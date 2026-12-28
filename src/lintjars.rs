//! Lint checks that come in jars: the `lint.jar`s libraries ship in their AARs, and the lint
//! checks a project adds itself (`lintChecks`, `lintPublish`).
//!
//! greenlight runs no jar. It has ported most library checks (the `LIBRARY_CHECKS` modules of
//! `rules::lint`), and says which of a jar's issues it covers (`model --lint-jars`). lint runs a
//! library check only where a `lint.jar` on the module's classpath has it, and a library adds
//! and drops issues from one release to the next (`NonObservableLocale` is in Compose UI's
//! lint.jar from 1.11 on): with a model that says which lint.jars each module has, a library
//! check's finding is kept only where one of them has its issue id (`gate`). A project's own
//! lint checks are listed, once per run, as not run.

use crate::config::Config;
use crate::engine::{Finding, SourceFile};
use crate::model::{Model, Module};
use crate::rules::{Origin, RuleMeta};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The `rules::lint` modules whose issues libraries ship in their `lint.jar`s (each module's
/// header names the registries), not lint's own. Checked against the issue ids read from the 33
/// library lint.jars of Element X's model and the 36 of the AARs `tools/ci/lint-classpath.sh`
/// pins (`model --lint-jars`): each id greenlight knows is in one of these modules.
pub const LIBRARY_CHECKS: &[&str] = &[
    "accompanist_permissions",
    "autoboxing_state_value_property",
    "composable_flow_operator",
    "composable_state_flow_value",
    "compose_coroutine_creation",
    "compose_retain",
    "frequently_changing_value",
    "mutable_collection_mutable_state",
    "opaque_unit_key",
    "produce_state",
    "remember_in_composition",
    "unremembered_state",
    "androidx_activity_fragment",
    "androidx_annotation_experimental",
    "androidx_annotation_keep",
    "androidx_appcompat",
    "androidx_credentials",
    "androidx_keep_plugin",
    "androidx_lifecycle",
    "androidx_lifecycle_testing",
    "androidx_navigation",
    "androidx_navigation_compose",
    "androidx_protolayout",
    "androidx_recyclerview",
    "androidx_startup",
    "androidx_uiautomator",
    "androidx_webkit",
    "androidx_work",
    "periodic_work",
    "coil",
    "compose_animation",
    "compose_foundation",
    "compose_material",
    "compose_runtime",
    "compose_saveable",
    "compose_stability",
    "compose_ui",
    "constraintlayout_compose",
    "glance_wear",
    "glance_wear_xml",
    "remote_compose",
    "timber",
    "wear_remote_material3",
];

/// The ids of the issues of `LIBRARY_CHECKS`, cached for the process.
pub(crate) fn library_issue_ids_ref() -> &'static HashSet<&'static str> {
    static IDS: std::sync::OnceLock<HashSet<&'static str>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        crate::rules::lint::modules().into_iter().filter(|(m, _, _)| LIBRARY_CHECKS.contains(m)).flat_map(|(_, issues, _)| issues.iter().map(|i| i.id)).collect()
    })
}

/// The ids of the issues of `LIBRARY_CHECKS`.
pub fn library_issue_ids() -> HashSet<&'static str> {
    library_issue_ids_ref().clone()
}

/// What a lint check jar holds, as read (see `classpath::lint_jar_ids`).
#[derive(Default)]
pub struct JarIds {
    /// The ids its classes create issues with, sorted.
    pub issues: Vec<String>,
    /// Every string constant shaped like an issue id.
    pub names: HashSet<String>,
}

/// Read each jar once.
#[derive(Default)]
pub struct Jars {
    read: HashMap<PathBuf, Option<JarIds>>,
}

impl Jars {
    pub fn get(&mut self, path: &Path) -> Option<&JarIds> {
        self.read
            .entry(path.to_path_buf())
            .or_insert_with(|| crate::classpath::lint_jar_ids(path).map(|(issues, names)| JarIds { issues, names }))
            .as_ref()
    }
}

