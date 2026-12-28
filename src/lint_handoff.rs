//! The lint hand-off: the lint issues greenlight checks itself under this configuration, as a
//! skip list for the Gradle lint run of a second CI job (`greenlight rules --lint-handoff`).
//!
//! It is a skip list, not a `checkOnly` list: lint keeps its own defaults, the project's
//! `lint.xml` and `lint { }` for everything else, the project's own lint checks included. What
//! real lint does with it was measured (docs/TWO-TIER-CI-PLAN.md, WP3; AGP 8.13 to 9.6):
//!
//! - A `disable` from an init script beats `lint.xml`, `lintConfig`, `checkOnly` and `enable`
//!   for that id, and leaves every other id's severity as it was.
//! - An id the module's lint does not know (a library's check whose `lint.jar` the module does not
//!   have) makes lint report `UnknownIssueId` at the module's build file. So the checks of the
//!   libraries' lint.jars are skipped only in the modules the model says have them, as greenlight
//!   reports them only there (`lintjars::gate`), and stay with lint when no model says.
//! - `androidComponents.finalizeDsl` runs after the module's own `android { lint { } }` and
//!   survives a `disable.clear()` there; `afterEvaluate` is too late on AGP 9.6.
//!   `gradle.lifecycle.beforeProject` works under Isolated Projects.
//! - The ids are those of lint 9.6 (AGP 9.6's lint), and an older lint reports `UnknownIssueId`
//!   for a core id it does not know just as for a library's (#189). [`SINCE`] says which ids came
//!   after AGP 8.13's lint, and in which AGP line. The init script reads the version of the
//!   Android Gradle plugin each module applies and leaves out the ids its lint does not know;
//!   `--lint-version`, or the lowest AGP version the model records, leaves them out of every
//!   format when it is made. `UnknownIssueId` itself is never disabled: one for an id of the
//!   project's own lint options is still reported.
//!
//! An id stays with lint whenever greenlight would not report it everywhere lint would: a check
//! that is off, one that needs types when they are off or there are no libraries to read (no
//! model, no `--classpath`), one that reads the model when there is none, one held in modules
//! whose model is out of date, the checks that need types or read the model while the model is
//! incomplete (Gradle could not resolve everything when it was made), the minSdk checks while
//! minSdk is not known, the checks of Kotlin sources when the project has `.java` files lint
//! checks (in a module's source directories), and those of build scripts when it has a Groovy
//! `build.gradle`; a check ported from lint's `GradleScanner` (`wants_gradle_dependencies`,
//! `wants_gradle_method_calls`), which greenlight hands only a part of what lint hands the
//! original; and the checks of the classes XML names ([`CLASS_LOOKUP`]) unless every
//! Android module is decided by `missing_class::undecidable`, the predicate `check` reports by
//! (#186: lint reports a class it does not find whatever its package, greenlight only where it
//! knows what lint finds).

use crate::engine::{Engine, MIN_SDK_CHECKS};
use crate::rules::{Origin, RuleMeta};
use std::collections::BTreeMap;

/// What `--lint-handoff` prints.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    /// A Gradle init script (`./gradlew lintDebug -I FILE`), the default.
    InitScript,
    /// An `android { lint { } }` block to paste into a module's `build.gradle.kts`.
    GradleKts,
    /// The ids skipped in every module, one per line.
    Ids,
}

impl Format {
    /// `--format`'s value; `lint-xml` is refused with the reason.
    pub fn parse(s: &str) -> Result<Format, String> {
        match s {
            "init-script" => Ok(Format::InitScript),
            "gradle-kts" => Ok(Format::GradleKts),
            "ids" => Ok(Format::Ids),
            "lint-xml" => Err("--lint-handoff --format lint-xml is not offered: lint.xml settings beat the lint { } block, and a lint.xml set as lintConfig takes the place of the project's own; use init-script or gradle-kts".into()),
            _ => Err(format!("--lint-handoff takes --format init-script, gradle-kts or ids, not `{s}`")),
        }
    }
}

/// `--keep-typed`, `--keep ID,...`, `--lint-version X.Y`.
#[derive(Default, Clone, Debug)]
pub struct Options {
    /// Leave the checks that need types in the lint run: its report fills the places they are
    /// silent (`docs/KNOWN-GAPS.md`).
    pub keep_typed: bool,
    /// Leave these ids in the lint run.
    pub keep: Vec<String>,
    /// The lint the list is for (`--lint-version`): the ids it does not know are left out.
    pub lint_version: Option<LintVersion>,
}

/// A lint's version, as the Android Gradle plugin's line it comes with: (major, minor).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LintVersion {
    pub major: u32,
    pub minor: u32,
}

impl std::fmt::Display for LintVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl LintVersion {
    /// `9.3.2`, `8.13`, `9.6.0-alpha06` (the Android Gradle plugin's numbering) or `32.3.2`
    /// (lint's own: AGP's major plus 23, from 30 = AGP 7 on).
    pub fn parse(s: &str) -> Result<LintVersion, String> {
        let bad = || format!("--lint-version takes the version of the Android Gradle plugin (9.3.2, 8.13, 9.6.0-alpha06) or of lint (32.3.2), not `{s}`");
        let core = match s.split_once('-') {
            Some((core, pre)) if !pre.is_empty() && pre.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') => core,
            Some(_) => return Err(bad()),
            None => s,
        };
        let parts: Vec<&str> = core.split('.').collect();
        if !(2..=3).contains(&parts.len()) || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
            return Err(bad());
        }
        let (Ok(major), Ok(minor)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) else { return Err(bad()) };
        if parts.get(2).is_some_and(|p| p.parse::<u32>().is_err()) {
            return Err(bad());
        }
        match major {
            // Lint's numbering: lint 30 is AGP 7's.
            30.. => Ok(LintVersion { major: major - 23, minor }),
            1..=19 => Ok(LintVersion { major, minor }),
            _ => Err(bad()),
        }
    }
}

/// The oldest lint whose ids were measured (AGP 8.13's): an id not in [`SINCE`] is in it.
pub const FLOOR: LintVersion = LintVersion { major: 8, minor: 13 };
/// The lint greenlight's inventory is of (AGP 9.6's, `lint-checks:32.6.0-alpha02`).
pub const TARGET: LintVersion = LintVersion { major: 9, minor: 6 };

/// Never disabled, in any format: lint's report of an id it does not know. One for an id of the
/// project's own lint options is the project's to see.
const NEVER: &[&str] = &["UnknownIssueId"];

/// Optional source scanners, offline snapshots and partial binary or project
/// inputs cannot replace the Gradle run, even when type resolution is on.
pub const PARTIAL_INPUTS: &[&str] = &[
    "AccidentalOctal",
    "AndroidGradlePluginVersion",
    "AppLinksAutoVerify",
    "BadPeriodicWorkRequestEnqueue",
    "ContextCastToActivity",
    "DevModeObsolete",
    "EditedTargetSdkVersion",
    "FindViewByIdCast",
    "GradleDependency",
    "GradleGetter",
    "GradleIdeError",
    "GradlePluginVersion",
    "InvalidPackage",
    "KotlinPropertyAccess",
    "KtxExtensionAvailable",
    "LambdaLast",
    "LintImplUseKotlin",
    "NewerVersionAvailable",
    "NoHardKeywords",
    "NotInterpolated",
    "NotificationTrampoline",
    "OutdatedLibrary",
    "PlaySdkIndexDeprecated",
    "PlaySdkIndexGenericIssues",
    "PlaySdkIndexNonCompliant",
    "PlaySdkIndexVulnerability",
    "R8GradualApi",
    "RiskyLibrary",
    "TrulyRandom",
];

/// Checks of the libraries' own files (`lint::dependency_detector`): greenlight reports a library the
/// project's files name, and leaves to lint each one that only another library brings in.
const OF_LIBRARIES: &[&str] = &["Aligned16KB", "GlobalOptionInConsumerRules"];

