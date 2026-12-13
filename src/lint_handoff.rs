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
//!
//! An id stays with lint whenever greenlight would not report it everywhere lint would: a check
//! that is off, one that needs types when they are off or there are no libraries to read (no
//! model, no `--classpath`), one that reads the model when there is none, one held in modules
//! whose model is out of date, the checks that need types or read the model while the model is
//! incomplete (Gradle could not resolve everything when it was made), the minSdk checks while
//! minSdk is not known, the checks of Kotlin sources when the project has `.java` files lint
//! checks (in a module's source directories), and those of build scripts when it has a Groovy
//! `build.gradle`.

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

/// `--keep-typed`, `--keep ID,...`.
#[derive(Default, Clone, Debug)]
pub struct Options {
    /// Leave the checks that need types in the lint run: its report fills the places they are
    /// silent (`docs/KNOWN-GAPS.md`).
    pub keep_typed: bool,
    /// Leave these ids in the lint run.
    pub keep: Vec<String>,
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
    let mut at = engine.registry.kt.len();
    for c in &engine.registry.checks {
        let n = c.issues().len();
        if c.reads_classpath() {
            typed[at..at + n].iter_mut().for_each(|t| *t = true);
        }
        needs_model[at..at + n].iter_mut().for_each(|t| *t = c.wants_model());
        reads_kotlin[at..at + n].iter_mut().for_each(|t| *t = !c.kinds().is_empty() || c.wants_kt_file() || !c.sem_kinds().is_empty() || c.wants_sem_file());
        reads_scripts[at..at + n].iter_mut().for_each(|t| *t = !c.gradle_kinds().is_empty() || c.wants_scripts());
        at += n;
    }
    let (java, groovy) = unread_files(cfg);
    let library = crate::lintjars::library_issue_ids();
    let min_sdk_unknown = !cfg.min_sdk_known && cfg.model.as_deref().is_none_or(|m| m.modules.iter().any(|md| md.kind.is_some() && md.min_sdk.is_none()));
    let mut core: BTreeMap<&'static str, ()> = BTreeMap::new();
    let mut lib: BTreeMap<&'static str, &'static RuleMeta> = BTreeMap::new();
    let (mut kept, mut kept_typed, mut kept_model, mut stale, mut min_sdk) = (Vec::new(), 0usize, 0usize, 0usize, Vec::new());
    let (mut kept_java, mut kept_groovy, mut handed_typed) = (0usize, 0usize, 0usize);
    // Without the libraries the checks that need types find less (`CommitPrefEdits` misses
    // `getSharedPreferences(..).edit()`): they stay with lint, as with --keep-typed. Without the
    // model, the checks that read it say nothing (`MockLocation`).
    let no_libraries = cfg.classpath.is_empty() && cfg.model.is_none();
    // A model `greenlight model` wrote with parts missing: greenlight knows less of the libraries
    // of the modules Gradle could not resolve (or of none, without java.base), so the checks that
    // need types or read the model stay with lint, wherever they would report.
    let incomplete = cfg.model.as_deref().filter(|m| !m.failed.is_empty());
    let mut kept_incomplete = 0usize;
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
        } else if t && (opts.keep_typed || no_libraries) {
            kept_typed += 1;
        } else if (t || model) && incomplete.is_some() {
            kept_incomplete += 1;
        } else if model && cfg.model.is_none() {
            kept_model += 1;
        } else if java.is_some() && reads_kotlin.get(i).copied().unwrap_or(false) {
            // Lint's detectors read Java as they read Kotlin; greenlight reads no Java.
            kept_java += 1;
        } else if groovy && reads_scripts.get(i).copied().unwrap_or(false) {
            kept_groovy += 1;
        } else if engine.stale_held_rule(i) {
            stale += 1;
        } else if min_sdk_unknown && MIN_SDK_CHECKS.contains(&m.id) {
            min_sdk.push(m.id);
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
    } else if opts.keep_typed {
        notes.push(format!("--keep-typed: the {kept_typed} active checks that need types stay with lint too."));
    } else if kept_typed > 0 {
        notes.push(format!("No .greenlight/model and no --classpath: the {kept_typed} active checks that need the libraries' types find less without them, so they stay with lint. Run `greenlight model` to hand them off too."));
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
    if kept_groovy > 0 {
        notes.push(format!("The project has Groovy build scripts (build.gradle), which greenlight does not read: the {kept_groovy} checks of build scripts stay with lint."));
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
    Handoff { ids: core.into_keys().collect(), by_module, notes }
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
/// (`/`-separated) and their name, until `visit` answers `false`. Hidden directories, build
/// outputs (a `build` directory outside a source set: `src/main/java/a/build/` is a package)
/// and other tools' trees are skipped.
fn walk(root: &std::path::Path, dir: &std::path::Path, visit: &mut dyn FnMut(&str, &str) -> bool) -> bool {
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
            let in_src = rel.split('/').any(|c| c == "src");
            let output = name == "build" && !in_src;
            if name.starts_with('.') || output || ["node_modules", "Pods", "DerivedData"].contains(&name) {
                continue;
            }
            if !walk(root, &path, visit) {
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
        "The ids are lint 9.6's. A lint that does not know one reports UnknownIssueId (a warning) at the module's build file.".into(),
    ];
    paras.extend(h.notes.iter().map(|n| format!("Note: {n}")));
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
def greenlightLint = { Project p ->
    def ids = greenlightSkip + (greenlightSkipIn[p.path] ?: [])
    // Android modules: finalizeDsl runs after the module's own android { lint { } }, and survives
    // a disable.clear() there (afterEvaluate is too late on AGP 9).
    ['com.android.application', 'com.android.library', 'com.android.dynamic-feature', 'com.android.test'].each { plugin ->
        p.plugins.withId(plugin) {
            p.extensions.getByName('androidComponents').finalizeDsl { dsl ->
                dsl.lint.disable.addAll(ids)
                dsl.lint.abortOnError = false
            }
        }
    }
    // JVM modules with the com.android.lint plugin: no androidComponents; the extension is lint.
    p.plugins.withId('com.android.lint') {
        p.afterEvaluate {
            def options = p.extensions.getByName('lint')
            options.disable.addAll(ids)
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

    #[test]
    fn lint_xml_is_refused_with_the_reason() {
        assert!(Format::parse("lint-xml").unwrap_err().contains("lintConfig"));
        assert_eq!(Format::parse("ids"), Ok(Format::Ids));
        assert!(Format::parse("yaml").is_err());
    }
}
