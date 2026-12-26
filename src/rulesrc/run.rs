//! Engine integration. **Frozen interface (E0); owner: P-detekt.** Frozen: `EXECUTION`,
//! `Session`, `register`, `drop_stopped`, `SourceRule`, `to_raw`, `is_source_meta`.
//!
//! Admitted source rules join every detekt run (the main run and each `[[detekt.sets]]` run) as
//! `KtRule`s, one per rule, each with a leaked `RuleMeta` of `Origin::Custom` whose state the
//! Custom branch of `config::rule_state` decides (active, excludes, includes, aliases,
//! ignoreAnnotated, severity). Per file, per active source rule, on the worker thread
//! (`KtRule::file`, which the engine calls for `.kt` and `.kts` files alike):
//!
//! 1. the file's view (`psi::view_for`, shared by the source rules of the file); a file with
//!    syntax errors is skipped (`PsiView::has_errors`), and the CLI notes how many were
//!    (`Session::notes`);
//! 2. a fresh `eval::Interp` and a fresh rule instance (`Interp::instantiate` with the rule's
//!    `detekt::ConfigNode`): one instance per file, as detekt;
//! 3. `detekt::run_rule`; on `Ok`, each `Reported` -> `to_raw` -> the sink; on a stop, nothing is
//!    reported and the stop is recorded in the run's `Session`;
//! 4. after the run, `drop_stopped` removes every finding of every stopped rule (all files, all
//!    runs: the session is shared by the main run and its `[[detekt.sets]]` runs), and the CLI
//!    prints `Session::warnings` (one per stopped rule).

#![allow(dead_code)]

use super::detekt::{self, ConfigNode, ReportAt, Reported};
use super::eval::Interp;
use super::load::Loaded;
use super::psi::{self, FileCx, PsiView};
use super::spec::{ApiGen, Registration, Stop, StopKind};
use super::types::Types;
use super::{Activation, RuleSources, Status};
use crate::config::Config;
use crate::engine::Finding;
use crate::kotlin::KtFile;
use crate::rules::{KtRule, Origin, Raw, Registry, RuleMeta, Severity, Sink, NO_SIG, SIG_NODE};
use crate::yaml::Yaml;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

/// Whether admission decides statuses and admitted rules run (v0.3.0: on). Off, every rule is
/// reported `NotRun("source execution arrives in v0.3.0")` as in v0.2.4 (the inventory alone).
pub const EXECUTION: bool = true;

/// What one check run learns about its source rules while it runs: the modules read once, which
/// rules stopped, and the warnings to print. Shared (cloned handle) by the main run's `Config` and
/// its `[[detekt.sets]]` runs' (`Config::detekt_set_config`).
#[derive(Clone, Default)]
pub struct Session(Arc<Mutex<Log>>);

#[derive(Default)]
struct Log {
    /// The modules, read for (root, dirs).
    loaded: Option<((PathBuf, Vec<String>), Arc<Loaded>)>,
    /// (rule set, rule id) -> the first stop and the file it happened in.
    stopped: BTreeMap<(String, String), (Stop, String)>,
    /// (rule set, rule id) -> a file where the rule read a global, object or enum that something
    /// could change (`shared.rs`), and which.
    mutable_reads: BTreeMap<(String, String), (String, String)>,
    /// A rule that is on and that detekt runs but greenlight does not (refused, kept out, or a
    /// native port): it may change shared state no source rule here sees change.
    unobserved: Option<String>,
    /// (rule set, rule id) -> the files where a typed rule reported nothing for some node or the
    /// whole file, each with the number of nodes (`0`: the whole file), because it asked a type
    /// greenlight cannot tell for certain (`StopKind::TypeUnknown`).
    withheld: BTreeMap<(String, String), BTreeMap<String, u32>>,
    /// The files with syntax errors that an active source rule would have run on and that no
    /// source rule was given (`PsiView::has_errors`).
    syntax_skipped: BTreeSet<String>,
    warnings: Vec<String>,
}

