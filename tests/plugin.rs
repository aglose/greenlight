//! A plugin built as a shared library (examples/example_plugin.rs, which `cargo test` builds) is
//! loaded at run time and its rule runs like any other: findings, options, `@Suppress`.
//!
//! And the plugin interface's compatibility rules (`src/plugin.rs`, docs/CUSTOM-RULES.md section
//! 3), on plugins built the ways `export_plugin!` never builds one (examples/abi/): for another
//! interface version, and with an older, a newer and an empty extension.

use greenlight::config::Config;
use greenlight::engine::Engine;
use greenlight::rules::{LintCheck, Origin};
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

/// A directory's shared library built from the example `name`: `lib<name>.so`, `.dylib`,
/// `<name>.dll` (Windows has no `lib` prefix), or the same with Cargo's hash after the name.
fn library_in(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let stem = match file.rsplit_once('.') {
                Some((stem, "so" | "dylib")) => stem.strip_prefix("lib"),
                Some((stem, "dll")) => Some(stem),
                _ => None,
            };
            stem.is_some_and(|s| s == name || s.strip_prefix(name).is_some_and(|hash| hash.starts_with('-')))
        })
        .collect();
    // The name without a hash sorts first.
    found.sort();
    found.into_iter().next()
}

/// Where Cargo may have put the examples, going by where it put this test:
/// - `target/<profile>/deps/plugin-…`: the examples are in `target/<profile>/examples/`;
/// - `target/<profile>/build/<package>/<hash>/out/plugin-…` (Cargo's newer layout): there, or in
///   another unit's `out/` beside this one's.
fn plugin_dirs() -> Vec<PathBuf> {
    let Ok(exe) = std::env::current_exe() else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = exe.ancestors().skip(1).take(5).map(|d| d.join("examples")).collect();
    if let Some(package) = exe.ancestors().nth(3) {
        for unit in std::fs::read_dir(package).into_iter().flatten().flatten() {
            dirs.push(unit.path().join("out"));
            dirs.push(unit.path().join("out").join("examples"));
        }
    }
    dirs
}

/// The shared library of the example `name`, which `cargo test` builds. `None` (the test is
/// skipped) when it is not there, unless CI or GREENLIGHT_REQUIRE_CLASSPATH is set: there a plugin
/// that is not there is a failure rather than a skip.
fn example_library(name: &str, test: &str) -> Option<PathBuf> {
    let found = plugin_dirs().iter().find_map(|d| library_in(d, name));
    if found.is_none() {
        let required = ["CI", "GREENLIGHT_REQUIRE_CLASSPATH"].iter().any(|v| std::env::var(v).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false")));
        let looked: Vec<String> = plugin_dirs().iter().filter(|d| d.is_dir()).map(|d| d.display().to_string()).collect();
        assert!(!required, "the example {name} was not found, and CI or GREENLIGHT_REQUIRE_CLASSPATH is set; looked in {looked:?}");
        eprintln!("{test}: skipped (example {name} not built; run `cargo build --examples`)");
    }
    found
}

static PLUGIN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn a_plugin_runs_in_the_same_pass() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(plugin) = example_library("example_plugin", "a_plugin_runs_in_the_same_pass") else { return };
    let dir = std::env::temp_dir().join(format!("greenlight-plugin-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/Jobs.kt"),
        "fun start() {\n    GlobalScope.launch { }\n    GlobalScope.async { 1 }\n}\n@Suppress(\"NoGlobalScopeLaunch\")\nfun ok() = GlobalScope.launch { }\n",
    )
    .unwrap();
    let run = |yaml: &str| {
        let mut cfg = Config::new(dir.clone());
        cfg.plugins = vec![plugin.clone()];
        cfg.only = vec!["NoGlobalScopeLaunch".into()];
        cfg.detekt_text = yaml.to_string();
        let engine = Engine::new(cfg);
        engine.run().findings.iter().map(|f| (f.line, f.col)).collect::<Vec<_>>()
    };
    assert_eq!(run(""), vec![(2, 5), (3, 5)]);
    assert_eq!(run("example-plugin:\n  NoGlobalScopeLaunch:\n    allowAsync: true\n"), vec![(2, 5)]);
}

/// The rules of `examples/ported/` (`greenlight::api`), in the plugin: their type queries are
/// answered by the greenlight that loads it, and the XML detector reads the resource files it is
/// handed. They report what the same rules built into a `greenlight` report (`tests/ported_rules.rs`),
/// lint's issues as lint's.
#[test]
fn api_rules_run_in_a_plugin_with_types_and_xml() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(plugin) = example_library("example_plugin", "api_rules_run_in_a_plugin_with_types_and_xml") else { return };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported");
    let mut cfg = Config::new(root);
    cfg.plugins = vec![plugin];
    cfg.only = ["DesignSystemComposable", "DesignSystemDialog", "NoInitBlockWithInject", "SemanticColorToken"].iter().map(|s| s.to_string()).collect();
    let run = Engine::new(cfg).run();
    let mut found: Vec<String> = run
        .findings
        .iter()
        .map(|f| format!("{}:{}:{} {} {:?}", run.files[f.file as usize].rel, f.line, f.col, run.metas[f.rule as usize].id, run.metas[f.rule as usize].origin))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "app/src/main/java/com/example/Injected.kt:15:5 NoInitBlockWithInject Custom",
            "app/src/main/java/com/example/Injected.kt:6:5 NoInitBlockWithInject Custom",
            "app/src/main/java/com/example/Screens.kt:11:5 DesignSystemComposable Lint",
            "app/src/main/java/com/example/Screens.kt:12:5 DesignSystemComposable Lint",
            "app/src/main/java/com/example/Screens.kt:14:5 DesignSystemDialog Lint",
            "app/src/main/res/layout/screen.xml:12:28 SemanticColorToken Lint",
            "app/src/main/res/layout/screen.xml:24:19 SemanticColorToken Lint",
            "app/src/main/res/layout/screen.xml:7:25 SemanticColorToken Lint",
            "app/src/main/res/values/styles.xml:4:9 SemanticColorToken Lint",
        ]
    );
}

#[test]
fn plugin_ktlint_rule_honors_editorconfig_suppress_and_scripts() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(plugin) = example_library("example_plugin", "plugin_ktlint_rule_honors_editorconfig_suppress_and_scripts") else { return };
    let dir = std::env::temp_dir().join(format!("greenlight-plugin-ktlint-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/disabled")).unwrap();
    std::fs::write(dir.join(".editorconfig"), "root = true\n\n[*.{kt,kts}]\nktlint_example_forbid_word = FIXME\n").unwrap();
    std::fs::write(dir.join("src/disabled/.editorconfig"), "[*.kt]\nktlint_example_no-todo = disabled\n").unwrap();
    std::fs::write(
        dir.join("src/Main.kt"),
        "// TODO: allowed\n// FIXME: flag me\nval keepSeparate = 1\n@Suppress(\"ktlint:example:no-todo\")\nfun ok() {\n    // FIXME: suppressed\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/disabled/Off.kt"), "// FIXME: disabled by .editorconfig\n").unwrap();
    std::fs::write(dir.join("build.kts"), "// FIXME: script flagged\n").unwrap();

    let mut cfg = Config::new(dir.clone());
    cfg.plugins = vec![plugin];
    let run = Engine::new(cfg).run();
    let _ = std::fs::remove_dir_all(&dir);

    let mut found: Vec<String> = run
        .findings
        .iter()
        .filter(|f| run.metas[f.rule as usize].id == "example:no-todo")
        .map(|f| format!("{}:{}:{} {}", run.files[f.file as usize].rel, f.line, f.col, f.msg))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "build.kts:1:4 Forbidden `FIXME` comment.",
            "src/Main.kt:2:4 Forbidden `FIXME` comment.",
        ]
    );
}

