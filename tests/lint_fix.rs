//! Byte-for-byte parity of `greenlight fix --lint` (`greenlight::lintfix`) with lint 9.6's own
//! `--apply-suggestions`.
//!
//! Each directory under `tests/fixtures/lint-fix/<case>/` holds `before/` (a project in lint's
//! command-line layout), `ids.txt` (the issues, lint's `--check`), `after/` (the tree lint left
//! after `lint --apply-suggestions --check <ids>` in a copy of `before/`) and `expected.xml`
//! (lint's report of `before/`); `tools/lint/fix-oracle.sh CASE` writes the last two. Every case
//! must:
//! 1. report what lint reports in `before/` (the findings the fixes start from);
//! 2. turn a copy of `before/` into `after/`, every file byte for byte;
//! 3. be idempotent: a second run changes nothing (and `--dry-run` says so).

use greenlight::config::Config;
use greenlight::engine::Engine;
use greenlight::oracle;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match std::fs::read_dir(p) {
        Ok(rd) => rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let dest = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &dest);
        } else {
            std::fs::copy(&p, &dest).unwrap();
        }
    }
}

/// Every file of a tree, by its path relative to the tree's root.
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-lint-fix-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn fix(dir: &Path, extra: &[&str]) -> i32 {
    let mut argv: Vec<String> = ["greenlight", "fix", "--lint", "--quiet"].iter().map(|s| s.to_string()).collect();
    argv.extend(extra.iter().map(|s| s.to_string()));
    argv.push(dir.to_string_lossy().into_owned());
    greenlight::cli::run(argv)
}

/// The differences between greenlight's findings in `root` and lint's report, if any.
fn report_differs(root: &Path, report: &Path, ids: &[String]) -> Option<String> {
    let toml = root.join("greenlight.toml");
    let mut cfg = if toml.is_file() { Config::load(root.to_path_buf(), &toml).unwrap() } else { Config::new(root.to_path_buf()) };
    // As `fix --lint` runs, and lint's `--check`: only these issues, but as the configuration has
    // them (`cfg.only` would turn on what lint.xml's `severity="ignore"` turns off).
    cfg.restrict = ids.to_vec();
    cfg.detekt_enabled = false;
    cfg.exclude.push("greenlight.toml".into());
    let expected = oracle::read_lint(report, root, Some("")).unwrap();
    let engine = Engine::new(cfg);
    let run = engine.run();
    let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
    let table = oracle::compare(&run, &expected, &active, false);
    let wrong: Vec<String> = table
        .iter()
        .filter(|(_, p)| !p.exact())
        .map(|(rule, p)| format!("{rule}: both {} missed {} extra {} {:?} {:?}", p.both, p.missed, p.extra, p.missed_examples, p.extra_examples))
        .collect();
    let found: usize = table.values().map(|p| p.both as usize).sum();
    if found != expected.len() {
        return Some(format!("{found} of lint's {} findings matched", expected.len()));
    }
    (!wrong.is_empty()).then(|| wrong.join("\n"))
}

fn tree_differs(got: &Path, want: &Path) -> Option<String> {
    let (got, want) = (tree(got), tree(want));
    let mut out = Vec::new();
    for (rel, bytes) in &want {
        match got.get(rel) {
            None => out.push(format!("{rel}: missing")),
            Some(g) if g != bytes => out.push(format!(
                "{rel}: differs from lint's\n--- lint ---\n{}\n--- greenlight ---\n{}",
                String::from_utf8_lossy(bytes),
                String::from_utf8_lossy(g)
            )),
            Some(_) => {}
        }
    }
    out.extend(got.keys().filter(|rel| !want.contains_key(*rel)).map(|rel| format!("{rel}: not in lint's tree")));
    (!out.is_empty()).then(|| out.join("\n"))
}

