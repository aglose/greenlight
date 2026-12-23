//! Rule sources: a project's own detekt rules, read from their Kotlin source and (from v0.3.0)
//! run by greenlight itself.
//!
//! `[detekt] rule-sources` names the project's detekt rule modules. greenlight reads them with
//! its own Kotlin parser and knows, without a build or a JVM, which rule sets and rules they
//! register, under which ids, with which options; v0.3.0 lowers each rule to an IR, admits it
//! whole or refuses it whole against one allow-list, and evaluates the admitted ones over a PSI
//! view exact with the Kotlin compiler's.
//!
//! # State (v0.3.0: execution on)
//!
//! v0.2.4 shipped the **inventory**: discovery ([`discover`]), activation as detekt would decide
//! it ([`RuleSources`]), precise warnings, `greenlight rules --sources`, the hand-off
//! configuration for the JVM run ([`handoff`]) and `require-rule-sources`.
//!
//! v0.3.0 runs them ([`run::EXECUTION`]): every rule is loaded ([`load`]), admitted or refused
//! whole, and an active admitted rule's status is "runs"; a refused one is "not run" with its
//! refusal (the construct, its place, why), warned about and handed off to the detekt run as
//! before (`docs/RULESRC.md`).
//!
//! | Interface | File | Package |
//! |---|---|---|
//! | Rule spec, refusals, stops | [`spec`] | shared (additive only) |
//! | Source index, discovery | [`index`], [`discover`] | v0.2.4 (P-lower may add) |
//! | PSI view, classes, tokens, members, walker, member dump | [`psi`] | P-psi |
//! | IR | [`ir`] | P-lower (agreed variants only) |
//! | Lowering, admission, loading | [`lower`], [`admit`], [`load`] | P-lower |
//! | Builtin table and host interface | [`allow`] | P-eval (types); rows by each package |
//! | Values, evaluator | [`value`], [`eval`] | P-eval |
//! | Kotlin stdlib rows | [`stdlib`] | P-stdlib |
//! | detekt API shim, engine integration | [`detekt`], [`run`] | P-detekt |
//!
//! The oracle tooling that proves each of them against real detekt is `tools/rulesrc/`
//! (maintainers only; CI runs no JVM).

pub mod admit;
pub mod allow;
pub mod converted;
pub mod detekt;
pub mod discover;
pub mod eval;
pub mod handoff;
pub mod index;
pub mod ir;
#[cfg(test)]
mod lang_conformance;
pub mod load;
pub mod lower;
pub mod modules;
pub mod psi;
pub mod run;
pub mod shared;
pub mod spec;
pub mod stdlib;
pub mod types;
pub mod value;

use crate::config::Config;
use crate::rules::{Origin, RuleMeta};
use crate::yaml::Yaml;
pub use spec::*;

/// Why no source rule runs, with execution off ([`run::EXECUTION`]): the status of every active
/// rule then, as in v0.2.4.
pub const NOT_IN_THIS_RELEASE: &str = "source execution arrives in v0.3.0";

/// Whether the detekt configuration turns a rule on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Activation {
    On,
    /// Off, and why (`not active in the detekt configuration`, …).
    Off(&'static str),
    /// The rule's or its set's id was not read from the source, so the configuration cannot be
    /// looked up: what was found instead.
    Unknown(String),
}

/// What happens to a rule in this run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Status {
    /// greenlight runs it from its source (admitted, v0.3.0).
    Runs,
    /// A loaded rule pack, plugin or rule crate has a rule of this set and id: that one runs.
    Native,
    /// Active, and greenlight does not run it: why. In v0.2.4 always [`NOT_IN_THIS_RELEASE`];
    /// from v0.3.0 also a refusal (the row's blocker).
    NotRun(String),
    /// Kept out of greenlight by `rule-sources-off`; detekt still runs it when it is active.
    KeptOut,
    /// Not active: detekt does not run it either.
    Off(&'static str),
}

/// One rule of the inventory with its place and its status.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    /// Indices into `Inventory::modules`, its `rule_sets`, and the set's `rules`.
    pub module: usize,
    pub set: usize,
    pub rule: usize,
    pub activation: Activation,
    pub status: Status,
}

impl Row {
    /// Whether the JVM detekt run is still needed for this rule: detekt would run it (or may:
    /// activation unknown) and greenlight does not.
    pub fn needs_jvm(&self) -> bool {
        matches!(self.status, Status::NotRun(_) | Status::KeptOut) && !matches!(self.activation, Activation::Off(_))
    }