impl Session {
    fn log(&self) -> std::sync::MutexGuard<'_, Log> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The modules of `cfg.rule_sources`, read, lowered and admitted the first time a run of this
    /// session asks.
    pub fn loaded(&self, cfg: &Config) -> Arc<Loaded> {
        let key = (cfg.root.clone(), cfg.rule_sources.clone());
        let mut log = self.log();
        if let Some((k, l)) = &log.loaded {
            if *k == key {
                return l.clone();
            }
        }
        let l = Arc::new(super::load::load(&cfg.root, &cfg.rule_sources));
        log.loaded = Some((key, l.clone()));
        l
    }

    /// Forget the stops and warnings of an earlier run of the same engine (`Engine::run`); the
    /// modules read stay.
    pub fn begin_run(&self) {
        let mut log = self.log();
        log.stopped.clear();
        log.mutable_reads.clear();
        log.withheld.clear();
        log.syntax_skipped.clear();
        log.warnings.clear();
    }

    /// A rule read, on `file`, a global, an object or an enum (`what`) that something could
    /// change: another rule may, in detekt, between files (`settle`).
    pub fn record_mutable_read(&self, set: &str, rule: &str, file: &str, what: String) {
        let mut log = self.log();
        let key = (set.to_string(), rule.to_string());
        match log.mutable_reads.get(&key) {
            Some((f, _)) if f.as_str() <= file => {}
            _ => {
                log.mutable_reads.insert(key, (file.to_string(), what));
            }
        }
    }

    /// Note a rule that is on and that greenlight does not run from its source.
    pub fn set_unobserved(&self, rule: String) {
        let mut log = self.log();
        if log.unobserved.is_none() {
            log.unobserved = Some(rule);
        }
    }

    /// After a run: a rule that read changeable shared state stops too when another rule could
    /// have changed it unseen (one that stopped, or a typed rule that withheld a node or a file,
    /// so greenlight did not see the rest of what it does, or one that detekt runs and greenlight
    /// does not), or when it withheld some itself.
    fn settle(&self) {
        let mut log = self.log();
        let reads = std::mem::take(&mut log.mutable_reads);
        let mut add = Vec::new();
        for (key, (file, what)) in &reads {
            if log.stopped.contains_key(key) {
                continue;
            }
            // A typed rule that withheld a node or a file did not run all of its code there: it,
            // or another, may have changed the state unseen (`record_withheld`).
            if log.withheld.contains_key(key) {
                add.push((key.clone(), (Stop::unsupported(format!("reads {what}, which it may change in detekt where greenlight withheld it for a type it cannot tell")), file.clone())));
                continue;
            }
            let other = log
                .stopped
                .keys()
                .find(|k| *k != key)
                .map(|(s, i)| format!("{s} > {i}, which stopped"))
                .or_else(|| log.withheld.keys().next().map(|(s, i)| format!("{s} > {i}, which greenlight withheld for a type it cannot tell")))
                .or_else(|| log.unobserved.clone().map(|r| format!("{r}, which greenlight does not run")));
            if let Some(other) = other {
                add.push((key.clone(), (Stop::unsupported(format!("reads {what}, which another rule ({other}) may change in detekt from one file to the next")), file.clone())));
            }
        }
        log.stopped.extend(add);
        log.mutable_reads = reads;
    }

    /// Record that a rule stopped on a file. The kept stop is the one of the smallest file path
    /// (files are checked in parallel; this makes the warning deterministic).
    pub fn record_stop(&self, set: &str, rule: &str, file: &str, stop: Stop) {
        let mut log = self.log();
        let key = (set.to_string(), rule.to_string());
        match log.stopped.get(&key) {
            Some((_, f)) if f.as_str() <= file => {}
            _ => {
                log.stopped.insert(key, (stop, file.to_string()));
            }
        }
    }