/// The lint issues greenlight knows that AGP 8.13's lint ([`FLOOR`]) does not: the first AGP line
/// (major, minor) whose lint has each, and the name an older lint has the issue under ("" for
/// none: before that line lint does not have it). Sorted by id. Measured on the `.0` release of
/// each line from 8.13 to [`TARGET`] (`tools/lint/handoff-since.py` prints it; run it again when
/// the target moves). Every id's history is plain: absent up to its line, then in every one;
/// `SquareAndRoundTilePreviews` is in every line before 9.5 and in none from it.
pub const SINCE: &[(&str, (u32, u32), &str)] = &[
    // BEGIN SINCE (tools/lint/handoff-since.py)
    ("CompileTimeConstant", (9, 4), ""),
    ("GlobalOptionInConsumerRules", (9, 0), ""),
    ("GuardedBy", (9, 5), ""),
    ("Immutable", (9, 5), ""),
    ("InvalidManifestAttribute", (9, 0), ""),
    ("InvalidPurposeString", (9, 0), ""),
    ("MissingExplicitUriGrant", (9, 5), ""),
    ("MissingPurpose", (9, 0), ""),
    ("NotShrinkingResources", (9, 2), ""),
    ("PackageManagerCheckPermission", (9, 2), ""),
    ("PrivateComputePermission", (9, 2), ""),
    ("ProguardAndroidTxtUsage", (9, 0), ""),
    ("RelativeClassResolution", (9, 2), ""),
    ("StaticInitializerThreadConstraint", (9, 6), ""),
    ("SynchronizeOnValueBasedClass", (9, 5), ""),
    ("TextConcatSpace", (9, 0), ""),
    ("ThreadPriorityConfusion", (9, 5), ""),
    ("TilePreviews", (9, 5), "SquareAndRoundTilePreviews"),
    // END SINCE
];

/// The first lint line that has `id`, and its older name, when it is not in [`FLOOR`]'s lint.
pub fn since(id: &str) -> Option<(LintVersion, Option<&'static str>)> {
    let i = SINCE.binary_search_by(|(s, _, _)| s.cmp(&id)).ok()?;
    let (_, (major, minor), older) = SINCE[i];
    Some((LintVersion { major, minor }, (!older.is_empty()).then_some(older)))
}

/// Where the version the list was made for came from.
#[derive(Clone, Debug, PartialEq)]
pub enum VersionFrom {
    /// `--lint-version`.
    Flag,
    /// The model: the lowest AGP version its modules record, as recorded, and the module.
    Model(String, String),
}

/// The skip list.
#[derive(Default, Debug, PartialEq)]
pub struct Handoff {
    /// Skipped in every module, sorted.
    pub ids: Vec<&'static str>,
    /// Per Gradle project path: the checks of the libraries' lint.jars skipped there too.
    pub by_module: Vec<(String, Vec<&'static str>)>,
    /// What stays with lint and why, for the output's comments.
    pub notes: Vec<String>,
    /// The lint the list was made for, if known: `ids` has none it does not know.
    pub version: Option<(LintVersion, VersionFrom)>,
    /// The ids greenlight checks that `version`'s lint does not know, left out of `ids`.
    pub left_out: Vec<&'static str>,
    /// Ids `version`'s lint knows by an older name: (the id, the name in `ids` in its place).
    pub renamed: Vec<(&'static str, &'static str)>,
}

impl Handoff {
    /// The ids of `ids` (and of the modules' lists) that not every lint from [`FLOOR`] on knows:
    /// for the init script, which leaves them out at run time where the AGP applied is older.
    /// (id, first line that has it, older name); and an older name in `ids` the other way:
    /// (older name, the line from which lint knows it only as the id, the id).
    pub fn versioned(&self) -> (Vec<(&'static str, LintVersion, Option<&'static str>)>, Vec<(&'static str, LintVersion, &'static str)>) {
        let all = || self.ids.iter().chain(self.by_module.iter().flat_map(|(_, ids)| ids.iter()));
        let mut since_rows: Vec<_> = all().filter_map(|id| since(id).map(|(v, older)| (*id, v, older))).collect();
        since_rows.sort();
        since_rows.dedup();
        let mut until_rows: Vec<_> = all().filter_map(|id| SINCE.iter().find(|(_, _, older)| older == id).map(|&(new, (major, minor), _)| (*id, LintVersion { major, minor }, new))).collect();
        until_rows.sort();
        until_rows.dedup();
        (since_rows, until_rows)
    }
}

/// The ids of the lint checks that read `.greenlight/model`: with no model, they stay with lint.
pub fn model_issue_ids() -> std::collections::HashSet<&'static str> {
    crate::rules::Registry::builtin().checks.iter().filter(|c| c.wants_model()).flat_map(|c| c.issues().iter().map(|m| m.id)).collect()
}

