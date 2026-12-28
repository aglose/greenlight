//! The engine: find the files, give each to a thread, run every rule over it in one walk, and
//! collect what they report.
//!
//! There is no cache and no state between runs. A run is: list the files; each worker thread takes
//! the next file, reads it into a buffer it reuses, lexes and parses it into arrays it reuses, and
//! walks the tree once, calling the rules that asked for each node kind (for XML, each element and
//! attribute name). Checks that need the whole project note facts as the files go by and read them
//! once at the end. Memory is what one thread needs for its largest file, times the threads, plus
//! the findings and the facts.

use crate::config::{Config, DetektTypeResolution, RuleState};
use crate::glob::{glob_match, GlobSet};
use crate::kotlin::{KtFile, KtWorkspace, K};
use crate::project::{Project, ProjectSink};
use crate::rules::android;
use crate::rules::{name_hash, FactBuf, IdHash, IssuePhases, Origin, Registry, RuleMeta, Severity, Sink, Str, XmlKind, FILE_LEVEL};
use crate::xml::{XmlDoc, XmlFile};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Kotlin,
    /// A Kotlin script other than a Gradle one (`*.kts`): detekt rules only.
    Script,
    /// A Gradle Kotlin script (`build.gradle.kts`, `settings.gradle.kts`): lint's Gradle hooks, and
    /// detekt rules as a script (detekt analyses every `.kts` under its input).
    Gradle,
    Xml(XmlKind),
    /// A resource that is not XML (an image, a font): it exists, and that is all greenlight reads.
    Asset,
    /// A resource folder (`res/values-fr`), empty or not, as lint's resource-folder scanners see
    /// it; listed only when a project check runs. Findings about it have no line.
    Dir,
    /// Project checks use package/name facts even with Java analysis off.
    /// Only explicitly enabled Java lint checks tokenize these files.
    Java,
    /// A text file lint reads whole: Groovy build scripts, the build's `.properties` files and possible ProGuard files
    /// (`*.pro`, `*.txt`, `*.cfg`). Listed only when a project check runs; the checks read the
    /// ones lint analyses in `finish`.
    Text,
    /// A compiled class, library jar, virtual jar entry, or file in a resource or asset folder
    /// (`blob_folder`): a direct child of `assets`, and a `.pem` or `.key` file anywhere in an
    /// `assets` or `res` folder that is not a resource by its place. Listed only when a project
    /// check runs.
    Blob,
}

#[derive(Clone)]
pub struct SourceFile {
    /// Path relative to the root, with `/` separators.
    pub rel: String,
    pub kind: FileKind,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub rule: u16,
    pub file: u32,
    pub line: u32,
    pub col: u32,
    pub msg: String,
    /// Hash of the reported line's text with its whitespace removed: what makes a finding
    /// recognisable in the baseline after the lines above it have moved.
    pub anchor: u32,
    /// The finding's own severity, when it is not its rule's (lint's `Incident.overrideSeverity`).
    pub severity: Option<Severity>,
    /// The syntax node of the file it is about (what detekt takes the entity's signature from),
    /// `u32::MAX` for none: a lint finding, a finding about a file as a whole, an imported one.
    pub node: u32,
    /// Bytes of the file whose text is the signature of the entity, if a leaf (`Raw::sig`).
    pub sig: (u32, u32),
    /// The entity detekt 2.0.0-alpha.5/alpha.6 name a ktlint wrapper finding by (`Raw::alt`).
    pub alt: (u32, u32),
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub kotlin_files: u32,
    pub xml_files: u32,
    pub gradle_files: u32,
    pub java_files: u32,
    pub bytes: u64,
    pub lines: u64,
    pub syntax_errors: u32,
    pub files_with_syntax_errors: u32,
    pub facts: u32,
    /// The second pass (rules that need names and types): files it parsed again, the time to
    /// join the declarations and open the libraries, and the time of the pass itself.
    pub sem_files: u32,
    pub sem_world_us: u64,
    pub sem_pass_us: u64,
    /// Summed over the workers: reading and parsing the files again, and the rules with the
    /// resolver.
    pub sem_parse_us: u64,
    /// Summed over the first pass's workers: writing down each file's declarations.
    pub sem_stub_us: u64,
    pub sem_rules_us: u64,
    /// What the second pass read from the libraries: classes, packages, megabytes inflated, and
    /// the time that took, summed over the threads.
    pub lib_classes: u64,
    pub lib_packages: u64,
    pub lib_inflated: u64,
    pub lib_us: u64,
    /// Answers taken from what an earlier run kept of the libraries, of how many it kept;
    /// whether the archives had to be opened; whether this run added to what is kept, and how
    /// long writing that took.
    pub lib_cached: u64,
    pub lib_kept: u64,
    pub lib_opened: bool,
    pub lib_saved: bool,
    pub lib_save_us: u64,
    pub lib_cache_hit: crate::classpath::CacheHit,
    pub lib_hashed: u64,
    pub lib_open_us: u64,
    pub sem: crate::sem::SemStats,
}

impl Stats {
    fn add(&mut self, s: &Stats, facts: usize) {
        self.kotlin_files += s.kotlin_files;
        self.sem_stub_us += s.sem_stub_us;
        self.xml_files += s.xml_files;
        self.gradle_files += s.gradle_files;
        self.java_files += s.java_files;
        self.bytes += s.bytes;
        self.lines += s.lines;
        self.syntax_errors += s.syntax_errors;
        self.files_with_syntax_errors += s.files_with_syntax_errors;
        self.facts += facts as u32;
    }
}

/// Where a run's time went, for `check --stats` (`Engine::time_rules`): wall times of the
/// passes, each `[[detekt.sets]]` run's, and per rule the time of its second-pass and project
/// parts, summed over the threads.
#[derive(Default, Clone, Debug)]
pub struct Timings {
    /// The first pass (listing, reading, parsing, the rules of one file), wall.
    pub pass_one_us: u64,
    /// The project checks, with the project they look at, wall.
    pub project_us: u64,
    /// Per rule (the run's numbering), microseconds of its second-pass and project parts. A lint
    /// check's time is its first issue's.
    pub rule_us: Vec<u64>,
    /// Each `[[detekt.sets]]` run: its `include`, and its wall time.
    pub sets: Vec<(String, u64)>,
    /// `conclude`, wall (the second pass is part of it).
    pub conclude_us: u64,
    /// Opening the classpath and the library cache of the second pass, wall.
    pub classpath_open_us: u64,
    /// Each project check: its first issue's number (the run's numbering) and its time.
    pub check_us: Vec<(usize, u64)>,
}

/// A piece of work: a directory to list, or a few files to check.
enum Task {
    Dir(String),
    Files(Vec<(u32, SourceFile)>),
}

struct QueueState {
    tasks: Vec<Task>,
    /// Threads holding a task: while any is, more tasks may still appear.
    active: usize,
}

struct Queue {
    state: Mutex<QueueState>,
    ready: Condvar,
}

impl Queue {
    /// The next task, waiting for one while other threads may still produce some; `None` when
    /// there is nothing left and nobody working.
    fn take(&self) -> Option<Task> {
        let mut q = self.state.lock().unwrap();
        loop {
            // Last in, first out: a thread tends to continue in the directory it just listed.
            if let Some(t) = q.tasks.pop() {
                q.active += 1;
                return Some(t);
            }
            if q.active == 0 {
                self.ready.notify_all();
                return None;
            }
            q = self.ready.wait(q).unwrap();
        }
    }

    /// Hand in the tasks a finished task produced.
    fn finish(&self, found: &mut Vec<Task>) {
        let mut q = self.state.lock().unwrap();
        q.active -= 1;
        let n = found.len();
        q.tasks.append(found);
        if n > 1 || (n == 0 && q.active == 0 && q.tasks.is_empty()) {
            self.ready.notify_all();
        } else if n == 1 {
            self.ready.notify_one();
        }
    }
}

pub struct Run {
    pub files: Vec<SourceFile>,
    pub findings: Vec<Finding>,
    pub stats: Stats,
    pub metas: Vec<&'static RuleMeta>,
    /// Each rule's severity, after configuration.
    pub severities: Vec<Severity>,
    /// The entries of lint's own baselines (`lint { baseline }`) that held a finding of this run.
    pub lint_held: Vec<crate::lintopts::Held>,
    /// The fixes greenlight's own rules offered with their findings (`Sink::fix`), sorted by
    /// file, line, column and rule; kept beside the findings, which they are found by
    /// (`fix_of`). Empty unless an own rule is on.
    pub fixes: Vec<FixEntry>,
}

impl Run {
    /// A finding's severity: its own, else its rule's.
    pub fn severity(&self, f: &Finding) -> Severity {
        f.severity.unwrap_or(self.severities[f.rule as usize])
    }

    /// The fix offered with a finding: the one entry of its rule at its place. `None` for a
    /// finding with none, and where two findings of one rule share the place (which one an entry
    /// is of cannot be told, so neither is fixed).
    pub fn fix_of(&self, f: &Finding) -> Option<&FixEntry> {
        if self.fixes.is_empty() {
            return None;
        }
        let key = (f.file, f.line, f.col, f.rule);
        let at = self.fixes.partition_point(|e| e.key() < key);
        let entry = self.fixes.get(at).filter(|e| e.key() == key)?;
        let twice = self.fixes.get(at + 1).is_some_and(|e| e.key() == key);
        (!twice).then_some(entry)
    }
}

/// The fix one finding of an own rule offers (`Sink::fix`): kept beside the findings
/// (`Run::fixes`), so `Finding` stays as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixEntry {
    pub file: u32,
    pub line: u32,
    pub col: u32,
    pub rule: u16,
    pub edits: Vec<FixEdit>,
}

impl FixEntry {
    fn key(&self) -> (u32, u32, u32, u16) {
        (self.file, self.line, self.col, self.rule)
    }
}

/// One edit of a fix: bytes `start..end` of the file as the engine read it (line ends normalized
/// to `\n`), at 1-based lines and columns `from`..`to` (UTF-16 units, as `Finding::col`; `to` is
/// exclusive), whose text `old` becomes `new`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixEdit {
    pub start: u32,
    pub end: u32,
    pub from: (u32, u32),
    pub to: (u32, u32),
    pub old: String,
    pub new: String,
}

/// The edits offered with raw finding `index` of a file (`Sink::fix`), placed in its text. `None`
/// when it offers none, or when one is not a range of whole characters of the text (the rule's
/// mistake: the finding is then reported without a fix).
fn fix_edits(src: &[u8], lexed: &crate::kotlin::Lexed, fixes: &[(u32, crate::rules::Edit)], index: u32) -> Option<Vec<FixEdit>> {
    let mut out = Vec::new();
    for (_, e) in fixes.iter().filter(|(i, _)| *i == index) {
        let (start, end) = (e.start as usize, e.end as usize);
        let boundary = |at: usize| at == src.len() || src.get(at).is_some_and(|&b| (b & 0xC0) != 0x80);
        if start > end || end > src.len() || !boundary(start) || !boundary(end) {
            return None;
        }
        let old = std::str::from_utf8(&src[start..end]).ok()?.to_string();
        out.push(FixEdit { start: e.start, end: e.end, from: lexed.line_col(src, e.start), to: lexed.line_col(src, e.end), old, new: e.text.clone() });
    }
    (!out.is_empty()).then_some(out)
}

/// What listing the project's files found.
pub struct Discovery {
    pub files: Vec<SourceFile>,
    /// Directories holding a Gradle build file, relative to the root, sorted.
    pub modules: Vec<String>,
    pub has_version_catalog: bool,
    pub java_files: u32,
}

/// Compact kind -> rule-slot dispatch table stored in one contiguous buffer (no per-kind heap
/// indirection in the AST node and token hot loops).
struct DispatchTable {
    entries: Box<[u16]>,
    ranges: [(u32, u32); 256],
}

impl DispatchTable {
    fn from_vecs(vecs: Vec<Vec<u16>>) -> Self {
        let total: usize = vecs.iter().map(|v| v.len()).sum();
        let mut entries = Vec::with_capacity(total);
        let mut ranges = [(0u32, 0u32); 256];
        for (k, v) in vecs.into_iter().enumerate() {
            let start = entries.len() as u32;
            entries.extend_from_slice(&v);
            ranges[k] = (start, entries.len() as u32);
        }
        DispatchTable { entries: entries.into_boxed_slice(), ranges }
    }

    #[inline]
    fn get(&self, kind: usize) -> &[u16] {
        let (s, e) = self.ranges[kind];
        &self.entries[s as usize..e as usize]
    }
}

pub struct Engine {
    pub cfg: Config,
    pub registry: Registry,
    pub metas: Vec<&'static RuleMeta>,
    pub states: Vec<RuleState>,
    /// For each Kotlin node kind, who wants it: a detekt rule (its index) or a lint check (the
    /// number of detekt rules plus its index).
    dispatch: DispatchTable,
    // A named bucket includes the unrestricted visitors, in registration order.
    named_calls: crate::sem::fx::FxMap<&'static [u8], Vec<u16>>,
    /// The same for Gradle scripts (lint checks only; stored as check indices).
    gradle_dispatch: DispatchTable,
    /// Active detekt rules.
    kt_active: Vec<u16>,
    /// Active rules of the second pass, those of them with a per-file hook, and who wants each
    /// node kind there.
    sem_active: Vec<u16>,
    sem_file_rules: Vec<u16>,
    sem_dispatch: DispatchTable,
    /// Per `KtRule`: whether its second-pass hooks also visit Kotlin scripts (`*.kts`, `*.gradle.kts`).
    sem_scripts: Vec<bool>,
    /// Whether any active `sem_active` rule is a custom rule (`Origin::Custom`).
    any_custom_sem: bool,
    /// The lint checks of the second pass (`LintCheck::sem_node`, `sem_file`), as check indices:
    /// the active ones, those of them with a per-file hook, and who wants each node kind.
    lint_sem_active: Vec<u16>,
    lint_sem_file: Vec<u16>,
    lint_sem_dispatch: DispatchTable,
    /// Per lint check: whether its semantic pass can run without an external classpath.
    lint_sem_no_cp: Vec<bool>,
    /// Whether any active `lint_sem_active` check can run without an external classpath.
    any_lint_sem_no_cp: bool,
    /// Per lint check: whether its second-pass hooks also visit Kotlin scripts (`*.kts`, `*.gradle.kts`).
    lint_sem_scripts: Vec<bool>,
    /// Whether any active second-pass rule or check visits Kotlin scripts.
    any_sem_scripts: bool,
    /// Auxiliary-file include globs derived from `cfg.include` (directory prefixes preserved,
    /// file-extension suffixes stripped) so `Asset`/`Dir`/`Text`/`Blob` lint inputs still run.
    aux_include: Vec<String>,
    /// Whether `cfg.include` explicitly names `.gradle` or `.kts` files.
    include_mentions_gradle: bool,
    /// What those checks share for the run (`rules::lint::types`); nothing is read until asked.
    lint_types: crate::rules::lint::types::Shared,
    /// Per lint check: the index of its first issue among the metas.
    issue_base: Vec<u16>,
    /// Per lint check: whether any of its issues is active.
    check_active: Vec<bool>,
    /// Per lint check: whether it is one of greenlight's own (`Origin::Greenlight`), which none of
    /// lint's own gates applies to: it sees every Kotlin file, not only those lint's model has
    /// (`lint_sees`).
    check_own: Vec<bool>,
    /// Per lint check: the kinds of XML file it looks at, as bits.
    xml_mask: Vec<u32>,
    /// XML kinds needed by any active check. Only restrict file discovery for isolated fixes.
    all_xml_mask: u32,
    elem_map: HashMap<u64, Vec<u16>, IdHash>,
    elem_all: Vec<u16>,
    attr_map: HashMap<u64, Vec<u16>, IdHash>,
    attr_all: Vec<u16>,
    xml_file_checks: Vec<u16>,
    kt_file_checks: Vec<u16>,
    kt_file_checks_scripts: Vec<bool>,
    project_checks: Vec<u16>,
    /// Per lint check: whether it is among `project_checks` (its `finish` runs, and it sees every
    /// file for the facts it reads there).
    check_project: Vec<bool>,
    /// The active checks whose hooks serve only some of their issues (`LintCheck::issue_phases`:
    /// a plugin's). Each file enters their phases only as `gate_open` says. Empty without one.
    gated: Vec<u16>,
    /// Per lint check: whether it is among `gated` (so the per-file passes ask no other check for
    /// its `issue_phases`).
    check_gated: Vec<bool>,
    /// Whether the run lists the project's `.java` files (for the project checks' facts): when an
    /// active check has a project hook, whether or not its issues on need it (`gated`), as before
    /// per-rule phases. The lint checks of the second pass do not read this list: they look for
    /// `package-info.java` themselves in every run (`lint::types::Shared::java_packages`), so that
    /// which project checks are on changes nothing of what they find.
    list_java: bool,
    /// Whether the run leaves the Kotlin sources (`.kt`, `.kts` other than build scripts) and the
    /// `.java` files unread: a run under `restrict` (`fix --lint`) whose rules on have nothing to
    /// do in them. No rule on reads them, no project check gathers facts from them, and no
    /// second pass needs their declarations; only what a run reports from other files counts.
    sources_unread: bool,
    any_gradle: bool,
    /// The checks whose Gradle hooks are the dependency-declaration and method-call callbacks
    /// (`LintCheck::wants_gradle_dependencies`, `wants_gradle_method_calls`): run in a build script only where
    /// `lint::gradle::lint_analyses` says lint analyses its module.
    gradle_deps: Vec<u16>,
    /// The distinct path scopes among the rules (a rule's own excludes and includes, and which
    /// tool's paths narrow it), and each rule's. Hundreds of rules share a handful of scopes, so
    /// a file is matched against each scope once, not against each rule's globs. The first
    /// `n_active_scopes` are those of active rules: all a file's checking needs.
    scopes: Vec<Scope>,
    n_active_scopes: usize,
    rule_scope: Vec<u16>,
    /// Per tool (`tool_slot`): its own `include` / `exclude`, once for all its rules.
    tool_paths: [ToolPaths; 4],
    /// `GREENLIGHT_SLOW_MS=n`: name each file that takes longer than this to check, on stderr.
    slow_ms: Option<u128>,
    /// The root as text, for `KtFile::root`.
    root_str: String,
    /// Per rule: whether it is on in this run (what `is_enabled` answers).
    enabled: Vec<bool>,
    /// Options the rules found invalid while reading their configuration. detekt fails the run
    /// on such a configuration; `greenlight check` does too.
    pub config_errors: Vec<String>,
    /// The project's detekt rules read from source (`[detekt] rule-sources`), with each rule's
    /// status; `None` when the configuration names none.
    pub rule_sources: Option<crate::rulesrc::RuleSources>,
    /// Active ktlint rules (their `.editorconfig` decides per file whether they run), and the
    /// `.editorconfig` files read so far.
    ktlint_rules: Vec<u16>,
    editorconfigs: crate::editorconfig::EditorConfigs,
    /// For each token kind, the rules that asked for it (`KtRule::tokens`).
    tok_dispatch: DispatchTable,
    any_tok_rule: bool,
    gap_rules: Vec<u16>,
    /// The root is a Gradle build and a lint check is on: which files lint's model has is
    /// decided by `lint_sees`.
    gradle: Option<GradleView>,
    /// Some `[[detekt.sets]]` has rules of the second pass on, so the libraries are needed.
    sets_need_types: bool,
    /// A targeted run whose findings in the targeted files do not depend on the other files
    /// (`files_independent`): only the targeted files are checked.
    narrow: bool,
    /// The directories no file is read in.
    pub(crate) skipped: crate::skipped::Skipped,
    /// Per rule: whether `--no-types` / `[types] enabled = false` turned it off in this run. Its
    /// baseline entries are held: neither matched nor gone (`types_off_for`).
    types_off: Vec<bool>,
    /// Per `[[detekt.sets]]` run: the ids of its detekt rules `--no-types` turned off there. Only
    /// in that set's files are their baseline entries held.
    sets_types_off: Vec<Vec<&'static str>>,
    /// Per rule: whether its findings are withheld in the modules whose part of the model is out
    /// of date (`Config::stale_modules`): a rule on with a part in the second pass, or a check
    /// that reads the model or the classpath. Its baseline entries there are held too. Empty when
    /// no module is stale.
    stale_held: Vec<bool>,
    /// Per `[[detekt.sets]]` run: the ids of the detekt rules withheld likewise in that set's run.
    sets_stale_held: Vec<Vec<&'static str>>,
    /// Whether a rule on needs types or reads the model or the classpath (`judges_from_model`).
    any_model_judged: bool,
    /// The classpath the checks were configured with. A check may keep it from `configure`, so
    /// the run's must be the same (#209): libraries are given before the engine is made
    /// (`model::attach_for_run`), never after; `run` asserts it in a debug build.
    configured_classpath: Vec<std::path::PathBuf>,
    /// `time_rules`: whether the run keeps `timings`.
    timing: bool,
    timings: Mutex<Timings>,
    /// Whether a lint check is on (then the build scripts' places matter to every file).
    lint_on: bool,
    /// With `[detekt] type-resolution = "auto"`: the detekt rules on that detekt runs only with
    /// type resolution though they need no second pass here; off in a run with no libraries.
    detekt_types_only: Vec<u16>,
    /// What a run found worth saying once (checks that are silent for want of a setting, lint
    /// checks the build adds that do not run): `check` prints them after the run.
    pub notes: std::sync::Mutex<Vec<String>>,
    /// The fixes own rules offered with the findings of this run (`Run::fixes`), as the workers
    /// found them. Empty unless an own rule with a fix is on.
    own_fixes: Mutex<Vec<FixEntry>>,
}

/// What lint's Gradle model knows of the build at the root.
struct GradleView {
    /// The directories of the projects `settings.gradle(.kts)` includes, sorted; `None` when it
    /// cannot be read that way (then every directory with a build script counts as a project).
    projects: Option<Vec<String>>,
}

/// lint checks that report nothing in a module of a Gradle build whose minSdk greenlight does not
/// know (neither the model, the module's script, `[[lint.modules]]` nor `[lint] min-sdk` says).
pub const MIN_SDK_CHECKS: &[&str] = &["NewApi", "InlinedApi", "UnusedAttribute", "RtlCompat"];