    /// Whether `require-rule-sources = true` fails the run for this rule: active (or possibly
    /// active) and not run, and not kept out on purpose.
    pub fn fails_strict(&self) -> bool {
        matches!(self.status, Status::NotRun(_))
    }
}

/// The rule sources of a run: the inventory and each rule's status under the configuration.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct RuleSources {
    pub inventory: Inventory,
    pub rows: Vec<Row>,
}

impl RuleSources {
    /// Read the modules `[detekt] rule-sources` names and work out each rule's status. `metas`
    /// are the run's native rules (a pack's or plugin's rule of the same set and id runs in the
    /// source rule's place).
    pub fn load(cfg: &Config, metas: &[&RuleMeta]) -> RuleSources {
        if !run::EXECUTION {
            return RuleSources::of(discover::discover(&cfg.root, &cfg.rule_sources), cfg, metas);
        }
        let loaded = cfg.rulesrc_session.loaded(cfg);
        let mut sources = RuleSources::of(loaded.inventory.clone(), cfg, metas);
        sources.admit(&loaded);
        sources
    }

    /// The statuses of an inventory already read.
    pub fn of(inventory: Inventory, cfg: &Config, metas: &[&RuleMeta]) -> RuleSources {
        let mut rows = Vec::new();
        for (mi, module) in inventory.modules.iter().enumerate() {
            for (si, set) in module.rule_sets.iter().enumerate() {
                for (ri, rule) in set.rules.iter().enumerate() {
                    let activation = activation(cfg, module, set, rule);
                    let native = match (&set.id, &rule.id) {
                        (Some(s), Some(r)) => metas.iter().any(|m| m.origin == Origin::Custom && m.set == s && m.id == r),
                        _ => false,
                    };
                    let kept_out = rule.id.as_ref().is_some_and(|id| cfg.rule_sources_off.iter().any(|o| o == id));
                    let status = match &activation {
                        _ if native => Status::Native,
                        Activation::Off(why) => Status::Off(why),
                        _ if kept_out => Status::KeptOut,
                        // v0.3.0: `Runs` for an admitted rule, `NotRun(refusal)` for a refused one.
                        _ => Status::NotRun(NOT_IN_THIS_RELEASE.to_string()),
                    };
                    rows.push(Row { module: mi, set: si, rule: ri, activation, status });
                }
            }
        }
        RuleSources { inventory, rows }
    }

    /// The statuses under the loader's admission (`run::EXECUTION` only): an admitted rule that
    /// would be `NotRun` becomes `Runs`; a refused one is `NotRun(refusal)` and gets the
    /// refusal as its first blocker. `loaded` must be of the same inventory.
    pub fn admit(&mut self, loaded: &load::Loaded) {
        for row in &mut self.rows {
            let Some(l) = loaded.rule(row.module, row.set, row.rule) else {
                // Not the inventory's own text ("arrives in v0.3.0"): execution is on.
                if matches!(row.status, Status::NotRun(_)) {
                    row.status = Status::NotRun("greenlight did not load it from the module's sources".to_string());
                }
                continue;
            };
            let set = &mut self.inventory.modules[row.module].rule_sets[row.set];
            let registration = set.registration;
            let rule = &mut set.rules[row.rule];
            // An admitted rule that implements 2.x `RequiresAnalysisApi` runs (with types, in the
            // second pass): the marker blocks it no more.
            if l.admitted() {
                rule.blockers.retain(|b| b.construct != "RequiresAnalysisApi");
            }
            // The refusal is the rule's first blocker whatever its status.
            if let Some(r) = l.refusal() {
                if r.kind != RefusalKind::NotImplemented {
                    rule.blockers.insert(0, r.blocker());
                }
            }
            // A provider detekt does not load runs nothing there (`PROBE-FINDINGS.md`, 10): a
            // provider listed only for the other API generation is off, one found nowhere in the
            // source tree is not run (its services file may be generated by the build).
            if matches!(row.status, Status::NotRun(_)) {
                match registration {
                    Registration::OtherApi => {
                        row.status = Status::Off("its provider is listed only in the other detekt API generation's services file, which detekt does not load");
                        continue;
                    }
                    Registration::NotFound => {
                        row.status = Status::NotRun("its provider is registered nowhere in the source tree (no services file, no @AutoService), so greenlight cannot tell that detekt loads it".to_string());
                        continue;
                    }
                    Registration::Services | Registration::AutoService => {}
                }
            }
            match l.refusal() {
                Some(r) => {
                    if matches!(row.status, Status::NotRun(_)) {
                        row.status = Status::NotRun(r.message());
                    }
                }
                None if l.admitted() && matches!(row.status, Status::NotRun(_)) => row.status = Status::Runs,
                None => {}
            }
        }
    }