/// The lint issues `check` runs under the engine's configuration, as a skip list.
pub fn plan(engine: &Engine, opts: &Options) -> Handoff {
    let cfg = &engine.cfg;
    // Whether a rule needs types: a part in the second pass, or the libraries read outside it
    // (as `baseline --import` counts them). Whether it reads the model, Kotlin sources, or Gradle
    // scripts.
    let mut typed = engine.registry.typed();
    let mut needs_model = vec![false; typed.len()];
    let mut reads_kotlin = vec![false; typed.len()];
    let mut reads_scripts = vec![false; typed.len()];
    // Whether a rule is served by a `GradleScanner` callback (`wants_gradle_dependencies`,
    // `wants_gradle_method_calls`): greenlight hands those a part of what lint hands the original
    // (the dependency declarations and the calls of the dependency blocks of Kotlin scripts; lint
    // every property assignment and every named call of every build script), so a port cannot be
    // known to see what its original sees, and it stays with lint.
    let mut gradle_callback = vec![false; typed.len()];
    let mut at = engine.registry.kt.len();
    for c in &engine.registry.checks {
        let n = c.issues().len();
        let (deps, calls) = (c.wants_gradle_dependencies(), c.wants_gradle_method_calls());
        if deps || calls {
            let served = c.issue_phases();
            for (j, t) in gradle_callback[at..at + n].iter_mut().enumerate() {
                *t = served.and_then(|p| p.get(j)).is_none_or(|p| deps && p.gradle || calls && p.gradle_calls);
            }
        }
        if c.reads_classpath() {
            typed[at..at + n].iter_mut().for_each(|t| *t = true);
        }
        needs_model[at..at + n].iter_mut().for_each(|t| *t = c.wants_model());
        let kotlin = !c.kinds().is_empty() || c.wants_kt_file() || !c.sem_kinds().is_empty() || c.wants_sem_file();
        let scripts = !c.gradle_kinds().is_empty() || c.wants_scripts();
        reads_kotlin[at..at + n].iter_mut().for_each(|t| *t = kotlin);
        reads_scripts[at..at + n].iter_mut().for_each(|t| *t = scripts);
        // A check that says which phases serve each issue (a plugin's rules): an issue reads Kotlin
        // (and scripts, which are Kotlin files) only if a Kotlin or typed phase serves it, so a
        // mixed plugin's XML-only rule is handed off as the dedicated plugin's would be.
        if let Some(phases) = c.issue_phases() {
            for (j, p) in phases.iter().enumerate().take(n) {
                reads_kotlin[at + j] = kotlin && (p.kotlin || p.typed);
                reads_scripts[at + j] = scripts && (p.kotlin || p.typed);
            }
        }
        at += n;
    }
    let (java, groovy) = unread_files(cfg);
    // A package a project `package-info.java` annotates is unknown to the typed checks, so
    // greenlight reports no call into it (`lint::types::annotated_package_infos`). Where that file
    // is Java lint reads and `unread_files` counts, the checks of Kotlin stay with lint anyway; one
    // it does not count (`exclude`d, or outside the source sets, where lint does not read it)
    // would leave the call reported by neither: the typed checks stay with lint then.
    let package_info = if java.is_none() && cfg.types_enabled { crate::rules::lint::types::annotated_package_infos(&cfg.root).into_iter().next().map(|(rel, _)| rel) } else { None };
    let library = crate::lintjars::library_issue_ids();
    let min_sdk_unknown = !cfg.min_sdk_known && cfg.model.as_deref().is_none_or(|m| m.modules.iter().any(|md| md.kind.is_some() && md.min_sdk.is_none()));
    let mut core: BTreeMap<&'static str, ()> = BTreeMap::new();
    let mut lib: BTreeMap<&'static str, &'static RuleMeta> = BTreeMap::new();
    let (mut kept, mut kept_typed, mut kept_model, mut stale, mut min_sdk) = (Vec::new(), 0usize, 0usize, 0usize, Vec::new());
    let (mut kept_java, mut kept_groovy, mut kept_package_info, mut handed_typed) = (0usize, 0usize, 0usize, 0usize);
    let mut kept_gradle = Vec::new();
    let mut kept_libraries = Vec::new();
    // Without the libraries the checks that need types find less (`CommitPrefEdits` misses
    // `getSharedPreferences(..).edit()`): they stay with lint, as with --keep-typed. Without the
    // model, the checks that read it say nothing (`MockLocation`).
    let no_libraries = cfg.classpath.is_empty() && cfg.model.is_none();
    // A model `greenlight model` wrote with parts missing: greenlight knows less of the libraries
    // of the modules Gradle could not resolve (or of none, without java.base), so the checks that
    // need types or read the model stay with lint, wherever they would report.
    let incomplete = cfg.model.as_deref().filter(|m| !m.failed.is_empty());
    let mut kept_incomplete = 0usize;
    // The checks of the classes XML names (#186): greenlight reports a missing class lint reports
    // only where the model says all that lint's lookup sees; asked once, if one is on.
    let mut class_lookup: Option<Option<String>> = None;
    let mut kept_class: Vec<&'static str> = Vec::new();
    for (i, &m) in engine.metas.iter().enumerate() {
        if m.origin != Origin::Lint || !engine.states[i].active {
            continue;
        }
        let t = typed.get(i).copied().unwrap_or(false);
        let model = needs_model.get(i).copied().unwrap_or(false);
        if t && !cfg.types_enabled {
            // A check reading the libraries outside the second pass stays on without types when
            // there is no classpath to drop; it is no less typed.
        } else if opts.keep.iter().any(|k| k == m.id) {
            kept.push(m.id);
        } else if PARTIAL_INPUTS.contains(&m.id) {
            continue;
        } else if gradle_callback.get(i).copied().unwrap_or(false) {
            kept_gradle.push(m.id);
        } else if OF_LIBRARIES.contains(&m.id) {
            kept_libraries.push(m.id);
        } else if (t || model) && incomplete.is_some() {
            kept_incomplete += 1;
        } else if model && cfg.model.is_none() {
            kept_model += 1;
        } else if java.is_some() && reads_kotlin.get(i).copied().unwrap_or(false) {
            // Lint's detectors read Java as they read Kotlin; greenlight reads no Java.
            kept_java += 1;
        } else if package_info.is_some() && t && reads_kotlin.get(i).copied().unwrap_or(false) {
            kept_package_info += 1;
        } else if groovy && reads_scripts.get(i).copied().unwrap_or(false) {
            kept_groovy += 1;
        } else if t && (opts.keep_typed || no_libraries) {
            kept_typed += 1;
        } else if engine.stale_held_rule(i) {
            stale += 1;
        } else if min_sdk_unknown && MIN_SDK_CHECKS.contains(&m.id) {
            min_sdk.push(m.id);
        } else if CLASS_LOOKUP.contains(&m.id) && class_lookup.get_or_insert_with(|| class_lookup_undecidable(cfg)).is_some() {
            kept_class.push(m.id);
        } else if library.contains(m.id) {
            handed_typed += usize::from(t || model);
            lib.insert(m.id, m);
        } else {
            handed_typed += usize::from(t || model);
            core.insert(m.id, ());
        }
    }
    let mut notes = Vec::new();
    if !cfg.types_enabled {
        notes.push("Types are off (--no-types or [types] enabled = false): the checks that need them stay with lint.".into());
    } else if no_libraries && kept_typed > 0 {
        notes.push(format!("No .greenlight/model and no --classpath: the {kept_typed} active checks that need the libraries' types find less without them, so they stay with lint. Run `greenlight model` to hand them off too."));
    } else if opts.keep_typed && kept_typed > 0 {
        notes.push(format!("The {kept_typed} active checks that need types stay with lint so its report fills the places greenlight is silent on Unknown (pass --include-typed to hand them off too)."));
    }
    if let Some(m) = incomplete {
        let modules = m.incomplete_modules();
        let at = match modules.len() {
            0 => format!("for the build as a whole ({})", m.failed_by_module().build.iter().map(|(w, _)| *w).collect::<Vec<_>>().join(", ")),
            1 => format!("for {}", modules[0]),
            n => format!("for {n} modules ({})", crate::model::some_names(&modules, 10)),
        };
        let kept = if kept_incomplete > 0 {
            format!(" greenlight finds less there: the {kept_incomplete} active checks that need types or read the model stay with lint.")
        } else {
            String::new()
        };
        notes.push(format!(".greenlight/model is incomplete: Gradle could not resolve everything {at} when it was made.{kept} Fix the build, then run `greenlight model` again and make this list again."));
    }
    if kept_model > 0 {
        notes.push(format!("No .greenlight/model: the {kept_model} active checks that read it find less or nothing without it, so they stay with lint. Run `greenlight model` to hand them off too."));
    }
    if handed_typed > 0 {
        let with = if cfg.model.is_some() { ".greenlight/model" } else { "--classpath" };
        notes.push(format!("Made with {with}: the {handed_typed} handed-off checks that need the libraries' types or the model run fully only with it. The job that runs `greenlight check` needs it too; if it has none, make this list without it."));
    }
    if let (true, Some(file)) = (kept_java > 0, &java) {
        notes.push(format!("The project has .java sources lint checks ({file}, and maybe more), which greenlight does not read: the {kept_java} checks of Kotlin sources stay with lint, which checks Java with them. A .java file outside every module's source directories does not count; one that should not, `exclude` it."));
    }
    if let (true, Some(file)) = (kept_package_info > 0, &package_info) {
        notes.push(format!("{file} annotates its package, and greenlight does not read Java: it reports no call into that package, while lint may (the file is excluded, or outside the source sets lint reads). The {kept_package_info} checks of Kotlin sources that need types stay with lint."));
    }
    if kept_groovy > 0 {
        notes.push(format!("The project has Groovy build scripts (build.gradle), which greenlight does not read: the {kept_groovy} checks of build scripts stay with lint."));
    }
    if !kept_gradle.is_empty() {
        notes.push(format!("{} stay with lint: ported from lint's GradleScanner, they are handed only the dependency declarations and the calls of the dependency blocks of Kotlin build scripts, where lint hands the original every property assignment and every call of every build script.", kept_gradle.join(", ")));
    }
    if !kept_libraries.is_empty() {
        notes.push(format!("{} stay with lint: greenlight reports only the libraries that a build script or version catalog names.", kept_libraries.join(", ")));
    }
    let unknown: Vec<&str> = opts.keep.iter().map(String::as_str).filter(|k| !kept.contains(k)).collect();
    if !kept.is_empty() {
        notes.push(format!("--keep: {} stay with lint.", kept.join(", ")));
    }
    if !unknown.is_empty() {
        notes.push(format!("--keep: {} not active in greenlight here, so with lint anyway.", unknown.join(", ")));
    }
    if stale > 0 {
        notes.push(format!("The model is out of date for some modules: {stale} checks held there stay with lint. Run `greenlight model`."));
    }
    if !min_sdk.is_empty() {
        notes.push(format!("minSdk is not known for every Android module (from [lint] min-sdk or the model): {} stay with lint.", min_sdk.join(", ")));
    }
    if let (false, Some(Some(why))) = (kept_class.is_empty(), &class_lookup) {
        notes.push(format!(
            "{} stay with lint: greenlight decides whether a class an XML file names exists only where the model says all that lint's lookup sees, and {why}.",
            kept_class.join(", ")
        ));
    }
    if !cfg.lint_include.is_empty() || !cfg.lint_exclude.is_empty() || !cfg.include.is_empty() || !cfg.exclude.is_empty() {
        notes.push("greenlight.toml or the command line narrows the files greenlight checks (include / exclude): lint skips these issues in the files left out too.".into());
    }
    let mut by_module = Vec::new();
    let model = cfg.model.as_deref().filter(|m| m.modules.iter().any(|md| md.lint_jars.is_some()));
    match model {
        None if !lib.is_empty() => notes.push(format!(
            "{} checks of libraries' lint.jars stay with lint: no model says which modules have those lint.jars, and lint reports UnknownIssueId for an id it does not know. Run `greenlight model`.",
            lib.len()
        )),
        None => {}
        Some(model) => {
            let mut jars = crate::lintjars::Jars::default();
            let mut unknown = Vec::new();
            for md in &model.modules {
                let Some(ids) = &md.lint_jars else {
                    unknown.push(md.path.as_str());
                    continue;
                };
                // As `lintjars::gate` keeps a finding: a lint.jar of the module has the id (or one
                // that cannot be read).
                let have: Vec<&'static str> = lib
                    .iter()
                    .filter(|(id, m)| ids.iter().any(|&j| model.lint_jars.get(j).and_then(|a| jars.get(&a.path)).is_none_or(|jar| jar.names.contains(**id) || m.aliases.iter().any(|a| jar.names.contains(*a)))))
                    .map(|(id, _)| *id)
                    .collect();
                if !have.is_empty() {
                    by_module.push((md.path.clone(), have));
                }
            }
            if !unknown.is_empty() && !lib.is_empty() {
                notes.push(format!(
                    "The model does not say which lint.jars {} modules have ({}): the checks of libraries' lint.jars stay with lint there.",
                    unknown.len(),
                    crate::model::some_names(&unknown, 10)
                ));
            }
        }
    }
    by_module.sort();
    for never in NEVER {
        core.remove(never);
        by_module.iter_mut().for_each(|(_, ids)| ids.retain(|id| id != never));
    }
    // The lint the list is for: --lint-version, or the lowest AGP version the model records.
    let version = match &opts.lint_version {
        Some(v) => Some((*v, VersionFrom::Flag)),
        None => cfg.model.as_deref().and_then(|m| {
            m.modules
                .iter()
                .filter_map(|md| md.agp.as_deref().and_then(|a| LintVersion::parse(a).ok().map(|v| (v, a, md.path.as_str()))))
                .min_by_key(|(v, _, _)| *v)
                .map(|(v, a, path)| (v, VersionFrom::Model(a.to_string(), path.to_string())))
        }),
    };
    let mut ids: Vec<&'static str> = core.into_keys().collect();
    let (mut left_out, mut renamed) = (Vec::new(), Vec::new());
    if let Some((v, _)) = &version {
        ids = ids
            .into_iter()
            .filter_map(|id| match since(id) {
                Some((first, older)) if *v < first => {
                    left_out.push(id);
                    older.inspect(|o| renamed.push((id, *o)))
                }
                _ => Some(id),
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
    }
    Handoff { ids, by_module, notes, version, left_out, renamed }
}

/// What the output says of the lint version, as notes: the version the list was made for and what
/// it left out, or, without one, which ids an older lint does not know and what does about it.
pub fn version_notes(h: &Handoff, format: Format) -> Vec<String> {
    let mut notes = Vec::new();
    let (since_rows, _) = h.versioned();
    match &h.version {
        Some((v, from)) => {
            let from = match from {
                VersionFrom::Flag => "--lint-version".to_string(),
                VersionFrom::Model(agp, path) => format!("the lowest version of the Android Gradle plugin .greenlight/model records ({agp}, in {path}; --lint-version sets another)"),
            };
            notes.push(format!("Made for AGP {v}'s lint: {from}."));
            if *v < FLOOR {
                notes.push(format!("greenlight knows which lint has which id only from AGP {FLOOR} on: the list is as for {FLOOR}'s lint, and an older lint may not know some of its ids."));
            }
            if !h.left_out.is_empty() {
                let mut s = format!("AGP {v}'s lint does not know {}: left out, as a lint reports UnknownIssueId for an id it does not know.", h.left_out.join(", "));
                for (id, older) in &h.renamed {
                    s.push_str(&format!(" It has {id} as {older}: that is disabled instead."));
                }
                notes.push(s);
            }
        }
        None if format != Format::InitScript && !since_rows.is_empty() => {
            let rows: Vec<String> = since_rows.iter().map(|(id, v, _)| format!("{id} ({v})")).collect();
            notes.push(format!(
                "Not every lint knows these ids (the AGP version whose lint has each first): {}. An older lint reports UnknownIssueId for each it does not know: make the list with --lint-version for the AGP version the build applies.",
                rows.join(", ")
            ));
        }
        None => {}
    }
    notes
}

/// The issues of lint's `MissingClassDetector`: whether a class an XML file names exists, and
/// what lint checks of one it finds. greenlight's answer is lint's only where the model says all
/// that lint's lookup sees (`missing_class::undecidable`); elsewhere it is silent on a class it
/// cannot see, which lint may report missing or check.
pub const CLASS_LOOKUP: [&str; 3] = ["MissingClass", "Instantiatable", "InnerclassSeparator"];

/// Why greenlight's answer to [`CLASS_LOOKUP`] may not be the lint run's somewhere in the project
/// (`None`: it is lint's everywhere): `missing_class::undecidable`, the predicate `check` decides
/// by, for some Android module. That predicate judges each module by its debug variants, so the
/// hand-off is for a debug lint run (`lintDebug`, `lint<Flavor>Debug`); XML of a source set no
/// debug variant builds (`src/release/res/layout`), which `check` leaves alone, keeps them with
/// lint too (`missing_class::unjudged_xml`).
fn class_lookup_undecidable(cfg: &crate::config::Config) -> Option<String> {
    let Some(model) = cfg.model.as_deref() else {
        return Some("there is no .greenlight/model".into());
    };
    let narrowed = cfg.narrows_walk();
    let scope = crate::rules::lint::missing_class::RunScope::new(&cfg.root, narrowed.as_deref());
    let android = |m: &crate::model::Module| m.kind.is_some() || !m.boot.is_empty() || m.source_dirs.iter().any(|d| d.kind == "res" || d.kind == "manifest");
    let mut why: Vec<String> = Vec::new();
    for m in model.modules.iter().filter(|m| android(m)) {
        let w = crate::rules::lint::missing_class::undecidable(model, m, &scope).or_else(|| crate::rules::lint::missing_class::unjudged_xml(m, &cfg.root));
        if let Some(w) = w {
            if !why.contains(&w) {
                why.push(w);
            }
            if narrowed.is_some() {
                break;
            }
        }
    }
    match why.len() {
        0 => None,
        1 => why.pop(),
        n => Some(format!("{} (and {} more such reasons)", why[0], n - 1)),
    }
}

/// What the project has that greenlight does not read and lint does: the first `.java` file
/// lint would analyse (relative to the root), and whether there are Groovy module scripts
/// (`build.gradle`). A `.java` file counts only in a module's source directories: the Java and
/// Kotlin ones the model records (`src-dir`), or `<module>/src/` for a module it records none
/// for, or without a model (a module being a directory with a build script; the whole tree when
/// there is none). Files `exclude`
/// names, build outputs and hidden directories aside: a tool's source outside every module
/// (`tools/x/X.java`) is not lint's.
fn unread_files(cfg: &crate::config::Config) -> (Option<String>, bool) {
    let root = cfg.root.as_path();
    let mut module_dirs: Vec<String> = Vec::new();
    let mut groovy = false;
    walk(root, root, &mut |rel, name| {
        if name == "build.gradle" || name == "build.gradle.kts" {
            groovy |= name == "build.gradle";
            module_dirs.push(rel.rsplit_once('/').map_or("", |(d, _)| d).to_string());
        }
        true
    });
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    match cfg.model.as_deref() {
        Some(model) => {
            for m in &model.modules {
                let recorded: Vec<&str> = m.source_dirs.iter().filter(|d| d.kind == "java" || d.kind == "kotlin").map(|d| d.path.as_str()).collect();
                if recorded.is_empty() {
                    dirs.push(root.join(&m.dir).join("src"));
                } else {
                    dirs.extend(recorded.iter().map(|p| root.join(p)));
                }
            }
        }
        // No Gradle module at all (lint run on a directory): the whole tree.
        None if module_dirs.is_empty() => dirs.push(root.to_path_buf()),
        None => dirs.extend(module_dirs.iter().map(|d| root.join(d).join("src"))),
    }
    let excluded = |rel: &str| cfg.exclude.iter().any(|g| crate::glob::glob_match(g.as_bytes(), rel.as_bytes()));
    let mut java: Option<String> = None;
    for d in dirs {
        walk(root, &d, &mut |rel, name| {
            if name.ends_with(".java") && !excluded(rel) {
                java = Some(rel.to_string());
                return false;
            }
            true
        });
        if java.is_some() {
            break;
        }
    }
    (java, groovy)
}

/// Visits the files under `dir` in name order, with their path relative to `root`
/// (`/`-separated) and their name, until `visit` answers `false`. The directories the engine's walk
/// leaves out are skipped (`crate::skipped`), but not a `build` below a `src`, which may be a package
/// even where the engine takes it for output: a Java file too many only leaves more with lint. The
/// typed lint checks look for `package-info.java` with it too
/// (`lint::types::annotated_package_infos`), so that the two agree on what the tree holds.
pub(crate) fn walk(root: &std::path::Path, dir: &std::path::Path, visit: &mut dyn FnMut(&str, &str) -> bool) -> bool {
    walk_in(&crate::skipped::Skipped::new(root), root, dir, visit)
}

fn walk_in(skipped: &crate::skipped::Skipped, root: &std::path::Path, dir: &std::path::Path, visit: &mut dyn FnMut(&str, &str) -> bool) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else { return true };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let Ok(ft) = e.file_type() else { continue };
        let path = e.path();
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if ft.is_dir() {
            let may_be_package = name == "build" && rel.split('/').any(|c| c == "src");
            if !may_be_package && skipped.skips(dir, &rel, name) {
                continue;
            }
            if !walk_in(skipped, root, &path, visit) {
                return false;
            }
        } else if !visit(&rel, name) {
            return false;
        }
    }
    true
}