/// The note, once per run, that the minSdk-dependent checks on are silent in some Android modules.
fn min_sdk_note(project: &Project, android: &[bool], metas: &[&'static RuleMeta], states: &[RuleState]) -> Option<String> {
    if project.min_sdk_known || project.modules.is_empty() {
        return None;
    }
    let on: Vec<&str> = MIN_SDK_CHECKS.iter().copied().filter(|id| metas.iter().zip(states).any(|(m, s)| m.origin == Origin::Lint && m.id == *id && s.active)).collect();
    if on.is_empty() {
        return None;
    }
    let unknown: Vec<&str> = project
        .modules
        .iter()
        .zip(&project.module_info)
        .zip(android)
        .filter(|((_, mi), &a)| a && mi.min_sdk.is_none())
        .map(|((m, _), _)| if m.is_empty() { "." } else { m.as_str() })
        .collect();
    if unknown.is_empty() {
        return None;
    }
    let shown: Vec<&str> = unknown.iter().copied().take(5).collect();
    let more = if unknown.len() > shown.len() { format!(", and {} more", unknown.len() - shown.len()) } else { String::new() };
    Some(format!(
        "minSdk is not known for {} Android module{} ({}{more}): {} report nothing there; run `greenlight model`, or set `min-sdk` in a [[lint.modules]] table of greenlight.toml",
        unknown.len(),
        if unknown.len() == 1 { "" } else { "s" },
        shown.join(", "),
        on.join(", ")
    ))
}

impl Engine {
    pub fn new(mut cfg: Config) -> Engine {
        // `--no-types` reads no library: not in the second pass (which does not run), nor in a
        // project check outside it (`reads_classpath`: off then, when a classpath was given).
        // (lint's API database, which the checks it configures with the classpath point at, is
        // read only in the second pass: it is never opened.)
        let classpath_dropped = !cfg.types_enabled && !cfg.classpath.is_empty();
        if !cfg.types_enabled {
            cfg.classpath.clear();
        }
        cfg.read_manifest_sdk();
        crate::lintopts::scan(&mut cfg);
        // lint's command-line layout (a manifest at the root, no Gradle build): its projects have
        // no test source folders, so `src/test/…` is an ordinary source folder there (the
        // package `test.pkg` of lint's own tests lives in it).
        let gradle_root = ["build.gradle.kts", "build.gradle", "settings.gradle.kts", "settings.gradle"].iter().any(|n| cfg.root.join(n).is_file());
        if !gradle_root && cfg.root.join("AndroidManifest.xml").is_file() {
            cfg.lint_check_tests = true;
        }
        // `[[detekt.sets]]`: each set is a run of its own (an `Engine` over its files, under its
        // configuration), built here once to find what is wrong with it; `run` builds them again
        // when the libraries are known. The main run's detekt rules skip the files the sets take.
        // The model has detekt tasks made for build scripts (`detektBuildScripts`): a Gradle script
        // is checked by the task that takes it, and by nothing else.
        let mut scripts_by_task = false;
        if cfg.detekt_enabled && cfg.detekt_sets.is_empty() && cfg.files_within.is_empty() {
            if let Some(model) = cfg.model.clone() {
                let mut yaml_cache: HashMap<Vec<String>, (crate::yaml::Yaml, String)> = HashMap::new();
                let mut load_yaml = |configs: &[String]| -> (crate::yaml::Yaml, String) {
                    if let Some(hit) = yaml_cache.get(configs) {
                        return hit.clone();
                    }
                    let mut y = crate::yaml::Yaml::Null;
                    let mut text = String::new();
                    for c in configs {
                        let p = Path::new(c);
                        let p = if p.is_absolute() { p.to_path_buf() } else { cfg.root.join(p) };
                        if let Ok(s) = std::fs::read_to_string(&p) {
                            let parsed = crate::yaml::parse(&s);
                            y = if matches!(y, crate::yaml::Yaml::Null) { parsed } else { crate::yaml::merge(y, parsed) };
                            if !text.is_empty() {
                                text.push('\n');
                            }
                            text.push_str(&s);
                        }
                    }
                    let res = (y, text);
                    yaml_cache.insert(configs.to_vec(), res.clone());
                    res
                };
                let is_kts_task = |name: &str| name == "detektBuildScripts" || name.contains("Kts");
                let primary_detekt = |m: &crate::model::Module| -> Option<crate::model::DetektModel> {
                    let ext = m.detekt.iter().find(|d| d.task == "extension");
                    let enabled_tasks: Vec<&crate::model::DetektModel> = m
                        .detekt
                        .iter()
                        .filter(|d| d.task != "extension" && !is_kts_task(&d.task) && d.enabled != Some(false))
                        .collect();
                    let best_task = enabled_tasks
                        .iter()
                        .find(|d| d.task == "detektDebug")
                        .or_else(|| enabled_tasks.iter().find(|d| d.task.ends_with("Debug")))
                        .or_else(|| enabled_tasks.iter().find(|d| d.task == "detektMain"))
                        .or_else(|| enabled_tasks.iter().find(|d| d.task == "detekt"))
                        .or_else(|| enabled_tasks.first())
                        .copied();
                    match (ext, best_task) {
                        (None, None) => None,
                        (Some(e), None) => Some(e.clone()),
                        (None, Some(t)) => Some(t.clone()),
                        (Some(e), Some(t)) => {
                            let mut merged = e.clone();
                            if !t.config.is_empty() {
                                merged.config = t.config.clone();
                            }
                            for ex in &t.excludes {
                                if !merged.excludes.contains(ex) {
                                    merged.excludes.push(ex.clone());
                                }
                            }
                            for inc in &t.includes {
                                if !merged.includes.contains(inc) {
                                    merged.includes.push(inc.clone());
                                }
                            }
                            if t.build_upon_default_config.is_some() {
                                merged.build_upon_default_config = t.build_upon_default_config;
                            }
                            if t.all_rules.is_some() {
                                merged.all_rules = t.all_rules;
                            }
                            for bt in &t.ignored_build_types {
                                if !merged.ignored_build_types.contains(bt) {
                                    merged.ignored_build_types.push(bt.clone());
                                }
                            }
                            for fl in &t.ignored_flavors {
                                if !merged.ignored_flavors.contains(fl) {
                                    merged.ignored_flavors.push(fl.clone());
                                }
                            }
                            for vr in &t.ignored_variants {
                                if !merged.ignored_variants.contains(vr) {
                                    merged.ignored_variants.push(vr.clone());
                                }
                            }
                            Some(merged)
                        }
                    }
                };
                let mut seen_excludes: HashSet<String> = cfg.detekt_exclude.iter().cloned().collect();
                let mut push_exclude = |p: String, out: &mut Vec<String>| {
                    if seen_excludes.insert(p.clone()) {
                        out.push(p);
                    }
                };
                let push_variant_excludes = |bts: &[String], fls: &[String], vrs: &[String], mod_dir: &str, out: &mut Vec<String>, push: &mut dyn FnMut(String, &mut Vec<String>)| {
                    let scope = |pat: String| -> String {
                        if mod_dir.is_empty() { format!("**/{pat}") } else { format!("{mod_dir}/{pat}") }
                    };
                    for bt in bts {
                        if bt.is_empty() {
                            continue;
                        }
                        push(scope(format!("src/{bt}/**")), out);
                        let mut chars = bt.chars();
                        if let Some(first) = chars.next() {
                            let cap = format!("{}{}", first.to_uppercase(), chars.as_str());
                            push(scope(format!("src/*{cap}/**")), out);
                        }
                    }
                    for fl in fls {
                        if !fl.is_empty() {
                            push(scope(format!("src/{fl}/**")), out);
                        }
                    }
                    for vr in vrs {
                        if !vr.is_empty() {
                            push(scope(format!("src/{vr}/**")), out);
                        }
                    }
                };

                let root_mod = model.modules.iter().find(|m| m.dir == "." || m.dir.is_empty());
                let root_dm = root_mod.and_then(primary_detekt);
                let sub_primaries: Vec<(&str, crate::model::DetektModel)> = model
                    .modules
                    .iter()
                    .filter(|m| m.dir != "." && !m.dir.is_empty())
                    .filter_map(|m| primary_detekt(m).map(|d| (m.dir.as_str(), d)))
                    .collect();

                // Pick the base detekt config: root module's config when present, else the most
                // frequent non-root module config so uniform multi-module builds stay in the main
                // run instead of spawning one sub-engine per module.
                let (base_cfg, base_defaults, base_all_rules): (Vec<String>, Option<bool>, Option<bool>) = if let Some(rd) = root_dm.as_ref().filter(|d| !d.config.is_empty()) {
                    (rd.config.clone(), rd.build_upon_default_config, rd.all_rules)
                } else {
                    let mut counts: HashMap<(Vec<String>, Option<bool>, Option<bool>), usize> = HashMap::new();
                    for (_, dm) in &sub_primaries {
                        if !dm.config.is_empty() {
                            *counts.entry((dm.config.clone(), dm.build_upon_default_config, dm.all_rules)).or_insert(0) += 1;
                        }
                    }
                    counts
                        .into_iter()
                        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
                        .map(|(k, _)| k)
                        .unwrap_or_default()
                };

                if let Some(rd) = &root_dm {
                    for ex in &rd.excludes {
                        push_exclude(ex.clone(), &mut cfg.detekt_exclude);
                    }
                    push_variant_excludes(&rd.ignored_build_types, &rd.ignored_flavors, &rd.ignored_variants, "", &mut cfg.detekt_exclude, &mut push_exclude);
                }
                if cfg.detekt_text.is_empty() && !base_cfg.is_empty() {
                    let (yaml, text) = load_yaml(&base_cfg);
                    if !text.is_empty() {
                        cfg.detekt = yaml;
                        cfg.detekt_text = text;
                    }
                    if let Some(d) = base_defaults {
                        cfg.detekt_defaults = d;
                    }
                    if let Some(a) = base_all_rules {
                        cfg.detekt_all_rules = a;
                    }
                } else if cfg.detekt_text.is_empty() {
                    if let Some(rd) = &root_dm {
                        if let Some(d) = rd.build_upon_default_config {
                            cfg.detekt_defaults = d;
                        }
                        if let Some(a) = rd.all_rules {
                            cfg.detekt_all_rules = a;
                        }
                    }
                }

                // Lift excludes & ignoredBuildTypes shared by every submodule with detekt into
                // single global globs instead of repeating one glob per module (avoids O(M) globs
                // per file in 500+ module monorepos).
                let mut global_bts: Vec<String> = Vec::new();
                let mut global_fls: Vec<String> = Vec::new();
                let mut global_vrs: Vec<String> = Vec::new();
                let mut global_ex: Vec<String> = Vec::new();
                if let Some((_, first)) = sub_primaries.first() {
                    if sub_primaries.len() > 1 {
                        for bt in &first.ignored_build_types {
                            if sub_primaries.iter().all(|(_, d)| d.ignored_build_types.contains(bt)) {
                                global_bts.push(bt.clone());
                            }
                        }
                        for fl in &first.ignored_flavors {
                            if sub_primaries.iter().all(|(_, d)| d.ignored_flavors.contains(fl)) {
                                global_fls.push(fl.clone());
                            }
                        }
                        for vr in &first.ignored_variants {
                            if sub_primaries.iter().all(|(_, d)| d.ignored_variants.contains(vr)) {
                                global_vrs.push(vr.clone());
                            }
                        }
                        for ex in &first.excludes {
                            if ex.starts_with("**/") && sub_primaries.iter().all(|(_, d)| d.excludes.contains(ex)) {
                                global_ex.push(ex.clone());
                            }
                        }
                        push_variant_excludes(&global_bts, &global_fls, &global_vrs, "", &mut cfg.detekt_exclude, &mut push_exclude);
                        for ex in &global_ex {
                            push_exclude(ex.clone(), &mut cfg.detekt_exclude);
                        }
                    }
                }

                // Coalesce synthesized `detektBuildScripts` and distinct submodule configs by
                // `(config_paths, build_upon_default_config)` so 800 modules sharing one
                // `detekt-kts.yml` become 1 DetektSet instead of 800 sub-engines.
                type SetKey = (Vec<String>, Option<bool>);
                let mut sub_kts_groups: Vec<(SetKey, Vec<String>, usize)> = Vec::new();
                let mut root_kts_groups: Vec<(SetKey, Vec<String>)> = Vec::new();
                let mut sub_groups: Vec<(SetKey, Vec<String>)> = Vec::new();
                let non_root_count = model.modules.iter().filter(|m| m.dir != "." && !m.dir.is_empty()).count();
                let mut any_explicitly_settings = false;

                for mm in &model.modules {
                    let mod_dir = if mm.dir == "." { "" } else { mm.dir.as_str() };
                    let is_root = mod_dir.is_empty();
                    for dm in &mm.detekt {
                        if is_kts_task(&dm.task) && dm.enabled != Some(false) {
                            let explicitly_settings = dm.includes.iter().any(|i| i.contains("settings.gradle.kts"));
                            any_explicitly_settings |= explicitly_settings;
                            let build_only = if dm.includes.is_empty() {
                                // `detektBuildScripts` registered with `setSource(file("build.gradle.kts"))`
                                // has empty `includes`; scope to `build.gradle.kts` rather than `settings.gradle.kts`.
                                dm.task == "detektBuildScripts"
                            } else {
                                dm.includes.iter().all(|i| i == "build.gradle.kts" || i.ends_with("/build.gradle.kts"))
                            };
                            let pat = if is_root {
                                if build_only {
                                    "build.gradle.kts".to_string()
                                } else if explicitly_settings {
                                    "**/*.gradle.kts".to_string()
                                } else {
                                    "**/build.gradle.kts".to_string()
                                }
                            } else if build_only {
                                format!("{mod_dir}/build.gradle.kts")
                            } else {
                                format!("{mod_dir}/**/*.gradle.kts")
                            };
                            // Manually registered Detekt build-script tasks default `buildUponDefaultConfig`
                            // to `false` unless explicitly set on the task (must not inherit main's `true`).
                            let defaults = dm.build_upon_default_config.or(Some(false));
                            let key = (dm.config.clone(), defaults);
                            if is_root {
                                if let Some((_, pats)) = root_kts_groups.iter_mut().find(|(k, _)| *k == key) {
                                    if !pats.contains(&pat) {
                                        pats.push(pat);
                                    }
                                } else {
                                    root_kts_groups.push((key, vec![pat]));
                                }
                            } else if let Some((_, pats, cnt)) = sub_kts_groups.iter_mut().find(|(k, _, _)| *k == key) {
                                if !pats.contains(&pat) {
                                    pats.push(pat);
                                    *cnt += 1;
                                }
                            } else {
                                sub_kts_groups.push((key, vec![pat], 1));
                            }
                        }
                    }
                }
                if (!sub_kts_groups.is_empty() || !root_kts_groups.is_empty()) && !any_explicitly_settings {
                    push_exclude("**/settings.gradle.kts".to_string(), &mut cfg.detekt_exclude);
                }
                // A project without such a task (often the root, which applies no convention
                // plugin) has its `build.gradle.kts` checked by no task at all: the variant tasks
                // (`detektDebug`, `detektMain`) take source sets, never the project directory. Left
                // to the main run it would be checked under the main configuration, which the
                // build never applies to a script.
                scripts_by_task = !sub_kts_groups.is_empty() || !root_kts_groups.is_empty();
                for (mod_dir, dm) in &sub_primaries {
                    for ex in &dm.excludes {
                        if global_ex.contains(ex) {
                            continue;
                        }
                        let ex = ex.trim_start_matches('/');
                        let scoped = if ex == *mod_dir || ex.starts_with(&format!("{mod_dir}/")) {
                            ex.to_string()
                        } else {
                            format!("{mod_dir}/{ex}")
                        };
                        push_exclude(scoped, &mut cfg.detekt_exclude);
                    }
                    let extra_bts: Vec<String> = dm.ignored_build_types.iter().filter(|b| !global_bts.contains(b)).cloned().collect();
                    let extra_fls: Vec<String> = dm.ignored_flavors.iter().filter(|f| !global_fls.contains(f)).cloned().collect();
                    let extra_vrs: Vec<String> = dm.ignored_variants.iter().filter(|v| !global_vrs.contains(v)).cloned().collect();
                    push_variant_excludes(&extra_bts, &extra_fls, &extra_vrs, mod_dir, &mut cfg.detekt_exclude, &mut push_exclude);

                    if !dm.config.is_empty() && dm.config != base_cfg {
                        let key = (dm.config.clone(), dm.build_upon_default_config);
                        let p1 = format!("{mod_dir}/**/*.kt");
                        let p2 = format!("{mod_dir}/**/*.kts");
                        if let Some((_, pats)) = sub_groups.iter_mut().find(|(k, _)| *k == key) {
                            if !pats.contains(&p1) {
                                pats.push(p1);
                            }
                            if !pats.contains(&p2) {
                                pats.push(p2);
                            }
                        } else {
                            sub_groups.push((key, vec![p1, p2]));
                        }
                    }
                }
                for ((cfgs, defaults), mut pats, cnt) in sub_kts_groups {
                    let (yaml, text) = load_yaml(&cfgs);
                    if !text.is_empty() || defaults.is_some() {
                        // When every non-root module shares this single kts set, collapse hundreds
                        // of per-module globs into one `*/**/*.gradle.kts` / `*/**/build.gradle.kts` glob.
                        if non_root_count > 1 && cnt == non_root_count {
                            let all_build = pats.iter().all(|p| p.ends_with("/build.gradle.kts"));
                            pats = vec![if all_build { "*/**/build.gradle.kts".to_string() } else { "*/**/*.gradle.kts".to_string() }];
                        }
                        cfg.detekt_sets.push(crate::config::DetektSet {
                            line: 0,
                            include: pats,
                            yaml,
                            defaults,
                            inherit: false,
                        });
                    }
                }
                for ((cfgs, defaults), pats) in root_kts_groups {
                    let (yaml, text) = load_yaml(&cfgs);
                    if !text.is_empty() || defaults.is_some() {
                        cfg.detekt_sets.push(crate::config::DetektSet {
                            line: 0,
                            include: pats,
                            yaml,
                            defaults,
                            inherit: false,
                        });
                    }
                }
                for ((cfgs, defaults), pats) in sub_groups {
                    let (yaml, text) = load_yaml(&cfgs);
                    if !text.is_empty() {
                        cfg.detekt_sets.push(crate::config::DetektSet {
                            line: 0,
                            include: pats,
                            yaml,
                            defaults,
                            inherit: false,
                        });
                    }
                }
            }
        }
        if cfg.detekt_enabled {
            cfg.check_detekt_rule_sets();
        }
        let (mut set_errors, mut set_warnings, mut sets_need_types, mut sets_take_kotlin) = (Vec::new(), Vec::new(), false, false);
        // The detekt rules `--no-types` turned off in each set's run.
        let mut sets_types_off: Vec<Vec<&'static str>> = Vec::new();
        let mut sets_stale_held: Vec<Vec<&'static str>> = Vec::new();
        let mut sets_taken: Vec<String> = Vec::new();
        if cfg.detekt_enabled && !cfg.detekt_sets.is_empty() {
            let mut keep = vec![true; cfg.detekt_sets.len()];
            for i in 0..cfg.detekt_sets.len() {
                let line = cfg.detekt_sets[i].line;
                let sub = Engine::new(cfg.detekt_set_config(i));
                let sub_files = sub.discover().files;
                let any = sub_files.iter().any(|f| matches!(f.kind, FileKind::Kotlin | FileKind::Script | FileKind::Gradle));
                if line == 0 && !any {
                    keep[i] = false;
                    sets_types_off.push(Vec::new());
                    sets_stale_held.push(Vec::new());
                    continue;
                }
                if line > 0 {
                    let which = format!("[[detekt.sets]] number {} (line {line} of greenlight.toml)", i + 1);
                    set_errors.extend(sub.config_errors.iter().map(|e| format!("{which}: {e}")));
                    set_warnings.extend(sub.cfg.warnings.iter().map(|w| format!("{which}: {w}")));
                    if !any {
                        set_errors.push(format!(
                            "{which} takes no file: no Kotlin file or script matches {:?} (files an earlier set took, or `include` / `exclude`, leave out are not counted)",
                            cfg.detekt_sets[i].include
                        ));
                    }
                } else {
                    set_warnings.extend(sub.cfg.warnings.iter().map(|w| format!("detekt model set: {w}")));
                }
                sets_need_types |= sub.needs_types();
                sets_types_off.push(sub.metas.iter().zip(&sub.types_off).filter(|(m, &off)| off && m.origin == Origin::Detekt).map(|(m, _)| m.id).collect());
                sets_stale_held.push(sub.metas.iter().zip(&sub.stale_held).filter(|(m, &held)| held && m.origin == Origin::Detekt).map(|(m, _)| m.id).collect());
                if line > 0 && sub_files.iter().any(|f| f.kind == FileKind::Kotlin) {
                    sets_take_kotlin = true;
                }
            }
            if keep.iter().any(|&k| !k) {
                let mut idx = 0;
                cfg.detekt_sets.retain(|_| {
                    let k = keep[idx];
                    idx += 1;
                    k
                });
                let mut idx = 0;
                sets_types_off.retain(|_| {
                    let k = keep[idx];
                    idx += 1;
                    k
                });
                let mut idx = 0;
                sets_stale_held.retain(|_| {
                    let k = keep[idx];
                    idx += 1;
                    k
                });
            }
            sets_taken = cfg.detekt_sets.iter().flat_map(|s| s.include.iter().cloned()).collect();
        }
        let explicit_kts_set = cfg.detekt_enabled && cfg.detekt_sets.iter().any(|s| s.include.iter().any(|p| p.ends_with(".gradle.kts")));
        if (scripts_by_task || explicit_kts_set) && !sets_taken.iter().any(|p| p == "**/*.gradle.kts") {
            // After the sets' own patterns: only the main run skips the scripts no set took.
            sets_taken.push("**/*.gradle.kts".to_string());
        }
        if !cfg.types_enabled {
            sets_need_types = false;
        }
        cfg.warnings.extend(set_warnings);
        let mut registry = Registry::all();
        // Custom rule packs; `Config` users load them once first (`custom::load`) to report errors.
        for p in &cfg.plugins {
            if let Ok(plugin) = crate::plugin::load(p) {
                plugin.configure(&cfg.detekt_text);
                registry.checks.push(Box::new(plugin));
            }
        }
        for p in &cfg.rule_packs {
            if let Ok(pack) = crate::custom::load(p) {
                registry.kt.extend(pack.kt);
                registry.checks.extend(pack.checks);
            }
        }
        // The project's own detekt rules, read from source (`[detekt] rule-sources`): the
        // inventory and its notes, and a rule per admitted source rule (`rulesrc::run::register`).
        let rule_sources = crate::rulesrc::attach(&mut cfg, &mut registry);
        let metas = registry.metas();
        // The main run's only: a `[[detekt.sets]]` run (`files_within`) loads no plugin or rule
        // pack, whose sets it would take for unknown, and would repeat the main run's notes.
        if cfg.detekt_enabled && cfg.files_within.is_empty() {
            cfg.check_unknown_detekt_config(&metas);
        }
        let mut states: Vec<RuleState> = metas.iter().map(|m| cfg.rule_state(m)).collect();
        // A tool's own include/exclude narrows each of its rules' scopes: kept once per tool, not
        // copied into every rule (a 270-module build's detekt excludes run to hundreds of globs).
        let tool_paths = {
            let mut detekt_ex = cfg.detekt_exclude.clone();
            detekt_ex.extend(sets_taken.iter().cloned());
            [
                ToolPaths { exclude: GlobSet::new(&detekt_ex), within: GlobSet::new(&cfg.detekt_include) },
                ToolPaths { exclude: GlobSet::new(&cfg.lint_exclude), within: GlobSet::new(&cfg.lint_include) },
                ToolPaths { exclude: GlobSet::new(&cfg.ktlint_exclude), within: GlobSet::new(&cfg.ktlint_include) },
                // greenlight's own rules: `[greenlight] include` / `exclude`.
                ToolPaths { exclude: GlobSet::new(&cfg.own.exclude), within: GlobSet::new(&cfg.own.include) },
            ]
        };
        let mut enabled: Vec<bool> = states.iter().map(|s| s.active).collect();
        let mut config_errors = set_errors;
        let kt_count = registry.kt.len();
        for (i, r) in registry.kt.iter_mut().enumerate() {
            if states[i].active {
                let rc = cfg.rule_config(metas[i]).with_run(&metas, &enabled);
                r.configure(&rc);
                config_errors.extend(rc.take_errors());
            }
        }
        let mut issue_base = Vec::with_capacity(registry.checks.len());
        let mut check_active = Vec::with_capacity(registry.checks.len());
        let mut next = kt_count;
        for c in registry.checks.iter_mut() {
            let n = c.issues().len();
            issue_base.push(next as u16);
            let active = states[next..next + n].iter().any(|s| s.active);
            check_active.push(active);
            if active {
                let rc = cfg.rule_config(metas[next]).with_issues(c.issues(), &enabled[next..next + n]).with_run(&metas, &enabled);
                c.configure(&rc);
                config_errors.extend(rc.take_errors());
            }
            next += n;
        }
        // `--no-types`: every rule on with a part in the second pass is off, whole (a lint
        // check's issues with it, but those its `typed_issues` leaves out), so none reports from
        // half its evidence, and its baseline entries are held, not reported as gone
        // (`types_off`). Whether a rule has such a part is asked after configuration:
        // `ForbiddenMethodCall` has one only with methods to forbid, and alpha.5's syntactic
        // `UnusedParameter` none. A check reading the libraries outside the second pass is off
        // likewise when there were libraries to read.
        // A module whose part of the model is out of date: what is judged from the libraries or
        // from the model is not judged there (`run_one` drops those findings).
        // Computed before `--no-types` turns the typed rules off: `model_judged` then says
        // nothing (`judges_from_model` asks for types on).
        let mut model_judged: Vec<bool> = registry.typed().into_iter().enumerate().map(|(i, typed)| typed && states[i].active).collect();
        for (ci, c) in registry.checks.iter().enumerate() {
            if c.wants_model() || c.reads_classpath() {
                let base = issue_base[ci] as usize;
                for i in base..base + c.issues().len() {
                    model_judged[i] |= states[i].active;
                }
            }
        }
        let any_model_judged = model_judged.iter().any(|&j| j);
        let stale_held = if cfg.stale_modules.is_empty() { Vec::new() } else { model_judged };
        let mut types_off = vec![false; metas.len()];
        if !cfg.types_enabled {
            for (i, typed) in registry.typed().into_iter().enumerate() {
                types_off[i] = typed && states[i].active;
            }
            if classpath_dropped {
                for (ci, c) in registry.checks.iter().enumerate() {
                    if c.reads_classpath() {
                        let base = issue_base[ci] as usize;
                        for i in base..base + c.issues().len() {
                            types_off[i] |= states[i].active;
                        }
                    }
                }
            }
            for (i, &off) in types_off.iter().enumerate() {
                if off {
                    states[i].active = false;
                    enabled[i] = false;
                }
            }
            for (ci, c) in registry.checks.iter().enumerate() {
                let base = issue_base[ci] as usize;
                check_active[ci] = states[base..base + c.issues().len()].iter().any(|s| s.active);
            }
        } else if cfg.detekt_type_resolution == DetektTypeResolution::Off {
            for (i, r) in registry.kt.iter().enumerate() {
                if states[i].active && (metas[i].origin == Origin::Detekt || r.requires_detekt_types()) && (!r.sem_kinds().is_empty() || r.wants_sem_file()) {
                    states[i].active = false;
                    enabled[i] = false;
                }
            }
        }
        // detekt without type resolution also never runs the rules it marks as needing it that
        // run here without a second pass (`LongParameterList` with no `ignoreAnnotatedParameter`):
        // off with `off`; with `auto`, off in a run that finds no libraries (`Worker`: a model or
        // classpath may be given after configuration, as `parity` does).
        let mut detekt_types_only = Vec::new();
        for i in 0..registry.kt.len() {
            if states[i].active && metas[i].origin == Origin::Detekt && cfg.detekt_version.runs_only_with_types(metas[i].id) {
                match cfg.detekt_type_resolution {
                    DetektTypeResolution::Full => {}
                    DetektTypeResolution::Auto => detekt_types_only.push(i as u16),
                    DetektTypeResolution::Off => {
                        states[i].active = false;
                        enabled[i] = false;
                    }
                }
            }
        }
        let mut dispatch: Vec<Vec<u16>> = (0..256).map(|_| Vec::new()).collect();
        let mut gradle_dispatch: Vec<Vec<u16>> = (0..256).map(|_| Vec::new()).collect();
        let mut kt_active = Vec::new();
        let mut tok_dispatch: Vec<Vec<u16>> = (0..256).map(|_| Vec::new()).collect();
        let mut ktlint_rules = Vec::new();
        let mut gap_rules = Vec::new();
        let (mut sem_active, mut sem_file_rules) = (Vec::new(), Vec::new());
        let mut sem_dispatch: Vec<Vec<u16>> = (0..256).map(|_| Vec::new()).collect();
        let mut sem_scripts = vec![false; registry.kt.len()];
        let mut any_custom_sem = false;
        let mut any_sem_scripts = false;
        for (i, r) in registry.kt.iter().enumerate() {
            if !states[i].active {
                continue;
            }
            kt_active.push(i as u16);
            for &k in r.kinds() {
                dispatch[k as usize].push(i as u16);
            }
            for &t in r.tokens() {
                tok_dispatch[t as usize].push(i as u16);
            }
            if r.wants_gaps() {
                gap_rules.push(i as u16);
            }
            if metas[i].origin == Origin::Ktlint {
                ktlint_rules.push(i as u16);
            }
            if !r.sem_kinds().is_empty() || r.wants_sem_file() {
                sem_active.push(i as u16);
                if metas[i].origin == Origin::Custom && !r.requires_detekt_types() {
                    any_custom_sem = true;
                }
                if r.wants_scripts() {
                    sem_scripts[i] = true;
                    any_sem_scripts = true;
                }
                if r.wants_sem_file() {
                    sem_file_rules.push(i as u16);
                }
                for &k in r.sem_kinds() {
                    sem_dispatch[k as usize].push(i as u16);
                }
            }
        }
        let mut xml_mask = vec![0u32; registry.checks.len()];
        let mut elem_map: HashMap<u64, Vec<u16>, IdHash> = HashMap::default();
        let mut attr_map: HashMap<u64, Vec<u16>, IdHash> = HashMap::default();
        let (mut elem_all, mut attr_all) = (Vec::new(), Vec::new());
        let (mut xml_file_checks, mut kt_file_checks, mut kt_file_checks_scripts, mut project_checks) = (Vec::new(), Vec::new(), vec![false; registry.checks.len()], Vec::new());
        let mut check_project = vec![false; registry.checks.len()];
        let mut gated = Vec::new();
        let mut check_gated = vec![false; registry.checks.len()];
        let mut list_java = false;
        let mut any_gradle = false;
        let mut gradle_deps = Vec::new();
        let (mut lint_sem_active, mut lint_sem_file) = (Vec::new(), Vec::new());
        // With `[[detekt.sets]]` taking Kotlin sources, the main run's world leaves out those
        // files, so lint's semantic checks stay off rather than query a world with holes. Sets
        // over `*.kts` / `build.gradle.kts` do not take Kotlin sources and leave semantic lint on.
        let lint_sem_ok = cfg.types_enabled && !(cfg.detekt_enabled && sets_take_kotlin);
        let mut lint_sem_dispatch: Vec<Vec<u16>> = (0..256).map(|_| Vec::new()).collect();
        let mut lint_sem_no_cp = vec![false; registry.checks.len()];
        let mut any_lint_sem_no_cp = false;
        let mut lint_sem_scripts = vec![false; registry.checks.len()];
        for (i, c) in registry.checks.iter().enumerate() {
            if !check_active[i] {
                continue;
            }
            let base = issue_base[i] as usize;
            let mut has_script_origin = false;
            for j in base..base + c.issues().len() {
                if states[j].active {
                    if metas[j].origin == Origin::Ktlint {
                        ktlint_rules.push(j as u16);
                        has_script_origin = true;
                    } else if metas[j].origin == Origin::Custom {
                        has_script_origin = true;
                    }
                }
            }
            let ci = i as u16;
            // A check that says which phases serve which of its issues: only the phases that
            // serve an issue on are entered at all (and per file, `gate_open`).
            let served = c.issue_phases().map(|phases| {
                gated.push(ci);
                check_gated[i] = true;
                phases.iter().zip(&states[base..base + c.issues().len()]).filter(|(_, st)| st.active).fold(IssuePhases::default(), |u, (&p, _)| u | p)
            });
            if lint_sem_ok && (!c.sem_kinds().is_empty() || c.wants_sem_file()) && served.is_none_or(|u| u.typed) {
                let no_cp = !c.sem_needs_classpath();
                lint_sem_no_cp[i] = no_cp;
                any_lint_sem_no_cp |= no_cp;
                if c.wants_scripts() {
                    lint_sem_scripts[i] = true;
                    any_sem_scripts = true;
                }
                lint_sem_active.push(ci);
                if c.wants_sem_file() {
                    lint_sem_file.push(ci);
                }
                for &k in c.sem_kinds() {
                    lint_sem_dispatch[k as usize].push(ci);
                }
            }
            for &k in c.kinds() {
                dispatch[k as usize].push((kt_count + i) as u16);
            }
            // A gated check's Gradle hooks serve its dependency rules (`IssuePhases::gradle`,
            // `gradle_calls`).
            if served.is_none_or(|u| u.gradle || u.gradle_calls) {
                for &k in c.gradle_kinds() {
                    gradle_dispatch[k as usize].push(ci);
                    any_gradle = true;
                }
                if (c.wants_gradle_dependencies() || c.wants_gradle_method_calls()) && !c.gradle_kinds().is_empty() {
                    gradle_deps.push(ci);
                }
            }
            if c.wants_kt_file() && served.is_none_or(|u| u.kotlin) {
                kt_file_checks.push(ci);
                kt_file_checks_scripts[i] = has_script_origin;
            }
            for &k in c.xml_kinds() {
                if served.is_some_and(|u| u.xml & 1 << k as u32 == 0) {
                    continue;
                }
                xml_mask[i] |= 1 << k as u32;
                // Interpolator files were `Other` before they had a kind: a check asking for
                // `Other` still gets them.
                if k == XmlKind::Other {
                    xml_mask[i] |= 1 << XmlKind::Interpolator as u32;
                }
            }
            if xml_mask[i] != 0 {
                for &name in c.elements() {
                    if name == "*" {
                        elem_all.push(ci);
                    } else {
                        elem_map.entry(name_hash(name.as_bytes())).or_default().push(ci);
                    }
                }
                for &name in c.attributes() {
                    if name == "*" {
                        attr_all.push(ci);
                    } else {
                        attr_map.entry(name_hash(name.as_bytes())).or_default().push(ci);
                    }
                }
                if c.wants_xml_file() {
                    xml_file_checks.push(ci);
                }
            }
            list_java |= c.wants_project();
            if c.wants_project() && served.is_none_or(|u| u.project) {
                project_checks.push(ci);
                check_project[i] = true;
            }
        }
        let sources_unread = !cfg.restrict.is_empty()
            && !cfg.detekt_enabled
            && !cfg.ktlint_enabled
            && cfg.plugins.is_empty()
            && rule_sources.is_none()
            && !crate::rules::registry_extended()
            && kt_active.is_empty()
            && dispatch.iter().all(Vec::is_empty)
            && kt_file_checks.is_empty()
            && lint_sem_active.is_empty()
            && !sets_need_types
            && project_checks.is_empty();
        let root_str = cfg.root.to_string_lossy().into_owned();
        let lint_on = metas.iter().zip(&states).any(|(m, s)| s.active && m.origin == Origin::Lint);
        let gradle = (gradle_root && lint_on).then(|| {
            let settings = ["settings.gradle.kts", "settings.gradle"].iter().find_map(|n| std::fs::read_to_string(cfg.root.join(n)).ok());
            GradleView { projects: settings.as_deref().and_then(crate::project::settings_project_dirs) }
        });
        // Distinct scopes, those of the active rules first. The other rules' are for the project
        // checks' `ignored_at_file`, which asks about an issue whatever its state.
        let mut keys: Vec<(&[String], &[String], Option<usize>)> = Vec::new();
        let mut rule_scope = vec![0u16; states.len()];
        let mut n_active_scopes = 0;
        for pass in [true, false] {
            for (i, st) in states.iter().enumerate() {
                if st.active != pass {
                    continue;
                }
                let key = (st.excludes.as_slice(), st.includes.as_slice(), tool_slot(metas[i]));
                let at = keys.iter().position(|k| *k == key).unwrap_or_else(|| {
                    keys.push(key);
                    keys.len() - 1
                });
                rule_scope[i] = at as u16;
            }
            if pass {
                n_active_scopes = keys.len();
            }
        }
        // A module's own excludes are tried only against that module's files.
        let scopes: Vec<Scope> = keys.iter().map(|&(ex, inc, tool)| Scope { exclude: GlobSet::new(ex), include: GlobSet::new(inc), tool }).collect();
        let aux_include = aux_include_globs(&cfg.include);
        let include_mentions_gradle = cfg.include.iter().any(|g| g.contains(".gradle") || g.contains(".kts"));
        let any_tok_rule = tok_dispatch.iter().any(|d| !d.is_empty()) || !gap_rules.is_empty();
        let check_own: Vec<bool> = registry.checks.iter().map(|c| !c.issues().is_empty() && c.issues().iter().all(|m| m.origin == Origin::Greenlight)).collect();
        let skipped = crate::skipped::Skipped::new(&cfg.root);
        // Split only the simple-name checks out of the general call bucket.
        // Keeping a merged list per name preserves visitor and fact ordering.
        let calls = &mut dispatch[K::Call as usize];
        let name_of = |slot: u16| (slot as usize).checked_sub(kt_count).and_then(|i| registry.checks[i].call_name());
        let mut named_calls = crate::sem::fx::FxMap::default();
        for name in calls.iter().copied().filter_map(name_of) {
            named_calls.entry(name).or_insert_with(|| {
                calls.iter().copied().filter(|&slot| name_of(slot).is_none_or(|n| n == name)).collect()
            });
        }
        calls.retain(|&slot| name_of(slot).is_none());
        let mut engine = Engine {
            cfg,
            registry,
            metas,
            states,
            dispatch: DispatchTable::from_vecs(dispatch),
            named_calls,
            gradle_dispatch: DispatchTable::from_vecs(gradle_dispatch),
            kt_active,
            sem_active,
            sem_file_rules,
            sem_dispatch: DispatchTable::from_vecs(sem_dispatch),
            sem_scripts,
            any_custom_sem,
            lint_sem_active,
            lint_sem_file,
            lint_sem_dispatch: DispatchTable::from_vecs(lint_sem_dispatch),
            lint_sem_no_cp,
            any_lint_sem_no_cp,
            lint_sem_scripts,
            any_sem_scripts,
            aux_include,
            include_mentions_gradle,
            // In lint's command-line layout no source folder is a test folder.
            lint_types: crate::rules::lint::types::Shared::new(gradle_root),
            issue_base,
            check_own,
            check_active,
            all_xml_mask: xml_mask.iter().fold(0, |mask, bit| mask | bit),
            xml_mask,
            elem_map,
            elem_all,
            attr_map,
            attr_all,
            xml_file_checks,
            kt_file_checks,
            kt_file_checks_scripts,
            project_checks,
            check_project,
            gated,
            check_gated,
            list_java,
            sources_unread,
            any_gradle,
            gradle_deps,
            scopes,
            n_active_scopes,
            rule_scope,
            tool_paths,
            slow_ms: std::env::var("GREENLIGHT_SLOW_MS").ok().and_then(|v| v.parse().ok()),
            root_str,
            enabled,
            config_errors,
            rule_sources,
            any_tok_rule,
            gap_rules,
            tok_dispatch: DispatchTable::from_vecs(tok_dispatch),
            ktlint_rules,
            editorconfigs: crate::editorconfig::EditorConfigs::default(),
            gradle,
            sets_need_types,
            types_off,
            sets_types_off,
            stale_held,
            sets_stale_held,
            any_model_judged,
            configured_classpath: Vec::new(),
            timing: false,
            timings: Mutex::new(Timings::default()),
            narrow: false,
            skipped,
            lint_on,
            detekt_types_only,
            notes: std::sync::Mutex::new(Vec::new()),
            own_fixes: Mutex::new(Vec::new()),
        };
        engine.narrow = engine.cfg.targets.as_ref().is_some_and(|t| !t.everything()) && engine.files_independent();
        engine.configured_classpath = engine.cfg.classpath.clone();
        engine
    }

    /// Whether an explicit `[[detekt.sets]]` run takes this file.
    fn in_detekt_set(&self, rel: &str) -> bool {
        self.cfg.detekt_sets.iter().any(|s| s.line > 0 && s.include.iter().any(|g| glob_match(g.as_bytes(), rel.as_bytes())))
    }

    /// Whether what this run reports in a file depends on that file alone (and on the
    /// configuration, the build's layout and the `.editorconfig` files, which a targeted run reads
    /// all the same): no rule of the second pass is on (its resolver reads every file's
    /// declarations), no project check is (it reports from every file's facts), and every rule is
    /// greenlight's own or a rule pack's (a plugin's or a rule crate's could keep state across
    /// files). Then a targeted run checks only the targeted files, and finds in them exactly what
    /// the whole run finds there: pass one runs each rule on one file at a time, lint's view of
    /// the build (`lint_sees`, the modules of `conclude`) comes from the file system and the
    /// listing of every directory, which a targeted run still walks, and `lintopts::apply`
    /// decides each finding by its own file.
    pub fn files_independent(&self) -> bool {
        !self.needs_types() && self.project_checks.is_empty() && self.cfg.plugins.is_empty() && !crate::rules::registry_extended()
    }

    /// Whether `--no-types` / `[types] enabled = false` turned some rule off, in this run or in a
    /// `[[detekt.sets]]` run.
    pub fn any_types_off(&self) -> bool {
        self.types_off.iter().any(|&off| off) || self.sets_types_off.iter().any(|s| !s.is_empty())
    }

    /// Whether `--no-types` / `[types] enabled = false` turned off the rule `rule` where it would
    /// have checked the file `rel`: one that would have run with types on, and has a part in the
    /// second pass once configured (or reads the libraries). A baseline holds such entries rather
    /// than judge them. In a file a `[[detekt.sets]]` run takes, a detekt rule is that set's run's
    /// (the main run's detekt rules skip the file), so the set's answer is the one that counts;
    /// elsewhere the main run's, though a set turned the rule off in its own files.
    pub fn types_off_for(&self, rel: &str, rule: &str) -> bool {
        let set = self.cfg.detekt_sets.iter().position(|s| s.include.iter().any(|g| glob_match(g.as_bytes(), rel.as_bytes()))).filter(|_| self.cfg.detekt_enabled);
        // Likewise a rule withheld where the model is out of date for the file's module.
        let stale = set.and_then(|i| self.sets_stale_held.get(i)).filter(|_| self.in_stale_module(rel));
        if stale.is_some_and(|ids| ids.contains(&rule)) {
            return true;
        }
        if self.in_stale_module(rel) && self.metas.iter().zip(&self.stale_held).any(|(m, &held)| held && m.id == rule && !(stale.is_some() && m.origin == Origin::Detekt)) {
            return true;
        }
        let set = set.and_then(|i| self.sets_types_off.get(i));
        if set.is_some_and(|ids| ids.contains(&rule)) {
            return true;
        }
        // A typed source rule withheld what it would report on the file (a type greenlight cannot
        // tell for certain): its entries there are not judged either.
        if self.cfg.rulesrc_session.withheld_on(rel, rule) {
            return true;
        }
        self.metas.iter().zip(&self.types_off).any(|(m, &off)| off && m.id == rule && !(set.is_some() && m.origin == Origin::Detekt))
    }

    /// Whether the file at `rel` is in a module whose part of the model is out of date
    /// (`Config::stale_modules`).
    pub fn in_stale_module(&self, rel: &str) -> bool {
        self.cfg.stale_modules.iter().any(|d| rel.strip_prefix(d.as_str()).is_some_and(|r| r.starts_with('/')))
    }

    /// Whether a rule that is on is withheld in the modules whose part of the model is out of
    /// date, in this run or in a `[[detekt.sets]]` run.
    pub fn any_stale_held(&self) -> bool {
        self.stale_held.iter().any(|&h| h) || self.sets_stale_held.iter().any(|s| !s.is_empty())
    }

    /// Whether the rule at `i` (of `metas`) is withheld in the modules whose part of the model is
    /// out of date (`stale_held_for`, for any such file).
    pub fn stale_held_rule(&self, i: usize) -> bool {
        self.stale_held.get(i).copied().unwrap_or(false)
    }

    /// Whether the rule `rule` is withheld in the file `rel`, whose module's part of the model is
    /// out of date (the part of `types_off_for` that is not about `--no-types`).
    pub fn stale_held_for(&self, rel: &str, rule: &str) -> bool {
        if !self.in_stale_module(rel) {
            return false;
        }
        let set = self.cfg.detekt_sets.iter().position(|s| s.include.iter().any(|g| glob_match(g.as_bytes(), rel.as_bytes()))).filter(|_| self.cfg.detekt_enabled);
        let set = set.and_then(|i| self.sets_stale_held.get(i));
        set.is_some_and(|ids| ids.contains(&rule)) || self.metas.iter().zip(&self.stale_held).any(|(m, &held)| held && m.id == rule && !(set.is_some() && m.origin == Origin::Detekt))
    }

    /// Whether this run checks only the targeted files (`files_independent`), rather than every
    /// file with only the targeted files' findings reported.
    pub fn narrows(&self) -> bool {
        self.narrow
    }

    /// Whether a run reports the findings of the file at `rel`: every file, unless targeted.
    fn reports(&self, rel: &str) -> bool {
        self.cfg.targets.as_ref().is_none_or(|t| t.contains(rel))
    }

    /// Whether a rule of the second pass is on: only then are the libraries read.
    pub fn needs_types(&self) -> bool {
        self.cfg.types_enabled && (!self.sem_active.is_empty() || !self.lint_sem_active.is_empty() || self.sets_need_types)
    }

    /// Whether external library metadata (`classpath` or `.greenlight/model`) is available.
    fn has_libraries(&self) -> bool {
        !self.cfg.classpath.is_empty() || self.cfg.model.is_some()
    }

    /// Which second-pass rule families should actually run given `types_enabled`, `type-resolution`,
    /// and whether external libraries are present on `cfg.classpath` / `cfg.model`.
    fn active_sem_passes(&self) -> (bool, bool) {
        if !self.cfg.types_enabled {
            return (false, false);
        }
        let has_cp = self.has_libraries();
        let run_detekt = !self.sem_active.is_empty()
            && (self.any_custom_sem
                || match self.cfg.detekt_type_resolution {
                    DetektTypeResolution::Full => true,
                    DetektTypeResolution::Auto => has_cp,
                    DetektTypeResolution::Off => false,
                });
        let run_lint = !self.lint_sem_active.is_empty() && (has_cp || self.any_lint_sem_no_cp);
        (run_detekt, run_lint)
    }

    /// Whether a file enters a phase of the gated check `ci` (`gated`): whether, of the issues the
    /// phase serves (`serves`), one is on in the file (`on`), or is on in the run and served by
    /// the check's `finish`, which reads facts from every file. A call the answer skips could
    /// only have reported issues that are off here, whose findings are dropped, and recorded
    /// facts no `finish` that runs reads. Any other check: always.
    fn gate_open(&self, ci: usize, on: &[bool], serves: impl Fn(&IssuePhases) -> bool) -> bool {
        if !self.check_gated[ci] {
            return true;
        }
        let Some(phases) = self.registry.checks[ci].issue_phases() else { return true };
        let base = self.issue_base[ci] as usize;
        phases.iter().enumerate().any(|(j, p)| serves(p) && (on[base + j] || (p.project && self.states[base + j].active)))
    }

    /// Keep where the run's time goes (`timings`), at the cost of a clock read around each rule
    /// of the second pass and each project check.
    pub fn time_rules(&mut self, on: bool) {
        self.timing = on;
    }

    /// A rule's name in `timings`: a lint check's time is its first issue's, so that issue is
    /// named with the number of the others.
    pub fn timed_rule_name(&self, rule: usize) -> String {
        let id = self.metas[rule].id;
        let others = self.issue_base.iter().zip(&self.registry.checks).find(|(&b, _)| b as usize == rule).map_or(0, |(_, c)| c.issues().len().saturating_sub(1));
        if others == 0 {
            id.to_string()
        } else {
            format!("{id} (with its check's {others} other issues)")
        }
    }

    /// Where the last `run`'s time went, when `time_rules` asked for it.
    pub fn timings(&self) -> Timings {
        self.timings.lock().unwrap().clone()
    }

    /// Whether a rule on judges from `.greenlight/model` or the libraries it names, so that a
    /// model out of date can change what this run finds: one that needs types, or a check that
    /// reads the model or the classpath, with types on.
    pub fn judges_from_model(&self) -> bool {
        self.cfg.types_enabled && (self.any_model_judged || self.sets_need_types)
    }

    /// Whether any active check reads `.greenlight/model` (`Model::depends_on`, library manifests).
    pub fn needs_model(&self) -> bool {
        self.needs_types() || self.project_checks.iter().any(|&ci| self.registry.checks[ci as usize].wants_model())
    }

    /// Whether lint's model of the build has this file. In a Gradle build lint reads the source
    /// sets of the projects `settings.gradle(.kts)` includes: not the files of a directory with a
    /// build script the settings leave out, nor a `src/` folder below a project's own directory
    /// that belongs to no project (a left-over `old/src/main/res`). `projects` caches, per
    /// directory, whether it is a project.
    fn lint_sees(&self, rel: &str, projects: &mut HashMap<String, bool>) -> bool {
        if let Some(m) = self.cfg.model.as_deref() {
            if m.source_dir_for_file(rel).is_some() {
                if self.cfg.variant.is_some() || self.cfg.build_type.is_some() {
                    return !m.source_set_inactive_for_lint(rel, self.cfg.variant.as_deref(), self.cfg.build_type.as_deref());
                }
                return true;
            }
        }
        let Some(g) = &self.gradle else { return true };
        let Some((dir, _)) = rel.rsplit_once('/') else { return true };
        // Directory names compare as a case-insensitive file system (macOS's) would: a mismatch
        // in case leaves the file visible, as it was before projects were told apart.
        let included = |d: &str| g.projects.as_ref().is_none_or(|ps| ps.iter().any(|p| p.eq_ignore_ascii_case(d)));
        // The project the file is in: the nearest directory above it that the settings include
        // or that has a build script, the root's at the latest.
        let mut owner = dir;
        while !owner.is_empty() {
            let is_project = match projects.get(owner) {
                Some(&b) => b,
                None => {
                    let path = self.cfg.root.join(owner);
                    let b = (g.projects.is_some() && included(owner)) || path.join("build.gradle.kts").is_file() || path.join("build.gradle").is_file();
                    projects.insert(owner.to_string(), b);
                    b
                }
            };
            if is_project {
                break;
            }
            owner = owner.rsplit_once('/').map_or("", |(up, _)| up);
        }
        if !included(owner) {
            return false;
        }
        let inner = dir[owner.len()..].trim_start_matches('/');
        let mut segments = inner.split('/');
        segments.next() == Some("src") || !segments.any(|s| s == "src")
    }

    /// Every file under the root that a rule could look at, sorted by path.
    pub fn discover(&self) -> Discovery {
        let mut d = Discovery { files: Vec::new(), modules: Vec::new(), has_version_catalog: false, java_files: 0 };
        let mut rel = String::new();
        let want_assets = !self.project_checks.is_empty();
        self.walk(&self.cfg.root, &mut rel, &mut d, want_assets);
        d.files.extend(self.binary_inputs(&d.modules));
        d.files.sort_by(|a, b| a.rel.cmp(&b.rel));
        d.modules.sort();
        d.has_version_catalog = self.cfg.root.join("gradle/libs.versions.toml").is_file();
        d
    }

    /// Attach binary-only inputs after ordinary discovery. Both walks keep
    /// generated source trees excluded, including the rest of each build/.
    fn binary_inputs(&self, modules: &[String]) -> Vec<SourceFile> {
        let active = |id: &str| self.metas.iter().zip(&self.states).any(|(m, s)| m.id == id && s.active);
        let classes = self.cfg.min_sdk < 19 && active("TrulyRandom");
        let jars = active("InvalidPackage");
        let mut files = Vec::new();
        let mut add = |path: &Path, suffix: &str| {
            let Ok(relative) = path.strip_prefix(&self.cfg.root) else { return };
            let Some(name) = relative.to_str() else { return };
            let rel = format!("{}{suffix}", name.replace('\\', "/"));
            if self.wanted_aux(&rel) {
                files.push(SourceFile { rel, kind: FileKind::Blob });
            }
        };
        if active("BadPeriodicWorkRequestEnqueue") {
            let local: Vec<_> = self.cfg.classpath.iter().filter(|path| path.starts_with(&self.cfg.root)).cloned().collect();
            if let Some(jar) = crate::rules::lint::periodic_work::declaration(&local) {
                add(&jar, "!/androidx/work/WorkManager.class");
            }
        }
        if classes || jars {
            let mut roots: Vec<&str> = modules.iter().map(String::as_str).collect();
            roots.push("");
            roots.sort_unstable();
            roots.dedup();
            for root in roots {
                let base = self.cfg.root.join(root);
                let mut dirs = Vec::new();
                if classes {
                    for dir in ["bin/classes", "build/classes", "build/tmp/kotlin-classes"] {
                        if !Path::new(dir).ancestors().skip(1).any(|p| base.join(p).is_symlink()) {
                            dirs.push((base.join(dir), "class"));
                        }
                    }
                }
                if jars {
                    dirs.push((base.join("libs"), "jar"));
                }
                while let Some((dir, ext)) = dirs.pop() {
                    if dir.is_symlink() { continue }
                    let Ok(entries) = dir.read_dir() else { continue };
                    for entry in entries.flatten() {
                        let Ok(kind) = entry.file_type() else { continue };
                        let path = entry.path();
                        if kind.is_dir() && ext == "class" {
                            dirs.push((path, ext));
                        } else if kind.is_file() && path.extension().is_some_and(|v| v == ext) {
                            add(&path, "");
                        }
                    }
                }
            }
        }
        files
    }

    fn walk(&self, dir: &Path, rel: &mut String, d: &mut Discovery, want_assets: bool) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name();
            let Some(name) = name.to_str() else { continue };
            let Ok(ft) = e.file_type() else { continue };
            let len = rel.len();
            if !rel.is_empty() {
                rel.push('/');
            }
            rel.push_str(name);
            let model = self.cfg.model.as_deref();
            if ft.is_dir() {
                if !self.skipped.skips(dir, rel, name) {
                    if want_assets && is_res_folder_for(rel, model) && self.wanted_aux(rel) {
                        d.files.push(SourceFile { rel: rel.clone(), kind: FileKind::Dir });
                    }
                    self.walk(&e.path(), rel, d, want_assets);
                }
            } else {
                if name == "build.gradle.kts" || name == "build.gradle" {
                    d.modules.push(rel[..len].to_string());
                }
                if let Some(kind) = classify_for(rel, name, model) {
                    if kind == FileKind::Java && !self.sources_unread && !self.excluded(rel) {
                        d.java_files += 1;
                    }
                    let take = match kind {
                        FileKind::Java => self.list_java && !self.sources_unread && !self.excluded(rel),
                        FileKind::Kotlin | FileKind::Script => !self.sources_unread && self.wanted(rel),
                        FileKind::Xml(k) if self.sources_unread => self.all_xml_mask & (1 << k as u32) != 0 && self.wanted(rel),
                        FileKind::Asset | FileKind::Text | FileKind::Blob => want_assets && self.wanted_aux(rel),
                        FileKind::Gradle => self.wanted(rel) || self.want_gradle_meta(rel),
                        _ => self.wanted(rel),
                    };
                    if take {
                        d.files.push(SourceFile { rel: rel.clone(), kind });
                    }
                }
            }
            rel.truncate(len);
        }
    }

    fn excluded(&self, rel: &str) -> bool {
        let b = rel.as_bytes();
        self.cfg.exclude.iter().any(|g| glob_match(g.as_bytes(), b))
    }

    fn wanted(&self, rel: &str) -> bool {
        if self.excluded(rel) {
            return false;
        }
        if (self.cfg.variant.is_some() || self.cfg.build_type.is_some())
            && self
                .cfg
                .model
                .as_deref()
                .is_some_and(|m| m.source_set_inactive_for_lint(rel, self.cfg.variant.as_deref(), self.cfg.build_type.as_deref()))
        {
            return false;
        }
        let b = rel.as_bytes();
        (self.cfg.include.is_empty() || self.cfg.include.iter().any(|g| glob_match(g.as_bytes(), b)))
            && (self.cfg.files_within.is_empty() || self.cfg.files_within.iter().any(|g| glob_match(g.as_bytes(), b)))
    }

    fn wanted_aux(&self, rel: &str) -> bool {
        if self.excluded(rel) {
            return false;
        }
        let b = rel.as_bytes();
        (self.aux_include.is_empty() || self.aux_include.iter().any(|g| glob_match(g.as_bytes(), b)))
            && (self.cfg.files_within.is_empty() || self.cfg.files_within.iter().any(|g| glob_match(g.as_bytes(), b)))
    }

    fn want_gradle_meta(&self, rel: &str) -> bool {
        self.cfg.lint_enabled && self.cfg.files_within.is_empty() && !self.include_mentions_gradle && !self.excluded(rel)
    }

    /// Check the project: list its files and check them, both at once and on every core. A
    /// thread that reads a directory hands its sub-directories and its files to whichever
    /// threads are free, so no file waits for the listing to finish.
    pub fn run(&self) -> Run {
        debug_assert_eq!(
            self.cfg.classpath, self.configured_classpath,
            "the classpath changed after the checks were configured: give it before `Engine::new` (`model::attach_for_run`)"
        );
        // Source rules' stops are per run, across the main run and its sets.
        self.cfg.rulesrc_session.begin_run();
        let mut run = self.withhold_stale(self.run_one());
        if self.cfg.detekt_enabled && !self.cfg.detekt_sets.is_empty() {
            // Each set is its own detekt run, as the real tool's separate runs are: its rules see
            // its files and nothing else, so what looks across files (the second pass) does too.
            for i in 0..self.cfg.detekt_sets.len() {
                let t = std::time::Instant::now();
                let mut sub = Engine::new(self.cfg.detekt_set_config(i));
                sub.timing = self.timing;
                merge_run(&mut run, sub.withhold_stale(sub.run_one()));
                if self.timing {
                    let s = sub.timings();
                    let mut me = self.timings.lock().unwrap();
                    me.sets.push((self.cfg.detekt_sets[i].include.join(", "), t.elapsed().as_micros() as u64));
                    // Its rules' time, under the main run's numbering.
                    for (r, us) in s.rule_us.iter().enumerate().filter(|(_, &us)| us > 0) {
                        if let Some(at) = self.metas.iter().position(|m| m.origin == sub.metas[r].origin && m.id == sub.metas[r].id) {
                            me.rule_us[at] += us;
                        }
                    }
                }
            }
        }
        // A source rule that stopped anywhere in the run reports nothing anywhere.
        crate::rulesrc::run::drop_stopped(&self.cfg, &run.metas, &mut run.findings);
        run
    }

    /// `run` without what the rules that need types or the model found in the modules whose
    /// part of the model is out of date: there the libraries, the module's options and what it
    /// depends on may be other than the model says, so nothing is judged from them.
    fn withhold_stale(&self, mut run: Run) -> Run {
        if self.stale_held.iter().any(|&h| h) {
            let files = &run.files;
            run.findings.retain(|f| !(self.stale_held[f.rule as usize] && self.in_stale_module(&files[f.file as usize].rel)));
        }
        run
    }

    /// One run over the files this engine's configuration takes.
    fn run_one(&self) -> Run {
        let t_one = std::time::Instant::now();
        if self.timing {
            *self.timings.lock().unwrap() = Timings { rule_us: vec![0; self.metas.len()], ..Timings::default() };
        }
        let threads = self.threads();
        let want_assets = !self.project_checks.is_empty();
        let queue = Queue { state: Mutex::new(QueueState { tasks: vec![Task::Dir(String::new())], active: 0 }), ready: Condvar::new() };
        let next_id = AtomicU32::new(0);
        let retained_bytes = AtomicUsize::new(0);
        let mut parts = Vec::new();
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..threads {
                let (queue, next_id, retained_bytes) = (&queue, &next_id, &retained_bytes);
                let handle = std::thread::Builder::new()
                    .stack_size(32 << 20)
                    .spawn_scoped(scope, move || {
                        let mut w = Worker::new(self);
                        let mut seen: Vec<(u32, SourceFile)> = Vec::new();
                        let mut modules: Vec<String> = Vec::new();
                        let mut pkg_infos: Vec<String> = Vec::new();
                        let mut found: Vec<Task> = Vec::new();
                        while let Some(task) = queue.take() {
                            match task {
                                Task::Dir(rel) => {
                                    self.list(&rel, want_assets, next_id, &mut found, &mut modules, &mut pkg_infos, &mut w.stats.java_files);
                                    queue.finish(&mut found);
                                }
                                Task::Files(batch) => {
                                    for (id, file) in batch {
                                        w.check(id, &file, retained_bytes);
                                        seen.push((id, file));
                                    }
                                    queue.finish(&mut found);
                                }
                            }
                        }
                        (w.findings, w.stats, w.sink.facts, seen, modules, pkg_infos, w.stubs, w.hidden, w.parsed)
                    })
                    .expect("spawn worker");
                handles.push(handle);
            }
            for h in handles {
                parts.push(h.join().expect("worker panicked"));
            }
        });
        // Files were numbered as they were met; put them in path order and renumber, so that
        // nothing in the result depends on which thread met what first.
        let count = next_id.load(Ordering::Relaxed) as usize;
        let mut slots: Vec<Option<SourceFile>> = (0..count).map(|_| None).collect();
        let mut modules = Vec::new();
        let mut pkg_infos = Vec::new();
        let mut findings = Vec::new();
        let mut stats = Stats::default();
        let mut fact_bufs = Vec::new();
        let mut stubs = Vec::new();
        let mut hidden = Vec::new();
        let mut raw_parsed = Vec::new();
        for (f, s, facts, seen, m, pi, st, h, p) in parts {
            stubs.extend(st);
            findings.extend(f);
            stats.add(&s, facts.facts.len());
            fact_bufs.push(facts);
            modules.extend(m);
            pkg_infos.extend(pi);
            hidden.extend(h);
            raw_parsed.extend(p);
            for (id, file) in seen {
                slots[id as usize] = Some(file);
            }
        }
        if !self.narrow {
            self.lint_types.set_java_packages_from_files(&self.cfg.root, pkg_infos);
        }
        slots.extend(self.binary_inputs(&modules).into_iter().map(Some));
        let count = slots.len();
        let mut order: Vec<u32> = (0..count as u32).filter(|&i| slots[i as usize].is_some()).collect();
        order.sort_unstable_by(|&a, &b| slots[a as usize].as_ref().unwrap().rel.cmp(&slots[b as usize].as_ref().unwrap().rel));
        let mut rank = vec![u32::MAX; count];
        for (r, &id) in order.iter().enumerate() {
            rank[id as usize] = r as u32;
        }
        let files: Vec<SourceFile> = order.iter().map(|&id| slots[id as usize].take().unwrap()).collect();
        for f in &mut findings {
            f.file = rank[f.file as usize];
        }
        for b in &mut fact_bufs {
            for f in &mut b.facts {
                f.file = rank[f.file as usize];
            }
        }
        for s in &mut stubs {
            s.file = rank[s.file as usize];
        }
        for h in &mut hidden {
            *h = rank[*h as usize];
        }
        let parsed = if raw_parsed.is_empty() {
            Vec::new()
        } else {
            let mut v: Vec<Option<ParsedKt>> = (0..files.len()).map(|_| None).collect();
            for (id, pk) in raw_parsed {
                v[rank[id as usize] as usize] = Some(pk);
            }
            v
        };
        modules.sort();
        let has_version_catalog = self.cfg.root.join("gradle/libs.versions.toml").is_file();
        if self.timing {
            self.timings.lock().unwrap().pass_one_us = t_one.elapsed().as_micros() as u64;
        }
        let t_conclude = self.timing.then(std::time::Instant::now);
        let run = self.conclude(files, modules, has_version_catalog, findings, stats, fact_bufs, stubs, hidden, parsed);
        if let Some(t) = t_conclude {
            self.timings.lock().unwrap().conclude_us = t.elapsed().as_micros() as u64;
        }
        run
    }

    fn threads(&self) -> usize {
        if self.cfg.threads > 0 {
            self.cfg.threads
        } else {
            std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
        }
    }

    /// Read one directory: its sub-directories and its files, in runs of a few, become tasks.
    #[allow(clippy::too_many_arguments)]
    fn list(&self, dir: &str, want_assets: bool, next_id: &AtomicU32, found: &mut Vec<Task>, modules: &mut Vec<String>, pkg_infos: &mut Vec<String>, java_files: &mut u32) {
        const BATCH: usize = 32;
        let path = if dir.is_empty() { self.cfg.root.clone() } else { self.cfg.root.join(dir) };
        let Ok(rd) = std::fs::read_dir(&path) else { return };
        let mut batch: Vec<(u32, SourceFile)> = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name();
            let Some(name) = name.to_str() else { continue };
            let Ok(ft) = e.file_type() else { continue };
            let mut rel = String::with_capacity(dir.len() + 1 + name.len());
            if !dir.is_empty() {
                rel.push_str(dir);
                rel.push('/');
            }
            rel.push_str(name);
            let model = self.cfg.model.as_deref();
            if ft.is_dir() {
                let skipped = self.skipped.skips(&path, &rel, name);
                if skipped && name == "build" && !self.narrow && rel.split('/').any(|c| c == "src") {
                    // `lint_handoff::walk` looks for `package-info.java` in such a directory, as it may
                    // be a package; check just that subtree here.
                    crate::lint_handoff::walk(&self.cfg.root, &e.path(), &mut |r, n| {
                        if n == "package-info.java" {
                            pkg_infos.push(r.to_string());
                        }
                        true
                    });
                }
                if !skipped {
                    if want_assets && is_res_folder_for(&rel, model) && self.wanted_aux(&rel) {
                        batch.push((next_id.fetch_add(1, Ordering::Relaxed), SourceFile { rel: rel.clone(), kind: FileKind::Dir }));
                        if batch.len() == BATCH {
                            found.push(Task::Files(std::mem::take(&mut batch)));
                        }
                    }
                    // A narrowed run need not list a directory with no targeted file, unless a
                    // lint check is on: then where the build scripts are says which module each
                    // file is in (`conclude`).
                    if !self.narrow || self.lint_on || self.cfg.targets.as_ref().is_none_or(|t| t.may_hold(&rel)) {
                        found.push(Task::Dir(rel));
                    }
                }
                continue;
            }
            if name == "package-info.java" {
                pkg_infos.push(rel.clone());
            }
            if name == "build.gradle.kts" || name == "build.gradle" {
                modules.push(dir.to_string());
            }
            if let Some(kind) = classify_for(&rel, name, model) {
                let in_target = !self.narrow
                    || (self.lint_on && matches!(kind, FileKind::Gradle))
                    || self.cfg.targets.as_ref().is_none_or(|t| t.contains(&rel));
                if kind == FileKind::Java && !self.sources_unread && !self.excluded(&rel) && in_target {
                    *java_files += 1;
                }
                let take = match kind {
                    FileKind::Java => self.list_java && !self.sources_unread && !self.excluded(&rel),
                    FileKind::Kotlin | FileKind::Script => !self.sources_unread && self.wanted(&rel),
                    FileKind::Xml(k) if self.sources_unread => self.all_xml_mask & (1 << k as u32) != 0 && self.wanted(&rel),
                    FileKind::Asset | FileKind::Text | FileKind::Blob => want_assets && self.wanted_aux(&rel),
                    FileKind::Gradle => self.wanted(&rel) || self.want_gradle_meta(&rel),
                    _ => self.wanted(&rel),
                    // A narrowed run reads only the targeted files, except the build scripts while a
                    // lint check is on: lint takes each module's settings from them, and what they
                    // report themselves is dropped with every untargeted file's findings.
                } && in_target;
                if take {
                    batch.push((next_id.fetch_add(1, Ordering::Relaxed), SourceFile { rel, kind }));
                    // A single package can contain most of a module's Kotlin.
                    // Share that work early, without making the many tiny resource
                    // entries acquire the queue lock as often.
                    if batch.len() == BATCH || (kind == FileKind::Kotlin && batch.len() >= 4) {
                        found.push(Task::Files(std::mem::take(&mut batch)));
                    }
                }
            }
        }
        if !batch.is_empty() {
            found.push(Task::Files(batch));
        }
    }

    /// Check a single in-memory file buffer (used by `greenlight lsp` for interactive diagnostics).
    pub fn check_single_in_memory(&self, rel: &str, bytes: &[u8]) -> Run {
        let name = rel.rsplit('/').next().unwrap_or(rel);
        let kind = classify_for(rel, name, self.cfg.model.as_deref()).unwrap_or_else(|| {
            if name.ends_with(".gradle.kts") {
                FileKind::Gradle
            } else if name.ends_with(".kts") {
                FileKind::Script
            } else if name.ends_with(".xml") {
                FileKind::Xml(XmlKind::Other)
            } else {
                FileKind::Kotlin
            }
        });
        let sf = SourceFile { rel: rel.to_string(), kind };
        let retained_bytes = AtomicUsize::new(0);
        let mut w = Worker::new(self);
        w.buf.clear();
        w.buf.extend_from_slice(bytes);
        w.check_file_bytes(0, &sf, &retained_bytes);
        let mut parsed: Vec<Option<ParsedKt>> = Vec::new();
        if !w.parsed.is_empty() {
            parsed.push(None);
            for (id, pk) in w.parsed {
                if (id as usize) < parsed.len() {
                    parsed[id as usize] = Some(pk);
                }
            }
        }
        let mut stats = Stats::default();
        stats.add(&w.stats, w.sink.facts.facts.len());
        self.conclude_inner(vec![sf], Vec::new(), false, w.findings, stats, vec![w.sink.facts], w.stubs, w.hidden, parsed, false)
    }

    /// Check a given list of files (as `discover` returns it).
    pub fn run_files(&self, d: Discovery) -> Run {
        let Discovery { files, modules, has_version_catalog, java_files } = d;
        let threads = self.threads().min(files.len().max(1));
        let next = AtomicUsize::new(0);
        let retained_bytes = AtomicUsize::new(0);
        let mut findings = Vec::new();
        let mut stats = Stats { java_files, ..Stats::default() };
        let mut fact_bufs = Vec::new();
        let mut stubs = Vec::new();
        let mut hidden = Vec::new();
        let mut parsed: Vec<Option<ParsedKt>> = Vec::new();
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..threads {
                let (next, files, retained_bytes) = (&next, &files, &retained_bytes);
                let handle = std::thread::Builder::new()
                    .stack_size(32 << 20)
                    .spawn_scoped(scope, move || {
                        let mut w = Worker::new(self);
                        // Take files in small runs: fewer trips to the shared counter, and
                        // neighbouring files (one directory) stay on one thread.
                        const CHUNK: usize = 8;
                        loop {
                            let start = next.fetch_add(CHUNK, Ordering::Relaxed);
                            if start >= files.len() {
                                break;
                            }
                            for i in start..(start + CHUNK).min(files.len()) {
                                w.check(i as u32, &files[i], retained_bytes);
                            }
                        }
                        (w.findings, w.stats, w.sink.facts, w.stubs, w.hidden, w.parsed)
                    })
                    .expect("spawn worker");
                handles.push(handle);
            }
            for h in handles {
                let (f, s, facts, st, h, p) = h.join().expect("worker panicked");
                stubs.extend(st);
                findings.extend(f);
                stats.add(&s, facts.facts.len());
                fact_bufs.push(facts);
                hidden.extend(h);
                if !p.is_empty() {
                    if parsed.is_empty() {
                        parsed = (0..files.len()).map(|_| None).collect();
                    }
                    for (id, pk) in p {
                        parsed[id as usize] = Some(pk);
                    }
                }
            }
        });
        self.conclude(files, modules, has_version_catalog, findings, stats, fact_bufs, stubs, hidden, parsed)
    }

    /// The second pass: the rules that need names and types, over every Kotlin file again, now
    /// that what each file declares is known.
    fn sem_pass(&self, files: &[SourceFile], modules: &[String], mut stubs: Vec<crate::sem::stub::FileStub>, parsed: &mut Vec<Option<ParsedKt>>, findings: &mut Vec<Finding>, fact_bufs: &mut Vec<FactBuf>, stats: &mut Stats) {
        let t0 = std::time::Instant::now();
        let model = self.cfg.model.as_deref();
        for s in &mut stubs {
            let rel = &files[s.file as usize].rel;
            let mut mod_idx = if !modules.is_empty() { crate::project::module_of(modules, rel) } else { crate::sem::stub::NONE };
            let mut src_set = String::new();
            if let Some(m) = model {
                if let Some((md, sd)) = m.source_dir_for_file(rel) {
                    if let Ok(idx) = modules.binary_search_by(|d| d.as_str().cmp(&md.dir)) {
                        mod_idx = idx as u32;
                    }
                    src_set = sd.set.clone();
                }
            }
            s.module = mod_idx;
            let set_dir = crate::sem::stub::source_set_of(rel);
            s.set = set_dir.into();
            if src_set.is_empty() && !set_dir.is_empty() {
                src_set = set_dir.rsplit('/').next().unwrap_or("").to_string();
            }
            s.is_test = !src_set.is_empty() && crate::model::is_test_name(&src_set);
            s.source_set = src_set.into();
        }
        let cp = crate::classpath::Classpath::open_cached(&self.cfg.classpath, self.cfg.lib_cache.as_deref());
        let t_open = t0.elapsed();
        if self.timing {
            self.timings.lock().unwrap().classpath_open_us = t_open.as_micros() as u64;
        }
        let mut world = crate::sem::stub::World::build(stubs, cp, !self.cfg.classpath.is_empty());
        if let Some(m) = model {
            let has_dep_graph = m.modules.iter().any(|md| !md.project_deps.is_empty() || !md.classpath_projects.is_empty());
            let has_distinct_libs = m.modules.len() > 1 && m.modules.iter().any(|md| !md.classpaths.is_empty() || !md.boot.is_empty());
            if modules.len() > 1 && m.modules.len() > 1 && (has_dep_graph || has_distinct_libs) {
                let mut scope = crate::sem::stub::ModuleScope::new(modules.len());
                scope.set_enforce_project_vis(has_dep_graph);
                let dir_of_path: HashMap<&str, usize> = m
                    .modules
                    .iter()
                    .filter_map(|md| modules.binary_search_by(|d| d.as_str().cmp(&md.dir)).ok().map(|idx| (md.path.as_str(), idx)))
                    .collect();
                for md in &m.modules {
                    let Some(&mi) = dir_of_path.get(md.path.as_str()) else { continue };
                    if self.cfg.variant.is_some() || self.cfg.build_type.is_some() {
                        let active = m.active_variants(md, self.cfg.variant.as_deref(), self.cfg.build_type.as_deref());
                        scope.set_active_variants(mi, active.iter().map(|&v| Box::<str>::from(v)).collect());
                    }
                    // Per-module compile classpath library archive masks (main & test).
                    if has_distinct_libs && !self.cfg.classpath.is_empty() {
                        let mut main_paths: Vec<std::path::PathBuf> = md.boot.clone();
                        let mut test_paths: Vec<std::path::PathBuf> = md.boot.clone();
                        let mut saw_main = !md.boot.is_empty();
                        let mut saw_test = false;
                        for (cfg_name, idxs) in &md.classpaths {
                            let is_test_cfg = crate::model::is_test_name(cfg_name);
                            for &ai in idxs {
                                if let Some(art) = m.artifacts.get(ai) {
                                    let p = art.path.clone();
                                    if is_test_cfg {
                                        saw_test = true;
                                        test_paths.push(p);
                                    } else {
                                        saw_main = true;
                                        main_paths.push(p.clone());
                                        test_paths.push(p);
                                    }
                                }
                            }
                        }
                        if saw_main {
                            let mask = world.cp.mask_for(&main_paths);
                            if mask.has_matches() {
                                scope.set_main_libs(mi, mask);
                            }
                        }
                        if saw_test {
                            let mask = world.cp.mask_for(&test_paths);
                            if mask.has_matches() {
                                scope.set_test_libs(mi, mask);
                            }
                        }
                    }
                    // Direct compile-classpath project dependencies recorded by Gradle.
                    for (cfg_name, deps) in &md.classpath_projects {
                        let is_test_cfg = crate::model::is_test_name(cfg_name);
                        for dep_path in deps {
                            if let Some(&ti) = dir_of_path.get(dep_path.as_str()) {
                                if is_test_cfg {
                                    scope.allow_test(mi, ti);
                                } else {
                                    scope.allow_main(mi, ti);
                                }
                            }
                        }
                    }
                    // Transitive main project dependencies via BFS.
                    let mut stack: Vec<&str> = md.project_deps.iter().map(String::as_str).collect();
                    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
                    while let Some(dep_path) = stack.pop() {
                        if !seen.insert(dep_path) {
                            continue;
                        }
                        if let Some(&ti) = dir_of_path.get(dep_path) {
                            scope.allow_main(mi, ti);
                        }
                        if let Some(dep_mod) = m.modules.iter().find(|x| x.path == dep_path) {
                            for next in &dep_mod.project_deps {
                                stack.push(next.as_str());
                            }
                        }
                    }
                    // Test project dependencies (plus transitive main deps of test targets).
                    let mut tstack: Vec<&str> = md.test_project_deps.iter().map(String::as_str).collect();
                    let mut tseen: std::collections::HashSet<&str> = std::collections::HashSet::new();
                    while let Some(dep_path) = tstack.pop() {
                        if !tseen.insert(dep_path) {
                            continue;
                        }
                        if let Some(&ti) = dir_of_path.get(dep_path) {
                            scope.allow_test(mi, ti);
                        }
                        if let Some(dep_mod) = m.modules.iter().find(|x| x.path == dep_path) {
                            for next in &dep_mod.project_deps {
                                tstack.push(next.as_str());
                            }
                        }
                    }
                }
                world.set_module_scope(scope);
            }
        }
        world.parsed = std::mem::take(parsed);
        stats.sem_world_us = t0.elapsed().as_micros() as u64;
        // `GREENLIGHT_TIMING=1`: where the time before the second pass went.
        if std::env::var_os("GREENLIGHT_TIMING").is_some() {
            let l = world.cp.stats();
            eprintln!("timing: classpath open {:.1} ms, symbol table and default imports {:.1} ms (libraries so far: {} classes, {} packages, {:.1} ms summed)", t_open.as_secs_f64() * 1e3, (t0.elapsed() - t_open).as_secs_f64() * 1e3, l.classes, l.packages, l.decode_nanos as f64 / 1e6);
        }
        let (run_detekt_sem, run_lint_sem) = self.active_sem_passes();
        if !self.lint_sem_active.is_empty() && run_lint_sem {
            for &ci in &self.lint_sem_active {
                let check = &self.registry.checks[ci as usize];
                if check.wants_sem_prepare() {
                    let at = |s: Str| s.start as usize..(s.start + s.len) as usize;
                    let mut facts = fact_bufs.iter().flat_map(|b| b.facts.iter().filter(move |f| f.owner == ci).map(move |f| (f.tag, &b.bytes[at(f.a)], &b.bytes[at(f.b)], &b.bytes[at(f.c)], f.n)));
                    check.sem_prepare(&mut facts);
                }
                if check.wants_gradle_plugins() {
                    let at = |s: Str| s.start as usize..(s.start + s.len) as usize;
                    let mut plugins = fact_bufs.iter().flat_map(|b| {
                        b.facts.iter().filter(|f| f.owner == crate::rules::CORE && f.tag == crate::project::core::GRADLE_PLUGIN).map(move |f| (files[f.file as usize].rel.as_str(), &b.bytes[at(f.a)]))
                    });
                    check.sem_prepare_gradle(&self.cfg.root, modules, &mut plugins);
                }
            }
            let mut ann_sets: Vec<&[&str]> = Vec::new();
            for &ci in &self.lint_sem_active {
                for &set in self.registry.checks[ci as usize].wanted_annotations() {
                    if !set.is_empty() {
                        ann_sets.push(set);
                    }
                }
            }
            if !ann_sets.is_empty() {
                if self.has_libraries() {
                    world.cp.prefetch_annotated_names(&ann_sets);
                }
                self.lint_types.prefetch_project_names(&world, &ann_sets, &self.cfg);
            }
        }
        let _ = run_detekt_sem;
        let t1 = std::time::Instant::now();
        world.cp.set_serial(true);
        let threads = self.threads().min(files.len().max(1));
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..threads {
                let (world, next) = (&world, &next);
                let handle = std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(scope, move || {
                        let mut w = Worker::new(self);
                        const CHUNK: usize = 8;
                        loop {
                            let start = next.fetch_add(CHUNK, Ordering::Relaxed);
                            if start >= files.len() {
                                break;
                            }
                            for i in start..(start + CHUNK).min(files.len()) {
                                if files[i].kind == FileKind::Kotlin || (self.any_sem_scripts && matches!(files[i].kind, FileKind::Script | FileKind::Gradle)) {
                                    w.sem_check(i as u32, &files[i], world, world.parsed.get(i).and_then(|p| p.as_ref()));
                                }
                            }
                        }
                        let sem = w.sem_cache.stats;
                        if self.cfg.last_run {
                            // Freeing the worker's tables one entry at a time is work nothing
                            // is waiting for.
                            std::mem::forget(std::mem::take(&mut w.sem_cache));
                        }
                        (w.findings, w.sink.facts, w.stats, sem, w.rule_ns)
                    })
                    .expect("spawn worker");
                handles.push(handle);
            }
            for h in handles {
                let (f, facts, ws, s, rule_ns) = h.join().expect("worker panicked");
                if !rule_ns.is_empty() {
                    let mut t = self.timings.lock().unwrap();
                    for (us, ns) in t.rule_us.iter_mut().zip(&rule_ns) {
                        *us += ns / 1000;
                    }
                }
                findings.extend(f);
                if !facts.facts.is_empty() {
                    fact_bufs.push(facts);
                }
                stats.sem_files += ws.sem_files;
                stats.sem_parse_us += ws.sem_parse_us;
                stats.sem_rules_us += ws.sem_rules_us;
                stats.sem.add(&s);
            }
        });
        stats.sem_pass_us = t1.elapsed().as_micros() as u64;
        let lib = world.cp.stats();
        stats.lib_classes = lib.classes;
        stats.lib_packages = lib.packages;
        stats.lib_inflated = lib.bytes_inflated;
        stats.lib_us = lib.decode_nanos / 1000;
        stats.lib_cached = lib.cached;
        stats.lib_kept = lib.kept;
        stats.lib_opened = world.cp.opened();
        stats.lib_cache_hit = lib.cache_hit;
        stats.lib_hashed = lib.hashed_archives;
        stats.lib_open_us = lib.open_nanos / 1000;
        let t2 = std::time::Instant::now();
        stats.lib_saved = world.cp.save();
        stats.lib_save_us = t2.elapsed().as_micros() as u64;
        if self.cfg.last_run {
            // The symbol table, the kept sources and the libraries' directories: left to the
            // operating system, as the workers' tables are.
            std::mem::forget(world);
        } else {
            *parsed = world.parsed;
        }
    }

    /// Run the project checks, and put the findings in order. `hidden` are the files lint's model
    /// does not have (`lint_sees`).
    #[allow(clippy::too_many_arguments)]
    fn conclude(&self, files: Vec<SourceFile>, modules: Vec<String>, has_version_catalog: bool, findings: Vec<Finding>, stats: Stats, fact_bufs: Vec<FactBuf>, stubs: Vec<crate::sem::stub::FileStub>, hidden: Vec<u32>, parsed: Vec<Option<ParsedKt>>) -> Run {
        self.conclude_inner(files, modules, has_version_catalog, findings, stats, fact_bufs, stubs, hidden, parsed, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn conclude_inner(&self, files: Vec<SourceFile>, modules: Vec<String>, has_version_catalog: bool, mut findings: Vec<Finding>, mut stats: Stats, mut fact_bufs: Vec<FactBuf>, stubs: Vec<crate::sem::stub::FileStub>, hidden: Vec<u32>, mut parsed: Vec<Option<ParsedKt>>, run_project_checks: bool) -> Run {
        let (run_detekt_sem, run_lint_sem) = self.active_sem_passes();
        let has_sem_files = files.iter().any(|f| {
            f.kind == FileKind::Kotlin
                || (self.any_sem_scripts && matches!(f.kind, FileKind::Script | FileKind::Gradle))
        });
        if (run_detekt_sem || run_lint_sem) && has_sem_files {
            // `GREENLIGHT_SEM_REPEAT=n`: run the second pass n more times and throw those runs
            // away, so that a sampling profiler has something to look at.
            let repeat: u32 = std::env::var("GREENLIGHT_SEM_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            for _ in 0..repeat {
                self.sem_pass(&files, &modules, stubs.clone(), &mut parsed, &mut Vec::new(), &mut Vec::new(), &mut Stats::default());
            }
            self.sem_pass(&files, &modules, stubs, &mut parsed, &mut findings, &mut fact_bufs, &mut stats);
            drop(parsed);
        }
        let metas = &self.metas;
        let mut is_hidden = vec![false; files.len()];
        for &h in &hidden {
            is_hidden[h as usize] = true;
        }
        findings.retain(|f| metas[f.rule as usize].origin != Origin::Lint || !is_hidden[f.file as usize]);
        // The project checks see only the files lint sees, numbered among themselves: `from_view`
        // takes a number back to the run's.
        let (view_files, from_view): (Vec<SourceFile>, Vec<u32>) = if hidden.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            let mut to_view = vec![u32::MAX; files.len()];
            let mut from_view = Vec::new();
            for i in 0..files.len() {
                if !is_hidden[i] {
                    to_view[i] = from_view.len() as u32;
                    from_view.push(i as u32);
                }
            }
            for b in &mut fact_bufs {
                b.facts.retain_mut(|f| match to_view.get(f.file as usize) {
                    Some(&v) if v != u32::MAX => {
                        f.file = v;
                        true
                    }
                    _ => false,
                });
            }
            (from_view.iter().map(|&i| files[i as usize].clone()).collect(), from_view)
        };
        let view: &[SourceFile] = if hidden.is_empty() { &files } else { &view_files };
        let to_view = |file: u32| if hidden.is_empty() { file } else { from_view.binary_search(&file).map_or(u32::MAX, |v| v as u32) };
        // lint analyses only Android modules: in a Gradle build, a lint finding in a module that
        // applies no Android plugin (a JVM or desktop-only module) is not lint's to make. The
        // module model comes from the Gradle scripts' facts, so the project is built once, here,
        // for this and for the project checks.
        let lint_on = self.metas.iter().zip(&self.states).any(|(m, s)| s.active && m.origin == Origin::Lint);
        let filter_modules = lint_on && !modules.is_empty();
        if run_project_checks && (!self.project_checks.is_empty() || filter_modules) {
            let mut project = Project::build(view, &modules, has_version_catalog, self.cfg.min_sdk, fact_bufs);
            project.min_sdk_known = self.cfg.min_sdk_known;
            project.root = self.cfg.root.clone();
            project.target_sdk = self.cfg.target_sdk;
            project.model = self.cfg.model.clone();
            project.stale_modules = self.cfg.stale_modules.clone();
            project.sdk_home = self.cfg.sdk_home.clone();
            project.compile_sdk = self.cfg.compile_sdk;
            project.classpath = self.cfg.classpath.clone();
            project.narrowed = self.cfg.narrows_walk().or_else(|| self.narrow.then(|| "this targeted run reads only the files it checks".to_string()));
            project.lint_modules = self.cfg.lint_modules.clone();
            project.read_gradle_model(&self.cfg.root);
            project.set_lint_covers(&crate::lintopts::covers(&self.cfg));
            project.set_lint_options(&self.cfg);
            if std::env::var_os("GREENLIGHT_DEBUG_MODULES").is_some() {
                for (i, m) in project.modules.iter().enumerate() {
                    let mi = &project.module_info[i];
                    eprintln!("{m:?} {:?} deps={:?} min={:?} target={:?} plugins={:?}", mi.kind, mi.dependencies.iter().map(|&d| &project.modules[d as usize]).collect::<Vec<_>>(), mi.min_sdk, mi.target_sdk, mi.plugins);
                }
            }
            let android: Vec<bool> = project.module_info.iter().map(|mi| mi.plugins.iter().any(|p| p.starts_with("com.android."))).collect();
            if let Some(note) = min_sdk_note(&project, &android, &self.metas, &self.states) {
                self.notes.lock().unwrap().push(note);
            }
            let any_android = filter_modules && android.iter().any(|&a| a);
            let keep: Vec<bool> = (0..view.len() as u32)
                .map(|file| match project.module(file) {
                    _ if !any_android => true,
                    u32::MAX => true,
                    // The build's version catalogs: lint reads them in one project's run, which the check names.
                    m => android.get(m as usize).copied().unwrap_or(true) || is_version_catalog(&view[file as usize].rel),
                })
                .collect();
            let keep_file = |file: u32| keep.get(file as usize).copied().unwrap_or(true);
            findings.retain(|f| metas[f.rule as usize].origin != Origin::Lint || keep_file(to_view(f.file)));
            if !self.project_checks.is_empty() {
                let t = std::time::Instant::now();
                let mut more = self.finish(&project);
                if self.timing {
                    self.timings.lock().unwrap().project_us = t.elapsed().as_micros() as u64;
                }
                more.retain(|f| keep_file(f.file));
                if !hidden.is_empty() {
                    for f in &mut more {
                        f.file = from_view[f.file as usize];
                    }
                }
                findings.extend(more);
            }
        }
        let metas = self.metas.clone();
        // Exclude Android lint findings on inactive variant source sets (e.g. `src/release` during
        // a default debug run) whenever a model is attached, matching `lintDebug`.
        if let Some(m) = self.cfg.model.as_deref() {
            findings.retain(|f| {
                metas[f.rule as usize].origin != Origin::Lint
                    || !m.source_set_inactive_for_lint(&files[f.file as usize].rel, self.cfg.variant.as_deref(), self.cfg.build_type.as_deref())
            });
        }
        findings.sort_by(|a, b| {
            (a.file, a.line, a.col, metas[a.rule as usize].id, &a.msg).cmp(&(b.file, b.line, b.col, metas[b.rule as usize].id, &b.msg))
        });
        // A library's lint check runs only in the modules one of whose lint.jars has it.
        let findings = crate::lintjars::gate(&self.cfg, &files, &metas, findings);
        if self.lint_on {
            if let Some(note) = self.cfg.model.as_deref().and_then(|m| {
                let mut jars = crate::lintjars::Jars::default();
                crate::lintjars::own_checks_note(&crate::lintjars::own_checks(m, &self.cfg.root, &mut jars))
            }) {
                self.notes.lock().unwrap().push(note);
            }
        }
        // lint's own options (`lint { }` in the build scripts, `[lint]`): which findings stay and
        // with which severity.
        let (findings, lint_held) = crate::lintopts::apply(&self.cfg, &files, &metas, findings);
        let severities = self.metas.iter().zip(&self.states).map(|(m, s)| s.severity.unwrap_or(m.severity)).collect();
        let mut fixes = std::mem::take(&mut *self.own_fixes.lock().unwrap_or_else(|e| e.into_inner()));
        fixes.sort_by(|a, b| a.key().cmp(&b.key()));
        // The second pass run again (`GREENLIGHT_SEM_REPEAT`) offers each fix again.
        fixes.dedup();
        Run { files, findings, stats, metas, severities, lint_held, fixes }
    }

    /// Run the project checks over the joined facts, in parallel across worker threads.
    fn finish(&self, project: &Project) -> Vec<Finding> {
        let n_checks = self.project_checks.len();
        if n_checks == 0 {
            return Vec::new();
        }
        // Which scopes each file is in, computed lock-free on first demand.
        let memo: Vec<std::sync::OnceLock<Box<[bool]>>> = (0..project.files.len()).map(|_| std::sync::OnceLock::new()).collect();
        let file_in_scope = |rule: u16, file: u32| -> bool {
            let on = memo[file as usize].get_or_init(|| {
                let mut on = vec![false; self.scopes.len()];
                self.fill_scopes(project.files[file as usize].rel.as_bytes(), &mut on);
                on.into()
            });
            on[self.rule_scope[rule as usize] as usize]
        };
        let run_one = |ci: u16| -> (Vec<Finding>, Option<u64>) {
            let check = &self.registry.checks[ci as usize];
            let t = self.timing.then(std::time::Instant::now);
            let excluded = |rule: u16, file: u32| !file_in_scope(rule, file);
            let mut sink = ProjectSink {
                issues: check.issues(),
                base: self.issue_base[ci as usize],
                bytes: project.bytes(),
                findings: Vec::new(),
                enabled: &self.enabled,
                excluded: &excluded,
            };
            project.with_owner(ci, || check.finish(project, &mut sink));
            let us = t.map(|t| t.elapsed().as_micros() as u64);
            let kept: Vec<Finding> = sink
                .findings
                .into_iter()
                .filter(|f| self.states[f.rule as usize].active && file_in_scope(f.rule, f.file))
                .collect();
            (kept, us)
        };
        let threads = self.threads().min(n_checks);
        let mut results: Vec<(usize, u16, Vec<Finding>, Option<u64>)> = if threads <= 1 {
            self.project_checks
                .iter()
                .enumerate()
                .map(|(idx, &ci)| {
                    let (kept, us) = run_one(ci);
                    (idx, ci, kept, us)
                })
                .collect()
        } else {
            let next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                let mut handles = Vec::with_capacity(threads);
                for _ in 0..threads {
                    let next = &next;
                    let run_one = &run_one;
                    handles.push(
                        std::thread::Builder::new()
                            .stack_size(32 << 20)
                            .spawn_scoped(scope, move || {
                                let mut local = Vec::new();
                                loop {
                                    let idx = next.fetch_add(1, Ordering::Relaxed);
                                    let Some(&ci) = self.project_checks.get(idx) else { return local };
                                    let (kept, us) = run_one(ci);
                                    local.push((idx, ci, kept, us));
                                }
                            })
                            .expect("spawn project worker"),
                    );
                }
                handles.into_iter().flat_map(|h| h.join().expect("project worker panicked")).collect()
            })
        };
        results.sort_unstable_by_key(|&(idx, _, _, _)| idx);
        let mut out = Vec::new();
        let mut tm = self.timing.then(|| self.timings.lock().unwrap());
        for (_, ci, kept, us) in results {
            if let (Some(tm), Some(us)) = (tm.as_deref_mut(), us) {
                tm.rule_us[self.issue_base[ci as usize] as usize] += us;
                tm.check_us.push((self.issue_base[ci as usize] as usize, us));
            }
            out.extend(kept);
        }
        out
    }
}