    pub fn set_of(&self, row: &Row) -> &RuleSetSpec {
        &self.inventory.modules[row.module].rule_sets[row.set]
    }

    pub fn rule_of(&self, row: &Row) -> &RuleSpec {
        &self.set_of(row).rules[row.rule]
    }

    /// The ids of the rule sets the sources provide (those read).
    pub fn set_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.inventory.rule_sets().filter_map(|s| s.id.clone()).collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// `set > id (file:line)` of a row, for messages.
    pub(crate) fn name_of(&self, row: &Row) -> String {
        let (set, rule) = (self.set_of(row), self.rule_of(row));
        format!("{} > {} ({})", set.shown_id(), rule.shown_id(), rule.loc)
    }

    /// The warnings of a run, one per rule that needs saying something about:
    ///
    /// - a rule that is on and does not run (with the place it is declared);
    /// - a rule whose id (or whose set's id) was not read, so whether it is on is unknown;
    /// - a rule the configuration turns on under one of the sources' rule sets that no provider
    ///   registers;
    /// - a module that could not be read.
    pub fn warnings(&self, cfg: &Config) -> Vec<String> {
        let mut out = Vec::new();
        for m in &self.inventory.modules {
            for p in &m.problems {
                out.push(format!("rule sources: {p}"));
            }
        }
        for row in &self.rows {
            let Status::NotRun(why) = &row.status else { continue };
            match &row.activation {
                Activation::Unknown(what) => out.push(format!(
                    "rule sources: {} does not run ({why}), and whether it is on is unknown: {what}; keep it in the detekt run",
                    self.name_of(row)
                )),
                _ => out.push(format!(
                    "rule sources: {} is on but does not run: {why}; keep it in the detekt run and import its report (`greenlight rules --sources --not-running --format detekt-yml`)",
                    self.name_of(row)
                )),
            }
        }
        // Rules the configuration turns on under a source rule set that the sources do not have.
        for set in self.inventory.rule_sets() {
            let Some(set_id) = &set.id else { continue };
            let Some(Yaml::Map(entries)) = cfg.detekt.get(set_id) else { continue };
            for (key, v) in entries {
                if !matches!(v, Yaml::Map(_)) || v.get("active").and_then(|a| a.as_bool()) != Some(true) {
                    continue;
                }
                let known = self.inventory.rule_sets().filter(|s| s.id.as_ref() == Some(set_id)).any(|s| s.rules.iter().any(|r| r.id.as_ref() == Some(key) || r.id.is_none()));
                if !known {
                    let w = format!("detekt configuration: {key} under `{set_id}` is on, but the provider {} ({}) registers no rule of that id, so it does not run", set.provider, set.loc);
                    if !out.contains(&w) {
                        out.push(w);
                    }
                }
            }
        }
        out
    }

    /// With `require-rule-sources = true`: the error for the rules that are on and do not run,
    /// or `None` when every active rule runs (or the key is off).
    pub fn strict_failure(&self, cfg: &Config) -> Option<String> {
        if !cfg.require_rule_sources {
            return None;
        }
        let unread: Vec<&String> = self.inventory.modules.iter().filter(|m| m.rule_sets.is_empty()).flat_map(|m| m.problems.iter()).collect();
        let failing: Vec<&Row> = self.rows.iter().filter(|r| r.fails_strict()).collect();
        if failing.is_empty() && unread.is_empty() {
            return None;
        }
        let mut msg = String::from("require-rule-sources: ");
        if !failing.is_empty() {
            msg.push_str(&format!("{} active source rule{} not run", failing.len(), if failing.len() == 1 { " is" } else { "s are" }));
        } else {
            msg.push_str("a rule source could not be read");
        }
        for p in unread {
            msg.push_str(&format!("\n  {p}"));
        }
        for row in failing {
            let Status::NotRun(why) = &row.status else { continue };
            msg.push_str(&format!("\n  {}: {why}", self.name_of(row)));
            if let Activation::Unknown(what) = &row.activation {
                msg.push_str(&format!(" (whether it is on is unknown: {what})"));
            }
        }
        msg.push_str("\n  (turn a rule off in the detekt configuration, list it in `[detekt] rule-sources-off`, or set `require-rule-sources = false`)");
        Some(msg)
    }
}