/// Whether a lint issue is ported, ported but needs types (the model's libraries), or not ported.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Coverage {
    Ported,
    NeedsTypes,
    NotPorted,
}

/// Every lint issue greenlight knows of and how it is covered (under the default
/// configuration), by id and by alias.
pub fn lint_coverage() -> HashMap<&'static str, Coverage> {
    let mut registry = crate::rules::Registry::all();
    let metas = registry.metas();
    let defaults = Config::new(PathBuf::from("."));
    let all_on = vec![true; metas.len()];
    let mut at = registry.kt.len();
    for c in registry.checks.iter_mut() {
        let n = c.issues().len();
        c.configure(&defaults.rule_config(metas[at]).with_issues(c.issues(), &all_on[at..at + n]));
        at += n;
    }
    let typed = registry.typed();
    let mut out = HashMap::new();
    for (meta, implemented) in crate::rules::lint::known() {
        out.insert(meta.id, if implemented { Coverage::Ported } else { Coverage::NotPorted });
    }
    let mut at = registry.kt.len();
    for c in &registry.checks {
        for (i, m) in c.issues().iter().enumerate() {
            if m.origin == Origin::Lint {
                let cov = if typed[at + i] || c.reads_classpath() { Coverage::NeedsTypes } else { Coverage::Ported };
                out.insert(m.id, cov);
                for a in m.aliases {
                    out.entry(a).or_insert(cov);
                }
            }
        }
        at += c.issues().len();
    }
    for (id, _) in crate::rules::lint::unported() {
        out.insert(id, Coverage::NotPorted);
    }
    out
}

/// One line per coverage kind: `ported 3: A, B, C`.
pub fn coverage_lines(ids: &[String], coverage: &HashMap<&'static str, Coverage>) -> Vec<String> {
    let mut groups: [(&str, Vec<&str>); 3] = [("ported", Vec::new()), ("needs types", Vec::new()), ("not ported", Vec::new())];
    for id in ids {
        let g = match coverage.get(id.as_str()) {
            Some(Coverage::Ported) => 0,
            Some(Coverage::NeedsTypes) => 1,
            _ => 2,
        };
        groups[g].1.push(id);
    }
    groups.iter().filter(|(_, v)| !v.is_empty()).map(|(name, v)| format!("{name} {}: {}", v.len(), v.join(", "))).collect()
}

/// The project's own lint checks, as its model says: per module, what `lintChecks` /
/// `lintPublish` adds, and the issue ids found for it (from a jar's classes, or from a project's
/// Kotlin sources).
pub struct OwnChecks {
    pub module: String,
    /// `lintChecks` or `lintPublish`; `lintChecks/lintPublish` for a jar the model has no
    /// declared dependency for (a `files(…)` jar in a model of greenlight 0.4.0 and before, or a
    /// jar a declared dependency brings).
    pub configuration: String,
    /// `:lint-rules`, `group:name:version`, or `file:<file name>`.
    pub what: String,
    pub ids: Vec<String>,
    /// Where the ids were read from.
    pub from: OwnFrom,
}

/// Where an `OwnChecks`'s ids were read from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OwnFrom {
    /// A lint check project's directory, as the model has it.
    Project(String),
    /// A jar; `readable` is false when it is missing or no jar.
    Jar { path: PathBuf, readable: bool },
    /// Nothing: a project the model does not have, or a dependency it recorded no jar for.
    Nothing,
}