    /// A typed rule reported nothing for `nodes` nodes of `file` (`0`: for the whole file),
    /// whose type greenlight cannot tell for certain.
    pub fn record_withheld(&self, set: &str, rule: &str, file: &str, nodes: u32) {
        let mut log = self.log();
        let files = log.withheld.entry((set.to_string(), rule.to_string())).or_default();
        let e = files.entry(file.to_string()).or_insert(nodes);
        if nodes == 0 || *e == 0 {
            *e = 0;
        } else {
            *e = (*e).max(nodes);
        }
    }

    /// Whether a rule withheld some of what it would report on a file (`record_withheld`).
    pub fn withheld_on(&self, file: &str, rule: &str) -> bool {
        self.log().withheld.iter().any(|((_, id), files)| id == rule && files.contains_key(file))
    }

    pub fn any_withheld(&self) -> bool {
        !self.log().withheld.is_empty()
    }

    /// A source rule would have run on `file`, which has syntax errors: it was not given the file.
    pub fn record_syntax_skipped(&self, file: &str) {
        let mut log = self.log();
        if !log.syntax_skipped.contains(file) {
            log.syntax_skipped.insert(file.to_string());
        }
    }

    /// One note per typed rule that withheld findings: where, and why; then one for the files
    /// with syntax errors that no source rule was given.
    pub fn notes(&self) -> Vec<String> {
        let log = self.log();
        let mut out: Vec<String> = log
            .withheld
            .iter()
            .map(|((set, id), files)| {
                let whole = files.values().filter(|&&n| n == 0).count();
                let nodes: u32 = files.values().sum();
                let first = files.keys().next().map(String::as_str).unwrap_or("");
                format!("rule sources: {set} > {id} reports nothing for {nodes} declarations and {whole} whole files of {} files (the first {first}) whose types greenlight cannot tell for certain (inferred, platform or unresolved); detekt may report there", files.len())
            })
            .collect();
        // The smallest path: files are checked in parallel.
        if let Some(first) = log.syntax_skipped.iter().next() {
            out.push(match log.syntax_skipped.len() {
                1 => format!("rule sources: no source rule runs on 1 file with syntax errors ({first}); detekt may report there"),
                n => format!("rule sources: no source rule runs on {n} files with syntax errors (the first {first}); detekt may report there"),
            });
        }
        out
    }

    pub fn is_stopped(&self, set: &str, rule: &str) -> bool {
        self.log().stopped.contains_key(&(set.to_string(), rule.to_string()))
    }

    pub fn any_stopped(&self) -> bool {
        !self.log().stopped.is_empty()
    }

    pub fn warn(&self, w: String) {
        let mut log = self.log();
        if !log.warnings.contains(&w) {
            log.warnings.push(w);
        }
    }

    /// The warnings to print after the run: one per stopped rule, then the others.
    pub fn warnings(&self) -> Vec<String> {
        let log = self.log();
        let mut out: Vec<String> = log.stopped.iter().map(|((set, id), (stop, file))| format!("rule sources: {set} > {id} stopped on {file}: {}; none of its findings are reported", stop.message())).collect();
        out.extend(log.warnings.iter().cloned());
        out
    }
}

/// What a source rule's meta is made of: the same values give the same meta.
type MetaKey = (&'static str, &'static str, bool, Severity, Vec<&'static str>);

/// The metas of the source rules of this process: each leaked once per distinct value (every
/// engine, and every `[[detekt.sets]]` run, registers its rules again), and their addresses,
/// which tell them from packs' (`drop_stopped`, baseline import, `@Suppress`).
#[derive(Default)]
struct SourceMetas {
    by_value: HashMap<MetaKey, &'static RuleMeta>,
    addrs: HashSet<usize>,
}

static SOURCE_METAS: RwLock<Option<SourceMetas>> = RwLock::new(None);

/// The meta for a source rule: leaked the first time these values are seen, and remembered as a
/// source rule's.
pub fn leak_meta(meta: RuleMeta) -> &'static RuleMeta {
    let key: MetaKey = (meta.id, meta.set, meta.default_active, meta.severity, meta.aliases.to_vec());
    if let Some(m) = SOURCE_METAS.read().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|s| s.by_value.get(&key).copied()) {
        if m.origin == meta.origin && m.default_excludes == meta.default_excludes {
            return m;
        }
    }
    let mut w = SOURCE_METAS.write().unwrap_or_else(|e| e.into_inner());
    let s = w.get_or_insert_with(SourceMetas::default);
    if let Some(&m) = s.by_value.get(&key).filter(|m| m.origin == meta.origin && m.default_excludes == meta.default_excludes) {
        return m;
    }
    let m: &'static RuleMeta = Box::leak(Box::new(meta));
    s.addrs.insert(m as *const RuleMeta as usize);
    s.by_value.insert(key, m);
    m
}