/// Whether detekt would run a rule under the configuration.
///
/// As the probe rule sets measured on detekt 1.23.8, 2.0.0-alpha.5 and alpha.7
/// (`tools/rulesrc/PROBE-FINDINGS.md`, section 6): a plugin's rule is off unless a configuration
/// in effect says `active: true`; the module's own `config/config.yml` is in effect only with
/// `build-upon-default-config`; the project's file wins over it; and a rule set's
/// `active: false` turns its rules off. `--all-rules` and running with no detekt configuration
/// at all were not probed and follow what greenlight does for detekt's own rules.
fn activation(cfg: &Config, module: &SourceModule, set: &RuleSetSpec, rule: &RuleSpec) -> Activation {
    if !cfg.detekt_enabled {
        return Activation::Off("detekt is disabled ([detekt] enabled = false)");
    }
    let Some(set_id) = &set.id else {
        return Activation::Unknown(format!("the rule set id of {} was not read ({})", set.provider, set.id_problem.as_deref().unwrap_or("no id")));
    };
    let Some(rule_id) = &rule.id else {
        return Activation::Unknown(format!("the rule id of {} was not read ({})", rule.class, rule.id_problem.as_deref().unwrap_or("no id")));
    };
    if !cfg.only.is_empty() {
        return if cfg.only.iter().any(|o| o == rule_id) { Activation::On } else { Activation::Off("not named by --only") };
    }
    if !cfg.restrict.is_empty() && !cfg.restrict.iter().any(|o| o == rule_id) {
        return Activation::Off("not among the rules this run is restricted to");
    }
    if !cfg.only_sets.is_empty() && !cfg.only_sets.iter().any(|s| s == set_id) {
        return Activation::Off("not in a rule set named by --only-set");
    }
    let project = cfg.detekt.get(set_id);
    let bundled = if cfg.detekt_defaults_in_effect() { module.config_yml.as_ref().and_then(|(_, y)| y.get(set_id)) } else { None };
    let active_of = |node: Option<&Yaml>| node.and_then(|n| n.get("active")).and_then(|a| a.as_bool());
    let set_active = active_of(project).or(active_of(bundled));
    if set_active == Some(false) {
        return Activation::Off("its rule set is off (`active: false`)");
    }
    let rule_node = |n: Option<&Yaml>| n.and_then(|s| s.get(rule_id)).cloned();
    let (in_project, in_bundled) = (rule_node(project), rule_node(bundled));
    let rule_active = active_of(in_project.as_ref()).or(active_of(in_bundled.as_ref()));
    match rule_active {
        Some(true) => Activation::On,
        // `--all-rules`, measured (`PROBE-FINDINGS.md` section 8) for a rule the configuration
        // does not name: 1.23.8 runs it, 2.0.0-alpha does not. A rule it names off is not measured.
        Some(false) if cfg.detekt_all_rules => Activation::Unknown("--all-rules with `active: false` was not measured for a plugin's rule".into()),
        Some(false) => Activation::Off("turned off in the detekt configuration (`active: false`)"),
        None if cfg.detekt_all_rules => match (rule.api, in_project.is_some() || in_bundled.is_some()) {
            (ApiGen::V1, false) => Activation::On,
            (ApiGen::V2, false) => Activation::Off("not named in the detekt configuration (detekt 2.x's --all-rules turns on only the rules it names)"),
            _ => Activation::Unknown("--all-rules for a rule named without `active` was not measured for a plugin's rule".into()),
        },
        None => Activation::Off("not turned on in the detekt configuration"),
    }
}

/// The engine's hook, for every detekt run: read the rule sources (once per session:
/// `run::Session::loaded`), register the admitted rules with the registry (`run::register`),
/// and, in the main run, note what the user must know and return the statuses.
///
/// A `[[detekt.sets]]` run (`files_within`) runs the same source rules over its files (detekt
/// loads its plugins for each run) and warns nothing of its own: the main run's warnings cover
/// it, and its stops go to the shared session.
pub fn attach(cfg: &mut Config, registry: &mut crate::rules::Registry) -> Option<RuleSources> {
    if cfg.rule_sources.is_empty() {
        return None;
    }
    let main = cfg.files_within.is_empty();
    let metas = registry.metas();
    let loaded = cfg.rulesrc_session.loaded(cfg);
    let mut sources = RuleSources::of(loaded.inventory.clone(), cfg, &metas);
    if run::EXECUTION {
        sources.admit(&loaded);
    }
    cfg.rule_source_configs = run::register(cfg, registry, &sources, &loaded);
    // The rule sets the sources provide are known: `check_unknown_detekt_config` then leaves
    // them to the per-rule notes here.
    cfg.rule_source_sets = sources.set_ids();
    if !main {
        return None;
    }
    if cfg.detekt_enabled {
        let warnings = sources.warnings(cfg);
        cfg.warnings.extend(warnings);
    }
    Some(sources)
}