/// Whether a set run's rule is a main run's: by origin and id, and by rule set too for a source
/// rule (two modules may each have a rule `Foo`, in sets `Rv` and `Other`: two rules).
fn same_rule(main: &RuleMeta, sub: &RuleMeta) -> bool {
    main.origin == sub.origin && main.id == sub.id && (main.set == sub.set || !(crate::rulesrc::run::is_source_meta(main) || crate::rulesrc::run::is_source_meta(sub)))
}

/// Put the findings of a detekt set's run into the main run: its files join the list (in path
/// order), and its rules are found again among the main run's by origin and id (`same_rule`).
fn merge_run(main: &mut Run, sub: Run) {
    let mut files: Vec<(String, FileKind)> = main.files.iter().chain(&sub.files).map(|f| (f.rel.clone(), f.kind)).collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.dedup_by(|a, b| a.0 == b.0);
    let place = |rel: &str| files.binary_search_by(|f| f.0.as_str().cmp(rel)).expect("every file is in the list") as u32;
    let main_at: Vec<u32> = main.files.iter().map(|f| place(&f.rel)).collect();
    let sub_at: Vec<u32> = sub.files.iter().map(|f| place(&f.rel)).collect();
    let rule_at: Vec<Option<u16>> = sub.metas.iter().map(|m| main.metas.iter().position(|o| same_rule(o, m)).map(|i| i as u16)).collect();
    for f in &mut main.findings {
        f.file = main_at[f.file as usize];
    }
    // Only the main run has own rules, so only its fixes.
    for e in &mut main.fixes {
        e.file = main_at[e.file as usize];
    }
    main.fixes.sort_by(|a, b| a.key().cmp(&b.key()));
    for f in &sub.findings {
        let Some(rule) = rule_at[f.rule as usize] else { continue };
        let mut g = f.clone();
        g.rule = rule;
        g.file = sub_at[f.file as usize];
        let sev = sub.severity(f);
        g.severity = (sev != main.severities[rule as usize]).then_some(sev);
        main.findings.push(g);
    }
    let metas = &main.metas;
    main.findings.sort_by(|a, b| (a.file, a.line, a.col, metas[a.rule as usize].id, &a.msg).cmp(&(b.file, b.line, b.col, metas[b.rule as usize].id, &b.msg)));
    main.files = files.into_iter().map(|(rel, kind)| SourceFile { rel, kind }).collect();
    // What a set's own run measured joins the main run's (the file counts do not: the set's
    // files are the main run's too).
    let (m, s) = (&mut main.stats, &sub.stats);
    m.sem_files += s.sem_files;
    m.sem_world_us += s.sem_world_us;
    m.sem_pass_us += s.sem_pass_us;
    m.sem_parse_us += s.sem_parse_us;
    m.sem_stub_us += s.sem_stub_us;
    m.sem_rules_us += s.sem_rules_us;
    m.lib_classes += s.lib_classes;
    m.lib_packages += s.lib_packages;
    m.lib_inflated += s.lib_inflated;
    m.lib_us += s.lib_us;
    m.lib_cached += s.lib_cached;
    m.lib_kept += s.lib_kept;
    m.lib_opened |= s.lib_opened;
    if m.lib_cache_hit == crate::classpath::CacheHit::Miss {
        m.lib_cache_hit = s.lib_cache_hit;
    }
    m.lib_hashed += s.lib_hashed;
    m.lib_open_us += s.lib_open_us;
    m.lib_saved |= s.lib_saved;
    m.lib_save_us += s.lib_save_us;
    m.sem.add(&s.sem);
}