/// Whether a meta is a source rule's (every source meta is `Origin::Custom`: other origins never
/// take the lock).
pub fn is_source_meta(m: &RuleMeta) -> bool {
    m.origin == Origin::Custom && SOURCE_METAS.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.addrs.contains(&(m as *const RuleMeta as usize)))
}

/// A string that lives as long as the process, once per distinct value (a meta holds `&'static
/// str`s, and every engine of a process registers the same ids again).
fn intern(s: &str) -> &'static str {
    static POOL: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let mut pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    let pool = pool.get_or_insert_with(HashMap::new);
    if let Some(&v) = pool.get(s) {
        return v;
    }
    let v: &'static str = Box::leak(s.to_string().into_boxed_str());
    pool.insert(s.to_string(), v);
    v
}

/// The detekt configuration a module's rules read: the project's, over the module's own
/// `config/config.yml` where detekt merges it (with `build-upon-default-config`, or with no
/// configuration at all: `PROBE-FINDINGS.md`, section 6).
fn effective_config(cfg: &Config, bundled: Option<&Yaml>) -> Arc<Yaml> {
    let project = cfg.detekt.clone();
    Arc::new(match bundled {
        Some(b) if cfg.detekt_defaults_in_effect() => crate::yaml::merge(b.clone(), project),
        _ => project,
    })
}

/// Add the admitted rules of `sources` to a run's registry (main run and `[[detekt.sets]]` runs
/// alike): one `SourceRule` with one leaked `Origin::Custom` meta per rule, the rules this run
/// does not turn on included (`merge_run` maps a set's metas to the main run's by origin and id,
/// so a rule only a set turns on needs its meta in the main run too). Whether a rule is on in a
/// run is `Config::rule_state`'s Custom branch: the meta's `default_active` (the activation of
/// `RuleSources`) and the run's `active`, `excludes`, `includes`, `aliases`, `ignoreAnnotated`
/// and `severity`.
///
/// Nothing is registered when detekt is off, for a rule a pack, plugin or rule crate provides
/// (`Status::Native`), for one kept out (`rule-sources-off`), for one whose id is unknown or that
/// is refused: those do not run here.
///
/// Returns the configuration each registered rule reads, by (rule set, rule id), for
/// `Config::rule_source_configs`.
pub fn register(cfg: &Config, registry: &mut Registry, sources: &RuleSources, loaded: &Arc<Loaded>) -> HashMap<(&'static str, &'static str), Arc<Yaml>> {
    let mut by_rule = HashMap::new();
    if !cfg.detekt_enabled {
        return by_rule;
    }
    let mut configs: HashMap<usize, Arc<Yaml>> = HashMap::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    // Only one detekt runs: active (a native port's row is `Native` whether its rule is on or off).
    if let Some(row) = sources.rows.iter().find(|r| matches!(r.status, Status::NotRun(_) | Status::KeptOut | Status::Native) && !matches!(r.activation, Activation::Off(_))) {
        cfg.rulesrc_session.set_unobserved(sources.name_of(row));
    }
    for row in &sources.rows {
        if !matches!(row.status, Status::Runs | Status::Off(_)) || matches!(row.activation, Activation::Unknown(_)) {
            continue;
        }
        let Some(l) = loaded.rule(row.module, row.set, row.rule) else { continue };
        if !l.admitted() {
            continue;
        }
        let (set, rule) = (sources.set_of(row), sources.rule_of(row));
        // A provider detekt does not load (or that greenlight cannot tell it loads) has no rules.
        if matches!(set.registration, Registration::OtherApi | Registration::NotFound) {
            continue;
        }
        let (Some(set_id), Some(rule_id)) = (&set.id, &rule.id) else { continue };
        if !seen.insert((set_id.clone(), rule_id.clone())) {
            continue;
        }
        let config = configs.entry(row.module).or_insert_with(|| effective_config(cfg, sources.inventory.modules[row.module].config_yml.as_ref().map(|(_, y)| y))).clone();
        let aliases: Vec<&'static str> = rule.default_aliases.iter().flatten().map(|a| intern(a)).collect();
        let meta = leak_meta(RuleMeta {
            id: intern(rule_id),
            origin: Origin::Custom,
            set: intern(set_id),
            default_active: row.activation == Activation::On,
            // What detekt reports for a plugin's rule with no `severity` configured.
            severity: if rule.api == ApiGen::V1 { Severity::Warning } else { Severity::Error },
            default_excludes: &[],
            aliases: Box::leak(aliases.into_boxed_slice()),
        });
        by_rule.insert((meta.set, meta.id), config.clone());
        let typed = l.entry.as_ref().is_some_and(|e| super::admit::is_typed(&loaded.modules[row.module].lowered.program, e.class));
        registry.kt.push(Box::new(SourceRule { meta, loaded: loaded.clone(), module: row.module, set: row.set, rule: row.rule, session: cfg.rulesrc_session.clone(), gen: rule.api, config, typed }));
    }
    by_rule
}