/// The status column of `rules --sources`.
pub fn status_text(row: &Row) -> String {
    match (&row.status, &row.activation) {
        (Status::Runs, _) => "runs".to_string(),
        (Status::Native, _) => "runs: a loaded rule pack, plugin or rule crate provides it".to_string(),
        (Status::NotRun(why), Activation::Unknown(_)) => format!("not run: {why} (whether it is on is unknown: id not read)"),
        (Status::NotRun(why), _) => format!("not run: {why}"),
        (Status::KeptOut, Activation::On) => "off: kept out by rule-sources-off (on in detekt)".to_string(),
        (Status::KeptOut, _) => "off: kept out by rule-sources-off".to_string(),
        (Status::Off(why), _) => format!("off: {why}"),
    }
}

/// The blocking-construct column: the first thing known to keep the rule from running.
pub fn blocker_text(rule: &RuleSpec) -> String {
    match rule.blockers.first() {
        Some(b) => format!("{} ({}) {}", b.construct, b.reason, b.loc),
        None => "-".to_string(),
    }
}

/// `greenlight rules --sources`: the table, one line per rule, then the totals and, plainly,
/// that nothing runs in this release. `not_running`: only the rules the JVM run is still
/// needed for.
pub fn render_text(s: &RuleSources, not_running: bool) -> String {
    let rows: Vec<&Row> = s.rows.iter().filter(|r| !not_running || r.needs_jvm()).collect();
    let mut out = String::new();
    let (set_w, id_w) = rows.iter().fold((8, 8), |(a, b), r| (a.max(s.set_of(r).shown_id().len()), b.max(s.rule_of(r).shown_id().len())));
    for row in &rows {
        let (set, rule) = (s.set_of(row), s.rule_of(row));
        out.push_str(&format!("{:<set_w$}  {:<id_w$}  {}  {}  {}\n", set.shown_id(), rule.shown_id(), rule.api.name(), status_text(row), blocker_text(rule)));
    }
    for m in &s.inventory.modules {
        for p in &m.problems {
            out.push_str(&format!("problem: {p}\n"));
        }
        for n in &m.notes {
            out.push_str(&format!("note: {n}\n"));
        }
        for (class, loc) in &m.unregistered {
            out.push_str(&format!("note: rule class {class} ({loc}) is registered by no provider: detekt does not run it\n"));
        }
        for set in &m.rule_sets {
            match set.registration {
                Registration::OtherApi => out.push_str(&format!(
                    "note: provider {} ({}) is listed only in the services file of the other detekt API generation, from which detekt {} does not load it\n",
                    set.provider,
                    set.loc,
                    set.api.name()
                )),
                Registration::NotFound => out.push_str(&format!(
                    "note: provider {} ({}) is in no META-INF/services file and has no @AutoService: detekt loads it only if the build registers it\n",
                    set.provider, set.loc
                )),
                Registration::Services | Registration::AutoService => {}
            }
            if let Some(p) = &set.id_problem {
                out.push_str(&format!("note: rule set of {} ({}): id not read: {p}\n", set.provider, set.loc));
            }
            for r in &set.rules {
                if let Some(p) = &r.id_problem {
                    out.push_str(&format!("note: rule {} ({}): id not read: {p}\n", r.class, r.loc));
                }
            }
        }
    }
    let count = |f: &dyn Fn(&Row) -> bool| s.rows.iter().filter(|r| f(r)).count();
    let runs = count(&|r| matches!(r.status, Status::Runs | Status::Native));
    let not_run = count(&|r| matches!(r.status, Status::NotRun(_)));
    let off = count(&|r| matches!(r.status, Status::Off(_) | Status::KeptOut));
    out.push_str(&format!(
        "{} rule{} in {} rule set{} from {} rule source{}: {runs} run, {not_run} on and not run, {off} off\n",
        s.rows.len(),
        if s.rows.len() == 1 { "" } else { "s" },
        s.inventory.rule_sets().count(),
        if s.inventory.rule_sets().count() == 1 { "" } else { "s" },
        s.inventory.modules.len(),
        if s.inventory.modules.len() == 1 { "" } else { "s" },
    ));
    if !run::EXECUTION {
        out.push_str(&format!(
            "No source rule runs in this release: {NOT_IN_THIS_RELEASE}. Keep these rules in the detekt run and import its report;\n`greenlight rules --sources --not-running --format detekt-yml` writes the configuration for that run.\n"
        ));
    } else if not_run > 0 {
        out.push_str(&format!(
            "{not_run} active rule{} not run here: keep {} in the detekt run and import its report;\n`greenlight rules --sources --not-running --format detekt-yml` writes the configuration for that run.\n",
            if not_run == 1 { " is" } else { "s are" },
            if not_run == 1 { "it" } else { "them" },
        ));
    }
    out
}