/// Derive auxiliary-file (`Asset`, `Dir`, `Text`, `Blob`) include globs from `cfg.include`.
/// Extension/filename-filtered globs (`*/src/**/*.kt`, `**/res/**/*.xml`, `**/AndroidManifest.xml`)
/// preserve their directory prefix so non-Kotlin/non-XML lint inputs in those directories are not
/// starved. Directory globs (`app/**`) keep their directory boundary.
fn aux_include_globs(include: &[String]) -> Vec<String> {
    if include.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for g in include {
        let (prefix, last) = match g.rsplit_once('/') {
            Some((p, l)) => (Some(p), l),
            None => (None, g.as_str()),
        };
        if last.contains('.') {
            match prefix {
                None | Some("**") | Some("**/**") => {
                    if !out.iter().any(|s| s == "**") {
                        out.push("**".to_string());
                    }
                }
                Some(p) => {
                    let base = p.strip_suffix("/**").unwrap_or(p);
                    if base.is_empty() || base == "**" {
                        if !out.iter().any(|s| s == "**") {
                            out.push("**".to_string());
                        }
                    } else {
                        for cand in [base.to_string(), format!("{base}/**")] {
                            if !out.contains(&cand) {
                                out.push(cand);
                            }
                        }
                    }
                }
            }
        } else {
            if !out.contains(g) {
                out.push(g.clone());
            }
            if let Some(base) = g.strip_suffix("/**") {
                if !base.is_empty() && !out.iter().any(|s| s == base) {
                    out.push(base.to_string());
                }
            }
        }
    }
    out
}