#[test]
fn plugin_project_detector_aggregates_facts_across_files_and_honors_suppress() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(plugin) = example_library("example_plugin", "plugin_project_detector_aggregates_facts_across_files_and_honors_suppress") else { return };
    let dir = std::env::temp_dir().join(format!("greenlight-plugin-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/A.kt"), "class Shared\n@Suppress(\"ExampleDuplicateClass\")\nclass SuppressedDup\n").unwrap();
    std::fs::write(dir.join("src/B.kt"), "class Shared\nclass SuppressedDup\n").unwrap();
    std::fs::write(dir.join("src/C.kt"), "class UniqueOnly\n").unwrap();

    let mut cfg = Config::new(dir.clone());
    cfg.plugins = vec![plugin];
    cfg.lint_enabled = true;
    cfg.only = vec!["ExampleDuplicateClass".into()];
    let run = Engine::new(cfg).run();
    let _ = std::fs::remove_dir_all(&dir);

    let mut found: Vec<String> = run
        .findings
        .iter()
        .map(|f| format!("{}:{}:{} {} {}", run.files[f.file as usize].rel, f.line, f.col, run.metas[f.rule as usize].id, f.msg))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "src/A.kt:1:7 ExampleDuplicateClass Duplicate class `Shared`.",
            "src/B.kt:1:7 ExampleDuplicateClass Duplicate class `Shared`.",
            "src/B.kt:2:7 ExampleDuplicateClass Duplicate class `SuppressedDup`.",
        ]
    );
}

#[test]
fn cli_import_ktlint_merges_sarif_and_checkstyle_into_check() {
    let dir = std::env::temp_dir().join(format!("greenlight-import-ktlint-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let dir = greenlight::paths::canonical(&dir).unwrap();
    std::fs::write(dir.join("src/A.kt"), "package p\nval a = 1;\n").unwrap();
    std::fs::write(dir.join("src/B.kt"), "package p\nval b = 2\n").unwrap();
    let xml_path = dir.join("ktlint.xml");
    let sarif_path = dir.join("ktlint.sarif");
    let out_json = dir.join("out.json");
    std::fs::write(
        &xml_path,
        "<checkstyle version=\"8.0\"><file name=\"src/A.kt\"><error line=\"2\" column=\"10\" severity=\"error\" message=\"Unnecessary semicolon\" source=\"standard:no-semi\" /></file></checkstyle>",
    )
    .unwrap();
    let dir_s = dir.to_string_lossy().replace('\\', "/");
    let uri = if dir_s.starts_with('/') { format!("file://{dir_s}/src/B.kt") } else { format!("file:///{dir_s}/src/B.kt") };
    std::fs::write(
        &sarif_path,
        format!(
            "{{\"version\":\"2.1.0\",\"runs\":[{{\"results\":[{{\"ruleId\":\"custom:no-foo\",\"level\":\"warning\",\"message\":{{\"text\":\"Custom ktlint message\"}},\"locations\":[{{\"physicalLocation\":{{\"artifactLocation\":{{\"uri\":\"{uri}\"}},\"region\":{{\"startLine\":2,\"startColumn\":5}}}}}}]}}]}}]}}"
        ),
    )
    .unwrap();

    let code = greenlight::cli::run(vec![
        "greenlight".into(),
        "check".into(),
        dir.to_string_lossy().into_owned(),
        "--only".into(),
        "EmptyClassFile".into(),
        "--import-ktlint".into(),
        xml_path.to_string_lossy().into_owned(),
        "--import-ktlint".into(),
        sarif_path.to_string_lossy().into_owned(),
        "--format".into(),
        "json".into(),
        "--output".into(),
        out_json.to_string_lossy().into_owned(),
        "--quiet".into(),
    ]);
    let json = std::fs::read_to_string(&out_json).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(code, 1, "imported ktlint error should fail check: {json}");
    assert!(json.contains("\"rule\":\"standard:no-semi\""), "missing xml rule in {json}");
    assert!(json.contains("\"file\":\"src/A.kt\",\"line\":2,\"col\":10"), "missing A.kt loc in {json}");
    assert!(json.contains("\"rule\":\"custom:no-foo\""), "missing sarif rule in {json}");
    assert!(json.contains("\"file\":\"src/B.kt\",\"line\":2,\"col\":5"), "missing B.kt loc in {json}");
    assert!(json.contains("Custom ktlint message"), "missing sarif msg in {json}");
}

/// A project of one Kotlin file, for the probes of examples/abi/, whose rule reports the start of
/// every file it is handed.
fn probe_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-abi-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/Probe.kt"), "fun probe() = Unit\n").unwrap();
    dir
}

/// What `AbiProbe` reported in `dir` with the plugin at `plugin` loaded: (line, column, origin).
fn probe(dir: &Path, plugin: &Path) -> Vec<(u32, u32, Origin)> {
    let mut cfg = Config::new(dir.to_path_buf());
    cfg.plugins = vec![plugin.to_path_buf()];
    cfg.only = vec!["AbiProbe".into()];
    let run = Engine::new(cfg).run();
    run.findings.iter().map(|f| (f.line, f.col, run.metas[f.rule as usize].origin)).collect()
}

/// A plugin built for another interface version is refused, with an error that names both
/// versions, and nothing of it is called but the function that says its version (everything else
/// of it aborts the process).
#[test]
fn a_plugin_of_another_interface_version_is_refused_cleanly() {
    let Some(plugin) = example_library("abi_plugin_mismatch", "a_plugin_of_another_interface_version_is_refused_cleanly") else { return };
    let other = greenlight::plugin::ABI + 1;
    let this = greenlight::plugin::ABI;
    let why = format!("a plugin for greenlight plugin interface version {other}, and this greenlight speaks version {this}: rebuild the plugin against a greenlight crate that speaks version {this}");
    let err = greenlight::plugin::load(&plugin).err().expect("refused");
    assert_eq!(err, format!("{}: {why}", plugin.display()));

    // The command line says so and stops, as for any bad configuration: an exit code (not a
    // crash), nothing checked.
    let dir = probe_project("mismatch");
    let out = Command::new(BIN).arg("check").arg(&dir).arg("--plugin").arg(&plugin).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains(&why), "stderr: {stderr}");
    assert!(!stderr.contains("abi-probe: the host called"), "stderr: {stderr}");

    // A library user's engine skips it (its `Config` was checked by `cli` first).
    assert_eq!(probe(&dir, &plugin), []);
}

/// A plugin built against an older extension, which ends after `origins`: the field it has is
/// read (a lint issue), the ones it does not take their defaults (`check` runs).
#[test]
fn an_older_extension_is_read_as_far_as_it_goes() {
    let Some(plugin) = example_library("abi_plugin_ext_older", "an_older_extension_is_read_as_far_as_it_goes") else { return };
    let p = greenlight::plugin::load(&plugin).unwrap();
    assert_eq!(p.issues().iter().map(|m| (m.id, m.origin)).collect::<Vec<_>>(), [("AbiProbe", Origin::Lint)]);
    assert!(p.wants_kt_file() && !p.wants_sem_file() && p.xml_kinds().is_empty());
    assert_eq!(probe(&probe_project("older"), &plugin), [(1, 1, Origin::Lint)]);
}

/// A plugin built against a newer extension, with fields after the ones this greenlight knows and
/// a kind of XML file it does not know: the fields it knows are read, the rest ignored (every hook
/// it must not call aborts).
#[test]
fn a_newer_extension_is_read_as_far_as_the_host_knows() {
    let Some(plugin) = example_library("abi_plugin_ext_newer", "a_newer_extension_is_read_as_far_as_the_host_knows") else { return };
    let p = greenlight::plugin::load(&plugin).unwrap();
    assert_eq!(p.issues().iter().map(|m| (m.id, m.origin)).collect::<Vec<_>>(), [("AbiProbe", Origin::Lint)]);
    assert!(p.wants_kt_file() && !p.wants_sem_file() && p.xml_kinds().is_empty());
    let dir = probe_project("newer");
    std::fs::create_dir_all(dir.join("src/main/res/layout")).unwrap();
    std::fs::write(dir.join("src/main/res/layout/main.xml"), "<LinearLayout/>\n").unwrap();
    assert_eq!(probe(&dir, &plugin), [(1, 1, Origin::Lint)]);
}