#[test]
fn lint_fix_matches_lint_byte_for_byte() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-fix");
    let cases = dirs(&base);
    assert!(!cases.is_empty(), "no lint-fix fixtures under {}", base.display());
    let mut failures = Vec::new();
    let mut edited = 0;
    for case in &cases {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let ids: Vec<String> = std::fs::read_to_string(case.join("ids.txt")).unwrap().trim().split(',').map(|s| s.trim().to_string()).collect();
        let work = scratch(&name);
        copy_dir(&case.join("before"), &work);
        if let Some(diff) = report_differs(&work, &case.join("expected.xml"), &ids) {
            failures.push(format!("{name}: the findings differ from lint's report\n{diff}"));
            continue;
        }
        let only = ids.join(",");
        let code = fix(&work, &["--only", &only]);
        if code != 0 {
            failures.push(format!("{name}: fix --lint exited {code}"));
            continue;
        }
        if let Some(diff) = tree_differs(&work, &case.join("after")) {
            failures.push(format!("{name}: {diff}"));
            continue;
        }
        edited += tree(&case.join("before")).iter().zip(tree(&case.join("after"))).filter(|((_, b), (_, a))| *b != a).count();
        // A second run finds nothing left to fix.
        if fix(&work, &["--only", &only, "--dry-run"]) != 0 || fix(&work, &["--only", &only]) != 0 {
            failures.push(format!("{name}: not idempotent"));
        } else if let Some(diff) = tree_differs(&work, &case.join("after")) {
            failures.push(format!("{name}: a second run changed the tree: {diff}"));
        }
        let _ = std::fs::remove_dir_all(&work);
    }
    println!("lint-fix fixtures: {} cases, {edited} files edited, {} differ", cases.len(), failures.len());
    assert!(failures.is_empty(), "lint-fix fixtures differ from lint --apply-suggestions:\n{}", failures.join("\n\n"));
}

const LAYOUT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="match_parent" android:layout_height="wrap_content">
    <FrameLayout android:layout_width="0dp" android:layout_height="wrap_content" android:layout_weight="1" />
    <FrameLayout android:layout_width="0dp" android:layout_height="wrap_content" android:layout_weight="1" />
</LinearLayout>
"#;

fn project(name: &str) -> PathBuf {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("res/layout")).unwrap();
    std::fs::write(dir.join("AndroidManifest.xml"), "<manifest package=\"p\"/>\n").unwrap();
    std::fs::write(dir.join("res/layout/a.xml"), LAYOUT).unwrap();
    std::fs::write(dir.join("res/layout/b.xml"), LAYOUT).unwrap();
    dir
}