/// A tool's own path filter (`[detekt] include` / `exclude`, and the paths of the files a
/// `[[detekt.sets]]` run takes): one copy for all the tool's rules.
#[derive(Default)]
struct ToolPaths {
    exclude: GlobSet,
    /// When not empty, a file must match one of these.
    within: GlobSet,
}

/// Which `Engine::tool_paths` a rule's origin uses; a custom rule has no tool's paths.
#[inline]
fn tool_slot(meta: &RuleMeta) -> Option<usize> {
    // A rule read from the project's rule sources is detekt's: detekt's paths (its own
    // `includes` / `excludes`, and the files a `[[detekt.sets]]` run takes) narrow it.
    if crate::rulesrc::run::is_source_meta(meta) {
        return Some(0);
    }
    match meta.origin {
        Origin::Detekt => Some(0),
        Origin::Lint => Some(1),
        Origin::Ktlint => Some(2),
        Origin::Custom => None,
        Origin::Greenlight => Some(3),
    }
}

/// What a rule's path scope is made of: its own excludes, its own includes (when not empty, a
/// file must match one), and the tool whose paths narrow it too.
struct Scope {
    exclude: GlobSet,
    include: GlobSet,
    tool: Option<usize>,
}

impl Engine {
    /// Per tool: whether the tool's own paths leave a file out.
    #[inline]
    fn tool_off(&self, rel: &[u8]) -> [bool; 4] {
        let mut off = [false; 4];
        for (o, t) in off.iter_mut().zip(&self.tool_paths) {
            *o = t.exclude.any(rel) || (!t.within.is_empty() && !t.within.any(rel));
        }
        off
    }

    /// Whether a file is in a scope (`tool_off` is the file's): no exclude matches, and an
    /// include (if any) and the tool's include (if any) do.
    #[inline]
    fn in_scope(&self, scope: &Scope, tool_off: &[bool; 4], rel: &[u8]) -> bool {
        !scope.tool.is_some_and(|t| tool_off[t]) && !scope.exclude.any(rel) && (scope.include.is_empty() || scope.include.any(rel))
    }

    /// Which of the first `out.len()` scopes a file is in.
    fn fill_scopes(&self, rel: &[u8], out: &mut [bool]) {
        let tool_off = self.tool_off(rel);
        for (o, scope) in out.iter_mut().zip(&self.scopes) {
            *o = self.in_scope(scope, &tool_off, rel);
        }
    }
}

/// Whether a directory is a resource folder: a directory directly inside a `res` directory.
/// A resource folder (`…/res/values-fr`), or a `res` directory itself (lint reports some
/// findings, such as IconMissingDensityFolder, at the `res` directory).
fn is_res_folder_for(rel: &str, model: Option<&crate::model::Model>) -> bool {
    if is_res_folder(rel) {
        return true;
    }
    if let Some((_, sd)) = model.and_then(|m| m.source_dir_for_file(rel)) {
        if sd.kind == "res" {
            let p = sd.path.trim_matches('/');
            return rel == p || rel.strip_prefix(p).and_then(|r| r.strip_prefix('/')).is_some_and(|rest| !rest.is_empty() && !rest.contains('/'));
        }
    }
    false
}

fn is_res_folder(rel: &str) -> bool {
    if rel == "res" || rel.ends_with("/res") {
        return res_dir_counts(&rel[..rel.len() - 3]);
    }
    let mut parts = rel.rsplit('/');
    let last = parts.next().unwrap_or("");
    parts.next() == Some("res") && res_dir_counts(&rel[..rel.len() - last.len() - 4])
}

/// Whether a directory named `res`, under `above` (its path up to and including the `/` before
/// it), is one lint reads resources from. A source set's `res` (or the root's, in the
/// command-line layout) is; one inside a source set's `assets` or Java `resources` is files the
/// app ships as they are, which lint never lists as resources.
fn res_dir_counts(above: &str) -> bool {
    !above.split('/').any(|seg| seg == "assets" || seg == "resources")
}

/// A Gradle version catalog lint reads: `gradle/*.versions.toml` at the root.
pub(crate) fn is_version_catalog(rel: &str) -> bool {
    rel.strip_prefix("gradle/").is_some_and(|name| name.ends_with(".versions.toml") && !name.contains('/'))
}

/// A file lint reads as text that is neither Kotlin nor XML: the build's `.properties` files at
/// the root, its version catalogs (`gradle/*.versions.toml`), and what may be a ProGuard file
/// (outside resource folders). The checks decide which of them lint actually analyses.
fn is_text_file(rel: &str, name: &str) -> bool {
    if matches!(rel, "local.properties" | "gradle.properties" | "gradle/wrapper/gradle-wrapper.properties") {
        return true;
    }
    if is_version_catalog(rel) {
        return true;
    }
    let proguard = name == "proguard.cfg" || name.ends_with(".pro") || name.ends_with(".txt") || name.ends_with(".cfg");
    proguard && rel.rsplit('/').nth(2) != Some("res")
}

fn classify_for(rel: &str, name: &str, model: Option<&crate::model::Model>) -> Option<FileKind> {
    if let Some((_, sd)) = model.and_then(|m| m.source_dir_for_file(rel)) {
        match sd.kind.as_str() {
            "manifest" => return Some(FileKind::Xml(XmlKind::Manifest)),
            "res" => {
                let p = sd.path.trim_matches('/');
                if let Some(rest) = rel.strip_prefix(p).and_then(|r| r.strip_prefix('/')) {
                    if let Some((dir, _file)) = rest.split_once('/').filter(|(_, f)| !f.contains('/')) {
                        if name.len() > 4 && name.as_bytes()[name.len() - 4..].eq_ignore_ascii_case(b".xml") {
                            return Some(FileKind::Xml(android::xml_kind_of(android::split_folder(dir).0)));
                        }
                        return Some(FileKind::Asset);
                    } else if name.len() >= 3 && (name.as_bytes()[name.len() - 3..].eq_ignore_ascii_case(b"pem") || name.as_bytes()[name.len() - 3..].eq_ignore_ascii_case(b"key")) {
                        return Some(FileKind::Blob);
                    }
                }
            }
            "assets" => {
                let p = sd.path.trim_matches('/');
                if let Some(rest) = rel.strip_prefix(p).and_then(|r| r.strip_prefix('/')) {
                    let depth = rest.matches('/').count() + 1;
                    let key = name.len() >= 3 && (name.as_bytes()[name.len() - 3..].eq_ignore_ascii_case(b"pem") || name.as_bytes()[name.len() - 3..].eq_ignore_ascii_case(b"key"));
                    if depth == 1 || key {
                        return Some(FileKind::Blob);
                    }
                }
            }
            _ => {}
        }
    }
    classify(rel, name)
}

fn classify(rel: &str, name: &str) -> Option<FileKind> {
    if name.ends_with(".kt") {
        return Some(FileKind::Kotlin);
    }
    if name.ends_with(".gradle.kts") {
        return Some(FileKind::Gradle);
    }
    if name.ends_with(".kts") {
        return Some(FileKind::Script);
    }
    if name == "AndroidManifest.xml" {
        return Some(FileKind::Xml(XmlKind::Manifest));
    }
    if name.ends_with(".java") {
        return Some(FileKind::Java);
    }
    if name == "build.gradle" || is_text_file(rel, name) {
        return Some(FileKind::Text);
    }
    classify_res(rel, name).or_else(|| blob_folder(rel, name).map(|_| FileKind::Blob))
}

/// Which folder `rel` is a file of, for the files lint's whole-file scanners read as bytes: a direct
/// child of an `assets` folder (`assets/tool`, `src/main/assets/tool`), or a file named `*pem` or
/// `*key` (as `PrivateKeyDetector` takes them) at any depth of an `assets` or `res` folder. The
/// folder is the one at the project root (lint's command-line layout) or in a source set
/// (`src/<set>/`). The answer says whether it is `assets` (else `res`) and how many path segments lie below it.
pub(crate) fn blob_folder(rel: &str, name: &str) -> Option<(bool, usize)> {
    let b = name.as_bytes();
    let key = b.len() >= 3 && (b[b.len() - 3..].eq_ignore_ascii_case(b"pem") || b[b.len() - 3..].eq_ignore_ascii_case(b"key"));
    if !key && !(rel.starts_with("assets/") || rel.contains("/assets/")) {
        return None;
    }
    let segs: Vec<&str> = rel.split('/').collect();
    for i in 0..segs.len() - 1 {
        let folder = segs[i];
        if (folder != "assets" && folder != "res") || !(i == 0 || (i >= 2 && segs[i - 2] == "src")) {
            continue;
        }
        let depth = segs.len() - 1 - i;
        let is_assets = folder == "assets";
        return if is_assets { (depth == 1 || key).then_some((true, depth)) } else { (key && depth != 2).then_some((false, depth)) };
    }
    None
}

fn classify_res(rel: &str, name: &str) -> Option<FileKind> {
    // res/<type>[-qualifiers]/<file>
    let mut parts = rel.rsplit('/');
    parts.next();
    let dir = parts.next()?;
    let res = parts.next()?;
    if res != "res" || !res_dir_counts(&rel[..rel.len() - name.len() - dir.len() - 5]) {
        return None;
    }
    // lint takes `.XML` as XML too (`SdkUtils.endsWithIgnoreCase`).
    if !(name.len() > 4 && name.as_bytes()[name.len() - 4..].eq_ignore_ascii_case(b".xml")) {
        // An image, a font, a raw file: a resource by its name alone. lint lists every file of
        // a resource folder, dot-files (`.DS_Store`) included.
        return Some(FileKind::Asset);
    }
    Some(FileKind::Xml(android::xml_kind_of(android::split_folder(dir).0)))
}

/// Cap total retained pass-1 source bytes across workers to avoid RSS/allocator spikes on
/// 10k–20k file repositories; files beyond this budget fall back to re-parsing in pass 2.
const MAX_RETAINED_SRC_BYTES: usize = 64 * 1024 * 1024;

/// A Kotlin file's lexed tokens and syntax tree retained from pass 1 for pass 2, avoiding
/// re-lexing and re-parsing in the semantic pass. Dropped as soon as pass 2 finishes.
pub(crate) struct ParsedKt {
    pub(crate) lexed: crate::kotlin::Lexed,
    pub(crate) tree: crate::kotlin::Tree,
}

struct Worker<'e> {
    engine: &'e Engine,
    buf: Vec<u8>,
    path: String,
    kt: KtWorkspace,
    xml: XmlDoc,
    sink: Sink,
    /// Which rules are on for the current file (per-rule `excludes` / `includes`).
    on: Vec<bool>,
    /// Which path scopes the current file is in.
    scope_on: Vec<bool>,
    /// Which lint checks run on the current file.
    check_on: Vec<bool>,
    ignore: Vec<u8>,
    findings: Vec<Finding>,
    stats: Stats,
    /// What each Kotlin file declares, for the second pass (kept only when a rule needs it).
    stubs: Vec<crate::sem::stub::FileStub>,
    /// Pass-1 parsed syntax trees retained for pass 2 (empty on syntactic-only runs).
    parsed: Vec<(u32, ParsedKt)>,
    sem_cache: crate::sem::Cache,
    /// What the lint checks of the second pass keep from file to file.
    lint_cache: crate::rules::lint::types::Cache,
    /// Per directory met, whether it holds a Gradle build script (`Engine::lint_sees`).
    projects: HashMap<String, bool>,
    /// The files lint's model does not have (`Engine::lint_sees`): no lint check sees them.
    hidden: Vec<u32>,
    /// Which ktlint rules each `.editorconfig` property set runs.
    kt_exec: crate::rules::ktlint::Execution,
    /// `Engine::time_rules`: per rule, nanoseconds in the second pass (else empty).
    rule_ns: Vec<u64>,
    /// Reusable buffer for active gap rules on the current file.
    active_gaps: Vec<u16>,
}