pub fn own_checks(model: &Model, root: &Path, jars: &mut Jars) -> Vec<OwnChecks> {
    let mut out = Vec::new();
    let mut jar = |path: &Path| {
        let j = jars.get(path);
        (j.map(|j| j.issues.clone()).unwrap_or_default(), OwnFrom::Jar { path: path.to_path_buf(), readable: j.is_some() })
    };
    for md in &model.modules {
        // The module's jars a declared dependency names.
        let mut listed: Vec<&Path> = Vec::new();
        for (conf, kind, dep) in &md.declared {
            if conf == "detektPlugins" || out.iter().any(|o: &OwnChecks| o.module == md.path && o.configuration == *conf && o.what == *dep) {
                continue;
            }
            let (ids, from) = if kind == "project" {
                match model.modules.iter().find(|m| &m.path == dep) {
                    Some(m) => {
                        let dir = if Path::new(&m.dir).is_absolute() { PathBuf::from(&m.dir) } else { root.join(&m.dir) };
                        (source_issue_ids(&dir), OwnFrom::Project(m.dir.clone()))
                    }
                    None => (Vec::new(), OwnFrom::Nothing),
                }
            } else {
                match md.lint_check_jars.iter().find(|a| &a.coordinates == dep) {
                    Some(a) => {
                        listed.push(&a.path);
                        jar(&a.path)
                    }
                    None => (Vec::new(), OwnFrom::Nothing),
                }
            };
            out.push(OwnChecks { module: md.path.clone(), configuration: conf.clone(), what: dep.clone(), ids, from });
        }
        // Jars no declared dependency names: a `files(…)` jar in a model that has no declared
        // record for it, or a jar a declared dependency brings with it.
        for a in &md.lint_check_jars {
            if listed.contains(&a.path.as_path()) {
                continue;
            }
            listed.push(&a.path);
            let (ids, from) = jar(&a.path);
            out.push(OwnChecks { module: md.path.clone(), configuration: "lintChecks/lintPublish".into(), what: a.coordinates.clone(), ids, from });
        }
    }
    out
}

/// The lint check jars the build adds itself (`lintChecks`, `lintPublish`), each file once.
pub fn own_jar_count(model: &Model) -> usize {
    let mut paths: Vec<&Path> = model.modules.iter().flat_map(|m| &m.lint_check_jars).map(|a| a.path.as_path()).collect();
    paths.sort();
    paths.dedup();
    paths.len()
}

/// `N library lint.jars`, and the build's own lint check jars when it has any: for the summaries
/// `model` prints.
pub fn jar_counts(model: &Model) -> String {
    let mut s = format!("{} library lint.jars", model.lint_jars.len());
    match own_jar_count(model) {
        0 => {}
        1 => s.push_str(", 1 lint check jar of the build's own"),
        n => s.push_str(&format!(", {n} lint check jars of the build's own")),
    }
    s
}

/// The issue ids a lint check project's Kotlin sources create: the `id = "…"` argument of an
/// `Issue.create(…)`, or its first string. A reading of the text, for the inventory only.
pub fn source_issue_ids(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_kt(&dir.join("src"), &mut files, 0);
    let mut ids: Vec<String> = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let mut rest = text.as_str();
        while let Some(at) = rest.find("Issue.create(") {
            let call = &rest[at + "Issue.create(".len()..];
            // The arguments: up to the parenthesis that closes the call (strings with parentheses
            // in them are rare enough in an issue's first lines).
            let mut depth = 0i32;
            let end = call
                .char_indices()
                .find(|&(_, c)| {
                    match c {
                        '(' => depth += 1,
                        ')' => depth -= 1,
                        _ => {}
                    }
                    depth < 0
                })
                .map_or(call.len(), |(i, _)| i);
            let window = &call[..end];
            let named = window.find("id = \"").map(|i| &window[i + "id = \"".len()..]);
            let first = window.find('"').map(|i| &window[i + 1..]);
            if let Some(id) = named.or(first).and_then(|s| s.split('"').next()) {
                if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && !ids.iter().any(|x| x == id) {
                    ids.push(id.to_string());
                }
            }
            rest = call;
        }
    }
    ids.sort();
    ids
}

fn collect_kt(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    if depth > 24 {
        return;
    }
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => collect_kt(&p, out, depth + 1),
            Ok(_) if p.extension().is_some_and(|x| x == "kt") => out.push(p),
            _ => {}
        }
    }
}