#[test]
fn lint_fix_dry_run_targets_and_options() {
    let dir = project("cli");
    let a = dir.join("res/layout/a.xml");
    let b = dir.join("res/layout/b.xml");
    // --dry-run changes nothing and exits 1.
    assert_eq!(fix(&dir, &["--dry-run"]), 1);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), LAYOUT);
    // An issue greenlight has no fix for is refused.
    assert_eq!(fix(&dir, &["--only", "InefficientWeight"]), 2);
    // `--lint` belongs to `fix`.
    assert_eq!(greenlight::cli::run(vec!["greenlight".into(), "check".into(), "--lint".into(), dir.to_string_lossy().into_owned()]), 2);
    // A targeted run fixes the files named, and only them.
    let code = greenlight::cli::run(vec!["greenlight".into(), "fix".into(), "--lint".into(), "--quiet".into(), "--root".into(), dir.to_string_lossy().into_owned(), a.to_string_lossy().into_owned()]);
    assert_eq!(code, 0);
    assert!(std::fs::read_to_string(&a).unwrap().contains("android:layout_height=\"wrap_content\" android:baselineAligned=\"false\">"));
    assert_eq!(std::fs::read_to_string(&b).unwrap(), LAYOUT);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_fix_leaves_what_the_baseline_holds() {
    let dir = project("baseline");
    let baseline = dir.join("greenlight-baseline.txt");
    let code = greenlight::cli::run(vec![
        "greenlight".into(),
        "baseline".into(),
        "--quiet".into(),
        "--only".into(),
        "DisableBaselineAlignment".into(),
        "--baseline".into(),
        baseline.to_string_lossy().into_owned(),
        dir.to_string_lossy().into_owned(),
    ]);
    assert_eq!(code, 0);
    assert_eq!(fix(&dir, &["--baseline", &baseline.to_string_lossy()]), 0);
    assert_eq!(std::fs::read_to_string(dir.join("res/layout/a.xml")).unwrap(), LAYOUT);
    // Without it, both files are fixed.
    assert_eq!(fix(&dir, &["--no-baseline"]), 0);
    assert_ne!(std::fs::read_to_string(dir.join("res/layout/a.xml")).unwrap(), LAYOUT);
    assert_ne!(std::fs::read_to_string(dir.join("res/layout/b.xml")).unwrap(), LAYOUT);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_fix_leaves_files_lint_would_reencode() {
    // lint writes a file back as UTF-8 whatever its declaration says; greenlight leaves it alone.
    let dir = project("latin1");
    let latin = LAYOUT.replace("utf-8", "ISO-8859-1").replace("<FrameLayout", "<!-- caf\u{e9} --><FrameLayout");
    let bytes: Vec<u8> = latin.chars().map(|c| c as u32 as u8).collect();
    std::fs::write(dir.join("res/layout/a.xml"), &bytes).unwrap();
    assert_eq!(fix(&dir, &[]), 0);
    assert_eq!(std::fs::read(dir.join("res/layout/a.xml")).unwrap(), bytes);
    assert_ne!(std::fs::read_to_string(dir.join("res/layout/b.xml")).unwrap(), LAYOUT);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The findings `greenlight check` reports in `dir`, of DisableBaselineAlignment.
fn checked(dir: &Path) -> usize {
    let toml = dir.join("greenlight.toml");
    let mut cfg = if toml.is_file() { Config::load(dir.to_path_buf(), &toml).unwrap() } else { Config::new(dir.to_path_buf()) };
    cfg.detekt_enabled = false;
    cfg.ktlint_enabled = false;
    let engine = Engine::new(cfg);
    let run = engine.run();
    run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "DisableBaselineAlignment").count()
}

#[test]
fn lint_fix_leaves_what_the_configuration_turns_off() {
    // What `greenlight check` does not report is not fixed, with or without --only: an issue turned
    // off in greenlight.toml (`[lint] disable`, `[lint] check-only`) or by the build script's
    // `lint { }` options. (lint.xml's `severity="ignore"` is the `severity_ignore` fixture's.)
    let cases: &[(&str, &str, Option<&str>)] = &[
        ("disable", "[lint]\ndisable = [\"DisableBaselineAlignment\"]\n", None),
        ("check_only", "[lint]\ncheck-only = [\"InefficientWeight\"]\n", None),
        ("ignore_all", "[lint]\nconfig = \"lint.xml\"\n", Some("<lint>\n    <issue id=\"all\" severity=\"ignore\" />\n</lint>\n")),
    ];
    for &(name, toml, lint_xml) in cases {
        for only in [&[][..], &["--only", "DisableBaselineAlignment"][..]] {
            let dir = project(name);
            std::fs::write(dir.join("greenlight.toml"), toml).unwrap();
            if let Some(x) = lint_xml {
                std::fs::write(dir.join("lint.xml"), x).unwrap();
            }
            assert_eq!(checked(&dir), 0, "{name}: check reports it");
            assert_eq!(fix(&dir, &[only, &["--no-baseline", "--dry-run"]].concat()), 0, "{name} {only:?}: fix --lint would edit");
            assert_eq!(fix(&dir, &[only, &["--no-baseline"]].concat()), 0);
            assert_eq!(std::fs::read_to_string(dir.join("res/layout/a.xml")).unwrap(), LAYOUT, "{name}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    // A Gradle module whose `lint { disable }` names the issue.
    let dir = scratch("gradle");
    let app = dir.join("app/src/main");
    std::fs::create_dir_all(app.join("res/layout")).unwrap();
    std::fs::write(dir.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    std::fs::write(app.join("AndroidManifest.xml"), "<manifest/>\n").unwrap();
    std::fs::write(app.join("res/layout/a.xml"), LAYOUT).unwrap();
    let script = |lint: &str| format!("plugins {{ id(\"com.android.application\") }}\nandroid {{\n    namespace = \"p.q\"\n    compileSdk = 35\n    lint {{\n        {lint}\n    }}\n}}\n");
    std::fs::write(dir.join("app/build.gradle.kts"), script("disable += \"DisableBaselineAlignment\"")).unwrap();
    assert_eq!(checked(&dir), 0, "gradle: check reports it");
    assert_eq!(fix(&dir, &["--no-baseline", "--dry-run"]), 0, "gradle: fix --lint would edit");
    assert_eq!(fix(&dir, &["--no-baseline", "--only", "DisableBaselineAlignment"]), 0);
    assert_eq!(std::fs::read_to_string(app.join("res/layout/a.xml")).unwrap(), LAYOUT);
    // Without it, the file is fixed.
    std::fs::write(dir.join("app/build.gradle.kts"), script("checkTestSources = false")).unwrap();
    assert_eq!(fix(&dir, &["--no-baseline", "--dry-run"]), 1, "gradle: fix --lint would not edit");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `fix --lint`'s issue is decided from the layout alone: a targeted run of it checks only the
/// files named (no project check, no values file, no style facts), the whole run reads no Kotlin
/// or Java source, and both find what the whole run with every source read finds.
#[test]
fn lint_fix_reads_only_what_its_issue_needs() {
    let dir = project("narrow");
    std::fs::create_dir_all(dir.join("src/p")).unwrap();
    std::fs::write(dir.join("src/p/A.kt"), "package p\n\nclass A\n").unwrap();
    std::fs::write(dir.join("src/p/B.java"), "package p;\n\nclass B {}\n").unwrap();
    std::fs::create_dir_all(dir.join("res/values")).unwrap();
    std::fs::write(dir.join("res/values/styles.xml"), "<resources>\n    <style name=\"S\" parent=\"P\" />\n</resources>\n").unwrap();
    let engine = |restrict: &[&str], targets: Option<&[&str]>| {
        let mut cfg = Config::new(dir.clone());
        cfg.restrict = restrict.iter().map(|s| s.to_string()).collect();
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.targets = targets.map(|t| std::sync::Arc::new(greenlight::targets::Targets::new(t.iter().map(|s| s.to_string()).collect(), Vec::new())));
        Engine::new(cfg)
    };
    let found = |run: &greenlight::engine::Run| -> Vec<String> {
        run.findings.iter().map(|f| format!("{}:{}:{} {} {}", run.files[f.file as usize].rel, f.line, f.col, run.metas[f.rule as usize].id, f.msg)).collect()
    };
    let files = |run: &greenlight::engine::Run| -> Vec<String> { run.files.iter().map(|f| f.rel.clone()).collect() };
    // Every issue of the check: project checks, the values files and the sources are read.
    let all = engine(&["DisableBaselineAlignment", "InefficientWeight", "NestedWeights", "Orientation", "Suspicious0dp"], None);
    assert!(!all.narrows());
    let all_run = all.run();
    assert!(files(&all_run).iter().any(|f| f.ends_with(".kt")));
    assert!(files(&all_run).iter().any(|f| f.ends_with("styles.xml")));
    // The fixable issue alone.
    let dba = engine(&["DisableBaselineAlignment"], None);
    let run = dba.run();
    assert_eq!(files(&run), ["res/layout/a.xml", "res/layout/b.xml"]);
    let want: Vec<String> = found(&all_run).into_iter().filter(|f| f.contains(" DisableBaselineAlignment ")).collect();
    assert_eq!(want.len(), 2);
    assert_eq!(found(&run), want);
    let targeted = engine(&["DisableBaselineAlignment"], Some(&["res/layout/a.xml"]));
    assert!(targeted.narrows());
    let run = targeted.run();
    assert_eq!(files(&run), ["res/layout/a.xml"]);
    assert_eq!(found(&run), want[..1]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn lint_fix_stops_writing_at_the_first_error() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project("write-error");
    let a = dir.join("res/layout/a.xml");
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o444)).unwrap();
    // Privileged test runners may still have write access.
    if std::fs::OpenOptions::new().write(true).open(&a).is_err() {
        assert_eq!(fix(&dir, &["--no-baseline", "--threads", "2"]), 2);
        assert_eq!(std::fs::read_to_string(dir.join("res/layout/b.xml")).unwrap(), LAYOUT);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn lint_fix_rewrites_deprecated_gradle_kts_declarations() {
    let dir = scratch("gradle-kts-fix");
    std::fs::create_dir_all(dir.join("src/main")).unwrap();
    std::fs::write(dir.join("src/main/AndroidManifest.xml"), "<manifest/>\n").unwrap();
    let app_before = concat!(
        "plugins {\n",
        "    id(\"com.android.application\")\n",
        "}\n",
        "android {\n",
        "    defaultConfig {\n",
        "        packageName = \"com.example.old\"\n",
        "    }\n",
        "    buildTypes {\n",
        "        debug {\n",
        "            packageNameSuffix = \".debug\"\n",
        "        }\n",
        "    }\n",
        "}\n",
        "dependencies {\n",
        "    provided(\"com.example:foo:1.0\")\n",
        "    testCompile(\"junit:junit:4.13.2\")\n",
        "}\n",
    );
    let app_build = dir.join("build.gradle.kts");
    std::fs::write(&app_build, app_before).unwrap();
    assert_eq!(fix(&dir, &["--no-baseline", "--only", "GradleDeprecated,GradleDeprecatedConfiguration"]), 0);
    let app_after = std::fs::read_to_string(&app_build).unwrap();
    assert!(app_after.contains("applicationId = \"com.example.old\""), "{app_after}");
    assert!(app_after.contains("applicationIdSuffix = \".debug\""), "{app_after}");
    assert!(app_after.contains("compileOnly(\"com.example:foo:1.0\")"), "{app_after}");
    assert!(app_after.contains("testImplementation(\"junit:junit:4.13.2\")"), "{app_after}");
    // Second run is a no-op.
    assert_eq!(fix(&dir, &["--no-baseline", "--only", "GradleDeprecated,GradleDeprecatedConfiguration", "--dry-run"]), 0);
    let _ = std::fs::remove_dir_all(&dir);

    let legacy_dir = scratch("gradle-kts-legacy-plugin");
    std::fs::create_dir_all(legacy_dir.join("src/main")).unwrap();
    std::fs::write(legacy_dir.join("src/main/AndroidManifest.xml"), "<manifest/>\n").unwrap();
    let legacy_build = legacy_dir.join("build.gradle.kts");
    std::fs::write(&legacy_build, "plugins {\n    id(\"android-library\")\n}\nandroid {\n    compileSdk = 35\n}\n").unwrap();
    assert_eq!(fix(&legacy_dir, &["--no-baseline", "--only", "GradleDeprecated"]), 0);
    let legacy_after = std::fs::read_to_string(&legacy_build).unwrap();
    assert!(legacy_after.contains("id(\"com.android.library\")"), "{legacy_after}");
    assert_eq!(fix(&legacy_dir, &["--no-baseline", "--only", "GradleDeprecated", "--dry-run"]), 0);
    let _ = std::fs::remove_dir_all(&legacy_dir);
}