impl<'e> Worker<'e> {
    fn new(engine: &'e Engine) -> Worker<'e> {
        Worker {
            engine,
            buf: Vec::with_capacity(1 << 16),
            path: String::new(),
            kt: KtWorkspace::default(),
            xml: XmlDoc::default(),
            sink: Sink { enabled: engine.states.iter().map(|s| s.active).collect(), ..Sink::new() },
            on: vec![false; engine.metas.len()],
            scope_on: vec![false; engine.scopes.len()],
            check_on: vec![false; engine.registry.checks.len()],
            ignore: Vec::new(),
            findings: Vec::new(),
            stats: Stats::default(),
            stubs: Vec::new(),
            parsed: Vec::new(),
            sem_cache: crate::sem::Cache::default(),
            lint_cache: crate::rules::lint::types::Cache::default(),
            projects: HashMap::new(),
            hidden: Vec::new(),
            kt_exec: Default::default(),
            rule_ns: if engine.timing { vec![0; engine.metas.len()] } else { Vec::new() },
            active_gaps: Vec::with_capacity(engine.gap_rules.len()),
        }
    }

    fn check(&mut self, id: u32, file: &SourceFile, retained_bytes: &AtomicUsize) {
        match self.engine.slow_ms {
            None => self.check_file(id, file, retained_bytes),
            Some(limit) => {
                let t = std::time::Instant::now();
                self.check_file(id, file, retained_bytes);
                let ms = t.elapsed().as_millis();
                if ms >= limit {
                    eprintln!("greenlight: {ms} ms {} ({} bytes)", file.rel, self.buf.len());
                }
            }
        }
    }

    /// The second pass over one Kotlin file: reuse its retained pass-1 syntax tree (or parse it
    /// again if not retained) and run the rules that resolve names and types.
    fn sem_check(&mut self, id: u32, file: &SourceFile, world: &crate::sem::stub::World, retained: Option<&ParsedKt>) {
        let e = self.engine;
        let Some(fs) = world.file_stub(id) else { return };
        let (run_detekt_sem, run_lint_sem) = e.active_sem_passes();
        let has_cp = e.has_libraries();
        let rel = file.rel.as_bytes();
        e.fill_scopes(rel, &mut self.scope_on[..e.n_active_scopes]);
        let is_script = file.kind != FileKind::Kotlin;
        let detekt_types_ok = match e.cfg.detekt_type_resolution {
            DetektTypeResolution::Full => true,
            DetektTypeResolution::Auto => has_cp,
            DetektTypeResolution::Off => false,
        };
        let mut any = false;
        if run_detekt_sem {
            for &r in &e.sem_active {
                let st = &e.states[r as usize];
                let allowed = detekt_types_ok || (e.metas[r as usize].origin == Origin::Custom && !e.registry.kt[r as usize].requires_detekt_types());
                self.on[r as usize] = st.active && allowed && (!is_script || e.sem_scripts[r as usize]) && self.scope_on[e.rule_scope[r as usize] as usize];
                any |= self.on[r as usize];
            }
        }
        // The lint checks of this pass: on where one of their issues is, in files lint sees.
        let mut any_lint = false;
        if run_lint_sem && !e.lint_sem_active.is_empty() {
            // lint's checks only in the files lint's model has; greenlight's own in every file.
            let sees = e.lint_sees(&file.rel, &mut self.projects);
            for &ci in &e.lint_sem_active {
                if (!sees && !e.check_own[ci as usize]) || (!has_cp && !e.lint_sem_no_cp[ci as usize]) || (is_script && !e.lint_sem_scripts[ci as usize]) {
                    self.check_on[ci as usize] = false;
                    continue;
                }
                let base = e.issue_base[ci as usize] as usize;
                let check = &e.registry.checks[ci as usize];
                let project_check = e.check_project[ci as usize];
                let mut check_on = false;
                for i in base..base + check.issues().len() {
                    self.on[i] = e.states[i].active && self.scope_on[e.rule_scope[i] as usize];
                    check_on |= self.on[i] || (project_check && e.states[i].active);
                }
                if check_on && e.check_gated[ci as usize] {
                    check_on = e.gate_open(ci as usize, &self.on, |p| p.typed);
                }
                self.check_on[ci as usize] = check_on;
                any_lint |= check_on;
            }
        }
        if !any && !any_lint {
            return;
        }
        let src: &[u8] = &fs.src;
        let (lexed, tree) = match retained {
            Some(pk) => (&pk.lexed, &pk.tree),
            None => {
                let t0 = std::time::Instant::now();
                if is_script {
                    self.kt.parse_script(src);
                } else {
                    self.kt.parse(src);
                }
                self.stats.sem_parse_us += t0.elapsed().as_micros() as u64;
                (&self.kt.lexed, &self.kt.tree)
            }
        };
        self.stats.sem_files += 1;
        let t1 = std::time::Instant::now();
        let kf = KtFile::with_root(&file.rel, src, lexed, tree, &e.root_str, is_script);
        self.sink.clear_raw();
        self.sink.psi_view = None;
        let first_fact = self.sink.facts.facts.len();
        {
            let mut cx = crate::sem::Sem::new(&kf, world, fs, &mut self.sem_cache);
            // `Engine::time_rules`: each rule's share, at a clock read per call.
            let timing = e.timing;
            let rule_ns = &mut self.rule_ns;
            let mut timed = |rule: usize, t: Option<std::time::Instant>| {
                if let Some(t) = t {
                    rule_ns[rule] += t.elapsed().as_nanos() as u64;
                }
            };
            if any {
                for &r in &e.sem_file_rules {
                    if self.on[r as usize] {
                        self.sink.rule = r;
                        let t = timing.then(std::time::Instant::now);
                        e.registry.kt[r as usize].sem_file(&mut cx, &mut self.sink);
                        timed(r as usize, t);
                    }
                }
            }
            let kinds = &tree.kind;
            // `GREENLIGHT_SEM_STRESS=1`: ask for the type of every call and qualified expression
            // and the signature of every lambda, as many type rules together would. A measure of
            // what the resolver costs and knows, not a mode of use.
            if sem_stress() {
                for n in 0..kinds.len() {
                    match kinds[n] {
                        K::Call | K::DotQualified | K::SafeQualified => {
                            cx.type_of(n as u32);
                        }
                        K::Lambda => {
                            cx.lambda_sig(n as u32);
                        }
                        _ => {}
                    }
                }
            }
            if any {
                for (n, &kind) in kinds.iter().enumerate() {
                    for &r in e.sem_dispatch.get(kind as usize) {
                        if self.on[r as usize] {
                            self.sink.rule = r;
                            let t = timing.then(std::time::Instant::now);
                            e.registry.kt[r as usize].sem_node(&mut cx, n as u32, &mut self.sink);
                            timed(r as usize, t);
                        }
                    }
                }
            }
            if any_lint {
                let mut lx = crate::rules::lint::types::Typed::new(&mut cx, &e.lint_types, &e.cfg, &mut self.lint_cache);
                for &ci in &e.lint_sem_file {
                    if self.check_on[ci as usize] {
                        enter(&mut self.sink, e, ci);
                        let t = timing.then(std::time::Instant::now);
                        e.registry.checks[ci as usize].sem_file(&mut lx, &mut self.sink);
                        timed(e.issue_base[ci as usize] as usize, t);
                    }
                }
                for (n, &kind) in kinds.iter().enumerate() {
                    for &ci in e.lint_sem_dispatch.get(kind as usize) {
                        if self.check_on[ci as usize] {
                            enter(&mut self.sink, e, ci);
                            let t = timing.then(std::time::Instant::now);
                            e.registry.checks[ci as usize].sem_node(&mut lx, n as u32, &mut self.sink);
                            timed(e.issue_base[ci as usize] as usize, t);
                        }
                    }
                }
            }
            cx.recycle();
        }
        self.stats.sem_rules_us += t1.elapsed().as_micros() as u64;
        let has_facts = self.sink.facts.facts.len() > first_fact;
        if self.sink.raw.is_empty() && !has_facts {
            return;
        }
        let suppressions = may_suppress(src);
        let comments = any_lint && has_noinspection(src);
        for (ri, raw) in self.sink.raw.drain(..).enumerate() {
            let meta = e.metas[raw.rule as usize];
            let st = &e.states[raw.rule as usize];
            // A lint check reports any of its issues: one that is off for this file says nothing.
            if any_lint && !self.on[raw.rule as usize] {
                continue;
            }
            if raw.node != u32::MAX && (suppressions || !st.ignore_annotated.is_empty() || !st.ignore_function.is_empty()) && kt_suppressed(&kf, raw.node, meta, st, suppressions) {
                continue;
            }
            if raw.node != u32::MAX && comments && meta.origin == Origin::Lint && kt_comment_suppressed(&kf, raw.node, meta) {
                continue;
            }
            let (line, col) = match raw.line {
                0 => lexed.line_col(src, raw.off),
                FILE_LEVEL => (0, 0),
                l => (l, raw.col),
            };
            let anchor = if line == 0 { 0 } else { anchor_hash(src, &lexed.line_starts, line) };
            if !self.sink.fixes.is_empty() && meta.origin == Origin::Greenlight {
                if let Some(edits) = fix_edits(src, lexed, &self.sink.fixes, ri as u32) {
                    e.own_fixes.lock().unwrap_or_else(|p| p.into_inner()).push(FixEntry { file: id, line, col, rule: raw.rule, edits });
                }
            }
            self.findings.push(Finding { rule: raw.rule, file: id, line, col, msg: raw.msg, anchor, severity: raw.severity, node: raw.node, sig: raw.sig, alt: raw.alt });
        }
        if has_facts {
            for i in first_fact..self.sink.facts.facts.len() {
                let (off, node) = {
                    let f = &self.sink.facts.facts[i];
                    (f.off, f.node)
                };
                let (line, col) = lexed.line_col(src, off);
                let anchor = anchor_hash(src, &lexed.line_starts, line);
                let mut ignore = Str::default();
                if (suppressions || comments) && node != u32::MAX {
                    self.ignore.clear();
                    if suppressions {
                        kt_suppress_ids(&kf, node, &mut self.ignore);
                    }
                    if comments {
                        kt_comment_directives(&kf, node, &mut self.ignore);
                    }
                    if !self.ignore.is_empty() {
                        ignore = self.sink.facts.put(&self.ignore);
                    }
                }
                let f = &mut self.sink.facts.facts[i];
                f.file = id;
                f.line = line;
                f.col = col;
                f.anchor = anchor;
                f.ignore = ignore;
            }
        }
    }

    fn check_file(&mut self, id: u32, file: &SourceFile, retained_bytes: &AtomicUsize) {
        let e = self.engine;
        let hidden = !e.lint_sees(&file.rel, &mut self.projects);
        if hidden {
            self.hidden.push(id);
        }
        // What lint does not see leaves no facts for its project checks either.
        let collect = !e.project_checks.is_empty() && !hidden;
        // The build scripts' facts (the plugins each module applies) are also what keeps lint's
        // findings to Android modules (`run_one`), whether or not a project check is on: they are
        // collected whenever a lint rule is (`gradle` is set only then too).
        let collect_gradle = !hidden && (collect || e.lint_on);
        if file.kind == FileKind::Gradle && !e.wanted(&file.rel) {
            if !collect_gradle {
                return;
            }
            self.path.clear();
            self.path.push_str(&e.cfg.root.to_string_lossy());
            self.path.push('/');
            self.path.push_str(&file.rel);
            if !read_file(&self.path, &mut self.buf) {
                return;
            }
            normalize_line_ends(&mut self.buf);
            self.kt.parse_script(&self.buf);
            let kf = KtFile::with_root(&file.rel, &self.buf, &self.kt.lexed, &self.kt.tree, &e.root_str, self.kt.script);
            let first_fact = self.sink.facts.facts.len();
            android::collect_gradle(&kf, &mut self.sink);
            for i in first_fact..self.sink.facts.facts.len() {
                let off = self.sink.facts.facts[i].off;
                let (line, col) = self.kt.lexed.line_col(&self.buf, off);
                let anchor = anchor_hash(&self.buf, &self.kt.lexed.line_starts, line);
                let f = &mut self.sink.facts.facts[i];
                f.file = id;
                f.line = line;
                f.col = col;
                f.anchor = anchor;
            }
            return;
        }
        match file.kind {
            FileKind::Dir | FileKind::Text | FileKind::Blob => return,
            FileKind::Asset => {
                if collect {
                    let mut parts = file.rel.rsplit('/');
                    let name = parts.next().unwrap_or("");
                    let (ty, config) = android::split_folder(parts.next().unwrap_or(""));
                    let res_name = android::resource_name(name);
                    let first = self.sink.facts.facts.len();
                    self.sink.fact_as(crate::rules::CORE, crate::project::core::RES_DEF, u32::MAX, 0, ty.as_bytes(), res_name.as_bytes(), config.as_bytes(), crate::project::res_flags::FILE);
                    // A file resource is the file as a whole: no line, no column (what lint's
                    // `Location.create(file)` reports).
                    for f in &mut self.sink.facts.facts[first..] {
                        f.file = id;
                        f.line = 0;
                        f.col = 0;
                    }
                }
                return;
            }
            FileKind::Java => {
                if collect {
                    self.path.clear();
                    self.path.push_str(&e.cfg.root.to_string_lossy());
                    self.path.push('/');
                    self.path.push_str(&file.rel);
                    let package = if read_file(&self.path, &mut self.buf) { java_package(&self.buf).to_vec() } else { Vec::new() };
                    let name = file.rel.rsplit('/').next().unwrap_or("");
                    let stem = name.strip_suffix(".java").unwrap_or(name);
                    let first = self.sink.facts.facts.len();
                    self.sink.fact_as(crate::rules::CORE, crate::project::core::JAVA_FILE, u32::MAX, 0, &package, stem.as_bytes(), b"", 0);
                    for f in &mut self.sink.facts.facts[first..] {
                        f.file = id;
                        f.line = 0;
                        f.col = 0;
                    }
                }
                return;
            }
            _ => {}
        }
        self.path.clear();
        self.path.push_str(&e.cfg.root.to_string_lossy());
        self.path.push('/');
        self.path.push_str(&file.rel);
        if !read_file(&self.path, &mut self.buf) {
            return;
        }
        self.check_file_bytes_inner(id, file, retained_bytes, hidden, collect, collect_gradle);
    }

    fn check_file_bytes(&mut self, id: u32, file: &SourceFile, retained_bytes: &AtomicUsize) {
        let e = self.engine;
        let hidden = !e.lint_sees(&file.rel, &mut self.projects);
        if hidden {
            self.hidden.push(id);
        }
        let collect = !e.project_checks.is_empty() && !hidden;
        let collect_gradle = !hidden && (collect || e.lint_on);
        self.check_file_bytes_inner(id, file, retained_bytes, hidden, collect, collect_gradle);
    }

    fn check_file_bytes_inner(&mut self, id: u32, file: &SourceFile, retained_bytes: &AtomicUsize, hidden: bool, collect: bool, collect_gradle: bool) {
        let e = self.engine;
        self.stats.bytes += self.buf.len() as u64;
        let rel = file.rel.as_bytes();
        e.fill_scopes(rel, &mut self.scope_on[..e.n_active_scopes]);
        for (i, st) in e.states.iter().enumerate() {
            self.on[i] = st.active && self.scope_on[e.rule_scope[i] as usize];
        }
        for (ci, check) in e.registry.checks.iter().enumerate() {
            // A project check sees every file: what it reports is decided when it reports.
            self.check_on[ci] = e.check_active[ci] && {
                let base = e.issue_base[ci] as usize;
                e.check_project[ci] || self.on[base..base + check.issues().len()].iter().any(|&b| b)
            } && !(hidden && check.issues().iter().any(|m| m.origin == Origin::Lint));
        }
        // A file a targeted run does not report on: what its rules would find there is dropped,
        // so only what other files' findings depend on is worked out (its declarations, below,
        // and the project checks' facts). Which rules are on still decides whether the second
        // pass wants its syntax tree.
        let quiet = !e.reports(&file.rel);
        self.sink.clear_raw();
        self.sink.psi_view = None;
        let first_fact = self.sink.facts.facts.len();
        let kt_count = e.registry.kt.len();
        match file.kind {
            FileKind::Kotlin | FileKind::Script | FileKind::Gradle => {
                // The Kotlin compiler reads a file with its line ends normalised to `\n` (PSI text
                // has no `\r`); every position detekt or lint gives is in that text.
                normalize_line_ends(&mut self.buf);
                if file.kind == FileKind::Kotlin {
                    self.kt.parse(&self.buf);
                } else {
                    self.kt.parse_script(&self.buf);
                }
                self.stats.lines += self.kt.lexed.line_count() as u64;
                if self.kt.syntax_errors > 0 && file.kind != FileKind::Gradle {
                    self.stats.syntax_errors += self.kt.syntax_errors;
                    self.stats.files_with_syntax_errors += 1;
                }
                if !e.ktlint_rules.is_empty() && !quiet {
                    // ktlint's rules run as the file's `.editorconfig` says.
                    let props = e.editorconfigs.props_for(Path::new(&self.path));
                    self.kt_exec.apply(&props, &e.ktlint_rules, &e.metas, &mut self.on);
                    let kf = KtFile::with_root(&file.rel, &self.buf, &self.kt.lexed, &self.kt.tree, &e.root_str, self.kt.script);
                    if self.kt.syntax_errors > 0 || crate::rules::ktlint::compiler_rejects(&kf) {
                        // ktlint reports nothing on a file the compiler cannot parse.
                        for &r in &e.ktlint_rules {
                            self.on[r as usize] = false;
                        }
                    }
                    for &r in &e.ktlint_rules {
                        self.sink.enabled[r as usize] = self.on[r as usize];
                    }
                    self.sink.ktlint = Some(props);
                }
                let kf = KtFile::with_root(&file.rel, &self.buf, &self.kt.lexed, &self.kt.tree, &e.root_str, self.kt.script);
                let kinds = &self.kt.tree.kind;
                match file.kind {
                    FileKind::Kotlin => self.stats.kotlin_files += 1,
                    FileKind::Script => self.stats.kotlin_files += 1,
                    _ => self.stats.gradle_files += 1,
                }
                // A file a `[[detekt.sets]]` run checks is not in the main run's world.
                let (run_detekt_sem, run_lint_sem) = e.active_sem_passes();
                let mut retain_for_sem = false;
                let is_script = file.kind != FileKind::Kotlin;
                if (run_detekt_sem || run_lint_sem) && (!is_script || e.any_sem_scripts) && !e.in_detekt_set(&file.rel) {
                    let t = std::time::Instant::now();
                    let mut stub = crate::sem::stub::extract(&kf, id);
                    stub.src = self.buf.clone();
                    self.stubs.push(stub);
                    self.stats.sem_stub_us += t.elapsed().as_micros() as u64;
                    let has_cp = e.has_libraries();
                    let detekt_sem = run_detekt_sem && e.sem_active.iter().any(|&r| self.on[r as usize] && (!is_script || e.sem_scripts[r as usize]));
                    let lint_sem = run_lint_sem
                        && e.lint_sem_active.iter().any(|&ci| {
                            (!hidden || e.check_own[ci as usize])
                                && self.check_on[ci as usize]
                                && (has_cp || e.lint_sem_no_cp[ci as usize])
                                && (!is_script || e.lint_sem_scripts[ci as usize])
                                && (!e.check_gated[ci as usize] || e.gate_open(ci as usize, &self.on, |p| p.typed))
                        });
                    retain_for_sem = detekt_sem || lint_sem;
                }
                if quiet {
                    self.on.iter_mut().for_each(|b| *b = false);
                    for ci in 0..self.check_on.len() {
                        self.check_on[ci] = self.check_on[ci] && e.check_project[ci];
                    }
                }
                if !e.detekt_types_only.is_empty() && !e.has_libraries() {
                    for &r in &e.detekt_types_only {
                        self.on[r as usize] = false;
                    }
                }
                // A build script is entered by the Kotlin pass and the dependency callbacks alike
                // (each hook of a gated check then hands over only what serves a rule on).
                for &ci in &e.gated {
                    let ci = ci as usize;
                    self.check_on[ci] = self.check_on[ci] && e.gate_open(ci, &self.on, |p| p.kotlin || (p.gradle || p.gradle_calls) && file.kind == FileKind::Gradle);
                }
                // detekt analyses every Kotlin file, scripts (`*.kts`, Gradle's included) too.
                for &r in &e.kt_active {
                    if self.on[r as usize] {
                        self.sink.rule = r;
                        e.registry.kt[r as usize].file(&kf, &mut self.sink);
                    }
                }
                // lint's Kotlin source checks see the sources of a source set, not scripts;
                // custom `Origin::Ktlint` and `Origin::Custom` plugin checks see scripts too.
                let lint_kt = file.kind == FileKind::Kotlin;
                if lint_kt {
                    for &ci in &e.kt_file_checks {
                        if self.check_on[ci as usize] {
                            enter(&mut self.sink, e, ci);
                            e.registry.checks[ci as usize].kt_file(&kf, &mut self.sink);
                        }
                    }
                    if collect {
                        android::collect_kt(&kf, &mut self.sink);
                    }
                } else {
                    for &ci in &e.kt_file_checks {
                        if e.kt_file_checks_scripts[ci as usize] && self.check_on[ci as usize] {
                            enter(&mut self.sink, e, ci);
                            e.registry.checks[ci as usize].kt_file(&kf, &mut self.sink);
                        }
                    }
                    if file.kind == FileKind::Gradle && collect_gradle {
                        android::collect_gradle(&kf, &mut self.sink);
                    }
                }
                let gradle = file.kind == FileKind::Gradle && e.any_gradle;
                // The dependency declarations and calls go only to a script of a module lint analyses, as
                // far as greenlight can tell (asked once, and only when a check taking them is on).
                if gradle && e.gradle_deps.iter().any(|&ci| self.check_on[ci as usize]) && !crate::rules::lint::gradle::lint_analyses(&kf, e.cfg.model.as_deref()) {
                    for &ci in &e.gradle_deps {
                        self.check_on[ci as usize] = false;
                    }
                }
                for (n, &kind) in kinds.iter().enumerate() {
                    let mut wanted = e.dispatch.get(kind as usize);
                    if kind == K::Call && lint_kt && !e.named_calls.is_empty() {
                        if let Some(bucket) = crate::rules::psi::callee_name(&kf, n as u32).and_then(|name| e.named_calls.get(name)) {
                            wanted = bucket;
                        }
                    }
                    for &slot in wanted {
                        let slot = slot as usize;
                        if slot < kt_count {
                            if self.on[slot] {
                                self.sink.rule = slot as u16;
                                e.registry.kt[slot].node(&kf, n as u32, &mut self.sink);
                            }
                        } else if lint_kt && self.check_on[slot - kt_count] {
                            let ci = (slot - kt_count) as u16;
                            enter(&mut self.sink, e, ci);
                            e.registry.checks[ci as usize].node(&kf, n as u32, &mut self.sink);
                        }
                    }
                }
                if gradle {
                    for (n, &kind) in kinds.iter().enumerate() {
                        for &ci in e.gradle_dispatch.get(kind as usize) {
                            if self.check_on[ci as usize] {
                                enter(&mut self.sink, e, ci);
                                e.registry.checks[ci as usize].gradle_node(&kf, n as u32, &mut self.sink);
                            }
                        }
                    }
                }
                if e.any_tok_rule {
                    let toks = &self.kt.lexed.toks;
                    self.active_gaps.clear();
                    for &r in &e.gap_rules {
                        if self.on[r as usize] {
                            self.active_gaps.push(r);
                        }
                    }
                    if !self.active_gaps.is_empty() {
                        let bom = if kf.src.starts_with(&[0xEF, 0xBB, 0xBF]) { 3u32 } else { 0u32 };
                        let mut prev_end = bom;
                        for (t, tok) in toks.iter().enumerate() {
                            if prev_end < tok.start {
                                for &r in &self.active_gaps {
                                    self.sink.rule = r;
                                    e.registry.kt[r as usize].gap(&kf, t as u32, prev_end, tok.start, &mut self.sink);
                                }
                            }
                            prev_end = tok.end;
                            let dis = e.tok_dispatch.get(tok.kind as usize);
                            for &r in dis {
                                if self.on[r as usize] {
                                    self.sink.rule = r;
                                    e.registry.kt[r as usize].token(&kf, t as u32, &mut self.sink);
                                }
                            }
                        }
                    } else {
                        for (t, tok) in toks.iter().enumerate() {
                            let dis = e.tok_dispatch.get(tok.kind as usize);
                            for &r in dis {
                                if self.on[r as usize] {
                                    self.sink.rule = r;
                                    e.registry.kt[r as usize].token(&kf, t as u32, &mut self.sink);
                                }
                            }
                        }
                    }
                }
                let has_raw = !self.sink.raw.is_empty();
                let has_facts = self.sink.facts.facts.len() > first_fact;
                if has_raw || has_facts {
                    let suppressions = may_suppress(&self.buf);
                    let comments = has_noinspection(&self.buf);
                    let mut ktlint_sup: Option<crate::rules::ktlint::Suppressions> = None;
                    // ktlint also suppresses between formatter tags, when `.editorconfig` enables them.
                    let kprops = self.sink.ktlint.as_deref();
                    let ktlint_may_suppress = suppressions || crate::rules::ktlint::formatter_tags(kprops).is_some();
                    let first_finding = self.findings.len();
                    let mut any_ktlint = false;
                    for (ri, raw) in self.sink.raw.drain(..).enumerate() {
                        if !self.on[raw.rule as usize] {
                            continue;
                        }
                        let meta = e.metas[raw.rule as usize];
                        let st = &e.states[raw.rule as usize];
                        if meta.origin == Origin::Ktlint {
                            // ktlint suppresses by offset (`SuppressionLocator`).
                            any_ktlint = true;
                            if ktlint_may_suppress && ktlint_sup.get_or_insert_with(|| crate::rules::ktlint::Suppressions::of(&kf, kprops)).suppressed(raw.off, meta.id) {
                                continue;
                            }
                        } else if raw.node != u32::MAX
                            && (suppressions || !st.ignore_annotated.is_empty() || !st.ignore_function.is_empty())
                            && kt_suppressed(&kf, raw.node, meta, st, suppressions)
                        {
                            continue;
                        }
                        if raw.node != u32::MAX && comments && meta.origin == Origin::Lint && kt_comment_suppressed(&kf, raw.node, meta) {
                            continue;
                        }
                        let (line, col) = match raw.line {
                            0 => self.kt.lexed.line_col(&self.buf, raw.off),
                            FILE_LEVEL => (0, 0),
                            l => (l, raw.col),
                        };
                        let anchor = if line == 0 { 0 } else { anchor_hash(&self.buf, &self.kt.lexed.line_starts, line) };
                        if !self.sink.fixes.is_empty() && meta.origin == Origin::Greenlight {
                            if let Some(edits) = fix_edits(&self.buf, &self.kt.lexed, &self.sink.fixes, ri as u32) {
                                e.own_fixes.lock().unwrap_or_else(|p| p.into_inner()).push(FixEntry { file: id, line, col, rule: raw.rule, edits });
                            }
                        }
                        self.findings.push(Finding { rule: raw.rule, file: id, line, col, msg: raw.msg, anchor, severity: raw.severity, node: raw.node, sig: raw.sig, alt: raw.alt });
                    }
                    if any_ktlint {
                        // ktlint collects a file's errors in a set: the same error twice is one.
                        let mut seen = std::collections::HashSet::new();
                        let mut i = first_finding;
                        while i < self.findings.len() {
                            let f = &self.findings[i];
                            if e.metas[f.rule as usize].origin == Origin::Ktlint && !seen.insert((f.rule, f.line, f.col, f.msg.clone())) {
                                self.findings.remove(i);
                            } else {
                                i += 1;
                            }
                        }
                    }
                    for i in first_fact..self.sink.facts.facts.len() {
                        let (off, node) = {
                            let f = &self.sink.facts.facts[i];
                            (f.off, f.node)
                        };
                        let (line, col) = self.kt.lexed.line_col(&self.buf, off);
                        let anchor = anchor_hash(&self.buf, &self.kt.lexed.line_starts, line);
                        let mut ignore = Str::default();
                        if (suppressions || comments) && node != u32::MAX {
                            self.ignore.clear();
                            if suppressions {
                                kt_suppress_ids(&kf, node, &mut self.ignore);
                            }
                            if comments {
                                kt_comment_directives(&kf, node, &mut self.ignore);
                            }
                            if !self.ignore.is_empty() {
                                ignore = self.sink.facts.put(&self.ignore);
                            }
                        }
                        let f = &mut self.sink.facts.facts[i];
                        f.file = id;
                        f.line = line;
                        f.col = col;
                        f.anchor = anchor;
                        f.ignore = ignore;
                    }
                }
                if retain_for_sem && retained_bytes.fetch_add(self.buf.len(), Ordering::Relaxed) < MAX_RETAINED_SRC_BYTES {
                    self.parsed.push((id, ParsedKt { lexed: std::mem::take(&mut self.kt.lexed), tree: std::mem::take(&mut self.kt.tree) }));
                }
            }
            FileKind::Xml(kind) => {
                self.stats.xml_files += 1;
                // Decoded as lint reads it (byte order mark, declared encoding), then parsed.
                self.xml.parse_file(&mut self.buf);
                self.stats.lines += self.xml.line_starts.len() as u64;
                let xf = XmlFile { path: &file.rel, src: &self.buf, doc: &self.xml, kind };
                let bit = 1u32 << kind as u32;
                for ci in 0..self.check_on.len() {
                    self.check_on[ci] = self.check_on[ci] && e.xml_mask[ci] & bit != 0 && (!quiet || e.check_project[ci]);
                }
                if quiet {
                    self.on.iter_mut().for_each(|b| *b = false);
                }
                // A check asking for `Other` gets interpolators (`xml_mask`).
                let served = if kind == XmlKind::Interpolator { bit | 1 << XmlKind::Other as u32 } else { bit };
                for &ci in &e.gated {
                    let ci = ci as usize;
                    self.check_on[ci] = self.check_on[ci] && e.gate_open(ci, &self.on, |p| p.xml & served != 0);
                }
                // lint's parser rejects a file that is not well-formed, and lint's XML checks see
                // nothing in it: no element, no resource. Only checks that read the raw text
                // (lint's whole-file scanners) still run.
                let malformed = self.xml.errors > 0;
                for &ci in &e.xml_file_checks {
                    let check = &e.registry.checks[ci as usize];
                    if self.check_on[ci as usize] && (!malformed || check.reads_raw_text()) {
                        enter(&mut self.sink, e, ci);
                        check.xml_file(&xf, &mut self.sink);
                    }
                }
                if collect && !malformed {
                    android::collect_xml(&xf, &mut self.sink);
                }
                let any_elem = !(e.elem_map.is_empty() && e.elem_all.is_empty());
                let any_attr = !(e.attr_map.is_empty() && e.attr_all.is_empty());
                if (any_elem || any_attr) && !malformed {
                    for el in xf.elems() {
                        if any_elem {
                            for &ci in &e.elem_all {
                                if self.check_on[ci as usize] {
                                    enter(&mut self.sink, e, ci);
                                    e.registry.checks[ci as usize].element(&xf, el, &mut self.sink);
                                }
                            }
                            // lint matches an element by its local name: `<x:receiver>` is a receiver.
                            let tag = xf.name(el);
                            let local = tag.iter().position(|&b| b == b':').map_or(tag, |i| &tag[i + 1..]);
                            if let Some(list) = e.elem_map.get(&name_hash(local)) {
                                for &ci in list {
                                    if self.check_on[ci as usize] {
                                        enter(&mut self.sink, e, ci);
                                        e.registry.checks[ci as usize].element(&xf, el, &mut self.sink);
                                    }
                                }
                            }
                        }
                        if any_attr {
                            for a in xf.attrs(el) {
                                for &ci in &e.attr_all {
                                    if self.check_on[ci as usize] {
                                        enter(&mut self.sink, e, ci);
                                        e.registry.checks[ci as usize].attribute(&xf, el, a, &mut self.sink);
                                    }
                                }
                                if let Some(list) = e.attr_map.get(&name_hash(xf.local(a))) {
                                    for &ci in list {
                                        if self.check_on[ci as usize] {
                                            enter(&mut self.sink, e, ci);
                                            e.registry.checks[ci as usize].attribute(&xf, el, a, &mut self.sink);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                for raw in self.sink.raw.drain(..) {
                    if !self.on[raw.rule as usize] {
                        continue;
                    }
                    let meta = e.metas[raw.rule as usize];
                    if raw.node != u32::MAX && xml_suppressed(&xf, raw.node, meta) {
                        continue;
                    }
                    let (line, col) = match raw.line {
                        0 => self.xml.line_col(&self.buf, raw.off),
                        FILE_LEVEL => (0, 0),
                        l => (l, raw.col),
                    };
                    let anchor = match raw.line {
                        0 => anchor_hash(&self.buf, &self.xml.line_starts, self.xml.line_of(raw.off)),
                        FILE_LEVEL => 0,
                        l => anchor_hash(&self.buf, &self.xml.line_starts, l.min(self.xml.line_starts.len() as u32)),
                    };
                    self.findings.push(Finding { rule: raw.rule, file: id, line, col, msg: raw.msg, anchor, severity: raw.severity, node: raw.node, sig: raw.sig, alt: raw.alt });
                }
                for i in first_fact..self.sink.facts.facts.len() {
                    let (off, node) = {
                        let f = &self.sink.facts.facts[i];
                        (f.off, f.node)
                    };
                    let (line, col) = self.xml.line_col(&self.buf, off);
                    let anchor = anchor_hash(&self.buf, &self.xml.line_starts, self.xml.line_of(off));
                    let mut ignore = Str::default();
                    if node != u32::MAX {
                        self.ignore.clear();
                        xml_ignore_ids(&xf, node, &mut self.ignore);
                        if !self.ignore.is_empty() {
                            ignore = self.sink.facts.put(&self.ignore);
                        }
                    }
                    let f = &mut self.sink.facts.facts[i];
                    f.file = id;
                    f.line = line;
                    f.col = col;
                    f.anchor = anchor;
                    f.ignore = ignore;
                }
            }
            FileKind::Asset | FileKind::Dir | FileKind::Java | FileKind::Text | FileKind::Blob => {}
        }
    }
}

/// `\r\n` and a lone `\r` become `\n`, in place, as the Kotlin compiler reads a file (only when the
/// file has a `\r` at all: one fast scan otherwise, no allocation either way).
pub fn normalize_line_ends(buf: &mut Vec<u8>) {
    let Some(first) = buf.iter().position(|&b| b == b'\r') else { return };
    let mut w = first;
    let mut r = first;
    let n = buf.len();
    while r < n {
        let b = buf[r];
        if b == b'\r' {
            buf[w] = b'\n';
            w += 1;
            r += if r + 1 < n && buf[r + 1] == b'\n' { 2 } else { 1 };
        } else {
            buf[w] = b;
            w += 1;
            r += 1;
        }
    }
    buf.truncate(w);
}

/// Read a whole file into a reused buffer with as few system calls as the file allows: open,
/// one read for a file smaller than the buffer, close. (`read_to_end` asks for the size and the
/// position first and reads once more to see the end: twice the calls, and on a large project
/// the calls are most of the time.)
fn read_file(path: &str, buf: &mut Vec<u8>) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    buf.clear();
    if buf.capacity() < (1 << 16) {
        buf.reserve(1 << 16);
    }
    loop {
        let len = buf.len();
        let cap = buf.capacity();
        // SAFETY: the bytes up to `cap` are allocated; `read` writes at most `cap - len` of them
        // and the length is set to exactly what it wrote.
        let spare = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr().add(len), cap - len) };
        match f.read(spare) {
            Ok(n) => {
                unsafe { buf.set_len(len + n) };
                // A regular file gives fewer bytes than asked only at its end.
                if n < cap - len {
                    return true;
                }
                buf.reserve(cap);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return false,
        }
    }
}

/// The package a Java source file declares (`package a.b;`), skipping comments before it; empty
/// for the default package.
fn java_package(src: &[u8]) -> &[u8] {
    let mut i = 0;
    let n = src.len();
    while i < n {
        match src[i] {
            b' ' | b'\t' | b'\r' | b'\n' | 0xEF | 0xBB | 0xBF => i += 1,
            b'/' if i + 1 < n && src[i + 1] == b'/' => {
                while i < n && src[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < n && src[i + 1] == b'*' => {
                i += 2;
                while i + 1 < n && !(src[i] == b'*' && src[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
            }
            b'@' => {
                // A package annotation (package-info.java): skip the annotation's name and arguments.
                i += 1;
                while i < n && (src[i].is_ascii_alphanumeric() || src[i] == b'_' || src[i] == b'.') {
                    i += 1;
                }
                if i < n && src[i] == b'(' {
                    let mut depth = 0;
                    while i < n {
                        if src[i] == b'(' {
                            depth += 1;
                        } else if src[i] == b')' {
                            depth -= 1;
                            if depth == 0 {
                                i += 1;
                                break;
                            }
                        }
                        i += 1;
                    }
                }
            }
            _ => {
                if src[i..].starts_with(b"package") && src.get(i + 7).is_some_and(|b| b.is_ascii_whitespace()) {
                    let start = i + 7;
                    let end = src[start..].iter().position(|&b| b == b';').map_or(n, |p| start + p);
                    let name = &src[start..end];
                    let a = name.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(name.len());
                    let z = name.iter().rposition(|b| !b.is_ascii_whitespace()).map_or(a, |p| p + 1);
                    return &name[a..z];
                }
                return b"";
            }
        }
    }
    b""
}

/// Point the sink at a lint check: its issues, and its facts.
#[inline]
fn enter(sink: &mut Sink, e: &Engine, ci: u16) {
    sink.issues = e.registry.checks[ci as usize].issues();
    sink.base = e.issue_base[ci as usize];
    sink.owner = ci;
}

/// FNV-1a over a line's bytes, skipping whitespace.
fn anchor_hash(src: &[u8], line_starts: &[u32], line: u32) -> u32 {
    let start = line_starts[(line - 1) as usize] as usize;
    let end = line_starts.get(line as usize).map(|&e| e as usize).unwrap_or(src.len());
    crate::baseline::hash_line(&src[start..end])
}

/// Whether a Kotlin file mentions suppression at all; most don't, and then no finding needs its
/// ancestors searched for `@Suppress`.
fn may_suppress(src: &[u8]) -> bool {
    // "Suppress" covers @Suppress, @SuppressWarnings and @SuppressLint.
    crate::classpath::contains(src, b"Suppress")
}

/// The annotation entries that apply at a node: those of each declaration or annotated expression
/// around it, and the file's. Calls `each` with every one; stops when it returns true.
fn annotations_around(f: &KtFile, node: u32, mut each: impl FnMut(u32, u32) -> bool) -> bool {
    let tree = f.tree;
    let mut n = node;
    loop {
        let k = tree.k(n);
        // Annotations sit in a declaration's modifier list, or wrap an expression.
        let annotated = match k {
            K::Annotated | K::File => Some(n),
            _ => tree.child(n, K::ModifierList),
        };
        if let Some(holder) = annotated {
            let range = if k == K::File {
                match tree.child(n, K::FileAnnotationList) {
                    Some(l) => tree.descendants(l),
                    None => 0..0,
                }
            } else if k == K::Annotated {
                // Only the annotations themselves, not the expression they are on.
                let first_non_annotation =
                    tree.children(n).find(|&c| !matches!(tree.k(c), K::AnnotationEntry | K::Annotation)).unwrap_or(tree.end[n as usize]);
                n + 1..first_non_annotation
            } else {
                tree.descendants(holder)
            };
            for a in range {
                if tree.k(a) == K::AnnotationEntry && each(a, n) {
                    return true;
                }
            }
        }
        match tree.parent_of(n) {
            Some(p) => n = p,
            None => return false,
        }
    }
}

/// Whether an annotation entry is one that suppresses findings of a rule of this origin. detekt
/// takes the annotation's type as written, `Suppress` or `SuppressWarnings` (not `kotlin.Suppress`,
/// not `SuppressLint`); lint takes `SuppressLint`, `Suppress` and `SuppressWarnings` by simple name.
fn is_suppress_annotation(f: &KtFile, a: u32, origin: Origin) -> bool {
    match origin {
        // A pack's rules are suppressed as detekt's are.
        // ktlint's own suppression is by offset (`crate::rules::ktlint::Suppressions`); it never
        // comes here, but if it did it would read the same annotations.
        // greenlight's own rules too: `@Suppress("Id")` as written (`own_suppresses`).
        Origin::Detekt | Origin::Custom | Origin::Ktlint | Origin::Greenlight => {
            let written = match f.tree.child(a, K::TypeReference) {
                Some(t) => f.text(t),
                None => f.annotation_name(a),
            };
            written == b"Suppress" || written == b"SuppressWarnings"
        }
        Origin::Lint => {
            let name = f.annotation_name(a);
            name == b"Suppress" || name == b"SuppressWarnings" || name == b"SuppressLint"
        }
    }
}

/// Whether an annotation or a configured `ignoreAnnotated` / `ignoreFunction` silences a finding
/// about `node`.
fn kt_suppressed(f: &KtFile, node: u32, meta: &RuleMeta, st: &RuleState, suppressions: bool) -> bool {
    let tree = f.tree;
    // detekt never suppresses ForbiddenSuppress by annotation (`isForbiddenSuppressById`): not
    // by its id, its rule set or `all`.
    let by_annotation = suppressions && !(meta.origin == Origin::Detekt && meta.id == "ForbiddenSuppress");
    if annotations_around(f, node, |a, _| {
        if by_annotation && is_suppress_annotation(f, a, meta.origin) {
            if let Some(args) = tree.child(a, K::ValueArgumentList) {
                if crate::rulesrc::run::detekt_semantics(meta) {
                    // detekt takes each argument's expression as written, quotes removed:
                    // `["X"]`, `arrayOf("X")` and `"X" + "Y"` name nothing.
                    for arg in tree.children(args) {
                        if tree.k(arg) != K::ValueArgument {
                            continue;
                        }
                        let Some(e) = tree.children(arg).filter(|&c| tree.k(c) != K::ValueArgumentName).last() else { continue };
                        if detekt_suppresses(f.text(e), meta.id, st.set, &st.aliases) {
                            return true;
                        }
                    }
                } else {
                    for s in tree.descendants(args) {
                        if tree.k(s) == K::LiteralStringEntry && suppresses(f.text(s), meta, st) {
                            return true;
                        }
                    }
                }
            }
        }
        !st.ignore_annotated.is_empty() && st.ignore_annotated.iter().any(|w| annotation_matches(w, f.annotation_name(a)))
    }) {
        return true;
    }
    if !st.ignore_function.is_empty() {
        let mut n = Some(node);
        while let Some(x) = n {
            if tree.k(x) == K::Fun {
                if let Some(name) = f.name(x) {
                    if st.ignore_function.iter().any(|w| w.rsplit('.').next().unwrap_or(w).as_bytes() == name) {
                        return true;
                    }
                }
            }
            n = tree.parent_of(x);
        }
    }
    false
}

/// lint's suppression comment prefix for Kotlin, Java and Gradle scripts (`Context.SUPPRESS_JAVA_COMMENT_PREFIX`):
/// `//noinspection Id`, or `@noinspection` in a doc comment.
const NOINSPECTION: &[u8] = b"noinspection ";

/// Whether a source file holds lint's suppression comment prefix anywhere
/// (`Context.containsCommentSuppress`); most don't, and then nothing needs its lines read.
fn has_noinspection(src: &[u8]) -> bool {
    crate::classpath::contains(src, NOINSPECTION)
}

/// Whether lint's `noinspection` comment silences `meta` for an element at byte `start` of a file
/// lint reads as plain text (a version catalog: `Context.isSuppressedWithComment(startOffset,
/// issue)`). The caller asks only when the file holds `noinspection ` at all.
pub(crate) fn text_comment_suppressed(src: &[u8], start: usize, meta: &RuleMeta) -> bool {
    noinspection_directive(src, start).is_some_and(|dir| lint_names(meta, |id| crate::xml::directive_names(dir, id)) || crate::xml::directive_names(dir, "all"))
}

/// `Context.getSuppressionDirective`: the text after `noinspection ` that governs an element
/// starting at `start`. That is the rest of the line of a comment that itself starts there, or else
/// the end of the nearest line above that is not blank, from its last `noinspection ` on, through
/// the blank lines up to the element's line. lint reads the prefix anywhere on that line, in a
/// comment or not.
fn noinspection_directive(src: &[u8], start: usize) -> Option<&[u8]> {
    let p = NOINSPECTION;
    if src[start..].starts_with(b"//") || src[start..].starts_with(b"/*") {
        let mut i = start + 2;
        while i < src.len() && src[i] == b' ' {
            i += 1;
        }
        if src[i..].starts_with(p) {
            if let Some(end) = src[i..].iter().position(|&b| b == b'\n') {
                return Some(&src[i + p.len()..i + end]);
            }
        }
    }
    if start == 0 || start >= src.len() {
        return None;
    }
    // `lastIndexOf('\n', start) + 1`: the start of the element's line.
    let line_start = src[..=start].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    if line_start <= 1 {
        return None;
    }
    // `findPrefixOnPreviousLine`: back from the end of the line above, over blank lines, to the
    // start of the first line that is not blank.
    let mut seen = false;
    let mut at = None;
    for off in (0..=line_start - 2).rev() {
        let c = src[off];
        if seen && c == b'\n' {
            break;
        }
        if !seen && !java_whitespace(c) {
            seen = true;
        }
        if c == p[0] && src[off..].starts_with(p) {
            at = Some(off);
            break;
        }
    }
    let i = at?;
    (i + p.len() < line_start).then(|| &src[i + p.len()..line_start])
}

/// `Character.isWhitespace` for one byte of UTF-8 (a byte of a multi-byte character is not).
fn java_whitespace(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r' | 0x1C..=0x1F)
}

/// The places lint reads a suppression comment for an element: where its PSI starts (comments
/// the compiler binds to it included), and for a named declaration also its name
/// (`JavaContext.isSuppressedWithComment`).
fn comment_offsets(f: &KtFile, n: u32) -> [Option<u32>; 2] {
    let start = crate::rules::psi::psi_start(f, n);
    let name = f.name_node(n).map(|x| f.span(x).0).filter(|&s| s != start);
    [Some(start), name]
}

/// Whether a `noinspection` comment silences a lint finding about `node`: lint asks at the node
/// and at every element around it (`LintDriver.isSuppressed`). greenlight asks at every node of the
/// tree around it, a superset of UAST's elements, so it may stay quiet where lint reports but
/// never reports where lint is quiet.
fn kt_comment_suppressed(f: &KtFile, node: u32, meta: &RuleMeta) -> bool {
    let mut n = Some(node);
    while let Some(x) = n {
        for off in comment_offsets(f, x).into_iter().flatten() {
            if let Some(dir) = noinspection_directive(f.src, off as usize) {
                if lint_names(meta, |id| crate::xml::directive_names(dir, id)) || crate::xml::directive_names(dir, "all") {
                    return true;
                }
            }
        }
        n = f.tree.parent_of(x);
    }
    false
}

/// The `noinspection` directives that apply at a node, for a fact's suppressions: each as a
/// `!`-prefixed directive (commas, which split the list, turned to spaces: both part words).
fn kt_comment_directives(f: &KtFile, node: u32, out: &mut Vec<u8>) {
    let mut n = Some(node);
    while let Some(x) = n {
        for off in comment_offsets(f, x).into_iter().flatten() {
            if let Some(dir) = noinspection_directive(f.src, off as usize) {
                if !out.is_empty() {
                    out.push(b',');
                }
                out.push(b'!');
                out.extend(dir.iter().map(|&b| if b == b',' { b' ' } else { b }));
            }
        }
        n = f.tree.parent_of(x);
    }
}

/// Every id named by a `@Suppress`-like annotation around a node, comma-separated.
fn kt_suppress_ids(f: &KtFile, node: u32, out: &mut Vec<u8>) {
    let tree = f.tree;
    annotations_around(f, node, |a, _| {
        if is_suppress_annotation(f, a, Origin::Lint) {
            if let Some(args) = tree.child(a, K::ValueArgumentList) {
                for s in tree.descendants(args) {
                    if tree.k(s) == K::LiteralStringEntry {
                        if !out.is_empty() {
                            out.push(b',');
                        }
                        out.extend_from_slice(f.text(s));
                    }
                }
            }
        }
        false
    });
}

/// `ignoreAnnotated` names an annotation by its simple name or its qualified name.
fn annotation_matches(wanted: &str, name: &[u8]) -> bool {
    let simple = wanted.rsplit('.').next().unwrap_or(wanted);
    if simple.contains('*') {
        return glob_match(simple.as_bytes(), name);
    }
    simple.as_bytes() == name
}

/// Whether one string in a `@Suppress(...)` names this rule.
fn suppresses(arg: &[u8], meta: &RuleMeta, st: &RuleState) -> bool {
    match meta.origin {
        Origin::Detekt => detekt_suppresses(arg, meta.id, st.set, &st.aliases),
        // A pack's rules are suppressed as detekt's are: by id, by the pack's name, or `all`.
        Origin::Custom => detekt_suppresses(arg, meta.id, meta.set, &st.aliases),
        Origin::Lint => lint_suppresses(arg, meta),
        Origin::Ktlint => false,
        Origin::Greenlight => own_suppresses(arg, meta.id, st.set, &st.aliases),
    }
}

/// Whether one `@Suppress` string names one of greenlight's own rules: its id, `greenlight:Id`,
/// its set (`algorithms`), `set:Id`, `all` (`ALL`, `All`), or an alias (a former id). Exactly as
/// written: no other prefix is taken off (`detekt:Id` does not name it).
fn own_suppresses(arg: &[u8], id: &str, set: &str, aliases: &[String]) -> bool {
    let (id, set) = (id.as_bytes(), set.as_bytes());
    if arg == id || arg == set || arg == b"all" || arg == b"ALL" || arg == b"All" {
        return true;
    }
    if let Some(rest) = arg.strip_prefix(b"greenlight:".as_slice()) {
        return rest == id;
    }
    if arg.len() == set.len() + 1 + id.len() && arg.starts_with(set) && arg[set.len()] == b':' && arg.ends_with(id) {
        return true;
    }
    aliases.iter().any(|a| a.as_bytes() == arg)
}

/// detekt's `isSuppressedBy`: every `detekt.` / `detekt:` (any case) and every `"` is removed from
/// the argument's text, which must then be the rule's id, `ALL`, `all` or `All`, its rule set, `set.Id`, `set:Id`, or
/// one of the aliases the configuration gives the rule.
fn detekt_suppresses(arg: &[u8], id: &str, set: &str, aliases: &[String]) -> bool {
    let mut buf = [0u8; 128];
    let mut len = 0;
    let mut i = 0;
    while i < arg.len() {
        if i + 7 <= arg.len() && arg[i..i + 6].eq_ignore_ascii_case(b"detekt") && (arg[i + 6] == b'.' || arg[i + 6] == b':') {
            i += 7;
            continue;
        }
        if arg[i] == b'"' {
            i += 1;
            continue;
        }
        if len == buf.len() {
            return false;
        }
        buf[len] = arg[i];
        len += 1;
        i += 1;
    }
    let s = &buf[..len];
    let (id, set) = (id.as_bytes(), set.as_bytes());
    if s == id || s == b"ALL" || s == b"all" || s == b"All" || s == set {
        return true;
    }
    if s.len() == set.len() + 1 + id.len() && s.starts_with(set) && s.ends_with(id) && (s[set.len()] == b'.' || s[set.len()] == b':') {
        return true;
    }
    aliases.iter().any(|a| a.as_bytes() == s)
}

/// The names lint suppresses an issue by (`LintDriver.isSuppressed`): its id, its aliases, its
/// category's name, and the full names of its category and the categories above it.
fn lint_names(meta: &RuleMeta, mut each: impl FnMut(&str) -> bool) -> bool {
    if each(meta.id) || meta.aliases.iter().any(|a| each(a)) {
        return true;
    }
    let set = meta.set;
    if set.is_empty() {
        return false;
    }
    if let Some(i) = set.rfind(':') {
        if each(&set[i + 1..]) {
            return true;
        }
    }
    // "Usability:Typography", then "Usability".
    let mut full = set;
    loop {
        if each(full) {
            return true;
        }
        match full.rfind(':') {
            Some(i) => full = &full[..i],
            None => return false,
        }
    }
}

/// Whether a lint suppression list (`tools:ignore`, `@SuppressLint`) names this issue.
pub(crate) fn lint_suppresses(list: &[u8], meta: &RuleMeta) -> bool {
    lint_names(meta, |name| crate::xml::suppress_list_matches(list, name))
}

/// `tools:ignore` (by the tools namespace, whatever its prefix) or a `<!--suppress -->` comment on
/// the element or one around it.
fn xml_suppressed(f: &XmlFile, elem: u32, meta: &RuleMeta) -> bool {
    let mut e = Some(elem);
    while let Some(el) = e {
        if (el as usize) >= f.doc.elems.len() {
            return false;
        }
        if let Some(a) = f.tools_attr(el, b"ignore") {
            if lint_suppresses(&f.value(a), meta) {
                return true;
            }
        }
        if f.doc.has_suppress_comment {
            if let Some(dir) = f.suppress_directive(el) {
                if lint_names(meta, |n| crate::xml::directive_names(dir, n)) || crate::xml::directive_names(dir, "all") {
                    return true;
                }
            }
        }
        e = f.parent(el);
    }
    false
}

/// Every id in a `tools:ignore` on an element or one around it, comma-separated (a value with no
/// comma as it is, others' parts trimmed); a `<!--suppress -->` directive as one entry `!text`,
/// its commas turned into spaces (see `fact_suppressed`).
fn xml_ignore_ids(f: &XmlFile, elem: u32, out: &mut Vec<u8>) {
    let mut e = Some(elem);
    while let Some(el) = e {
        if (el as usize) >= f.doc.elems.len() {
            return;
        }
        if let Some(a) = f.tools_attr(el, b"ignore") {
            let v = f.value(a);
            let whole = !v.contains(&b',');
            for part in v.split(|&b| b == b',') {
                let part = if whole { part } else { trim_ascii(part) };
                if !part.is_empty() {
                    if !out.is_empty() {
                        out.push(b',');
                    }
                    out.extend_from_slice(part);
                }
            }
        }
        if f.doc.has_suppress_comment {
            if let Some(dir) = f.suppress_directive(el) {
                if !out.is_empty() {
                    out.push(b',');
                }
                out.push(b'!');
                out.extend(dir.iter().map(|&b| if b == b',' { b' ' } else { b }));
            }
        }
        e = f.parent(el);
    }
}

fn trim_ascii(mut p: &[u8]) -> &[u8] {
    while let [f, rest @ ..] = p {
        if f.is_ascii_whitespace() || *f == 0x0B {
            p = rest;
        } else {
            break;
        }
    }
    while let [rest @ .., l] = p {
        if l.is_ascii_whitespace() || *l == 0x0B {
            p = rest;
        } else {
            break;
        }
    }
    p
}

/// Whether the suppressions noted at a fact (`Fact::ignore`: comma-separated ids from
/// `tools:ignore` or `@Suppress`/`@SuppressLint`, and `!`-prefixed `<!--suppress -->` directives)
/// silence an issue, matched as lint matches them.
pub(crate) fn fact_suppressed(ignore: &[u8], meta: &RuleMeta) -> bool {
    // greenlight's own rules take the names their findings in a file take (`own_suppresses`), not
    // lint's; a `<!--suppress -->` directive is lint's alone.
    if meta.origin == Origin::Greenlight {
        let aliases: Vec<String> = meta.aliases.iter().map(|a| a.to_string()).collect();
        return ignore.split(|&b| b == b',').any(|part| !part.is_empty() && !part.starts_with(b"!") && own_suppresses(part, meta.id, meta.set, &aliases));
    }
    !ignore.is_empty()
        && ignore.split(|&b| b == b',').any(|part| match part.strip_prefix(b"!") {
            Some(dir) => lint_names(meta, |n| crate::xml::directive_names(dir, n)) || crate::xml::directive_names(dir, "all"),
            None => lint_suppresses(part, meta),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Severity;

    #[test]
    fn named_call_buckets_preserve_the_general_visitors_and_registration_order() {
        let mut cfg = Config::new(std::path::PathBuf::from("."));
        cfg.only = ["GetInstance", "DeletedProvider", "ShowToast"].map(String::from).to_vec();
        let engine = Engine::new(cfg);
        let generic = engine.dispatch.get(K::Call as usize);
        let bucket = &engine.named_calls[b"getInstance".as_slice()];
        let mut names = Vec::new();
        let mut unrestricted = Vec::new();
        for &slot in bucket {
            let name = (slot as usize).checked_sub(engine.registry.kt.len())
                .and_then(|i| engine.registry.checks[i].call_name());
            if let Some(name) = name {
                names.push(name);
            } else {
                unrestricted.push(slot);
            }
        }
        assert_eq!(names, [b"getInstance", b"getInstance"]);
        assert!(!generic.is_empty());
        assert_eq!(unrestricted, generic);
        assert!(bucket.windows(2).all(|slots| slots[0] < slots[1]));
    }

    /// What `@Suppress` names turn off an own rule: its id, `greenlight:Id`, its set, `set:Id`,
    /// `all`; nothing loose (`detekt:Id`, another case, a prefix).
    #[test]
    fn own_rules_are_suppressed_by_id_prefix_set_and_all() {
        let yes = |arg: &str| own_suppresses(arg.as_bytes(), "RegexInLoop", "algorithms", &[]);
        for arg in ["RegexInLoop", "greenlight:RegexInLoop", "algorithms", "algorithms:RegexInLoop", "all", "ALL", "All"] {
            assert!(yes(arg), "{arg}");
        }
        for arg in ["regexinloop", "detekt:RegexInLoop", "greenlight:algorithms", "greenlight.RegexInLoop", "algorithms.RegexInLoop", "Regex", "leaks:RegexInLoop", "greenlight", ""] {
            assert!(!yes(arg), "{arg}");
        }
        assert!(own_suppresses(b"Old", "RegexInLoop", "algorithms", &["Old".to_string()]));
    }

    /// A `[[detekt.sets]]` run's finding of a source rule lands on the main run's rule of the same
    /// rule set, not on another set's rule of the same id, and a stop of that rule drops it.
    #[test]
    fn a_set_runs_source_finding_keeps_its_rule_set() {
        let meta = |set: &'static str, severity| crate::rulesrc::run::leak_meta(RuleMeta { id: "SameIdInTwoSets", origin: Origin::Custom, set, default_active: true, severity, default_excludes: &[], aliases: &[] });
        let (rv, other) = (meta("MergeRv", Severity::Warning), meta("MergeOther", Severity::Info));
        let finding = |rule: u16, file: u32| Finding { rule, file, line: 3, col: 7, msg: format!("rule {rule}"), anchor: 0, severity: None, node: u32::MAX, sig: crate::rules::NO_SIG, alt: crate::rules::NO_SIG };
        let file = |rel: &str| SourceFile { rel: rel.into(), kind: FileKind::Kotlin };
        let mut main = Run { files: vec![file("src/main/Main.kt")], findings: vec![finding(0, 0)], stats: Stats::default(), metas: vec![rv, other], severities: vec![Severity::Warning, Severity::Info], lint_held: Vec::new(), fixes: Vec::new() };
        // The set run registers the same rules (in another order here) and only `MergeOther`'s reports.
        let sub = Run { files: vec![file("src/test/MainTest.kt")], findings: vec![finding(0, 0)], stats: Stats::default(), metas: vec![other, rv], severities: vec![Severity::Info, Severity::Warning], lint_held: Vec::new(), fixes: Vec::new() };
        merge_run(&mut main, sub);
        let rules: Vec<(&str, Severity)> = main.findings.iter().map(|f| (main.metas[f.rule as usize].set, main.severity(f))).collect();
        assert_eq!(rules, [("MergeRv", Severity::Warning), ("MergeOther", Severity::Info)]);
        let cfg = Config::new(std::env::temp_dir());
        cfg.rulesrc_session.record_stop("MergeOther", "SameIdInTwoSets", "src/test/MainTest.kt", crate::rulesrc::Stop::unsupported("x"));
        crate::rulesrc::run::drop_stopped(&cfg, &main.metas, &mut main.findings);
        assert_eq!(main.findings.iter().map(|f| main.metas[f.rule as usize].set).collect::<Vec<_>>(), ["MergeRv"]);
    }

    /// Which files lint's model of a Gradle build has (`Engine::lint_sees`).
    #[test]
    fn lint_sees_the_included_projects_source_sets() {
        let root = std::env::temp_dir().join(format!("greenlight-lint-sees-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, text) in [
            ("settings.gradle.kts", "include(\":app\", \":lib\")\n"),
            ("build.gradle.kts", ""),
            ("app/build.gradle.kts", ""),
            ("unused/build.gradle.kts", ""),
        ] {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let engine = Engine::new(Config::new(root.clone()));
        let mut cache = HashMap::new();
        let sees = |rel: &str, cache: &mut HashMap<String, bool>| engine.lint_sees(rel, cache);
        // The included projects' sources, build scripts, files outside source folders. `lib` has no
        // build script of its own (the root's `subprojects {}` may configure it).
        for rel in ["app/src/main/res/values-fr/strings.xml", "app/src/main/java/a/src/B.kt", "app/build.gradle.kts", "app/proguard/rules.pro", "lib/src/main/res/values/strings.xml", "gradle/libs.versions.toml", "src/main/AndroidManifest.xml"] {
            assert!(sees(rel, &mut cache), "{rel}");
        }
        // A project the settings leave out; source folders of directories that are no project.
        for rel in ["unused/src/main/res/values-es/strings.xml", "unused/build.gradle.kts", "app/old/src/main/res/values-it/strings.xml", "legacy/src/main/res/values-de/strings.xml", "lib/old/src/main/res/values/strings.xml"] {
            assert!(!sees(rel, &mut cache), "{rel}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A rule's scope is its own excludes and includes and its tool's paths (`[detekt] include`,
    /// `exclude`, ...), kept once per tool: for every rule, active or not, the answer is the one
    /// the rule's globs would give if each were tried in turn.
    #[test]
    fn a_rules_scope_is_its_own_globs_and_its_tools() {
        let root = std::env::temp_dir().join(format!("greenlight-scope-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let make = || {
            let mut cfg = Config::new(root.clone());
            let globs = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            cfg.detekt_include = globs(&["**/src/**", "tools/**"]);
            cfg.detekt_exclude = globs(&["app/build/", "features/x/src/main/gen/**", "**/generated/**", "lib/{a,b}/**"]);
            cfg.lint_exclude = globs(&["features/y/**"]);
            cfg.ktlint_include = globs(&["features/**"]);
            cfg.ktlint_exclude = globs(&["**/Vendored.kt"]);
            cfg.own.include = globs(&["features/**", "lib/**"]);
            cfg.own.exclude = globs(&["**/x/**"]);
            cfg
        };
        let probe = make();
        let engine = Engine::new(make());
        let paths = [
            "app/build/A.kt",
            "app/src/main/A.kt",
            "features/x/src/main/gen/B.kt",
            "features/x/src/main/B.kt",
            "features/y/src/main/C.kt",
            "features/y/Vendored.kt",
            "lib/a/src/D.kt",
            "lib/c/src/D.kt",
            "tools/E.kt",
            "other/E.kt",
            "core/src/generated/F.kt",
            "build.gradle.kts",
            "",
        ];
        let linear = |l: &[String], rel: &str| l.iter().any(|g| glob_match(g.as_bytes(), rel.as_bytes()));
        let mut seen = [false; 4];
        for (i, m) in engine.metas.iter().enumerate() {
            let st = probe.rule_state(m);
            let (inc, ex): (&[String], &[String]) = match m.origin {
                Origin::Detekt => (&probe.detekt_include, &probe.detekt_exclude),
                Origin::Lint => (&probe.lint_include, &probe.lint_exclude),
                Origin::Ktlint => (&probe.ktlint_include, &probe.ktlint_exclude),
                Origin::Custom => (&[], &[]),
                Origin::Greenlight => (&probe.own.include, &probe.own.exclude),
            };
            // The scope of an inactive rule is for the project checks' `ignored_at_file`.
            assert_eq!(engine.states[i].active, st.active);
            if i % 7 != 0 && m.origin != Origin::Greenlight {
                continue;
            }
            if let Some(slot) = tool_slot(m) {
                seen[slot] = true;
            }
            let scope = &engine.scopes[engine.rule_scope[i] as usize];
            for rel in paths {
                let want = !linear(&st.excludes, rel) && !linear(ex, rel) && (st.includes.is_empty() || linear(&st.includes, rel)) && (inc.is_empty() || linear(inc, rel));
                assert_eq!(engine.in_scope(scope, &engine.tool_off(rel.as_bytes()), rel.as_bytes()), want, "{} on {rel:?}", m.id);
                if st.active {
                    let mut on = vec![false; engine.n_active_scopes];
                    engine.fill_scopes(rel.as_bytes(), &mut on);
                    assert_eq!(on[engine.rule_scope[i] as usize], want, "{} on {rel:?}", m.id);
                }
            }
        }
        assert_eq!(seen, [true; 4]);
        // The active rules' scopes come first, and the tool's globs are in none of the rules'.
        assert!(engine.n_active_scopes <= engine.scopes.len());
        assert!(engine.states.iter().all(|st| !st.excludes.iter().any(|g| g == "app/build/")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn line_ends_normalised_in_place() {
        let mut b = b"a\r\nb\rc\n\r".to_vec();
        normalize_line_ends(&mut b);
        assert_eq!(b, b"a\nb\nc\n\n");
        let mut b = b"no cr\n".to_vec();
        normalize_line_ends(&mut b);
        assert_eq!(b, b"no cr\n");
    }

    static META: RuleMeta = RuleMeta {
        id: "VariableNaming",
        origin: Origin::Detekt,
        set: "naming",
        default_active: true,
        severity: Severity::Warning,
        default_excludes: &[],
        aliases: &[],
    };

    #[test]
    fn detekt_suppression_ids() {
        let al = vec!["PropertyName".to_string()];
        for yes in ["\"VariableNaming\"", "\"naming:VariableNaming\"", "\"detekt.naming.VariableNaming\"", "\"DETEKT:VariableNaming\"", "\"All\"", "\"naming\"", "\"PropertyName\"", "\"\"\"VariableNaming\"\"\""] {
            assert!(detekt_suppresses(yes.as_bytes(), META.id, META.set, &al), "{yes}");
        }
        for no in ["\"aLL\"", "\"naming:PropertyName\"", "[\"VariableNaming\"]", "\"Variable\" + \"Naming\"", "arrayOf(\"VariableNaming\")"] {
            assert!(!detekt_suppresses(no.as_bytes(), META.id, META.set, &al), "{no}");
        }
    }

    static LINT: RuleMeta = RuleMeta {
        id: "TypographyQuotes",
        origin: Origin::Lint,
        set: "Usability:Typography",
        default_active: true,
        severity: Severity::Warning,
        default_excludes: &[],
        aliases: &["OldQuotes"],
    };

    #[test]
    fn lint_suppression_names() {
        for yes in ["TypographyQuotes", "typographyquotes", "all", "AndroidLintTypographyQuotes", "OldQuotes", "Typography", "Usability:Typography", "Usability", "A, TypographyQuotes"] {
            assert!(lint_suppresses(yes.as_bytes(), &LINT), "{yes}");
        }
        for no in [" TypographyQuotes", "Typo", "Correctness"] {
            assert!(!lint_suppresses(no.as_bytes(), &LINT), "{no}");
        }
        assert!(fact_suppressed(b"Foo,!HardcodedText TypographyQuotes", &LINT));
        assert!(!fact_suppressed(b"Foo,!HardcodedText", &LINT));
    }

    #[test]
    fn missing_class_sees_java_files_even_when_include_omits_java() {
        let root = std::env::temp_dir().join(format!("greenlight-missing-class-java-include-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |rel: &str, body: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        };
        write(
            "AndroidManifest.xml",
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example\">\n\
             <application>\n\
               <activity android:name=\".JavaActivity\"/>\n\
             </application>\n\
             </manifest>\n",
        );
        write("src/main/java/com/example/JavaActivity.java", "package com.example;\npublic class JavaActivity {}\n");
        write("src/main/kotlin/com/example/Helper.kt", "package com.example\nclass Helper\n");

        let mut cfg = Config::new(root.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.include = vec!["**/*.kt".into(), "**/AndroidManifest.xml".into()];
        cfg.only = vec!["MissingClass".into()];
        let r = Engine::new(cfg).run();
        assert!(r.findings.is_empty(), "expected 0 MissingClass findings when .java exists despite include, got {:?}", r.findings.iter().map(|f| &f.msg).collect::<Vec<_>>());

        // Excluding the Java directory explicitly must still honor `exclude`.
        let mut cfg_ex = Config::new(root.clone());
        cfg_ex.detekt_enabled = false;
        cfg_ex.ktlint_enabled = false;
        cfg_ex.include = vec!["**/*.kt".into(), "**/AndroidManifest.xml".into()];
        cfg_ex.exclude = vec!["src/main/java/**".into()];
        cfg_ex.only = vec!["MissingClass".into()];
        let r_ex = Engine::new(cfg_ex).run();
        assert_eq!(r_ex.findings.len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sem_pass_reuses_pass_one_syntax_trees() {
        let root = std::env::temp_dir().join(format!("greenlight-sem-reuse-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |rel: &str, body: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        };
        write("a/A.kt", "package a\nimport a.B\nimport b.Unused\nclass A\nclass B\n");
        write("b/Unused.kt", "package b\nclass Unused\n");

        // Semantic pass reuses pass-1 syntax trees: zero re-parse time in both `run` and `run_files`.
        let mut cfg = Config::new(root.clone());
        cfg.lint_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["UnusedImport".into()];
        let engine = Engine::new(cfg);
        let r1 = engine.run();
        assert_eq!(r1.stats.sem_files, 2);
        assert_eq!(r1.stats.sem_parse_us, 0);
        assert_eq!(r1.findings.len(), 2);

        let r2 = engine.run_files(engine.discover());
        assert_eq!(r2.stats.sem_files, 2);
        assert_eq!(r2.stats.sem_parse_us, 0);
        assert_eq!(r2.findings.len(), 2);

        // Syntactic-only run does no semantic work.
        let mut syn_cfg = Config::new(root.clone());
        syn_cfg.lint_enabled = false;
        syn_cfg.ktlint_enabled = false;
        syn_cfg.only = vec!["MagicNumber".into()];
        let r_syn = Engine::new(syn_cfg).run();
        assert_eq!(r_syn.stats.sem_files, 0);
        assert_eq!(r_syn.stats.sem_parse_us, 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cross_module_val_is_not_smart_cast() {
        let root = std::env::temp_dir().join(format!("greenlight-cross-module-smart-cast-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |rel: &str, body: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        };
        write("mod-a/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
        write(
            "mod-a/src/main/kotlin/Models.kt",
            "package a\nclass Peloton(val ride: String?)\nclass Param(val peloton: Peloton?)\n",
        );
        write(
            "mod-a/src/main/kotlin/SameMod.kt",
            "package a\nfun f(param: Param?) { if (param?.peloton != null && param.peloton?.ride != null) {} }\n",
        );
        write(
            "mod-a/src/test/kotlin/SameModTest.kt",
            "package a\nfun t(param: Param?) { if (param?.peloton != null && param.peloton?.ride != null) {} }\n",
        );
        write("mod-b/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
        write(
            "mod-b/src/main/kotlin/Fetcher.kt",
            "package b\nimport a.Param\nfun f(param: Param?) { if (param?.peloton != null && param.peloton?.ride != null) {} }\n",
        );

        let mut cfg = Config::new(root.clone());
        cfg.lint_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["UnnecessarySafeCall".into()];
        let run = Engine::new(cfg).run();
        let files: Vec<&str> = run.findings.iter().map(|f| run.files[f.file as usize].rel.as_str()).collect();
        assert_eq!(files, vec!["mod-a/src/main/kotlin/SameMod.kt", "mod-a/src/test/kotlin/SameModTest.kt"]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detekt_type_resolution_and_no_cp_lint_skip() {
        let root = std::env::temp_dir().join(format!("greenlight-type-res-modes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |rel: &str, body: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        };
        write("A.kt", "package a\nclass Box(val x: Int)\nfun f(b: Box) {\n    b?.x\n}\n");

        // Full (default): runs UnnecessarySafeCall even without classpath.
        let mut full = Config::new(root.clone());
        full.lint_enabled = false;
        full.ktlint_enabled = false;
        full.only = vec!["UnnecessarySafeCall".into()];
        let r_full = Engine::new(full).run();
        assert_eq!(r_full.findings.len(), 1);
        assert_eq!(r_full.stats.sem_files, 1);

        // Off: disables detekt type-resolution rule and skips pass 2.
        let mut off = Config::new(root.clone());
        off.lint_enabled = false;
        off.ktlint_enabled = false;
        off.only = vec!["UnnecessarySafeCall".into()];
        off.detekt_type_resolution = DetektTypeResolution::Off;
        let e_off = Engine::new(off);
        assert!(!e_off.needs_types());
        let r_off = e_off.run();
        assert!(r_off.findings.is_empty());
        assert_eq!(r_off.stats.sem_files, 0);

        // Auto without classpath: `needs_types` stays true for model loading, but pass 2 skips.
        let mut auto_cfg = Config::new(root.clone());
        auto_cfg.lint_enabled = false;
        auto_cfg.ktlint_enabled = false;
        auto_cfg.only = vec!["UnnecessarySafeCall".into()];
        auto_cfg.detekt_type_resolution = DetektTypeResolution::Auto;
        let e_auto = Engine::new(auto_cfg);
        assert!(e_auto.needs_types());
        let r_auto = e_auto.run();
        assert!(r_auto.findings.is_empty());
        assert_eq!(r_auto.stats.sem_files, 0);

        // detekt marks LongParameterList as needing type resolution, though with no annotations
        // to ignore it runs here without a second pass: off without it, as in `./gradlew detekt`.
        write("B.kt", "package a\nfun g(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int) {}\n");
        let long = |mode: DetektTypeResolution, classpath: bool| {
            let mut cfg = Config::new(root.clone());
            cfg.lint_enabled = false;
            cfg.ktlint_enabled = false;
            cfg.only = vec!["LongParameterList".into()];
            cfg.detekt_type_resolution = mode;
            if classpath {
                cfg.classpath.push(root.join("lib.jar"));
            }
            Engine::new(cfg).run().findings.len()
        };
        assert_eq!(long(DetektTypeResolution::Full, false), 1);
        assert_eq!(long(DetektTypeResolution::Off, false), 0);
        assert_eq!(long(DetektTypeResolution::Off, true), 0);
        assert_eq!(long(DetektTypeResolution::Auto, false), 0);
        assert_eq!(long(DetektTypeResolution::Auto, true), 1);
        // A model counts as libraries for `auto`, as a classpath does: `check` and `parity` give
        // the engine both before it is made (`model::attach_for_run`), never after (#209).
        let mut with_model = Config::new(root.clone());
        with_model.lint_enabled = false;
        with_model.ktlint_enabled = false;
        with_model.only = vec!["LongParameterList".into()];
        with_model.detekt_type_resolution = DetektTypeResolution::Auto;
        with_model.model = Some(std::sync::Arc::new(crate::model::Model::default()));
        assert_eq!(Engine::new(with_model).run().findings.len(), 1);

        // Library-only semantic lint checks without a classpath skip pass 2 completely.
        let mut lint_no_cp = Config::new(root.clone());
        lint_no_cp.detekt_enabled = false;
        lint_no_cp.ktlint_enabled = false;
        lint_no_cp.only = vec!["SetTextI18n".into()];
        let r_lint = Engine::new(lint_no_cp).run();
        assert_eq!(r_lint.stats.sem_files, 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// #209: a check may keep the classpath it is configured with, so libraries given after the
    /// engine is made would be seen by some checks and not by others.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "the classpath changed after the checks were configured")]
    fn a_classpath_given_after_configuration_is_refused() {
        let root = std::env::temp_dir().join(format!("greenlight-late-classpath-{}", std::process::id()));
        let mut cfg = Config::new(root.clone());
        cfg.only = vec!["UnusedAttribute".into()];
        let mut engine = Engine::new(cfg);
        engine.cfg.classpath.push(root.join("lib.jar"));
        engine.run();
    }

    #[test]
    fn no_types_turns_off_what_needs_types_once_configured_and_drops_the_classpath() {
        let root = std::env::temp_dir().join(format!("greenlight-no-types-configured-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let engine = |only: &[&str], types: bool, classpath: bool| {
            let mut cfg = Config::new(root.clone());
            cfg.only = only.iter().map(|s| s.to_string()).collect();
            cfg.types_enabled = types;
            if classpath {
                cfg.classpath.push(root.join("lib.jar"));
            }
            Engine::new(cfg)
        };
        let on = |e: &Engine, id: &str| e.metas.iter().zip(&e.states).any(|(m, st)| m.id == id && st.active);
        // ForbiddenMethodCall has a second pass with its default methods; ForbiddenSuperclass, with
        // no parent class to forbid by default, has none and runs (and reports nothing).
        let e = engine(&["ForbiddenMethodCall", "ForbiddenSuperclass", "EmptyFunctionBlock"], false, false);
        assert!(!on(&e, "ForbiddenMethodCall") && on(&e, "ForbiddenSuperclass") && on(&e, "EmptyFunctionBlock"));
        assert!(e.types_off_for("A.kt", "ForbiddenMethodCall") && !e.types_off_for("A.kt", "ForbiddenSuperclass") && e.any_types_off());
        assert!(!e.needs_types() && e.files_independent());
        // With types on nothing is off for them, and the second pass is needed.
        let e = engine(&["ForbiddenMethodCall", "ForbiddenSuperclass"], true, false);
        assert!(on(&e, "ForbiddenMethodCall") && !e.any_types_off() && e.needs_types());
        // A check that reads the classpath outside the second pass is off only when there was one
        // to read; the classpath is dropped either way.
        let e = engine(&["AppCompatResource"], false, true);
        assert!(!on(&e, "AppCompatResource") && e.types_off_for("res/menu/m.xml", "AppCompatResource"));
        assert!(e.cfg.classpath.is_empty());
        let e = engine(&["AppCompatResource"], false, false);
        assert!(on(&e, "AppCompatResource") && !e.any_types_off());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn extension_include_preserves_lint_assets_dirs_and_gradle_metadata() {
        let root = std::env::temp_dir().join(format!("greenlight-ext-include-lint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |rel: &str, body: &[u8]| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        };
        // Minimal valid 1x1 RGBA PNG.
        let png: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
            0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
            0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
            0x42, 0x60, 0x82,
        ];
        write("settings.gradle.kts", b"include(\":app\")\ninclude(\":other\")\n");
        write("app/build.gradle.kts", b"plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 24 } }\n");
        write("app/src/main/AndroidManifest.xml", b"<manifest package=\"com.example\"><application/></manifest>\n");
        write("app/src/main/res/drawable-hdpi/ic_big.png", png);
        write("other/build.gradle.kts", b"plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 24 } }\n");
        write("other/src/main/AndroidManifest.xml", b"<manifest package=\"com.other\"><application/></manifest>\n");
        write("other/src/main/res/drawable-hdpi/ic_other.png", png);

        // Extension-based `include` (README pattern) must still run ConvertToWebp & IconMissingDensityFolder.
        let mut cfg = Config::new(root.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.include = vec!["*/src/**/*.kt".into(), "**/res/**/*.xml".into(), "**/AndroidManifest.xml".into()];
        cfg.only = vec!["ConvertToWebp".into(), "IconMissingDensityFolder".into()];
        let run = Engine::new(cfg).run();
        let got: Vec<(&str, &str)> = run.findings.iter().map(|f| (run.metas[f.rule as usize].id, run.files[f.file as usize].rel.as_str())).collect();
        assert!(got.contains(&("ConvertToWebp", "app/src/main/res/drawable-hdpi/ic_big.png")), "got {got:?}");
        assert!(got.contains(&("IconMissingDensityFolder", "app/src/main/res")), "got {got:?}");

        // Directory-scoped `include = ["app/**"]` excludes `other/`.
        let mut scoped = Config::new(root.clone());
        scoped.detekt_enabled = false;
        scoped.ktlint_enabled = false;
        scoped.include = vec!["app/**".into()];
        scoped.only = vec!["ConvertToWebp".into()];
        let r_scoped = Engine::new(scoped).run();
        let f_scoped: Vec<&str> = r_scoped.findings.iter().map(|f| r_scoped.files[f.file as usize].rel.as_str()).collect();
        assert_eq!(f_scoped, vec!["app/src/main/res/drawable-hdpi/ic_big.png"]);

        // Explicit `exclude` on `.png` still filters out the asset.
        let mut ex = Config::new(root.clone());
        ex.detekt_enabled = false;
        ex.ktlint_enabled = false;
        ex.include = vec!["*/src/**/*.kt".into(), "**/res/**/*.xml".into(), "**/AndroidManifest.xml".into()];
        ex.exclude = vec!["**/*.png".into()];
        ex.only = vec!["ConvertToWebp".into()];
        let r_ex = Engine::new(ex).run();
        assert!(r_ex.findings.is_empty(), "expected excluded png to be skipped, got {:?}", r_ex.findings);

        let _ = std::fs::remove_dir_all(&root);
    }
}

fn sem_stress() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var_os("GREENLIGHT_SEM_STRESS").is_some())
}