/// `greenlight rules --sources --json`: one object per rule.
pub fn render_json(s: &RuleSources, not_running: bool) -> String {
    use crate::report::json_escape;
    let q = |v: &str| {
        let mut o = String::from("\"");
        json_escape(v, &mut o);
        o.push('"');
        o
    };
    let opt = |v: &Option<String>| v.as_deref().map_or("null".to_string(), q);
    let mut out = String::from("[");
    let mut first = true;
    for row in s.rows.iter().filter(|r| !not_running || r.needs_jvm()) {
        let (module, set, rule) = (&s.inventory.modules[row.module], s.set_of(row), s.rule_of(row));
        out.push_str(if first { "\n" } else { ",\n" });
        first = false;
        let status = match row.status {
            Status::Runs | Status::Native => "runs",
            Status::NotRun(_) => "not-run",
            Status::KeptOut | Status::Off(_) => "off",
        };
        let active = match row.activation {
            Activation::On => "true",
            Activation::Off(_) => "false",
            Activation::Unknown(_) => "null",
        };
        out.push_str(&format!(
            "{{\"source\":{},\"set\":{},\"id\":{},\"id_from\":{},\"class\":{},\"api\":{},\"file\":{},\"line\":{},\"provider\":{},\"active\":{active},\"status\":{},\"reason\":{},\"runs\":{}",
            q(&module.dir),
            opt(&set.id),
            opt(&rule.id),
            q(rule.id_from.name()),
            q(&rule.class),
            q(rule.api.name()),
            q(&rule.loc.file),
            rule.loc.line,
            q(&set.provider),
            q(status),
            q(&status_text(row)),
            matches!(row.status, Status::Runs | Status::Native),
        ));
        out.push_str(",\"id_problem\":");
        out.push_str(&opt(&rule.id_problem.clone().or_else(|| set.id_problem.clone())));
        out.push_str(",\"blocker\":");
        match rule.blockers.first() {
            Some(b) => out.push_str(&format!("{{\"construct\":{},\"reason\":{},\"file\":{},\"line\":{}}}", q(&b.construct), q(b.reason), q(&b.loc.file), b.loc.line)),
            None => out.push_str("null"),
        }
        out.push_str(",\"options\":[");
        for (i, o) in rule.options.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{{\"key\":{},\"default\":{}}}", q(o.key.as_deref().unwrap_or(&o.key_expr)), q(&o.default.show())));
        }
        out.push_str("]}");
    }
    out.push_str("\n]\n");
    out
}

/// `greenlight rules --source-subset`: the allow-list the loader admits rules against, printed
/// from the table the loader uses (`allow::Table::global`, `admit::LANGUAGE`). `rows` counts
/// what admission accepts; pending rows are written and not yet proven.
pub fn render_subset() -> String {
    let mut out = String::new();
    let tables = allow::tables();
    for t in &tables {
        out.push_str(&format!("{}: {} row{}", t.name, t.rows, if t.rows == 1 { "" } else { "s" }));
        if t.pending > 0 || t.refused > 0 {
            out.push_str(&format!(" ({} pending, {} refused)", t.pending, t.refused));
        }
        out.push('\n');
    }
    if !run::EXECUTION || tables.iter().all(|t| t.rows == 0) {
        out.push_str(&format!("No construct is admitted in this release: {NOT_IN_THIS_RELEASE}.\n"));
    }
    out
}

#[cfg(test)]
mod tests;