/// A plugin whose extension has size 0 runs as a plugin without one, whatever the rest of the
/// struct says: a custom rule, `check` called, no typed or XML hooks.
#[test]
fn an_empty_extension_is_no_extension() {
    let Some(plugin) = example_library("abi_plugin_ext_empty", "an_empty_extension_is_no_extension") else { return };
    let p = greenlight::plugin::load(&plugin).unwrap();
    assert_eq!(p.issues().iter().map(|m| (m.id, m.origin)).collect::<Vec<_>>(), [("AbiProbe", Origin::Custom)]);
    assert!(p.wants_kt_file() && !p.wants_sem_file() && p.xml_kinds().is_empty());
    assert_eq!(probe(&probe_project("empty"), &plugin), [(1, 1, Origin::Custom)]);
}

/// A plugin that says, per rule, which phases serve it (`issue_caps`, written by hand as a C
/// author would): with only its Kotlin rule on, its XML, typed and project hooks are never called,
/// though the plugin as a whole has them (each aborts the process).
#[test]
fn a_plugin_with_issue_caps_enters_only_the_phases_of_the_rules_on() {
    let Some(plugin) = example_library("abi_plugin_ext_caps", "a_plugin_with_issue_caps_enters_only_the_phases_of_the_rules_on") else { return };
    let p = greenlight::plugin::load(&plugin).unwrap();
    assert!(p.issue_phases().is_some());
    let dir = probe_project("caps");
    std::fs::create_dir_all(dir.join("src/main/res/layout")).unwrap();
    std::fs::write(dir.join("src/main/res/layout/main.xml"), "<LinearLayout/>\n").unwrap();
    // A dependency declaration `AbiGradle`'s hook would be handed, and calls `AbiGradleCall`'s
    // would (were either, the process aborts).
    std::fs::write(dir.join("build.gradle.kts"), "plugins { id(\"com.android.application\") }\n\ndependencies {\n    implementation(\"com.example:a:1.0\")\n    implementation(group = \"com.example\", name = \"b\")\n}\n").unwrap();
    // `AbiProbe` (a custom rule) reports the start of each Kotlin file, the build script included.
    assert_eq!(probe(&dir, &plugin), [(1, 1, Origin::Custom), (1, 1, Origin::Custom)]);
}

/// A hand-written plugin whose `issue_caps` declares less than its typed hook reports: the host
/// judges "needs types" from `CAP_TYPED`, so what the second pass reports for a rule without it
/// is dropped (the rule is judged untyped, and must not report from a pass that has types).
#[test]
fn a_typed_hook_cannot_report_a_rule_that_does_not_declare_it() {
    let Some(plugin) = example_library("abi_plugin_ext_undeclared", "a_typed_hook_cannot_report_a_rule_that_does_not_declare_it") else { return };
    let dir = probe_project("undeclared");
    let mut cfg = Config::new(dir);
    cfg.plugins = vec![plugin];
    cfg.only = vec!["AbiProbe".into(), "AbiTyped".into()];
    let run = Engine::new(cfg).run();
    let mut got: Vec<String> = run.findings.iter().map(|f| format!("{}: {}", run.metas[f.rule as usize].id, f.msg)).collect();
    got.sort();
    assert_eq!(got, ["AbiProbe: AbiProbe: check ran.", "AbiTyped: AbiTyped: check_typed ran."]);
}

/// A project for the `phases_*` plugins (examples/phases/): one finding of each family in main
/// sources, more in a test source (which lint's issues skip), and files of other XML kinds.
fn phases_project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-plugin-phases-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let files: [(&str, &str); 7] = [
        ("app/src/main/res/drawable/icon.xml", "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <path android:fillColor=\"#FF0000\" />\n    <path android:fillColor=\"@color/ok\" />\n</vector>\n"),
        ("app/src/main/res/layout/main.xml", "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\" android:fillColor=\"#00FF00\" />\n"),
        ("app/src/main/java/a/A.kt", "package a\n\nclass Dup\n\nfun f() {\n    println(\"x\")\n}\n"),
        ("app/src/main/java/b/B.kt", "package b\n\nclass Dup\n"),
        ("app/src/main/java/io/element/android/tests/testutils/lambda/Lambda.kt", "package io.element.android.tests.testutils.lambda\n\nfun lambdaError(): Nothing = throw IllegalStateException()\n"),
        ("app/src/main/java/a/Caller.kt", "package a\n\nimport io.element.android.tests.testutils.lambda.lambdaError\n\nfun g() {\n    lambdaError()\n    println(\"y\")\n}\n"),
        ("app/src/test/java/t/T.kt", "package t\n\nimport io.element.android.tests.testutils.lambda.lambdaError\n\nclass Dup\n\nfun h() {\n    lambdaError()\n    println(\"z\")\n}\n"),
    ];
    for (rel, text) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

/// What `greenlight check --only ONLY` printed with the plugins loaded (`legacy`: as plugins built
/// before `issue_caps`, `GREENLIGHT_PHASES_LEGACY`): its findings, sorted, and each plugin's hook
/// counts (`GREENLIGHT_PHASE_COUNTS`), by plugin name.
fn phases_run(dir: &Path, plugins: &[&Path], only: &str, legacy: bool) -> (Vec<String>, std::collections::BTreeMap<String, std::collections::BTreeMap<String, u64>>) {
    phases_check(&[dir.as_os_str(), "--only".as_ref(), only.as_ref()], plugins, legacy)
}