/// Where lint writes a module's XML report for `lintDebug`.
const REPORT: &str = "build/reports/lint-results-debug.xml";

/// The comment the init script and the Gradle snippet open with, one line each.
fn preamble(h: &Handoff, format: Format) -> Vec<String> {
    let per_module = h.by_module.iter().map(|(_, ids)| ids.len()).sum::<usize>();
    let (flag, run) = match format {
        Format::InitScript => ("init-script", "./gradlew lintDebug -I greenlight-lint.init.gradle"),
        _ => ("gradle-kts", "./gradlew lintDebug"),
    };
    let what = if per_module > 0 {
        format!("{} ids, and {per_module} checks of libraries' lint.jars in the modules that have them", h.ids.len())
    } else {
        format!("{} ids", h.ids.len())
    };
    let mut paras = vec![
        format!("greenlight {} lint hand-off: `greenlight rules --lint-handoff --format {flag}`.", env!("CARGO_PKG_VERSION")),
        format!(
            "Disables the lint issues greenlight checks itself under this configuration ({what}), so lint runs only the others, as the project's lint.xml and lint {{ }} decide. Sets abortOnError = false: greenlight gates the report. A lint baseline the build sets stays in effect (AGP cannot unset it): take it over with `greenlight baseline --import lint-baseline.xml` and remove it from the build."
        ),
        format!("  {run}"),
        format!("lintDebug runs in each Android module without product flavors, and writes {REPORT} there, with absolute paths. A module with flavors has only lint<Flavor>Debug (build/reports/lint-results-<flavor>Debug.xml), and a com.android.lint module only lint (build/reports/lint-results.xml): name those tasks too, or lint does not run there, and --require-imports does not notice. Read the reports back in the same job:"),
        "  greenlight check . --imported-only --require-imports --import-lint '**/build/reports/lint-results*.xml'".into(),
        "or name each one in greenlight.toml:".into(),
        format!("  [import]\n  lint = [\"app/{REPORT}\"]\n  required = true"),
        match format {
            Format::InitScript => format!(
                "The ids are AGP {TARGET}'s lint's. A lint that does not know one reports UnknownIssueId at the module's build file, so the script reads the version of the Android Gradle plugin each module applies and leaves out the ids that version's lint does not know (greenlightSince; at --info it says which). Where it cannot read the version, it {}. It never disables UnknownIssueId itself: one for an id of the project's own lint options is still reported.",
                match &h.version {
                    Some((v, _)) => format!("takes {v}, the version the list was made for"),
                    None => "disables them all".into(),
                }
            ),
            _ => format!(
                "The ids are AGP {TARGET}'s lint's{}. A lint that does not know one reports UnknownIssueId at the module's build file. UnknownIssueId itself is never disabled: one for an id of the project's own lint options is still reported.",
                match &h.version {
                    Some((v, _)) => format!(", less those AGP {v}'s lint does not know"),
                    None => String::new(),
                }
            ),
        },
    ];
    paras.extend(h.notes.iter().chain(version_notes(h, format).iter()).map(|n| format!("Note: {n}")));
    let mut l = Vec::new();
    for (i, p) in paras.iter().enumerate() {
        if i > 0 {
            l.push(String::new());
        }
        if p.starts_with("  ") {
            l.extend(p.lines().map(str::to_string));
        } else {
            wrap(p, 96, &mut l);
        }
    }
    l
}