/// The note `check` prints once when the build adds lint checks of its own.
pub fn own_checks_note(own: &[OwnChecks]) -> Option<String> {
    if own.is_empty() {
        return None;
    }
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for o in own {
        if !seen.iter().any(|(w, _)| *w == o.what) {
            seen.push((&o.what, o.ids.len()));
        }
    }
    let list: Vec<String> = seen.iter().map(|(w, n)| if *n == 0 { w.to_string() } else { format!("{w} ({n} issues)") }).collect();
    Some(format!(
        "the build adds lint checks of its own (lintChecks/lintPublish: {}); greenlight does not run them, so their issues are reported only through `[import] lint` (`greenlight model --lint-jars` lists their ids)",
        list.join(", ")
    ))
}

/// Drop a library check's finding in a module none of whose lint.jars has the issue: lint does
/// not run it there. Only where the model says which lint.jars the module has; other findings
/// pass through.
pub fn gate(cfg: &Config, files: &[SourceFile], metas: &[&'static RuleMeta], findings: Vec<Finding>) -> Vec<Finding> {
    let Some(model) = cfg.model.as_deref() else { return findings };
    if !model.modules.iter().any(|m| m.lint_jars.is_some()) {
        return findings;
    }
    let library = library_issue_ids_ref();
    if !findings.iter().any(|f| {
        let meta = metas[f.rule as usize];
        meta.origin == Origin::Lint && library.contains(meta.id)
    }) {
        return findings;
    }
    let mut jars = Jars::default();
    // Per (module, issue): whether one of the module's lint.jars has the issue.
    let mut has: HashMap<(*const Module, &'static str), bool> = HashMap::new();
    findings
        .into_iter()
        .filter(|f| {
            let meta = metas[f.rule as usize];
            if meta.origin != Origin::Lint || !library.contains(meta.id) {
                return true;
            }
            let Some(md) = model.module_for_file(&files[f.file as usize].rel) else { return true };
            let Some(ids) = &md.lint_jars else { return true };
            *has.entry((md as *const Module, meta.id)).or_insert_with(|| {
                ids.iter().any(|&i| model.lint_jars.get(i).and_then(|a| jars.get(&a.path)).is_none_or(|j| j.names.contains(meta.id) || meta.aliases.iter().any(|a| j.names.contains(*a))))
            })
        })
        .collect()
}

/// `greenlight model --lint-jars`: each library lint.jar of the model, its registries and what
/// greenlight covers of its issues; then the project's own lint checks.
pub fn print_inventory(model: &Model, root: &Path) -> String {
    let coverage = lint_coverage();
    let mut jars = Jars::default();
    let mut out = String::new();
    for art in &model.lint_jars {
        let regs = crate::model::lint_jar_registries(&art.path);
        if regs.is_empty() {
            out.push_str(&format!("{}\t{}\n", art.coordinates, art.path.display()));
        } else {
            out.push_str(&format!("{}\t{}\t{}\n", art.coordinates, regs.join(","), art.path.display()));
        }
        match jars.get(&art.path) {
            Some(j) if !j.issues.is_empty() => {
                for line in coverage_lines(&j.issues, &coverage) {
                    out.push_str(&format!("  {line}\n"));
                }
            }
            Some(_) => out.push_str("  no issue ids found in its classes\n"),
            None => out.push_str("  not readable\n"),
        }
    }
    let own = own_checks(model, root, &mut jars);
    if !own.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("Lint checks the build adds itself (greenlight does not run them; `[import] lint` takes their findings):\n");
        for o in &own {
            out.push_str(&format!("{}\t{}\t{}", o.module, o.configuration, o.what));
            let mut regs = Vec::new();
            match &o.from {
                OwnFrom::Project(dir) => out.push_str(&format!("\t{dir}")),
                OwnFrom::Jar { path, readable } => {
                    if *readable {
                        regs = crate::model::lint_jar_registries(path);
                    }
                    if !regs.is_empty() {
                        out.push_str(&format!("\t{}", regs.join(",")));
                    }
                    out.push_str(&format!("\t{}", path.display()));
                }
                OwnFrom::Nothing => {}
            }
            out.push('\n');
            if !o.ids.is_empty() {
                for line in coverage_lines(&o.ids, &coverage) {
                    out.push_str(&format!("  {line}\n"));
                }
                continue;
            }
            match &o.from {
                OwnFrom::Jar { readable: false, .. } => out.push_str("  not readable; its issues are unknown\n"),
                OwnFrom::Jar { .. } if regs.is_empty() => out.push_str("  no issue ids found in its classes; its issues are unknown\n"),
                OwnFrom::Jar { .. } => out.push_str(&format!("  no issue ids found in its classes; the issues of {} are unknown\n", regs.join(", "))),
                OwnFrom::Project(_) => out.push_str("  no issue ids found in its sources\n"),
                OwnFrom::Nothing => out.push_str("  no jar or project recorded for it; its issues are unknown\n"),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_checks_are_modules_and_lints_own_are_not_among_them() {
        let modules: Vec<&str> = crate::rules::lint::modules().into_iter().map(|(m, _, _)| m).collect();
        for m in LIBRARY_CHECKS {
            assert!(modules.contains(m), "{m} is no lint check module");
        }
        let ids = library_issue_ids();
        for id in ["NonObservableLocale", "ModifierParameter", "UnrememberedMutableState", "TimberArgCount", "InvalidSetHasFixedSize"] {
            assert!(ids.contains(id), "{id}");
        }
        for id in ["NewApi", "HardcodedText", "MissingPermission", "UnusedResources"] {
            assert!(!ids.contains(id), "{id}");
        }
    }

    #[test]
    fn coverage_groups_ids() {
        let cov = lint_coverage();
        assert_eq!(cov.get("HardcodedText"), Some(&Coverage::Ported));
        assert_eq!(cov.get("ContextCastToActivity"), Some(&Coverage::NeedsTypes));
        assert_eq!(cov.get("WearWidgetEmptyBackground"), Some(&Coverage::NotPorted));
        let lines = coverage_lines(&["HardcodedText".into(), "NoSuchIssueAnywhere".into()], &cov);
        assert_eq!(lines, vec!["ported 1: HardcodedText".to_string(), "not ported 1: NoSuchIssueAnywhere".to_string()]);
    }

    #[test]
    fn issue_ids_are_read_from_a_lint_projects_sources() {
        let dir = std::env::temp_dir().join(format!("greenlight-lint-src-{}", std::process::id()));
        let src = dir.join("src/main/java/x");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("A.kt"),
            "val A = Issue.create(\n    id = \"NamedId\",\n    briefDescription = \"x y\",\n)\nval B = Issue.create(\"PlainId\", \"brief\", \"more\")\nval C = Issue.create(id = \"Bad Id\")\n",
        )
        .unwrap();
        assert_eq!(source_issue_ids(&dir), vec!["NamedId".to_string(), "PlainId".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn app(declared: &[(&str, &str, &str)], jars: &[(&str, &PathBuf)]) -> Model {
        Model {
            modules: vec![Module {
                path: ":app".into(),
                dir: "app".into(),
                declared: declared.iter().map(|(c, k, d)| (c.to_string(), k.to_string(), d.to_string())).collect(),
                lint_check_jars: jars.iter().map(|(c, p)| crate::model::Artifact { coordinates: c.to_string(), path: (*p).clone() }).collect(),
                ..Module::default()
            }],
            ..Model::default()
        }
    }

    #[test]
    fn a_local_lint_checks_jar_with_no_declared_record_is_listed() {
        // As greenlight 0.4.0 wrote it for `lintChecks files('libs/checks.jar')`: the jar, and no
        // declared record for it; no library lint.jars (#188).
        let dir = std::env::temp_dir().join(format!("greenlight-own-file-jar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let checks = dir.join("checks.jar");
        let service: &[u8] = b"dagger.lint.DaggerIssueRegistry\n";
        std::fs::write(&checks, crate::model::tests::make_stored_zip(&[("META-INF/services/com.android.tools.lint.client.api.IssueRegistry", service)])).unwrap();
        let model = app(&[], &[("file:checks.jar", &checks)]);
        assert_eq!(own_jar_count(&model), 1);
        assert_eq!(jar_counts(&model), "0 library lint.jars, 1 lint check jar of the build's own");
        let own = own_checks(&model, &dir, &mut Jars::default());
        assert_eq!(own.len(), 1);
        assert_eq!((own[0].configuration.as_str(), own[0].what.as_str()), ("lintChecks/lintPublish", "file:checks.jar"));
        assert_eq!(own[0].from, OwnFrom::Jar { path: checks.clone(), readable: true });
        let inventory = print_inventory(&model, &dir);
        assert_eq!(
            inventory,
            format!(
                "Lint checks the build adds itself (greenlight does not run them; `[import] lint` takes their findings):\n\
                 :app\tlintChecks/lintPublish\tfile:checks.jar\tdagger.lint.DaggerIssueRegistry\t{}\n  \
                 no issue ids found in its classes; the issues of dagger.lint.DaggerIssueRegistry are unknown\n",
                checks.display()
            )
        );
        assert!(own_checks_note(&own).unwrap().contains("lintChecks/lintPublish: file:checks.jar)"));

        // With the declared record `model` now writes: listed once, under its configuration.
        let model = app(&[("lintChecks", "file", "file:checks.jar")], &[("file:checks.jar", &checks)]);
        let own = own_checks(&model, &dir, &mut Jars::default());
        assert_eq!(own.len(), 1);
        assert_eq!((own[0].configuration.as_str(), own[0].what.as_str()), ("lintChecks", "file:checks.jar"));
        assert!(print_inventory(&model, &dir).contains(&format!(":app\tlintChecks\tfile:checks.jar\tdagger.lint.DaggerIssueRegistry\t{}\n", checks.display())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn own_lint_check_jars_say_what_is_not_known() {
        let dir = std::env::temp_dir().join(format!("greenlight-own-jars-unknown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("gone.jar");
        let plain = dir.join("plain.jar");
        std::fs::write(&plain, crate::model::tests::make_stored_zip(&[("a.txt", b"x")])).unwrap();
        let model = app(
            &[("lintChecks", "module", "com.x:checks:1"), ("lintPublish", "module", "com.x:unresolved:1"), ("detektPlugins", "module", "com.x:detekt:1")],
            // The declared library's jar, a jar it brings, and the same jar again (both configurations).
            &[("com.x:checks:1", &missing), ("com.x:dep:1", &plain), ("com.x:dep:1", &plain)],
        );
        let inventory = print_inventory(&model, &dir);
        assert!(inventory.contains(&format!(":app\tlintChecks\tcom.x:checks:1\t{}\n  not readable; its issues are unknown\n", missing.display())), "{inventory}");
        assert!(inventory.contains(":app\tlintPublish\tcom.x:unresolved:1\n  no jar or project recorded for it; its issues are unknown\n"), "{inventory}");
        assert!(
            inventory.contains(&format!(":app\tlintChecks/lintPublish\tcom.x:dep:1\t{}\n  no issue ids found in its classes; its issues are unknown\n", plain.display())),
            "{inventory}"
        );
        assert_eq!(inventory.matches("com.x:dep:1").count(), 1, "{inventory}");
        assert!(!inventory.contains("detekt"), "{inventory}");
        assert_eq!(jar_counts(&model), "0 library lint.jars, 2 lint check jars of the build's own");
        assert_eq!(jar_counts(&Model::default()), "0 library lint.jars");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