/// Whether detekt's own baseline and `@Suppress` semantics apply to a meta: a detekt rule's, or a
/// source rule's (a plugin's rule, in detekt).
pub fn detekt_semantics(m: &RuleMeta) -> bool {
    m.origin == Origin::Detekt || is_source_meta(m)
}

/// Whether a meta is of the origin `o`, where a detekt baseline's entries (`o` = `Detekt`) cover
/// source rules too.
pub fn origin_is(m: &RuleMeta, o: Origin) -> bool {
    m.origin == o || (o == Origin::Detekt && is_source_meta(m))
}

/// Remove the findings of every source rule that stopped in this run (`Engine::run`, after the
/// `[[detekt.sets]]` runs are merged: `merge_run` maps a set's metas to the main run's by origin
/// and id, so `register` gives every source rule a meta in every run, active or not).
pub fn drop_stopped(cfg: &Config, metas: &[&'static RuleMeta], findings: &mut Vec<Finding>) {
    let session = &cfg.rulesrc_session;
    session.settle();
    if !session.any_stopped() {
        return;
    }
    let stopped: Vec<bool> = metas.iter().map(|m| is_source_meta(m) && session.is_stopped(m.set, m.id)).collect();
    findings.retain(|f| !stopped.get(f.rule as usize).copied().unwrap_or(false));
}

/// A source rule as the engine runs it.
pub struct SourceRule {
    pub meta: &'static RuleMeta,
    pub loaded: Arc<Loaded>,
    /// Its place: `loaded.rule(module, set, rule)`.
    pub module: usize,
    pub set: usize,
    pub rule: usize,
    pub session: Session,
    pub gen: ApiGen,
    /// The configuration its `Config` reads: the project's over the module's own.
    pub config: Arc<Yaml>,
    /// It implements 2.x `RequiresAnalysisApi` (`admit::is_typed`): it runs in the second pass,
    /// with types, and only where detekt's typed rules run.
    pub typed: bool,
}

/// A typed rule withheld a node or a file, skipping code detekt runs, and something the rule
/// reaches throws by design (`RuleEntry::throws`): the skipped code may throw in detekt, which then
/// fails the run and reports nothing. A stop, then (every finding of the rule dropped), not a
/// withholding.
fn throws_past(at: &str) -> Stop {
    Stop::unsupported(format!("a type greenlight cannot tell for certain, in a rule that may throw in the code it would skip ({at}): detekt may fail the run there"))
}

impl SourceRule {
    /// The `Config` a rule instance gets: 2.x its own node, 1.x its set's.
    fn config_node(&self) -> ConfigNode {
        let path = match self.gen {
            ApiGen::V2 => vec![self.meta.set.to_string(), self.meta.id.to_string()],
            ApiGen::V1 => vec![self.meta.set.to_string()],
        };
        ConfigNode { root: self.config.clone(), path }
    }

    /// What the rule reports on one file, or why it stopped. A fresh evaluator and a fresh rule
    /// instance, as detekt makes one per file.
    fn run_file(&self, f: &KtFile, view: &PsiView, rule: u16, types: Option<&mut dyn Types>) -> Result<Vec<Raw>, Stop> {
        let Some(l) = self.loaded.rule(self.module, self.set, self.rule) else { return Ok(Vec::new()) };
        let Some(entry) = l.entry.as_ref().filter(|_| l.admitted()) else { return Ok(Vec::new()) };
        let module = &self.loaded.modules[self.module];
        let cx = FileCx { f, view };
        let mut interp = Interp::compiled(&module.lowered.program, self.gen, Some(cx), module.code.clone());
        if let Some(t) = types {
            interp = interp.with_types(t);
        }
        let instance = interp.instantiate(entry, detekt::config_value(self.config_node())).map_err(Interp::into_stop)?;
        if self.typed {
            interp.withhold_nodes(instance.clone());
        }
        let reported = match detekt::run_rule(&mut interp, &instance) {
            Ok(r) => r,
            Err(u) => {
                let stop = Interp::into_stop(u);
                // A type it cannot tell outside a node it can isolate: nothing on this file,
                // unless the rule changed what detekt keeps across files.
                if stop.kind == StopKind::TypeUnknown {
                    if let Some(at) = &entry.throws {
                        return Err(throws_past(at));
                    }
                    if let Some(what) = interp.shared_check().changed {
                        return Err(Stop::unsupported(format!("changes {what}, which detekt keeps from one file to the next")));
                    }
                    self.session.record_withheld(self.meta.set, self.meta.id, f.path, 0);
                    return Ok(Vec::new());
                }
                return Err(stop);
            }
        };
        if interp.withheld() > 0 {
            if let Some(at) = &entry.throws {
                return Err(throws_past(at));
            }
            // A withheld node did not run the rest of its visit: when a global, object or enum
            // the rule reached can carry what one visit leaves to a later one, what the rest of
            // the file reported may differ from detekt's. Nothing on this file, then.
            if interp.roots_carry() {
                if let Some(what) = interp.shared_check().changed {
                    return Err(Stop::unsupported(format!("changes {what}, which detekt keeps from one file to the next")));
                }
                self.session.record_withheld(self.meta.set, self.meta.id, f.path, 0);
                return Ok(Vec::new());
            }
            self.session.record_withheld(self.meta.set, self.meta.id, f.path, interp.withheld());
        }
        // detekt keeps globals, objects and enums from file to file (one JVM); here they start
        // fresh on every file, which is the same only if the rule left them as they were.
        let shared = interp.shared_check();
        if let Some(what) = shared.changed {
            return Err(Stop::unsupported(format!("changes {what}, which detekt keeps from one file to the next")));
        }
        if let Some(what) = shared.reads_mutable {
            self.session.record_mutable_read(self.meta.set, self.meta.id, f.path, what);
        }
        let mut out = Vec::with_capacity(reported.len());
        for r in &reported {
            // 1.x: a `CodeSmell` of another issue is a finding of another rule id, which this
            // rule's meta cannot carry.
            if let Some(id) = r.id.as_deref().filter(|id| *id != self.meta.id) {
                return Err(Stop::unsupported(format!("reports under the issue id `{id}`, not the rule's `{}`", self.meta.id)));
            }
            out.push(to_raw_checked(&cx, rule, r).map_err(Stop::unsupported)?);
        }
        Ok(out)
    }
}

impl KtRule for SourceRule {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn file(&self, f: &KtFile, out: &mut Sink) {
        // A typed rule runs in the second pass (`sem_file`).
        if self.typed {
            return;
        }
        let view = out.get_psi_view(f, self.gen);
        // A file with syntax errors is not run: greenlight's recovery differs from the compiler's.
        // `check` says so (`Session::notes`).
        if view.has_errors() {
            self.session.record_syntax_skipped(f.path);
            return;
        }
        match self.run_file(f, &view, out.rule, None) {
            Ok(raws) => out.raw.extend(raws),
            // The rule goes on with the other files, so the warning (the smallest path) does not
            // depend on the order the workers get to them.
            Err(stop) => self.session.record_stop(self.meta.set, self.meta.id, f.path, stop),
        }
    }

    fn wants_sem_file(&self) -> bool {
        self.typed
    }

    /// detekt runs a `RequiresAnalysisApi` rule on scripts too (`PROBE-FINDINGS.md`, 11.1).
    fn wants_scripts(&self) -> bool {
        self.typed
    }

    fn requires_detekt_types(&self) -> bool {
        self.typed
    }

    fn sem_file(&self, cx: &mut crate::sem::Sem, out: &mut Sink) {
        if !self.typed {
            return;
        }
        let f = cx.f;
        let view = out.get_psi_view(f, self.gen);
        if view.has_errors() {
            self.session.record_syntax_skipped(f.path);
            return;
        }
        match self.run_file(f, &view, out.rule, Some(cx)) {
            Ok(raws) => out.raw.extend(raws),
            Err(stop) => self.session.record_stop(self.meta.set, self.meta.id, f.path, stop),
        }
    }
}

/// A reported finding as the engine's `Raw`: `node` the nearest node of greenlight's tree at or
/// above the entity's element (`PsiView::k_anchor`: suppression and signature), `off` the byte
/// offset of its location (`Utf16Map::to_byte`), `sig` the element's bytes when it is not that
/// node itself (a leaf or a synthetic element) or `(SIG_NODE, n)` for a separate signature
/// element. `None` where the finding cannot be placed exactly (`to_raw_checked` says why).
pub fn to_raw(cx: &FileCx<'_>, rule: u16, r: &Reported) -> Option<Raw> {
    to_raw_checked(cx, rule, r).ok()
}

/// The byte offset `offset` UTF-16 units after the byte `start` (`Entity.from(element, offset)`:
/// detekt counts in the compiler's UTF-16 offsets, which leave a BOM out). A position inside a surrogate
/// pair, or past the end of the file, is not a position.
fn offset_of(view: &PsiView, len: usize, start: u32, offset: u32) -> Result<u32, String> {
    if offset == 0 {
        return Ok(start);
    }
    let units = view.utf16().to_utf16(start) + offset;
    view.utf16().to_byte(units).filter(|&b| b as usize <= len).ok_or_else(|| "an entity offset inside a surrogate pair or past the file".to_string())
}

/// `to_raw`, with the reason it could not place the finding.
pub fn to_raw_checked(cx: &FileCx<'_>, rule: u16, r: &Reported) -> Result<Raw, String> {
    let (f, view) = (cx.f, cx.view);
    let known = |n: u32, what: &str| if view.has(n) { Ok(n) } else { Err(format!("{what} is not an element of the file")) };
    let anchor = |n: u32| view.k_anchor(n).ok_or_else(|| "an element with no node in greenlight's tree to suppress or sign by".to_string());
    // A script is signed by its text, which the compiler's `KtScript` takes to the end of the
    // file (white space after its last declaration too): the node of greenlight's tree ends at
    // the last token (`DeclNames:1st.kts:class InScript ` in a baseline).
    let script = psi::classes::by_name("KtScript");
    let own_sig = |e: u32| if view.k_node(e).is_some() && script.is_none_or(|s| view.class(e) != s) { NO_SIG } else { view.byte_range(e) };
    // The element the finding is about (suppression), its byte offset or line and column, and
    // what names it in a baseline.
    let (about, off, line_col, mut sig) = match &r.at {
        ReportAt::Element { element, offset } => {
            let e = known(*element, "the entity's element")?;
            let off = offset_of(view, f.src.len(), view.byte_range(e).0, *offset)?;
            (e, off, None, own_sig(e))
        }
        ReportAt::Name { decl } => {
            let d = known(*decl, "the declaration")?;
            let k = view.k_node(d).ok_or("the declaration of Entity.atName is not a node of greenlight's tree")?;
            let off = match f.name_node(k) {
                Some(n) => f.span(n).0,
                None => view.byte_range(d).0,
            };
            (d, off, None, NO_SIG)
        }
        ReportAt::LineCol { element, line, col } => {
            let e = known(*element, "the entity's element")?;
            (e, view.byte_range(e).0, Some((*line, *col)), own_sig(e))
        }
        ReportAt::PackageOrFirstDecl => {
            // `file.packageDirective ?: file.firstChild ?: file`; the signature is the file's.
            let pkg = psi::classes::by_name("KtPackageDirective");
            let kids = view.all_children(view.root());
            let at = kids.iter().copied().find(|&k| pkg.is_some_and(|p| view.class(k) == p)).or(kids.first().copied()).unwrap_or(view.root());
            (at, view.byte_range(at).0, None, (SIG_NODE, anchor(view.root())?))
        }
    };
    if let Some(s) = r.signature {
        let s = known(s, "the signature element")?;
        sig = (SIG_NODE, anchor(s)?);
    }
    let node = anchor(about)?;
    let (line, col) = line_col.unwrap_or((0, 0));
    Ok(Raw { rule, off, node, msg: r.message.clone(), line, col, severity: None, sig, alt: NO_SIG })
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod run_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Origin, Severity};

    fn meta(id: &'static str) -> RuleMeta {
        RuleMeta { id, origin: Origin::Custom, set: "team", default_active: false, severity: Severity::Error, default_excludes: &[], aliases: &[] }
    }

    #[test]
    fn a_stop_drops_every_finding_of_its_rule_and_warns_once() {
        let cfg = Config::new(std::env::temp_dir());
        let stopping = leak_meta(meta("NoFoo"));
        let other = leak_meta(meta("NoBar"));
        // A pack's rule of the same set and id is not a source rule.
        let pack: &'static RuleMeta = Box::leak(Box::new(meta("NoFoo")));
        let metas = vec![stopping, other, pack];
        let finding = |rule: u16| Finding { rule, file: 0, line: 1, col: 1, msg: String::new(), anchor: 0, severity: None, node: u32::MAX, sig: crate::rules::NO_SIG, alt: crate::rules::NO_SIG };
        let mut findings: Vec<Finding> = (0..3).map(finding).collect();
        drop_stopped(&cfg, &metas, &mut findings);
        assert_eq!(findings.len(), 3);
        let s = cfg.rulesrc_session.clone();
        s.record_stop("team", "NoFoo", "b/B.kt", Stop::unsupported("x"));
        s.record_stop("team", "NoFoo", "a/A.kt", Stop::unsupported("y"));
        s.record_stop("team", "NoFoo", "c/C.kt", Stop::unsupported("z"));
        drop_stopped(&cfg, &metas, &mut findings);
        assert_eq!(findings.iter().map(|f| f.rule).collect::<Vec<_>>(), vec![1, 2]);
        let w = cfg.rulesrc_session.warnings();
        assert_eq!(w.len(), 1);
        assert!(w[0].starts_with("rule sources: team > NoFoo stopped on a/A.kt: "), "{}", w[0]);
        assert!(w[0].contains('y'), "{}", w[0]);
    }

    #[test]
    fn a_session_reads_the_modules_once() {
        let mut cfg = Config::new(std::env::temp_dir().join("gl-rulesrc-no-such-root"));
        cfg.rule_sources = vec!["rules".into()];
        let a = cfg.rulesrc_session.loaded(&cfg);
        let b = cfg.rulesrc_session.clone().loaded(&cfg);
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(a.inventory.modules.len(), 1);
    }
}