/// `text` in lines of at most `width` columns, broken at spaces.
fn wrap(text: &str, width: usize, out: &mut Vec<String>) {
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    out.push(line);
}

fn groovy(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn kotlin(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$"))
}

/// The hand-off in `format`.
pub fn render(h: &Handoff, format: Format) -> String {
    let mut out = String::new();
    match format {
        Format::Ids => {
            for id in &h.ids {
                out.push_str(id);
                out.push('\n');
            }
        }
        Format::InitScript => {
            for l in preamble(h, format) {
                out.push_str(if l.is_empty() { "//" } else { "// " });
                out.push_str(&l);
                out.push('\n');
            }
            out.push_str("\ndef greenlightSkip = [\n");
            for id in &h.ids {
                out.push_str(&format!("    {},\n", groovy(id)));
            }
            out.push_str("]\n// Per Gradle project: the checks of libraries' lint.jars greenlight checks there.\n");
            if h.by_module.is_empty() {
                out.push_str("def greenlightSkipIn = [:]\n");
            } else {
                out.push_str("def greenlightSkipIn = [\n");
                for (path, ids) in &h.by_module {
                    let ids: Vec<String> = ids.iter().map(|i| groovy(i)).collect();
                    out.push_str(&format!("    {}: [{}],\n", groovy(path), ids.join(", ")));
                }
                out.push_str("]\n");
            }
            let (since_rows, until_rows) = h.versioned();
            out.push_str("// The ids above that not every lint knows: the first AGP version whose lint has each, and the name\n// an older lint has it under.\n");
            if since_rows.is_empty() {
                out.push_str("def greenlightSince = [:]\n");
            } else {
                out.push_str("def greenlightSince = [\n");
                for (id, v, older) in &since_rows {
                    let older = older.map(|o| format!(", {}", groovy(o))).unwrap_or_default();
                    out.push_str(&format!("    {}: ['{v}'{older}],\n", groovy(id)));
                }
                out.push_str("]\n");
            }
            out.push_str("// Those an older lint has under another name: the AGP version from which lint has only the new one.\n");
            if until_rows.is_empty() {
                out.push_str("def greenlightUntil = [:]\n");
            } else {
                out.push_str("def greenlightUntil = [\n");
                for (id, v, new) in &until_rows {
                    out.push_str(&format!("    {}: ['{v}', {}],\n", groovy(id), groovy(new)));
                }
                out.push_str("]\n");
            }
            out.push_str("// The AGP version taken where a module's cannot be read: the one the list was made for, if any.\n");
            match &h.version {
                Some((v, _)) => out.push_str(&format!("def greenlightVersion = '{v}'\n")),
                None => out.push_str("def greenlightVersion = null\n"),
            }
            out.push_str(INIT_BODY);
        }
        Format::GradleKts => {
            for l in preamble(h, format) {
                out.push_str(if l.is_empty() { "//" } else { "// " });
                out.push_str(&l);
                out.push('\n');
            }
            out.push_str("//\n// In each Android module's build.gradle.kts (a com.android.lint module: the lint { } block alone).\n");
            out.push_str("// A module that gets its lint options from a convention plugin needs them there instead.\n");
            for (path, ids) in &h.by_module {
                let ids: Vec<String> = ids.iter().map(|i| kotlin(i)).collect();
                out.push_str(&format!("// In {path} also: disable += listOf({})\n", ids.join(", ")));
            }
            out.push_str("android {\n    lint {\n        disable += listOf(\n");
            for id in &h.ids {
                out.push_str(&format!("            {},\n", kotlin(id)));
            }
            out.push_str("        )\n        abortOnError = false\n    }\n}\n");
        }
    }
    out
}

/// The init script after its lists: the hooks as measured (docs/TWO-TIER-CI-PLAN.md, WP3).
const INIT_BODY: &str = "\
// [major, minor] of the Android Gradle plugin a project applies (`plugin` is one of its plugins),
// or null: androidComponents.pluginVersion, else com.android.Version through the plugin's class
// loader (a com.android.lint module has no androidComponents).
def greenlightAgp = { Project p, Object plugin ->
    try {
        def components = p.extensions.findByName('androidComponents')
        if (components != null) {
            def v = components.pluginVersion
            return [v.major as int, v.minor as int]
        }
    } catch (Throwable ignored) {}
    try {
        def s = String.valueOf(plugin.class.classLoader.loadClass('com.android.Version').getField('ANDROID_GRADLE_PLUGIN_VERSION').get(null))
        def m = s =~ /^(\\d+)\\.(\\d+)/
        if (m.find()) {
            return [m.group(1) as int, m.group(2) as int]
        }
    } catch (Throwable ignored) {}
    null
}
// Whether version `v` ([major, minor]) is older than `line` ('9.5').
def greenlightOlder = { List v, String line ->
    def l = line.tokenize('.').collect { it as int }
    v[0] < l[0] || (v[0] == l[0] && v[1] < l[1])
}
// The ids to disable in `p`: those its lint knows, an older name in place of a new one. Anything
// unexpected disables them all, as before there was a filter: it never fails the build.
def greenlightIds = { Project p, Object plugin ->
    def ids = greenlightSkip + (greenlightSkipIn[p.path] ?: [])
    try {
        def v = greenlightAgp(p, plugin) ?: (greenlightVersion == null ? null : greenlightVersion.tokenize('.').collect { it as int })
        if (v == null) {
            p.logger.info(\"greenlight: ${p.path}: the Android Gradle plugin's version is not known; all ${ids.size()} ids disabled\")
            return ids
        }
        def out = []
        def left = []
        ids.each { id ->
            def since = greenlightSince[id]
            def until = greenlightUntil[id]
            if (since != null && greenlightOlder(v, since[0])) {
                left << id
                if (since.size() > 1) {
                    out << since[1]
                }
            } else if (until != null && !greenlightOlder(v, until[0])) {
                left << id
                out << until[1]
            } else {
                out << id
            }
        }
        if (!left.isEmpty()) {
            p.logger.info(\"greenlight: ${p.path}: AGP ${v[0]}.${v[1]}'s lint does not know ${left.join(', ')}: not disabled (an older name, if it has one, is)\")
        }
        return out.unique()
    } catch (Throwable t) {
        p.logger.info(\"greenlight: ${p.path}: ${t}; all ${ids.size()} ids disabled\")
        return ids
    }
}
def greenlightLint = { Project p ->
    // Android modules: finalizeDsl runs after the module's own android { lint { } }, and survives
    // a disable.clear() there (afterEvaluate is too late on AGP 9).
    ['com.android.application', 'com.android.library', 'com.android.dynamic-feature', 'com.android.test'].each { id ->
        p.plugins.withId(id) { plugin ->
            def ids = greenlightIds(p, plugin)
            p.extensions.getByName('androidComponents').finalizeDsl { dsl ->
                dsl.lint.disable.addAll(ids)
                dsl.lint.abortOnError = false
            }
        }
    }
    // JVM modules with the com.android.lint plugin: no androidComponents; the extension is lint.
    p.plugins.withId('com.android.lint') { plugin ->
        p.afterEvaluate {
            def options = p.extensions.getByName('lint')
            options.disable.addAll(greenlightIds(p, plugin))
            options.abortOnError = false
        }
    }
}
// Gradle 8.8+: beforeProject touches only the project it runs for, as Isolated Projects requires.
if (gradle.metaClass.respondsTo(gradle, 'getLifecycle') || gradle.hasProperty('lifecycle')) {
    gradle.lifecycle.beforeProject(greenlightLint)
} else {
    gradle.allprojects(greenlightLint)
}
";

#[cfg(test)]
mod tests {

    use super::*;

    fn sample() -> Handoff {
        Handoff {
            ids: vec!["DefaultLocale", "HardcodedText"],
            by_module: vec![(":app".into(), vec!["ModifierNodeInspectableProperties"])],
            notes: vec!["--keep: NewApi stay with lint.".into()],
            ..Default::default()
        }
    }

    fn write(path: &std::path::Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn java_counts_only_in_a_modules_sources_and_not_excluded() {
        let dir = std::env::temp_dir().join(format!("greenlight-handoff-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = |exclude: &[&str]| {
            let mut c = crate::config::Config::new(dir.clone());
            c.exclude = exclude.iter().map(|s| s.to_string()).collect();
            c
        };
        write(&dir.join("app/build.gradle.kts"), "");
        write(&dir.join("app/build/generated/G.java"), "class G {}\n");
        // A tool's source outside every module (HomeSafe's `tools/preview-server`).
        write(&dir.join("tools/preview-server/PreviewServer.java"), "class P {}\n");
        assert_eq!(unread_files(&cfg(&[])), (None, false));
        // A package named `build` is a package, not a build output.
        write(&dir.join("app/src/main/java/a/build/J.java"), "class J {}\n");
        assert_eq!(unread_files(&cfg(&[])), (Some("app/src/main/java/a/build/J.java".into()), false));
        assert_eq!(unread_files(&cfg(&["app/src/main/java/**"])), (None, false));
        write(&dir.join("lib/build.gradle"), "");
        assert_eq!(unread_files(&cfg(&["**/*.java"])).1, true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn with_a_model_java_counts_in_the_source_dirs_it_records() {
        use crate::model::{Model, Module, SourceDir};
        let dir = std::env::temp_dir().join(format!("greenlight-handoff-unread-model-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let src = |path: &str| SourceDir { set: "main".into(), kind: "java".into(), path: path.into() };
        let model = Model {
            modules: vec![
                Module { path: ":app".into(), dir: "app".into(), source_dirs: vec![src("app/src/main/java")], ..Default::default() },
                // A module the model records no source directories for (a KMP module).
                Module { path: ":shared".into(), dir: "shared".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        let mut cfg = crate::config::Config::new(dir.clone());
        cfg.model = Some(std::sync::Arc::new(model));
        write(&dir.join("app/src/unused/java/U.java"), "class U {}\n");
        assert_eq!(unread_files(&cfg).0, None);
        write(&dir.join("shared/src/androidMain/java/S.java"), "class S {}\n");
        assert_eq!(unread_files(&cfg).0.as_deref(), Some("shared/src/androidMain/java/S.java"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An annotated `package-info.java` the hand-off does not count as Java (excluded, or outside
    /// every source set): greenlight leaves calls into its package unreported while lint reports
    /// them (lint 9.3.2, `CheckResult` with `@Deprecated package p;` in either place), so the
    /// checks that need types stay with lint; the others do not.
    #[test]
    fn an_uncounted_annotated_package_info_keeps_the_typed_checks_with_lint() {
        let dir = std::env::temp_dir().join(format!("greenlight-handoff-package-info-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write(&dir.join("app/build.gradle.kts"), "");
        write(&dir.join("app/src/main/kotlin/q/Other.kt"), "package q\n\nimport p.Api\n\nfun other(a: Api) {\n    a.compute()\n}\n");
        let plan_with = |exclude: &[&str]| {
            let mut cfg = crate::config::Config::new(dir.clone());
            cfg.only = vec!["CheckResult".into(), "SdCardPath".into()];
            cfg.exclude = exclude.iter().map(|s| s.to_string()).collect();
            cfg.classpath = vec![dir.join("annotation-jvm.jar")];
            plan(&Engine::new(cfg), &Options::default())
        };
        let excluded = ["**/package-info.java"];
        assert_eq!(plan_with(&excluded).ids, ["CheckResult", "SdCardPath"], "no package-info.java");
        // In a source set and excluded: lint reads it.
        write(&dir.join("app/src/main/java/p/package-info.java"), "@Deprecated\npackage p;\n");
        let h = plan_with(&excluded);
        assert_eq!(h.ids, ["SdCardPath"], "{:?}", h.notes);
        assert!(h.notes.iter().any(|n| n.starts_with("app/src/main/java/p/package-info.java annotates its package")), "{:?}", h.notes);
        // Not excluded: Java lint reads, and every check of Kotlin stays with lint.
        assert!(plan_with(&[]).ids.is_empty());
        // Without a package annotation it changes nothing.
        write(&dir.join("app/src/main/java/p/package-info.java"), "package p;\n");
        assert_eq!(plan_with(&excluded).ids, ["CheckResult", "SdCardPath"]);
        std::fs::remove_file(dir.join("app/src/main/java/p/package-info.java")).unwrap();
        // Outside every source set: lint does not read it, greenlight still counts it.
        write(&dir.join("tools/gen/p/package-info.java"), "@Deprecated\npackage p;\n");
        assert_eq!(plan_with(&[]).ids, ["SdCardPath"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_are_one_per_line() {
        assert_eq!(render(&sample(), Format::Ids), "DefaultLocale\nHardcodedText\n");
        assert_eq!(render(&Handoff::default(), Format::Ids), "");
    }

    #[test]
    fn the_init_script_lists_the_ids_and_the_modules_library_checks() {
        let s = render(&sample(), Format::InitScript);
        assert!(s.contains("def greenlightSkip = [\n    'DefaultLocale',\n    'HardcodedText',\n]\n"), "{s}");
        assert!(s.contains("def greenlightSkipIn = [\n    ':app': ['ModifierNodeInspectableProperties'],\n]\n"), "{s}");
        assert!(s.contains("// Disables the lint issues greenlight checks itself under this configuration (2 ids, and 1 checks\n// of libraries' lint.jars in the modules that have them), so lint runs only the others, as the\n"), "{s}");
        assert!(s.contains("// Note: --keep: NewApi stay with lint.\n"), "{s}");
        assert!(s.ends_with(INIT_BODY));
        let empty = render(&Handoff::default(), Format::InitScript);
        assert!(empty.contains("def greenlightSkip = [\n]\n") && empty.contains("def greenlightSkipIn = [:]\n"), "{empty}");
    }

    #[test]
    fn the_gradle_snippet_names_the_modules_library_checks_in_a_comment() {
        let s = render(&sample(), Format::GradleKts);
        assert!(s.contains("// In :app also: disable += listOf(\"ModifierNodeInspectableProperties\")\n"), "{s}");
        assert!(s.ends_with("android {\n    lint {\n        disable += listOf(\n            \"DefaultLocale\",\n            \"HardcodedText\",\n        )\n        abortOnError = false\n    }\n}\n"), "{s}");
    }

    /// A model whose `:app` has a lint.jar (unreadable, so taken to have every id, as
    /// `lintjars::gate` takes it) and whose `:lib` has none.
    fn engine(root: &std::path::Path, only: &[&str], jars: bool) -> Engine {
        engine_with(root, only, jars, |_| {})
    }

    /// [`engine`], its model with these `failed` records.
    fn engine_failed(root: &std::path::Path, only: &[&str], jars: bool, failed: Vec<(String, String)>) -> Engine {
        engine_with(root, only, jars, |m| m.failed = failed)
    }

    /// [`engine`], its model changed by `change` first.
    fn engine_with(root: &std::path::Path, only: &[&str], jars: bool, change: impl FnOnce(&mut crate::model::Model)) -> Engine {
        use crate::model::{Artifact, Model, Module};
        let mut cfg = crate::config::Config::new(root.to_path_buf());
        cfg.only = only.iter().map(|s| s.to_string()).collect();
        let module = |path: &str, lint_jars: Option<Vec<usize>>| Module { path: path.into(), dir: path[1..].into(), kind: Some("lib".into()), min_sdk: Some(21), lint_jars, ..Default::default() };
        let model = Model {
            lint_jars: vec![Artifact { coordinates: "a:b:1".into(), path: root.join("lint.jar") }],
            modules: vec![module(":app", jars.then(|| vec![0])), module(":lib", jars.then(Vec::new))],
            ..Default::default()
        };
        let mut model = model;
        change(&mut model);
        cfg.model = Some(std::sync::Arc::new(model));
        Engine::new(cfg)
    }

    #[test]
    fn library_checks_are_skipped_only_where_the_model_has_their_lint_jar() {
        let root = std::env::temp_dir().join(format!("greenlight-lint-handoff-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut library: Vec<&str> = crate::lintjars::library_issue_ids().into_iter().collect();
        library.sort_unstable();
        let lib_id = library[0];
        let h = plan(&engine(&root, &["DefaultLocale", lib_id], true), &Options::default());
        assert_eq!(h.ids, ["DefaultLocale"]);
        assert_eq!(h.by_module, [(":app".to_string(), vec![lib_id])]);
        assert!(h.notes.iter().all(|n| n.starts_with("Made with .greenlight/model")), "{:?}", h.notes);
        // No module's lint.jars known: the library check stays with lint everywhere.
        let h = plan(&engine(&root, &["DefaultLocale", lib_id], false), &Options::default());
        assert_eq!(h.ids, ["DefaultLocale"]);
        assert!(h.by_module.is_empty());
        assert!(h.notes.iter().any(|n| n.starts_with("1 checks of libraries' lint.jars stay with lint")), "{:?}", h.notes);
        // --keep wins over the model.
        let h = plan(&engine(&root, &["DefaultLocale", lib_id], true), &Options { keep: vec![lib_id.to_string()], ..Default::default() });
        assert!(h.by_module.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #187: a model with parts missing keeps the checks that need types or read the model with
    /// lint, and says which modules are incomplete; one that does not say which lint.jars some
    /// modules have names them.
    #[test]
    fn an_incomplete_model_keeps_the_typed_checks_with_lint_and_names_its_modules() {
        let root = std::env::temp_dir().join(format!("greenlight-lint-handoff-incomplete-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let only = ["DefaultLocale", "CommitPrefEdits", "MockLocation"];
        let complete = plan(&engine(&root, &only, true), &Options::default());
        assert_eq!(complete.ids, ["CommitPrefEdits", "DefaultLocale", "MockLocation"]);
        let failed = vec![
            (":app debugRuntimeClasspath".to_string(), "Problems writing to Binary store".to_string()),
            (":gone greenlightModel".to_string(), "the task did not run".to_string()),
        ];
        let h = plan(&engine_failed(&root, &only, true, failed), &Options::default());
        assert_eq!(h.ids, ["DefaultLocale"]);
        let note = h.notes.iter().find(|n| n.starts_with(".greenlight/model is incomplete")).expect("a note");
        assert_eq!(
            note,
            ".greenlight/model is incomplete: Gradle could not resolve everything for 2 modules (:app, :gone) when it was made. greenlight finds less there: the 2 active checks that need types or read the model stay with lint. Fix the build, then run `greenlight model` again and make this list again."
        );
        assert!(!h.notes.iter().any(|n| n.starts_with("Made with")), "{:?}", h.notes);
        // Only the build's own part missing (java.base): said as such.
        let h = plan(&engine_failed(&root, &only, true, vec![("java.base".into(), "no jmods".into())]), &Options::default());
        assert!(h.notes.iter().any(|n| n.contains("for the build as a whole (java.base) when")), "{:?}", h.notes);
        // A module whose lint.jars are not known is named.
        let mut library: Vec<&str> = crate::lintjars::library_issue_ids().into_iter().collect();
        library.sort_unstable();
        let h = plan(&engine_with(&root, &["DefaultLocale", library[0]], true, |m| m.modules[1].lint_jars = None), &Options::default());
        assert!(h.notes.iter().any(|n| n.starts_with("The model does not say which lint.jars 1 modules have (:lib): ")), "{:?}", h.notes);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The ids greenlight checks that AGP 9.3's lint does not know: the six of #189 (what AGP
    /// 9.3.2's lint reported UnknownIssueId for), `GuardedBy` and `Immutable`.
    const NOT_IN_9_3: [&str; 8] = ["CompileTimeConstant", "GuardedBy", "Immutable", "MissingExplicitUriGrant", "StaticInitializerThreadConstraint", "SynchronizeOnValueBasedClass", "ThreadPriorityConfusion", "TilePreviews"];

    fn v(major: u32, minor: u32) -> LintVersion {
        LintVersion { major, minor }
    }

    #[test]
    fn lint_versions_read_in_agps_numbering_and_lints() {
        assert_eq!(LintVersion::parse("9.3.2"), Ok(v(9, 3)));
        assert_eq!(LintVersion::parse("8.13"), Ok(v(8, 13)));
        assert_eq!(LintVersion::parse("9.6.0-alpha06"), Ok(v(9, 6)));
        assert_eq!(LintVersion::parse("9.6.0-rc01"), Ok(v(9, 6)));
        assert_eq!(LintVersion::parse("32.3.2"), Ok(v(9, 3)));
        assert_eq!(LintVersion::parse("31.13.0"), Ok(v(8, 13)));
        assert_eq!(LintVersion::parse("32.6.0-alpha02"), Ok(v(9, 6)));
        assert_eq!(LintVersion::parse("30.0"), Ok(v(7, 0)));
        assert_eq!(LintVersion::parse("10.0.0"), Ok(v(10, 0)));
        for bad in ["", "9", "9.", ".3", "9.3.2.1", "9.x", "nine.three", "9.3-", "9.3.2 ", "-9.3", "0.3", "26.1.0", "9.3.2-al pha", "99999999999.1"] {
            let e = LintVersion::parse(bad).unwrap_err();
            assert!(e.contains("--lint-version") && e.contains(&format!("`{bad}`")), "{bad}: {e}");
        }
        assert!(v(8, 13) < v(9, 0) && v(9, 2) < v(9, 10));
        assert_eq!(v(9, 3).to_string(), "9.3");
    }

    /// The table: sorted, of lint ids greenlight knows, each past the floor and up to the target,
    /// an older name an alias of the id; and `NOT_IN_9_3` is exactly the ones past 9.3 among
    /// the ids greenlight checks.
    #[test]
    fn the_since_table_is_sorted_and_of_known_lint_ids() {
        let known: std::collections::HashMap<&str, &RuleMeta> = crate::rules::lint::known().into_iter().map(|(m, _)| (m.id, m)).collect();
        assert!(SINCE.windows(2).all(|w| w[0].0 < w[1].0), "SINCE is not sorted");
        for &(id, (major, minor), older) in SINCE {
            let m = known.get(id).unwrap_or_else(|| panic!("{id} is not a lint id greenlight knows"));
            let at = v(major, minor);
            assert!(FLOOR < at && at <= TARGET, "{id}: {at}");
            assert!(older.is_empty() || m.aliases.contains(&older), "{id}: {older} is not one of its aliases");
            assert!(!NEVER.contains(&id));
        }
        let implemented: Vec<&str> = crate::rules::lint::known().into_iter().filter(|(_, i)| *i).map(|(m, _)| m.id).collect();
        let past_9_3: Vec<&str> = SINCE.iter().filter(|(id, at, _)| v(at.0, at.1) > v(9, 3) && implemented.contains(id)).map(|(id, _, _)| *id).collect();
        assert_eq!(past_9_3, NOT_IN_9_3);
        assert_eq!(since("TilePreviews"), Some((v(9, 5), Some("SquareAndRoundTilePreviews"))));
        assert_eq!(since("DefaultLocale"), None);
    }

    /// The ids of #189 and a few that AGP 8.13's lint has, in an [`engine`] whose modules record
    /// these AGP versions.
    fn versioned_engine(root: &std::path::Path, agp: &[Option<&str>]) -> Engine {
        let only: Vec<&str> = NOT_IN_9_3.iter().copied().chain(["DefaultLocale", "HardcodedText", "InvalidManifestAttribute", "NotShrinkingResources"]).collect();
        let agp: Vec<Option<String>> = agp.iter().map(|a| a.map(str::to_string)).collect();
        engine_with(root, &only, false, |m| {
            for (md, a) in m.modules.iter_mut().zip(agp) {
                md.agp = a;
            }
        })
    }

    #[test]
    fn a_lint_version_leaves_out_the_ids_its_lint_does_not_know() {
        let root = std::env::temp_dir().join(format!("greenlight-lint-handoff-version-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let engine = versioned_engine(&root, &[None, None]);
        let all = plan(&engine, &Options::default());
        for id in NOT_IN_9_3.iter().chain(&["DefaultLocale", "HardcodedText", "InvalidManifestAttribute", "NotShrinkingResources"]) {
            assert!(all.ids.contains(id), "{id} not handed off: {:?} {:?}", all.ids, all.notes);
        }
        assert_eq!(all.version, None);
        assert!(all.left_out.is_empty());
        // Without a version, the static formats say which ids not every lint knows.
        let notes = version_notes(&all, Format::Ids);
        assert!(notes.len() == 1 && notes[0].contains("TilePreviews (9.5)") && notes[0].contains("InvalidManifestAttribute (9.0)") && notes[0].contains("--lint-version"), "{notes:?}");
        assert!(version_notes(&all, Format::InitScript).is_empty());

        let h = plan(&engine, &Options { lint_version: Some(LintVersion::parse("9.3.2").unwrap()), ..Default::default() });
        assert_eq!(h.version, Some((v(9, 3), VersionFrom::Flag)));
        assert_eq!(h.left_out, NOT_IN_9_3);
        assert_eq!(h.renamed, [("TilePreviews", "SquareAndRoundTilePreviews")]);
        for id in NOT_IN_9_3 {
            assert!(!h.ids.contains(&id), "{id}");
        }
        assert_eq!(h.ids, ["DefaultLocale", "HardcodedText", "InvalidManifestAttribute", "NotShrinkingResources", "SquareAndRoundTilePreviews"]);
        let notes = version_notes(&h, Format::GradleKts).join("\n");
        assert!(notes.contains("Made for AGP 9.3's lint: --lint-version."), "{notes}");
        assert!(notes.contains("AGP 9.3's lint does not know CompileTimeConstant, GuardedBy, Immutable, MissingExplicitUriGrant, StaticInitializerThreadConstraint, SynchronizeOnValueBasedClass, ThreadPriorityConfusion, TilePreviews: left out"), "{notes}");
        assert!(notes.contains("It has TilePreviews as SquareAndRoundTilePreviews: that is disabled instead."), "{notes}");
        let ids = render(&h, Format::Ids);
        assert!(!ids.contains("ThreadPriorityConfusion\n") && ids.contains("SquareAndRoundTilePreviews\n"), "{ids}");

        // The floor and below: only what 8.13's lint has, and a note that older is not known.
        let h = plan(&engine, &Options { lint_version: Some(v(8, 12)), ..Default::default() });
        assert_eq!(h.ids, ["DefaultLocale", "HardcodedText", "SquareAndRoundTilePreviews"]);
        assert!(version_notes(&h, Format::Ids).iter().any(|n| n.contains("only from AGP 8.13 on")), "{:?}", version_notes(&h, Format::Ids));
        // The target and past it: everything.
        let h = plan(&engine, &Options { lint_version: Some(v(9, 6)), ..Default::default() });
        assert_eq!(h.ids, all.ids);
        assert!(h.left_out.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_model_gives_the_lowest_agp_version_and_the_flag_wins() {
        let root = std::env::temp_dir().join(format!("greenlight-lint-handoff-model-version-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let engine = versioned_engine(&root, &[Some("9.5.0"), Some("9.3.2")]);
        let h = plan(&engine, &Options::default());
        assert_eq!(h.version, Some((v(9, 3), VersionFrom::Model("9.3.2".into(), ":lib".into()))));
        assert_eq!(h.left_out, NOT_IN_9_3);
        let notes = version_notes(&h, Format::InitScript).join("\n");
        assert!(notes.contains("Made for AGP 9.3's lint: the lowest version of the Android Gradle plugin .greenlight/model records (9.3.2, in :lib; --lint-version sets another)."), "{notes}");
        // --lint-version wins over the model, either way.
        let h = plan(&engine, &Options { lint_version: Some(v(9, 6)), ..Default::default() });
        assert_eq!((h.version.clone(), h.left_out.len()), (Some((v(9, 6), VersionFrom::Flag)), 0));
        let h = plan(&engine, &Options { lint_version: Some(v(9, 4)), ..Default::default() });
        assert_eq!(h.left_out, ["GuardedBy", "Immutable", "MissingExplicitUriGrant", "StaticInitializerThreadConstraint", "SynchronizeOnValueBasedClass", "ThreadPriorityConfusion", "TilePreviews"]);
        // A version the model cannot read, or none, does not count.
        let h = plan(&versioned_engine(&root, &[Some("garbage"), Some("9.5.3")]), &Options::default());
        assert_eq!(h.version, Some((v(9, 5), VersionFrom::Model("9.5.3".into(), ":lib".into()))));
        assert_eq!(h.left_out, ["StaticInitializerThreadConstraint"]);
        assert_eq!(plan(&versioned_engine(&root, &[None, Some("x")]), &Options::default()).version, None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_init_script_carries_the_since_map_and_filters_at_run_time() {
        let h = Handoff { ids: vec!["DefaultLocale", "TilePreviews", "ThreadPriorityConfusion"], ..Default::default() };
        let s = render(&h, Format::InitScript);
        assert!(s.contains("def greenlightSince = [\n    'ThreadPriorityConfusion': ['9.5'],\n    'TilePreviews': ['9.5', 'SquareAndRoundTilePreviews'],\n]\n"), "{s}");
        assert!(s.contains("def greenlightUntil = [:]\n") && s.contains("def greenlightVersion = null\n"), "{s}");
        assert!(s.replace("\n// ", " ").contains("the script reads the version of the Android Gradle plugin each module applies"), "{s}");
        // The run-time filter: AGP's version read, the older ones' ids left out, said at --info.
        for part in ["components.pluginVersion", "com.android.Version", "ANDROID_GRADLE_PLUGIN_VERSION", "greenlightOlder(v, since[0])", "p.logger.info(", "def ids = greenlightIds(p, plugin)", "options.disable.addAll(greenlightIds(p, plugin))"] {
            assert!(s.contains(part), "{part}: {s}");
        }
        // Made for 9.3: the older name listed, and lint 9.5's name in its place from 9.5 on.
        let h = Handoff { ids: vec!["DefaultLocale", "SquareAndRoundTilePreviews"], version: Some((v(9, 3), VersionFrom::Flag)), ..Default::default() };
        let s = render(&h, Format::InitScript);
        assert!(s.contains("def greenlightSince = [:]\n"), "{s}");
        assert!(s.contains("def greenlightUntil = [\n    'SquareAndRoundTilePreviews': ['9.5', 'TilePreviews'],\n]\n"), "{s}");
        assert!(s.contains("def greenlightVersion = '9.3'\n") && s.replace("\n// ", " ").contains("Where it cannot read the version, it takes 9.3, the version the list was made for."), "{s}");
    }

    /// `UnknownIssueId` is never disabled, in any format: one for the project's own lint options
    /// must still be reported.
    #[test]
    fn unknown_issue_id_is_never_disabled() {
        let root = std::env::temp_dir().join(format!("greenlight-lint-handoff-unknown-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for only in [&[][..], &["UnknownIssueId", "DefaultLocale"][..]] {
            for lint_version in [None, Some(v(9, 3)), Some(v(8, 0))] {
                let h = plan(&engine(&root, only, true), &Options { lint_version, keep: vec!["NotAnIssue".into()], ..Default::default() });
                assert!(!h.ids.is_empty());
                for format in [Format::InitScript, Format::GradleKts, Format::Ids] {
                    let out = render(&h, format);
                    let listed: Vec<&str> = out.lines().map(|l| l.trim().trim_end_matches(',').trim_matches(|c| c == '\'' || c == '"')).collect();
                    assert!(!listed.contains(&"UnknownIssueId"), "{format:?}: {out}");
                    assert!(!out.contains("'UnknownIssueId'") && !out.contains("\"UnknownIssueId\""), "{format:?}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lint_xml_is_refused_with_the_reason() {
        assert!(Format::parse("lint-xml").unwrap_err().contains("lintConfig"));
        assert_eq!(Format::parse("ids"), Ok(Format::Ids));
        assert!(Format::parse("yaml").is_err());
    }
}