/// What `greenlight check --no-cache ARGS` printed with the plugins loaded, as `phases_run` says.
///
/// The report is read as text, so text is asked for (`--format text`). Without it, under GitHub
/// Actions (`GITHUB_ACTIONS` set) the report is annotations, none of which reads as a finding
/// here. The child runs as under Actions on every host, so a run that does not ask for text fails
/// locally too, and a line of the report that is not a finding fails rather than being dropped.
fn phases_check(args: &[&std::ffi::OsStr], plugins: &[&Path], legacy: bool) -> (Vec<String>, std::collections::BTreeMap<String, std::collections::BTreeMap<String, u64>>) {
    let only = args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ");
    let mut cmd = Command::new(BIN);
    cmd.arg("check").args(args).args(["--no-cache", "--format", "text"]).env("GITHUB_ACTIONS", "true").env("GREENLIGHT_PHASE_COUNTS", "1").env_remove("GREENLIGHT_PHASES_LEGACY");
    for p in plugins {
        cmd.arg("--plugin").arg(p);
    }
    if legacy {
        cmd.env("GREENLIGHT_PHASES_LEGACY", "1");
    }
    let out = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(matches!(out.status.code(), Some(0 | 1)), "{only}: {stderr}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let (mut found, other): (Vec<String>, Vec<String>) = stdout.lines().filter(|l| !l.is_empty()).map(str::to_string).partition(|l| l.contains(": warning: ") || l.contains(": error: "));
    assert!(other.is_empty(), "{only}: report lines that are not text findings: {other:?}");
    found.sort();
    let counts = stderr
        .lines()
        .filter_map(|l| l.strip_prefix("PHASES "))
        .map(|l| {
            let mut fields = l.split(' ').filter_map(|kv| kv.split_once('='));
            let name = fields.next().map_or("", |(_, v)| v).to_string();
            (name, fields.map(|(k, v)| (k.to_string(), v.parse().unwrap())).collect())
        })
        .collect();
    (found, counts)
}

/// Issue #191: a plugin bundling rules of every phase (examples/phases_mixed.rs) with one rule on
/// enters only that rule's phases: with only its XML rule on, no Kotlin, typed or project hook,
/// no tree and no project file or fact handed over, as a plugin of just that rule
/// (examples/phases_xml.rs); likewise in every other family. And in every family it finds exactly
/// what it found before per-rule phases (the same plugin, legacy) and what the dedicated plugin
/// finds.
#[test]
fn a_mixed_plugin_enters_only_the_phases_of_the_rules_on() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let test = "a_mixed_plugin_enters_only_the_phases_of_the_rules_on";
    let libs: Vec<Option<PathBuf>> = ["phases_mixed", "phases_xml", "phases_kotlin", "phases_typed", "phases_project"].iter().map(|n| example_library(n, test)).collect();
    let Some(libs) = libs.into_iter().collect::<Option<Vec<PathBuf>>>() else { return };
    let (mixed, dedicated) = (&libs[0], &libs[1..]);
    let dir = phases_project("families");

    let (found, counts) = phases_run(&dir, &[mixed], "PhasesXmlColor", false);
    assert_eq!(found, ["app/src/main/res/drawable/icon.xml:2:30: warning: Use a colour resource, not a literal fillColor [PhasesXmlColor]"]);
    let c = &counts["phases-mixed"];
    for hook in ["check", "check_kt_parsed", "check_typed", "check_typed_parsed", "check_xml", "finish_project", "tree_nodes", "project_files", "project_facts"] {
        assert_eq!(c[hook], 0, "{hook} entered with only the XML rule on: {c:?}");
    }
    // The one drawable, as the dedicated plugin.
    assert_eq!(c["check_xml_v2"], 1, "{c:?}");
    let (dedicated_found, dedicated_counts) = phases_run(&dir, &[&dedicated[0]], "PhasesXmlColor", false);
    assert_eq!(found, dedicated_found);
    assert_eq!(c, &dedicated_counts["phases-xml"]);
    // Before per-rule phases, the same plugin entered every phase it has.
    let (_, legacy_counts) = phases_run(&dir, &[mixed], "PhasesXmlColor", true);
    let l = &legacy_counts["phases-mixed"];
    assert!(l["check_kt_parsed"] > 0 && l["check_typed_parsed"] > 0 && l["finish_project"] == 1, "{l:?}");

    // Findings, family by family and all together: the mixed plugin now, before, and the
    // dedicated plugins.
    // And with one family on, the mixed plugin is entered exactly as that family's plugin is: the
    // same hooks, as often, handed the same trees, files and facts (the typed rule, a lint issue,
    // skips the test source; the project rule's facts come from every file).
    let families = [("PhasesXmlColor", "phases-xml"), ("PhasesKotlinPrintln", "phases-kotlin"), ("PhasesTypedLambdaError", "phases-typed"), ("PhasesProjectDupe", "phases-project")];
    let all = families.iter().map(|(id, _)| *id).collect::<Vec<_>>().join(",");
    let one_by_one = families.iter().enumerate().map(|(i, &(id, name))| (id.to_string(), vec![dedicated[i].as_path()], Some(name)));
    for (only, plugins, name) in one_by_one.chain([(all, dedicated.iter().map(PathBuf::as_path).collect(), None)]) {
        let (now, now_counts) = phases_run(&dir, &[mixed], &only, false);
        let (before, _) = phases_run(&dir, &[mixed], &only, true);
        let (alone, alone_counts) = phases_run(&dir, &plugins, &only, false);
        assert!(!now.is_empty(), "{only}: found nothing");
        assert_eq!(now, before, "{only}: the mixed plugin finds what it found before per-rule phases");
        assert_eq!(now, alone, "{only}: the mixed plugin finds what the dedicated ones find");
        if let Some(name) = name {
            assert_eq!(now_counts["phases-mixed"], alone_counts[name], "{only}: the mixed plugin is entered as {name} is");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The mixed plugin's per-rule phases against what the engine itself narrows a run by, with the
/// findings written out (not taken from another run of the same host): a rule off in a file
/// (`lint.xml`'s `ignore`, a targeted run's other files, a detekt-style `excludes`) whose project
/// rule is on in the run still has its facts recorded there, as the project rule's `finish` reads
/// them from every file; and a phase of a rule off in a file is not entered there.
#[test]
fn a_mixed_plugin_still_records_facts_where_its_project_rule_is_off() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let test = "a_mixed_plugin_still_records_facts_where_its_project_rule_is_off";
    let Some(mixed) = example_library("phases_mixed", test) else { return };
    let Some(xml_facts) = example_library("phases_xml_facts", test) else { return };
    let dir = phases_project("facts");
    let os = |s: &str| std::ffi::OsString::from(s);
    let arg = |p: &Path| p.as_os_str().to_os_string();
    let run = |args: &[std::ffi::OsString]| phases_check(&args.iter().map(|a| a.as_os_str()).collect::<Vec<_>>(), &[&mixed], false);
    let dupe = |rel: &str| format!("{rel}:3:7: warning: Duplicate class `Dup`. [PhasesProjectDupe]");
    let (a, b) = ("app/src/main/java/a/A.kt", "app/src/main/java/b/B.kt");

    // The whole project: the two main sources' classes (the test source's is lint's to skip).
    let (found, _) = run(&[arg(&dir), os("--only"), os("PhasesProjectDupe")]);
    assert_eq!(found, [dupe(a), dupe(b)]);

    // lint.xml ignores the project rule in `b/`: B.kt's finding goes, but its class is still a fact
    // that makes A.kt's a duplicate.
    std::fs::write(dir.join("lint.xml"), "<lint>\n    <issue id=\"PhasesProjectDupe\">\n        <ignore path=\"app/src/main/java/b/**\" />\n    </issue>\n</lint>\n").unwrap();
    let (found, _) = run(&[arg(&dir), os("--only"), os("PhasesProjectDupe"), os("--lint-config"), arg(&dir.join("lint.xml"))]);
    assert_eq!(found, [dupe(a)], "a file the project rule is ignored in still records its facts");

    // A run targeting A.kt: every other file is quiet, but still feeds the project rule (whose
    // facts come from the typed pass, which a quiet file enters with its rules on).
    let (found, counts) = run(&[os("--root"), arg(&dir), arg(&dir.join(a)), os("--only"), os("PhasesProjectDupe")]);
    assert_eq!(found, [dupe(a)], "a file a targeted run does not report on still records its facts");
    assert_eq!(counts["phases-mixed"]["finish_project"], 1);
    // Likewise a project rule whose facts come from the XML pass, where a quiet file has every rule
    // off: a second drawable of the same literal colour, not targeted, still makes the targeted
    // one's a repeat.
    let drawable = "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <path android:fillColor=\"#FF0000\" />\n</vector>\n";
    std::fs::write(dir.join("app/src/main/res/drawable/other.xml"), drawable).unwrap();
    let icon = "app/src/main/res/drawable/icon.xml";
    let (found, counts) = phases_check(&[os("--root").as_os_str(), dir.as_os_str(), dir.join(icon).as_os_str(), os("--only").as_os_str(), os("PhasesXmlColorTwice").as_os_str()], &[&xml_facts], false);
    assert_eq!(found, [format!("{icon}:2:30: warning: Fill colour `#FF0000` is also used in another file. [PhasesXmlColorTwice]")], "a quiet file's XML facts");
    let c = &counts["phases-xml-facts"];
    assert_eq!((c["check_xml_v2"], c["check_kt_parsed"], c["check_typed_parsed"], c["finish_project"]), (2, 0, 0, 1), "{c:?}");
    std::fs::remove_file(dir.join("app/src/main/res/drawable/other.xml")).unwrap();

    // A detekt-style `excludes` of the Kotlin rule (not a lint rule): with the project rule on too,
    // the Kotlin hook is entered only in the three Kotlin files the Kotlin rule is on in, and the
    // typed hook (where the project rule records its facts) in all five.
    std::fs::write(dir.join("detekt.yml"), "phases:\n  PhasesKotlinPrintln:\n    excludes: [\"**/a/**\"]\n").unwrap();
    let (found, counts) = run(&[arg(&dir), os("--only"), os("PhasesKotlinPrintln,PhasesProjectDupe"), os("--detekt-config"), arg(&dir.join("detekt.yml"))]);
    assert_eq!(found, [dupe(a), dupe(b), "app/src/test/java/t/T.kt:9:5: warning: Do not use println [PhasesKotlinPrintln]".to_string()]);
    let c = &counts["phases-mixed"];
    assert_eq!((c["check_kt_parsed"], c["check_typed_parsed"], c["finish_project"]), (3, 5, 1), "{c:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// lint analyses only Android modules: two modules and no settings or root build script, `app`
/// applying the Android plugin and `lib` Kotlin JVM, each with a drawable the mixed plugin's XML
/// rule reports. The XML rule reports in `app` alone, whether or not the plugin's project rule (the
/// only project check here) is on: the plugins each module applies come from the build scripts,
/// which are read for any lint rule. And its Kotlin rule (not lint's) reports in both build scripts
/// (`.kts`), which are then parsed with every Kotlin file.
#[test]
fn a_mixed_plugin_reports_lint_findings_in_android_modules_alone() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let test = "a_mixed_plugin_reports_lint_findings_in_android_modules_alone";
    let Some(mixed) = example_library("phases_mixed", test) else { return };
    let dir = std::env::temp_dir().join(format!("greenlight-plugin-phases-modules-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let drawable = "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <path android:fillColor=\"#FF0000\" />\n</vector>\n";
    for (rel, text) in [
        ("app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n\nprintln(\"app\")\n"),
        ("lib/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n\nprintln(\"lib\")\n"),
        ("app/src/main/res/drawable/icon.xml", drawable),
        ("lib/src/main/res/drawable/icon.xml", drawable),
    ] {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let xml = "app/src/main/res/drawable/icon.xml:2:30: warning: Use a colour resource, not a literal fillColor [PhasesXmlColor]";
    let println = |m: &str| format!("{m}/build.gradle.kts:3:1: warning: Do not use println [PhasesKotlinPrintln]");
    for legacy in [false, true] {
        for only in ["PhasesXmlColor", "PhasesXmlColor,PhasesProjectDupe"] {
            let (found, _) = phases_run(&dir, &[&mixed], only, legacy);
            assert_eq!(found, [xml], "{only}, legacy {legacy}");
        }
        let (found, counts) = phases_run(&dir, &[&mixed], "PhasesXmlColor,PhasesKotlinPrintln", legacy);
        assert_eq!(found, [println("app"), xml.to_string(), println("lib")], "legacy {legacy}");
        if !legacy {
            let c = &counts["phases-mixed"];
            assert_eq!((c["check_kt_parsed"], c["check_xml_v2"], c["check_typed_parsed"], c["finish_project"]), (2, 2, 0, 0), "{c:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a run lists does not depend on which of a plugin's rules are on: the project's `.java`
/// files (facts for the project checks; lint's typed checks look for `package-info.java`
/// themselves in every run) are listed whenever a check with a project hook is active, the mixed
/// plugin's with only its XML rule on too, as before per-rule phases.
#[test]
fn a_mixed_plugin_lists_java_files_whichever_of_its_rules_are_on() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mixed) = example_library("phases_mixed", "a_mixed_plugin_lists_java_files_whichever_of_its_rules_are_on") else { return };
    let dir = phases_project("java");
    std::fs::write(dir.join("app/src/main/java/a/package-info.java"), "@Deprecated\npackage a;\n").unwrap();
    let listed = |plugins: Vec<PathBuf>, only: &str| {
        let mut cfg = Config::new(dir.clone());
        cfg.plugins = plugins;
        cfg.only = vec![only.to_string()];
        let run = Engine::new(cfg).run();
        run.files.iter().any(|f| f.rel.ends_with(".java"))
    };
    assert!(listed(vec![mixed.clone()], "PhasesXmlColor"), "the plugin's project rule off");
    assert!(listed(vec![mixed.clone()], "PhasesProjectDupe"), "the plugin's project rule on");
    assert!(!listed(Vec::new(), "HardcodedText"), "no check with a project hook");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `greenlight CMD DIR ARGS` with the plugins loaded (`legacy`: as plugins built before
/// `issue_caps`), as under GitHub Actions (so `--format text` is asked for where a report is
/// read): stdout's lines, sorted, and stderr.
fn phases_cmd(cmd: &str, dir: &Path, args: &[&str], plugins: &[&Path], legacy: bool) -> (Vec<String>, String) {
    let mut c = Command::new(BIN);
    c.arg(cmd).arg(dir).args(args).arg("--no-cache").env("GITHUB_ACTIONS", "true").env_remove("GREENLIGHT_PHASES_LEGACY").env_remove("GREENLIGHT_PHASE_COUNTS");
    for p in plugins {
        c.arg("--plugin").arg(p);
    }
    if legacy {
        c.env("GREENLIGHT_PHASES_LEGACY", "1");
    }
    let out = c.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(matches!(out.status.code(), Some(0 | 1)), "{cmd} {args:?}: {stderr}");
    let mut lines: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
    lines.sort();
    (lines, stderr)
}

/// The ids of the `phases_*` plugins' rules among `lines` (text findings, or a hand-off's ids),
/// sorted, once each.
fn phases_ids(lines: &[String]) -> Vec<String> {
    const IDS: [&str; 4] = ["PhasesXmlColor", "PhasesKotlinPrintln", "PhasesTypedLambdaError", "PhasesProjectDupe"];
    let mut ids: Vec<String> = lines.iter().filter_map(|l| IDS.into_iter().find(|id| l == id || l.ends_with(&format!("[{id}]")))).map(str::to_string).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Issue #206: a plugin's rules are typed one by one (`issue_caps`), not as the plugin. With
/// `--no-types` the mixed plugin's XML and syntax rules run and find what the dedicated plugins
/// find, while its typed rule and its project rule (whose facts come from the typed pass) are off,
/// as the dedicated plugins' are. Built before `issue_caps` (legacy), the mixed plugin is typed as
/// a whole and finds nothing, as before. The lint hand-off hands off exactly the lint rules `check`
/// runs (the XML rule; the Kotlin rule is not lint's), of the mixed plugin as of the dedicated
/// one; and `baseline` rewrites a baseline of the untyped rules without types.
#[test]
fn a_mixed_plugins_untyped_rules_run_without_types() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let test = "a_mixed_plugins_untyped_rules_run_without_types";
    let libs: Vec<Option<PathBuf>> = ["phases_mixed", "phases_xml", "phases_kotlin", "phases_typed", "phases_project"].iter().map(|n| example_library(n, test)).collect();
    let Some(libs) = libs.into_iter().collect::<Option<Vec<PathBuf>>>() else { return };
    let mixed: &[&Path] = &[&libs[0]];
    let dedicated: Vec<&Path> = libs[1..].iter().map(PathBuf::as_path).collect();
    let dir = phases_project("no-types");
    let all = "PhasesXmlColor,PhasesKotlinPrintln,PhasesTypedLambdaError,PhasesProjectDupe";
    let check = |only: &str, plugins: &[&Path], legacy: bool| phases_cmd("check", &dir, &["--only", only, "--no-types", "--format", "text", "--no-baseline"], plugins, legacy).0;

    let untyped = [
        "app/src/main/java/a/A.kt:6:5: warning: Do not use println [PhasesKotlinPrintln]",
        "app/src/main/java/a/Caller.kt:7:5: warning: Do not use println [PhasesKotlinPrintln]",
        "app/src/main/res/drawable/icon.xml:2:30: warning: Use a colour resource, not a literal fillColor [PhasesXmlColor]",
        "app/src/test/java/t/T.kt:9:5: warning: Do not use println [PhasesKotlinPrintln]",
    ];
    for only in ["PhasesXmlColor,PhasesKotlinPrintln", all] {
        assert_eq!(check(only, mixed, false), untyped, "{only}: the mixed plugin without types");
        assert_eq!(check(only, &dedicated, false), untyped, "{only}: the dedicated plugins without types");
        assert_eq!(check(only, mixed, true), Vec::<String>::new(), "{only}: the mixed plugin built before issue_caps is typed whole");
    }
    // With types, all four, the same either way.
    let typed = |plugins: &[&Path], legacy: bool| phases_cmd("check", &dir, &["--only", all, "--format", "text", "--no-baseline"], plugins, legacy).0;
    let with_types = typed(mixed, false);
    assert_eq!(phases_ids(&with_types), ["PhasesKotlinPrintln", "PhasesProjectDupe", "PhasesTypedLambdaError", "PhasesXmlColor"]);
    assert_eq!(with_types, typed(&dedicated, false));
    assert_eq!(with_types, typed(mixed, true));

    // The hand-off without types: the lint rules `check` runs are handed off, the others stay.
    let handoff = |plugins: &[&Path], legacy: bool| phases_ids(&phases_cmd("rules", &dir, &["--lint-handoff", "--format", "ids", "--no-types"], plugins, legacy).0);
    assert_eq!(handoff(mixed, false), ["PhasesXmlColor"]);
    assert_eq!(handoff(&dedicated, false), ["PhasesXmlColor"]);
    assert_eq!(handoff(mixed, true), Vec::<String>::new());

    // A baseline of the untyped rules' findings is rewritten without types, as with the dedicated
    // plugins (before, it held findings of rules that were off, and `baseline` refused), and a run
    // without types matches its entries.
    let baseline = dir.join("baseline.txt");
    let b = baseline.to_str().unwrap();
    for plugins in [mixed, &dedicated[..]] {
        let _ = std::fs::remove_file(&baseline);
        phases_cmd("baseline", &dir, &["--only", "PhasesXmlColor,PhasesKotlinPrintln", "--baseline", b], plugins, false);
        let (_, err) = phases_cmd("baseline", &dir, &["--only", all, "--no-types", "--baseline", b], plugins, false);
        assert!(err.contains("wrote 4 findings"), "{err}");
        let (found, err) = phases_cmd("check", &dir, &["--only", all, "--no-types", "--format", "text", "--baseline", b], plugins, false);
        assert!(found.is_empty() && err.contains("0 new findings (0 errors), 4 in the baseline"), "{found:?} {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Issue #206, the lint hand-off in a project with a `.java` file (which greenlight does not read,
/// as lint does): a mixed plugin's XML-only lint rule reads no Kotlin or Java, so it is handed off
/// exactly as with the dedicated plugin, though the plugin as a whole reads Kotlin. Built before
/// `issue_caps`, the plugin reads Kotlin whole, and its rule stays with lint.
#[test]
fn a_mixed_plugins_xml_rule_is_handed_off_in_a_project_with_java_as_the_dedicated_ones_is() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let test = "a_mixed_plugins_xml_rule_is_handed_off_in_a_project_with_java_as_the_dedicated_ones_is";
    let libs: Vec<Option<PathBuf>> = ["phases_mixed", "phases_xml"].iter().map(|n| example_library(n, test)).collect();
    let Some(libs) = libs.into_iter().collect::<Option<Vec<PathBuf>>>() else { return };
    let dir = phases_project("java-handoff");
    std::fs::write(dir.join("app/src/main/java/a/J.java"), "package a;\n\nclass J {}\n").unwrap();
    let handoff = |plugin: &Path, legacy: bool| phases_ids(&phases_cmd("rules", &dir, &["--lint-handoff", "--format", "ids", "--no-types"], &[plugin], legacy).0);
    assert_eq!(handoff(&libs[1], false), ["PhasesXmlColor"]);
    assert_eq!(handoff(&libs[0], false), ["PhasesXmlColor"]);
    assert_eq!(handoff(&libs[0], true), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Issue #206, a model out of date for one module (`stale-model = "hold"`, the default), made as
/// `greenlight model` makes one and then outdated by a change to the module's build script: there,
/// the mixed plugin's XML and syntax rules report and their baseline entries are judged, and its
/// typed rule and project rule (facts from the typed pass) are held, as the dedicated plugins'.
/// Built before `issue_caps` (legacy), the mixed plugin had every rule held there.
#[test]
fn a_mixed_plugins_untyped_rules_are_not_held_in_a_stale_module() {
    use greenlight::model::{key, Model, Module, MODEL_FILE};
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let test = "a_mixed_plugins_untyped_rules_are_not_held_in_a_stale_module";
    let libs: Vec<Option<PathBuf>> = ["phases_mixed", "phases_xml", "phases_kotlin", "phases_typed", "phases_project"].iter().map(|n| example_library(n, test)).collect();
    let Some(libs) = libs.into_iter().collect::<Option<Vec<PathBuf>>>() else { return };
    let mixed: &[&Path] = &[&libs[0]];
    let dedicated: Vec<&Path> = libs[1..].iter().map(PathBuf::as_path).collect();
    let dir = std::env::temp_dir().join(format!("greenlight-plugin-phases-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let write = |rel: &str, text: &str| {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("settings.gradle.kts", "rootProject.name = \"p\"\ninclude(\":app\", \":lib\")\n");
    write("build.gradle.kts", "");
    write("app/src/main/java/io/element/android/tests/testutils/lambda/Lambda.kt", "package io.element.android.tests.testutils.lambda\n\nfun lambdaError(): Nothing = throw IllegalStateException()\n");
    let source = "\n\nimport io.element.android.tests.testutils.lambda.lambdaError\n\nclass Dup\n\nfun f() {\n    println(\"x\")\n    lambdaError()\n}\n";
    for m in ["app", "lib"] {
        write(&format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.library\") }\n");
        write(&format!("{m}/src/main/res/drawable/icon.xml"), "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <path android:fillColor=\"#FF0000\" />\n</vector>\n");
        write(&format!("{m}/src/main/java/{m}/A.kt"), &format!("package {m}{source}"));
    }
    let snapshot = key::Snapshot::of(&dir);
    let module = |path: &str, dir: &str| Module { path: path.into(), dir: dir.into(), ..Module::default() };
    let model = Model { key: snapshot.key(), key_files: snapshot.hashes, modules: vec![module(":app", "app"), module(":lib", "lib")], ..Model::default() };
    write(MODEL_FILE, &model.write());
    let all = "PhasesXmlColor,PhasesKotlinPrintln,PhasesTypedLambdaError,PhasesProjectDupe";
    let check = |plugins: &[&Path], legacy: bool, baseline: &[&str]| {
        let args = [&["--only", all, "--format", "text"][..], if baseline.is_empty() { &["--no-baseline"] } else { baseline }].concat();
        phases_cmd("check", &dir, &args, plugins, legacy)
    };
    let finding = |m: &str, at: &str, what: &str| format!("{m}/src/main/{at}: warning: {what}");
    let xml = |m: &str| finding(m, "res/drawable/icon.xml:2:30", "Use a colour resource, not a literal fillColor [PhasesXmlColor]");
    let println = |m: &str| finding(m, &format!("java/{m}/A.kt:8:5"), "Do not use println [PhasesKotlinPrintln]");
    let typed = |m: &str| finding(m, &format!("java/{m}/A.kt:9:5"), "lambdaError() call [PhasesTypedLambdaError]");
    let dupe = |m: &str| finding(m, &format!("java/{m}/A.kt:5:7"), "Duplicate class `Dup`. [PhasesProjectDupe]");
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };

    // Fresh: every rule in both modules, whichever plugins.
    let fresh = sorted(["app", "lib"].iter().flat_map(|m| [xml(m), println(m), typed(m), dupe(m)]).collect());
    for (plugins, legacy) in [(mixed, false), (mixed, true), (&dedicated[..], false)] {
        let (found, err) = check(plugins, legacy, &[]);
        assert_eq!(found, fresh, "legacy {legacy}: {err}");
        assert!(!err.contains("out of date"), "{err}");
    }
    let baseline = dir.join("baseline.txt");
    let b = baseline.to_str().unwrap();
    phases_cmd("baseline", &dir, &["--only", all, "--baseline", b], mixed, false);

    // `lib`'s script changes: the model is out of date for `lib`.
    write("lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\ndependencies { implementation(\"a:b:1\") }\n");
    let held = sorted([xml("app"), println("app"), typed("app"), dupe("app"), xml("lib"), println("lib")].into());
    for plugins in [mixed, &dedicated[..]] {
        let (found, err) = check(plugins, false, &[]);
        assert_eq!(found, held, "{err}");
        assert!(err.contains(".greenlight/model is out of date for 1 module (lib)"), "{err}");
    }
    // Before `issue_caps`, everything of the mixed plugin was held in `lib`.
    let (found, _) = check(mixed, true, &[]);
    assert_eq!(found, sorted([xml("app"), println("app"), typed("app"), dupe("app")].into()));
    // The hand-off keeps with lint the lint rules held in `lib`, and hands off the one `check`
    // reports everywhere (the XML rule), of the mixed plugin as of the dedicated ones.
    let handoff = |plugins: &[&Path], legacy: bool| phases_ids(&phases_cmd("rules", &dir, &["--lint-handoff", "--format", "ids"], plugins, legacy).0);
    assert_eq!(handoff(mixed, false), ["PhasesXmlColor"]);
    assert_eq!(handoff(&dedicated, false), ["PhasesXmlColor"]);
    assert_eq!(handoff(mixed, true), Vec::<String>::new());

    // `lib`'s XML, syntax and typed findings go (its class stays, a duplicate of `app`'s). Its XML
    // and syntax rules' baseline entries are judged gone, its typed and project rules' are held;
    // `baseline --prune` drops the first and keeps the second.
    write("lib/src/main/res/drawable/icon.xml", "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <path android:fillColor=\"@color/ok\" />\n</vector>\n");
    write("lib/src/main/java/lib/A.kt", "package lib\n\nclass Dup\n");
    // A baseline's (file, rule) entries.
    let entries = |path: &Path| {
        let mut file = String::new();
        let mut out = Vec::new();
        for l in std::fs::read_to_string(path).unwrap().lines().filter(|l| !l.starts_with('#')) {
            match l.strip_prefix("  ") {
                Some(rest) => out.push(format!("{file} {}", rest.split_whitespace().next().unwrap())),
                None => file = l.to_string(),
            }
        }
        out
    };
    let mut pruned = Vec::new();
    for (plugins, legacy) in [(mixed, false), (&dedicated[..], false), (mixed, true)] {
        let copy = dir.join(format!("baseline-{}-{legacy}.txt", plugins.len()));
        std::fs::copy(&baseline, &copy).unwrap();
        let c = copy.to_str().unwrap();
        let (found, err) = check(plugins, legacy, &["--baseline", c]);
        assert!(found.is_empty(), "{found:?}");
        let gone = if legacy { "0 new findings (0 errors), 4 in the baseline\n" } else { "0 new findings (0 errors), 4 in the baseline, 2 baseline entries no longer found" };
        assert!(err.contains(gone), "legacy {legacy}: {err}");
        phases_cmd("baseline", &dir, &["--only", all, "--prune", "--baseline", c], plugins, legacy);
        pruned.push((legacy, std::fs::read_to_string(&copy).unwrap(), entries(&copy)));
    }
    assert_eq!(pruned[0].1, pruned[1].1, "the mixed plugin prunes what the dedicated plugins prune");
    let app = ["app/src/main/java/app/A.kt PhasesKotlinPrintln", "app/src/main/java/app/A.kt PhasesProjectDupe", "app/src/main/java/app/A.kt PhasesTypedLambdaError", "app/src/main/res/drawable/icon.xml PhasesXmlColor"];
    let lib_held = ["lib/src/main/java/lib/A.kt PhasesProjectDupe", "lib/src/main/java/lib/A.kt PhasesTypedLambdaError"];
    assert_eq!(sorted(pruned[0].2.clone()), sorted(app.iter().chain(&lib_held).map(|s| s.to_string()).collect()), "{}", pruned[0].1);
    // Before `issue_caps`, every entry of `lib` was held.
    assert_eq!(pruned[2].2, entries(&baseline), "legacy");
    assert_eq!(pruned[2].2.len(), 8);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Issue #192: the port of a lint `GradleScanner` (`examples/ported/sample_only_dependency.rs`) in
/// the example plugin reports what the same rule built into a `greenlight` reports
/// (`tests/ported_rules.rs`): the forbidden module's two declarations at their values, nothing
/// under `samples/`, nothing suppressed, nothing in the Groovy script; a lint issue.
#[test]
fn a_gradle_scanner_port_runs_in_a_plugin() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(plugin) = example_library("example_plugin", "a_gradle_scanner_port_runs_in_a_plugin") else { return };
    let mut cfg = Config::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported-gradle"));
    cfg.plugins = vec![plugin];
    cfg.only = vec!["SampleOnlyDependency".into()];
    let run = Engine::new(cfg).run();
    let found: Vec<String> = run
        .findings
        .iter()
        .map(|f| format!("{}:{}:{} {:?} {}", run.files[f.file as usize].rel, f.line, f.col, run.metas[f.rule as usize].origin, f.msg))
        .collect();
    assert_eq!(
        found,
        [
            "app/build.gradle.kts:12:20 Lint `libs.example.images` is for the samples only: declare it in a module under `samples/`",
            "app/build.gradle.kts:13:45 Lint `libs.example.images` is for the samples only: declare it in a module under `samples/`",
        ]
    );
}

/// Two Android modules whose build scripts declare dependencies, and a drawable.
fn gradle_phases_project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-plugin-gradle-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let drawable = "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <path android:fillColor=\"#FF0000\" />\n</vector>\n";
    for (rel, text) in [
        ("settings.gradle.kts", "include(\":app\", \":lib\")\n"),
        ("app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n\ndependencies {\n    implementation(\"com.example:a:1.0\")\n    implementation(libs.example.b)\n    api(\"com.example:c:1.0\")\n    implementation(group = \"com.example\", name = \"e\", version = \"1.0\")\n}\n"),
        ("lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\n\ndependencies {\n    implementation(\"com.example:d:1.0\")\n}\n"),
        ("legacy/build.gradle", "dependencies {\n    implementation(\"com.example:e:1.0\")\n}\n"),
        ("app/src/main/res/drawable/icon.xml", drawable),
    ] {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

/// Pay only when used: the mixed plugin bundles a rule served by the dependency declarations
/// (`PhasesGradleCoordinate`). With it off, the plugin is never handed a declaration, whichever of
/// its other rules are on (the Kotlin one sees the build scripts); with it on, once per
/// declaration of the Kotlin build scripts (none of the Groovy one) and nothing of its Kotlin
/// pass; with it off in a module (`lint.xml`), not for that module's.
#[test]
fn a_plugin_is_handed_dependency_declarations_only_where_its_rule_is_on() {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mixed) = example_library("phases_mixed", "a_plugin_is_handed_dependency_declarations_only_where_its_rule_is_on") else { return };
    let dir = gradle_phases_project("calls");
    let coordinate = |file: &str, line: u32, ga: &str| format!("{file}:{line}:20: warning: Declare `{ga}` in the version catalog [PhasesGradleCoordinate]");
    let (app, lib) = ("app/build.gradle.kts", "lib/build.gradle.kts");

    for only in ["PhasesXmlColor", "PhasesKotlinPrintln", "PhasesXmlColor,PhasesKotlinPrintln,PhasesTypedLambdaError,PhasesProjectDupe"] {
        let (_, counts) = phases_run(&dir, &[&mixed], only, false);
        assert_eq!(counts["phases-mixed"]["check_gradle_dependency"], 0, "{only}: {:?}", counts["phases-mixed"]);
        assert_eq!(counts["phases-mixed"]["check_gradle_method_call"], 0, "{only}: {:?}", counts["phases-mixed"]);
    }

    let (found, counts) = phases_run(&dir, &[&mixed], "PhasesGradleCoordinate", false);
    let mut expected = vec![coordinate(app, 4, "com.example:a"), coordinate(app, 6, "com.example:c").replace(":6:20:", ":6:9:"), coordinate(lib, 4, "com.example:d")];
    expected.sort();
    assert_eq!(found, expected);
    let c = &counts["phases-mixed"];
    assert_eq!(c["check_gradle_dependency"], 4, "{c:?}");
    for hook in ["check", "check_kt_parsed", "check_typed", "check_typed_parsed", "check_xml", "check_xml_v2", "finish_project", "check_gradle_method_call"] {
        assert_eq!(c[hook], 0, "{hook} entered with only the dependency rule on: {c:?}");
    }

    // Issue #211: the rule served by the calls of the dependency blocks alone. Once per call of
    // the Kotlin scripts' dependency blocks (four in `app`, one in `lib`), no declaration, nothing
    // of the Kotlin pass.
    let (found, counts) = phases_run(&dir, &[&mixed], "PhasesGradleNamedCall", false);
    assert_eq!(found, [format!("{app}:7:5: warning: Declare \"com.example\":\"e\" in the version catalog [PhasesGradleNamedCall]")]);
    let c = &counts["phases-mixed"];
    assert_eq!(c["check_gradle_method_call"], 5, "{c:?}");
    for hook in ["check", "check_kt_parsed", "check_typed", "check_typed_parsed", "check_xml", "check_xml_v2", "finish_project", "check_gradle_dependency"] {
        assert_eq!(c[hook], 0, "{hook} entered with only the method-call rule on: {c:?}");
    }

    std::fs::write(dir.join("lint.xml"), "<lint>\n    <issue id=\"PhasesGradleCoordinate\">\n        <ignore path=\"app/**\" />\n    </issue>\n</lint>\n").unwrap();
    let (found, counts) = phases_check(&[dir.as_os_str(), "--only".as_ref(), "PhasesGradleCoordinate".as_ref(), "--lint-config".as_ref(), dir.join("lint.xml").as_os_str()], &[&mixed], false);
    assert_eq!(found, [coordinate(lib, 4, "com.example:d")]);
    assert_eq!(counts["phases-mixed"]["check_gradle_dependency"], 1);
    assert_eq!(counts["phases-mixed"]["check_gradle_method_call"], 0);
    let _ = std::fs::remove_dir_all(&dir);
}

// --- Issue #192: the reference suite, through the example plugin ----------------------------------

#[path = "gradle_reference/mod.rs"]
mod gradle_reference;

/// Run `body` with a runner and a command line that load the example plugin (the ports of
/// `examples/ported/`, built into it).
fn with_gradle_plugin(test: &str, body: impl FnOnce(gradle_reference::Runner, gradle_reference::Cli)) {
    with_gradle_plugin_and_model(test, |run, _, cli| body(run, cli));
}

/// The same, with a runner that takes a project model too.
fn with_gradle_plugin_and_model(test: &str, body: impl FnOnce(gradle_reference::Runner, gradle_reference::ModelRunner, gradle_reference::Cli)) {
    let _guard = PLUGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(plugin) = example_library("example_plugin", test) else { return };
    let run_model = |root: &Path, only: &[&str], model: Option<&str>| -> Vec<gradle_reference::Found> {
        let mut cfg = Config::new(root.to_path_buf());
        cfg.plugins = vec![plugin.clone()];
        cfg.only = only.iter().map(|s| s.to_string()).collect();
        cfg.model = model.map(|m| std::sync::Arc::new(greenlight::model::Model::parse(m).unwrap()));
        let run = Engine::new(cfg).run();
        let mut found: Vec<gradle_reference::Found> = run
            .findings
            .iter()
            .map(|f| gradle_reference::Found { file: run.files[f.file as usize].rel.to_string(), line: f.line, col: f.col, rule: run.metas[f.rule as usize].id.to_string(), msg: f.msg.to_string() })
            .collect();
        found.sort();
        found
    };
    let run = |root: &Path, only: &[&str]| run_model(root, only, None);
    let with_model = |root: &Path, only: &[&str], model: &str| run_model(root, only, Some(model));
    let cli = |args: &[String]| -> i32 {
        let out = Command::new(BIN).args(args).arg("--plugin").arg(&plugin).output().unwrap();
        out.status.code().unwrap_or(-1)
    };
    body(&run, &with_model, &cli);
}

#[test]
fn the_plugin_matches_the_real_lint_on_the_reference_fixture() {
    with_gradle_plugin("the_plugin_matches_the_real_lint_on_the_reference_fixture", |run, _| gradle_reference::matches_the_lint_reference(run));
}

#[test]
fn the_plugins_parity_with_the_real_lints_report_is_exact() {
    with_gradle_plugin("the_plugins_parity_with_the_real_lints_report_is_exact", |_, cli| gradle_reference::parity_with_the_report_is_exact(cli));
}

#[test]
fn the_plugin_applies_the_directory_condition_to_each_variant_alias_and_comment() {
    with_gradle_plugin("the_plugin_applies_the_directory_condition_to_each_variant_alias_and_comment", |run, _| {
        gradle_reference::allowed_and_forbidden_paths(run);
        gradle_reference::variant_configurations(run);
        gradle_reference::aliases(run);
        gradle_reference::comments(run);
        gradle_reference::report_locations(run);
    });
}

#[test]
fn the_plugin_suppresses_in_a_build_script_as_lint_does() {
    with_gradle_plugin("the_plugin_suppresses_in_a_build_script_as_lint_does", |run, cli| {
        gradle_reference::suppression(run, cli);
        gradle_reference::lint_baseline_import(cli);
    });
}

#[test]
fn the_plugins_gradle_ports_stay_with_lint_in_the_lint_handoff() {
    with_gradle_plugin("the_plugins_gradle_ports_stay_with_lint_in_the_lint_handoff", |_, cli| gradle_reference::the_ports_stay_with_lint_in_the_handoff(cli));
}

#[test]
fn the_plugin_is_handed_only_the_scripts_of_modules_lint_analyses() {
    with_gradle_plugin_and_model("the_plugin_is_handed_only_the_scripts_of_modules_lint_analyses", |run, with_model, _| {
        gradle_reference::the_convention_plugin_layout(run);
        gradle_reference::the_convention_plugin_layout_with_a_model(with_model);
    });
}

#[test]
fn the_plugin_is_handed_the_forms_of_the_table_and_no_groovy() {
    with_gradle_plugin("the_plugin_is_handed_the_forms_of_the_table_and_no_groovy", |run, _| {
        gradle_reference::the_forms_of_the_table(run);
        gradle_reference::the_calls_of_the_table(run);
        gradle_reference::groovy_scripts_have_no_events(run);
    });
}
