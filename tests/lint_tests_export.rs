//! The comparison side of the lint-tests export (docs/CUSTOM-RULES.md section 5, "Exporting
//! lint-tests cases"), without the JVM: `tools/lint/parity-cases.sh` over the committed export of
//! the demonstration suite (`tests/fixtures/lint-tests-export`, refreshed from a real lint-tests
//! run by `tools/lint/test-export/refresh-fixtures.sh`), for the good port
//! (`examples/ported_greenlight.rs`) and for the deliberately broken one
//! (`examples/broken_ported_greenlight.rs`). Nothing here runs a JVM or exports anything.

use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE: &str = "tests/fixtures/lint-tests-export";

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The executable of the example `name`, which `cargo test` builds, in the directories Cargo may
/// have put the examples (as tests/plugin.rs looks for libraries). `None` (the test is skipped)
/// when it is not there, unless CI or GREENLIGHT_REQUIRE_CLASSPATH is set.
fn example(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let mut dirs: Vec<PathBuf> = exe.ancestors().skip(1).take(5).map(|d| d.join("examples")).collect();
    if let Some(package) = exe.ancestors().nth(3) {
        for unit in std::fs::read_dir(package).into_iter().flatten().flatten() {
            dirs.push(unit.path().join("out"));
        }
    }
    let found = dirs.iter().map(|d| d.join(&file)).find(|p| p.is_file());
    if found.is_none() {
        let required = ["CI", "GREENLIGHT_REQUIRE_CLASSPATH"].iter().any(|v| std::env::var(v).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false")));
        assert!(!required, "the example {name} was not found, and CI or GREENLIGHT_REQUIRE_CLASSPATH is set");
        eprintln!("lint_tests_export: skipped (example {name} not built; run `cargo build --examples`)");
    }
    found
}

/// The driver on `export`, with `args` before it and `cmd` as the greenlight command (words
/// after `--with` are options for it): (exit status, stdout followed by stderr).
fn driver_cmd(export: &Path, args: &[&str], cmd: &[&str]) -> (i32, String) {
    let o = Command::new("sh")
        .arg(manifest_dir().join("tools/lint/parity-cases.sh"))
        .args(args)
        .arg(export)
        .arg("--")
        .args(cmd)
        .output()
        .expect("sh");
    let mut out = String::from_utf8_lossy(&o.stdout).into_owned();
    out.push_str(&String::from_utf8_lossy(&o.stderr));
    (o.status.code().unwrap_or(-1), out)
}

/// The driver on `export`, with `args` before it: (exit status, stdout and stderr).
fn driver(export: &Path, args: &[&str], greenlight: &Path) -> (i32, String) {
    driver_cmd(export, args, &[greenlight.to_str().unwrap()])
}

/// A copy of the committed export that a test may damage, in its own temporary directory.
struct Damaged(PathBuf);

impl Damaged {
    fn new(name: &str) -> Damaged {
        let dir = std::env::temp_dir().join(format!("greenlight-lte-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy_dir(&export(), &dir);
        Damaged(dir)
    }

    fn case(&self, name: &str) -> PathBuf {
        let (class, method) = name.split_once('/').unwrap();
        self.0.join(format!("{SUITE}.{class}")).join(method)
    }

    /// Replace `from` by `to` in a file of case `name`; the replacement must change it.
    fn edit(&self, name: &str, file: &str, from: &str, to: &str) {
        let path = self.case(name).join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file} of {name} has no {from:?}:\n{text}");
        std::fs::write(&path, text.replacen(from, to, 1)).unwrap();
    }
}

impl Damaged {
    /// An issue id renamed in a case's manifest and report: the port, which has the old name, lacks the new.
    fn rename_id(&self, name: &str, from: &str, to: &str) {
        for file in ["case.json", "lint-results.xml"] {
            let path = self.case(name).join(file);
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, text.replace(from, to)).unwrap();
        }
    }
}

impl Drop for Damaged {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            std::fs::copy(e.path(), &target).unwrap();
        }
    }
}

fn export() -> PathBuf {
    manifest_dir().join(FIXTURE)
}

const SUITE: &str = "com.example.lint";

/// The line of case `name` (`<test class>/<method>`) and its verdict word.
fn verdict<'a>(out: &'a str, name: &str) -> &'a str {
    let full = format!("{SUITE}.{name}");
    out.lines().find(|l| l.split_whitespace().nth(1).is_some_and(|w| w.trim_end_matches(':') == full)).unwrap_or_else(|| panic!("no line for {name} in:\n{out}"))
}

fn assert_verdict(out: &str, name: &str, word: &str) {
    let line = verdict(out, name);
    assert!(line.starts_with(word), "{name}: expected {word}, got: {line}\nin:\n{out}");
}

const POSITIVE: &[&str] = &[
    "DesignSystemDetectorTest/testMaterialButton",
    "DesignSystemDetectorTest/testMaterialMemberCalls",
    "DesignSystemDetectorTest/testSuppressLintTwinReports",
    "Junit4StyleTest/outlinedButtonIsReported",
    "SemanticColorDetectorTest/testPaletteColours",
    "SemanticColorDetectorTest/testToolsIgnoreTwinReports",
];

const CLEAN: &[&str] = &[
    "DesignSystemDetectorTest/testDesignSystemButtonIsClean",
    "DesignSystemDetectorTest/testDesignSystemTextIsClean",
    "DesignSystemDetectorTest/testSameNamedMemberMethodsAreClean",
    "DesignSystemDetectorTest/testSuppressLint",
    "SemanticColorDetectorTest/testSemanticTokensAreClean",
    "SemanticColorDetectorTest/testToolsIgnore",
];

const UNSUPPORTED: &[(&str, &str)] = &[
    ("DesignSystemDetectorTest/testJavaCaller", "java-source"),
    ("UnsupportedCasesTest/testAllowCompilationErrors", "lint-config"),
    ("UnsupportedCasesTest/testAllowCompilationErrorsUnresolved", "lint-config"),
    ("UnsupportedCasesTest/testAllowDuplicates", "lint-config"),
    ("UnsupportedCasesTest/testAllowMissingSdkClean", "lint-config"),
    ("UnsupportedCasesTest/testAllowMissingSdkPositive", "lint-config"),
    ("UnsupportedCasesTest/testAllowMissingSdkSuppressed", "lint-config"),
    ("UnsupportedCasesTest/testImageFile", "binary"),
    ("UnsupportedCasesTest/testJarLibrary", "compiled"),
    ("UnsupportedCasesTest/testJavaStubWithAllowMissingSdk", "java-source"),
    ("UnsupportedCasesTest/testKotlinLanguageLevel", "lint-config"),
    ("UnsupportedCasesTest/testMultiModuleOutOfRootReport", "path-outside-root"),
    ("UnsupportedCasesTest/testNoDefaultTestMode", "test-mode"),
    ("UnsupportedCasesTest/testOverrideConfig", "lint-config"),
    ("UnsupportedCasesTest/testReportFromSingleModule", "lint-config"),
    ("UnsupportedCasesTest/testTwoModules", "multi-module"),
];

const SUMMARY: &str = "28 cases: 12 compared";

/// The two semantic-colour cases that carry findings, and a clean one.
const PALETTE: &str = "SemanticColorDetectorTest/testPaletteColours";
const MATERIAL: &str = "DesignSystemDetectorTest/testMaterialButton";
const CLEAN_COLOURS: &str = "SemanticColorDetectorTest/testToolsIgnore";

fn windows() -> bool {
    cfg!(windows)
}

#[test]
fn export_paths_are_literal_arguments_to_check_and_parity() {
    if windows() {
        return;
    }
    let Some(good) = example("ported_greenlight") else { return };
    let export = Damaged::new("spaces ' and $HOME [glob]");
    let (status, out) = driver(&export.0, &["--case", &format!("{SUITE}.{MATERIAL}")], &good);
    assert_eq!(status, 0, "{out}");
    assert_verdict(&out, MATERIAL, "PASS");
}

#[test]
fn the_good_port_passes_every_compared_case_and_no_unsupported_case_counts() {
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    let (status, out) = driver(&export(), &[], &good);
    assert_eq!(status, 0, "{out}");
    for name in POSITIVE.iter().chain(CLEAN) {
        assert_verdict(&out, name, "PASS");
    }
    for (name, reason) in UNSUPPORTED {
        assert_verdict(&out, name, "UNSUPPORTED");
        assert!(verdict(&out, name).contains(reason), "{name}: reason {reason} missing: {}", verdict(&out, name));
    }
    assert!(out.contains(&format!("{SUMMARY}, 12 passed, 0 failed, 16 unsupported, 0 unverified, 0 not ported, 0 errors")), "{out}");
    // Unsupported cases would have passed had they been compared (all are clean): not counted.
    assert_eq!(out.lines().filter(|l| l.starts_with("PASS")).count(), POSITIVE.len() + CLEAN.len(), "{out}");
}

#[test]
fn the_broken_port_fails_on_a_missed_finding_and_on_an_extra_one_in_a_clean_case() {
    let Some(broken) = example("broken_ported_greenlight") else { return };
    if windows() {
        return;
    }
    let (status, out) = driver(&export(), &[], &broken);
    assert_eq!(status, 1, "{out}");
    // Missed: the `Text` finding of the positive case (and of its suppression twin).
    assert_verdict(&out, "DesignSystemDetectorTest/testMaterialButton", "FAIL");
    assert!(out.contains("missed  src/test/pkg/test.kt:7:28 Use `DsText`"), "{out}");
    assert_verdict(&out, "DesignSystemDetectorTest/testSuppressLintTwinReports", "FAIL");
    // Extra: the design system's own Button, in a clean case.
    assert_verdict(&out, "DesignSystemDetectorTest/testDesignSystemButtonIsClean", "FAIL");
    assert!(out.contains("extra   src/test/pkg/test.kt:6:5 Use `DsButton`"), "{out}");
    // The member calls: Material's `Text` members missed, another class's `Button` member extra.
    assert_verdict(&out, "DesignSystemDetectorTest/testMaterialMemberCalls", "FAIL");
    assert!(out.contains("missed  src/test/pkg/Holder.kt:9:5 Use `DsText`"), "{out}");
    assert_verdict(&out, "DesignSystemDetectorTest/testSameNamedMemberMethodsAreClean", "FAIL");
    assert!(out.contains("extra   src/test/pkg/Toolkit.kt:9:5 Use `DsButton`"), "{out}");
    // The broken port has no rule for the semantic-colour issue: its four cases are not passes
    // (before, they passed with "0 rules compared", because only the port's own rules are compared).
    for name in ["testPaletteColours", "testSemanticTokensAreClean", "testToolsIgnore", "testToolsIgnoreTwinReports"] {
        let name = format!("SemanticColorDetectorTest/{name}");
        assert_verdict(&out, &name, "NOT-PORTED");
        assert!(verdict(&out, &name).contains("SemanticColorToken"), "{}", verdict(&out, &name));
    }
    assert!(out.contains("28 cases: 8 compared, 3 passed, 5 failed, 16 unsupported, 0 unverified, 4 not ported, 0 errors"), "{out}");
    assert_eq!(out.lines().filter(|l| l.starts_with("PASS")).count(), 3, "{out}");
    for (name, _) in UNSUPPORTED {
        assert_verdict(&out, name, "UNSUPPORTED");
    }
}

/// Member calls on classes declared in the sources are resolved (#207), so the member cases tell a
/// right port from a wrong one, as the top-level ones do: `testSameNamedMemberMethodsAreClean`
/// (`toolkit.Button(…)` on a class of `test.pkg`) is clean for the good port and has an extra
/// finding for the broken one, which does not check the method's class; `testMaterialMemberCalls`
/// (members of classes of Material's package) is reported by the good port, whose locations take
/// in the receiver as lint's do.
#[test]
fn the_member_method_cases_tell_ports_apart_as_the_top_level_cases_do() {
    let (Some(good), Some(broken)) = (example("ported_greenlight"), example("broken_ported_greenlight")) else { return };
    if windows() {
        return;
    }
    for case in ["testSameNamedMemberMethodsAreClean", "testMaterialMemberCalls"] {
        let case = format!("{SUITE}.DesignSystemDetectorTest/{case}");
        let (status, out) = driver(&export(), &["--case", &case], &good);
        assert_eq!(status, 0, "{out}");
        assert!(out.contains("1 passed"), "{out}");
        let (status, out) = driver(&export(), &["--case", &case], &broken);
        assert_eq!(status, 1, "{out}");
        assert!(out.contains("1 failed"), "{out}");
    }
    let top = ["testDesignSystemButtonIsClean", "testDesignSystemTextIsClean"].map(|m| format!("{SUITE}.DesignSystemDetectorTest/{m}"));
    let (status, out) = driver(&export(), &["--case", &top[0]], &good);
    assert_eq!(status, 0, "{out}");
    let (status, out) = driver(&export(), &["--case", &top[0]], &broken);
    assert_eq!(status, 1, "{out}");
    assert!(out.contains("1 failed"), "{out}");
    // The `Text` twin checks the same for `Text`, which the broken port does not report at all
    // (its other bug): it passes there, so only the `Button` case demonstrates the extra finding.
    assert_eq!(driver(&export(), &["--case", &top[1]], &good).0, 0);
    assert_eq!(driver(&export(), &["--case", &top[1]], &broken).0, 0);
}

#[test]
fn a_port_lacking_an_issue_never_passes_that_issues_cases() {
    let Some(good) = example("ported_greenlight") else { return };
    let Some(broken) = example("broken_ported_greenlight") else { return };
    if windows() {
        return;
    }
    // Asked for the id it lacks: nothing compared, exit 1.
    let (status, out) = driver(&export(), &["--issue", "SemanticColorToken"], &broken);
    assert_eq!(status, 1, "{out}");
    assert!(out.contains("4 cases for SemanticColorToken: 0 compared, 0 passed, 0 failed, 0 unsupported, 0 unverified, 4 not ported"), "{out}");
    // A misspelled id in the port: the good port, on an export whose id it does not have.
    let export = Damaged::new("misspelled");
    for case in ["testPaletteColours", "testSemanticTokensAreClean", "testToolsIgnore", "testToolsIgnoreTwinReports"] {
        export.rename_id(&format!("SemanticColorDetectorTest/{case}"), "SemanticColorToken", "SemanticColourToken");
    }
    let (status, out) = driver(&export.0, &[], &good);
    assert_eq!(status, 1, "{out}");
    assert_verdict(&out, PALETTE, "NOT-PORTED");
    assert!(verdict(&out, PALETTE).contains("SemanticColourToken"), "{out}");
    assert_verdict(&out, CLEAN_COLOURS, "NOT-PORTED");
    assert!(out.contains("28 cases: 8 compared, 8 passed, 0 failed, 16 unsupported, 0 unverified, 4 not ported, 0 errors"), "{out}");
    // The user restricts the run to ids the port has: the others are not selected, and it passes.
    let (status, out) = driver(&export.0, &["--issue", "DesignSystemComposable"], &good);
    assert_eq!(status, 0, "{out}");
}

#[test]
fn one_issue_id_selects_its_cases_and_an_unchecked_id_verifies_nothing() {
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    let (status, out) = driver(&export(), &["--issue", "SemanticColorToken"], &good);
    assert_eq!(status, 0, "{out}");
    assert!(out.contains("4 cases for SemanticColorToken: 4 compared, 4 passed"), "{out}");
    // The broken port has the other detector's bugs only: it fails its cases.
    if let Some(broken) = example("broken_ported_greenlight") {
        let (status, _) = driver(&export(), &["--issue", "DesignSystemComposable"], &broken);
        assert_eq!(status, 1);
    }
    // An id no case checks: nothing compared, so not a pass.
    let (status, out) = driver(&export(), &["--issue", "NoSuchIssue"], &good);
    assert_eq!(status, 1, "{out}");
    assert!(out.contains("0 compared"), "{out}");
}

#[test]
fn unsupported_cases_alone_are_never_a_pass_and_strict_fails_them() {
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    for (name, _) in UNSUPPORTED {
        let (status, out) = driver(&export(), &["--case", &format!("{SUITE}.{name}")], &good);
        assert_eq!(status, 1, "{name}: {out}");
        assert!(out.contains("0 compared, 0 passed"), "{name}: {out}");
        assert!(out.contains("1 unsupported"), "{name}: {out}");
    }
    let (status, out) = driver(&export(), &["--strict"], &good);
    assert_eq!(status, 1, "{out}");
    assert!(out.contains("12 passed"), "{out}");
}

/// lint's report is validated against the manifest before it is compared: a cut or emptied one
/// is an error, not fewer findings.
#[test]
fn a_truncated_or_emptied_report_is_an_error_not_fewer_findings() {
    let Some(broken) = example("broken_ported_greenlight") else { return };
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    // Cut after its first </issue> (the `Text` finding of the two lost): the broken port, which
    // lacks `Text`, used to pass this case.
    let cut = Damaged::new("cut");
    let path = cut.case(MATERIAL).join("lint-results.xml");
    let xml = std::fs::read_to_string(&path).unwrap();
    let whole_report = xml.clone();
    let end = xml.find("</issue>").unwrap() + "</issue>".len();
    std::fs::write(&path, &xml[..end]).unwrap();
    for port in [&broken, &good] {
        let (status, out) = driver(&cut.0, &["--case", &format!("{SUITE}.{MATERIAL}")], port);
        assert_eq!(status, 2, "{out}");
        assert_verdict(&out, MATERIAL, "ERROR");
        assert!(verdict(&out, MATERIAL).contains("truncated"), "{out}");
    }
    // Cut so that it is well-formed but has one finding less than the manifest says.
    let fewer = Damaged::new("fewer");
    let path = fewer.case(MATERIAL).join("lint-results.xml");
    let first = whole_report.find("</issue>").unwrap() + "</issue>".len();
    let last = whole_report.rfind("</issue>").unwrap() + "</issue>".len();
    std::fs::write(&path, format!("{}{}", &whole_report[..first], &whole_report[last..])).unwrap();
    let (status, out) = driver(&fewer.0, &["--case", &format!("{SUITE}.{MATERIAL}")], &broken);
    assert_eq!(status, 2, "{out}");
    assert!(verdict(&out, MATERIAL).contains("manifest says"), "{out}");
    // Emptied, and with a "greenlight" that prints nothing and exits 0.
    let empty = Damaged::new("empty");
    std::fs::write(empty.case(MATERIAL).join("lint-results.xml"), "").unwrap();
    let (status, out) = driver(&empty.0, &["--case", &format!("{SUITE}.{MATERIAL}")], &broken);
    assert_eq!(status, 2, "{out}");
    assert_verdict(&out, MATERIAL, "ERROR");
    let (status, out) = driver_cmd(&empty.0, &[], &["/usr/bin/true"]);
    assert_eq!(status, 2, "{out}");
    assert!(!out.lines().any(|l| l.starts_with("PASS")), "{out}");
    // A clean case whose report has a finding is as inconsistent.
    let dirty = Damaged::new("dirty");
    std::fs::write(dirty.case(CLEAN_COLOURS).join("lint-results.xml"), &whole_report).unwrap();
    let (status, out) = driver(&dirty.0, &["--case", &format!("{SUITE}.{CLEAN_COLOURS}")], &good);
    assert_eq!(status, 2, "{out}");
    assert_verdict(&out, CLEAN_COLOURS, "ERROR");
}

/// Parity's exit status ignores a wrong column or message; the driver does not.
#[test]
fn a_finding_with_another_message_is_not_a_pass() {
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    let export = Damaged::new("message");
    let path = export.case(MATERIAL).join("lint-results.xml");
    let xml = std::fs::read_to_string(&path).unwrap().replacen("DsButton", "DsButtons", 1);
    std::fs::write(&path, xml).unwrap();
    let (status, out) = driver(&export.0, &["--case", &format!("{SUITE}.{MATERIAL}")], &good);
    assert_eq!(status, 1, "{out}");
    assert_verdict(&out, MATERIAL, "FAIL");
    assert!(verdict(&out, MATERIAL).contains("differ in column, message or severity"), "{out}");
}

/// A manifest whose root, report or files do not hold is an error: greenlight on an empty
/// directory analyses nothing, and a clean case would pass.
#[test]
fn a_missing_or_wrong_root_is_an_error_not_a_vacuous_pass() {
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    let only = |c: &str| ["--case".to_string(), format!("{SUITE}.{c}")];
    let run = |export: &Damaged, c: &str| {
        let [a, b] = only(c);
        driver(&export.0, &[&a, &b], &good)
    };
    let clean = "DesignSystemDetectorTest/testDesignSystemTextIsClean";
    for (label, from, to) in [
        ("empty-root", "\"root\": \"tree/app\"", "\"root\": \"\""),
        ("tree-root", "\"root\": \"tree/app\"", "\"root\": \"tree\""),
        ("absent-root", "\"root\": \"tree/app\"", "\"root\": \"tree/nowhere\""),
        ("escaping-root", "\"root\": \"tree/app\"", "\"root\": \"tree/../tree/app\""),
        ("null-report", "\"report\": \"lint-results.xml\"", "\"report\": null"),
        ("absent-report", "\"report\": \"lint-results.xml\"", "\"report\": \"gone.xml\""),
        ("absent-file", "\"files\": [", "\"files\": [\"app/src/test/pkg/missing.kt\", "),
    ] {
        let export = Damaged::new(label);
        export.edit(clean, "case.json", from, to);
        let (status, out) = run(&export, clean);
        assert_eq!(status, 2, "{label}: {out}");
        assert_verdict(&out, clean, "ERROR");
        assert!(!out.contains("PASS"), "{label}: {out}");
    }
    // A root that exists but holds none of the case's files: also an error.
    let export = Damaged::new("other-root");
    std::fs::create_dir_all(export.case(clean).join("tree/empty")).unwrap();
    export.edit(clean, "case.json", "\"root\": \"tree/app\"", "\"root\": \"tree/empty\"");
    let (status, out) = run(&export, clean);
    assert_eq!(status, 2, "{out}");
    // greenlight analysed fewer files of the root than the manifest lists (one is in a `build/`
    // directory, which it skips): the root is not what lint analysed.
    let export = Damaged::new("fewer-files");
    let case = export.case(clean);
    std::fs::create_dir_all(case.join("tree/app/build")).unwrap();
    std::fs::write(case.join("tree/app/build/Gen.kt"), "package gen\n").unwrap();
    export.edit(clean, "case.json", "\"files\": [", "\"files\": [\"app/build/Gen.kt\", ");
    let (status, out) = run(&export, clean);
    assert_eq!(status, 2, "{out}");
    assert!(verdict(&out, clean).contains("analysed"), "{out}");
}

/// Options for greenlight go after `--with`, and the driver puts them after each subcommand:
/// `greenlight --plugin LIB parity …` is not a command, `greenlight parity … --plugin LIB` is.
#[test]
fn options_for_greenlight_go_after_with_and_a_plugin_is_one() {
    if windows() {
        return;
    }
    let Some(plugin) = plugin_library() else { return };
    let bin = env!("CARGO_BIN_EXE_greenlight");
    let plugin = plugin.to_str().unwrap();
    // The plugin carries the three ported rules: the semantic-colour cases pass through it.
    let (status, out) = driver_cmd(&export(), &["--issue", "SemanticColorToken"], &[bin, "--with", "--plugin", plugin]);
    assert_eq!(status, 0, "{out}");
    assert!(out.contains("4 cases for SemanticColorToken: 4 compared, 4 passed"), "{out}");
    let (status, out) = driver_cmd(&export(), &[], &[bin, "--with", "--plugin", plugin]);
    assert_eq!(status, 0, "{out}");
    assert!(out.contains("12 passed, 0 failed, 16 unsupported, 0 unverified, 0 not ported, 0 errors"), "{out}");
    // Without the plugin the same binary has no port: nothing is compared.
    let (status, out) = driver_cmd(&export(), &[], &[bin]);
    assert_eq!(status, 1, "{out}");
    assert!(out.contains("0 compared") && out.contains("not ported"), "{out}");
    // Before the subcommand it is not a greenlight command at all: exit 2, with the reason.
    let (status, out) = driver_cmd(&export(), &[], &[bin, "--plugin", plugin]);
    assert_eq!(status, 2, "{out}");
    assert!(out.contains("--with"), "{out}");
    assert!(!out.lines().any(|l| l.starts_with("PASS")), "{out}");
}

#[test]
fn usage_errors_exit_2() {
    if windows() {
        return;
    }
    let ok = ["/bin/true"];
    for args in [&["--issue", ""][..], &["--issue"], &["--case", ""], &["--bogus"]] {
        let (status, out) = driver_cmd(&export(), args, &ok);
        assert_eq!(status, 2, "{args:?}: {out}");
    }
    let o = Command::new("sh").arg(manifest_dir().join("tools/lint/parity-cases.sh")).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    let (status, _) = driver_cmd(Path::new("/no/such/export"), &[], &ok);
    assert_eq!(status, 2);
    // No greenlight command after `--with`/`--`.
    let o = Command::new("sh").arg(manifest_dir().join("tools/lint/parity-cases.sh")).arg(export()).arg("--").arg("--with").arg("--plugin").arg("x").output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

/// The shared library of the example plugin (built by `cargo test`), or `None` (skipped), as in tests/plugin.rs.
fn plugin_library() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dirs: Vec<PathBuf> = exe.ancestors().skip(1).take(5).map(|d| d.join("examples")).collect();
    if let Some(package) = exe.ancestors().nth(3) {
        for unit in std::fs::read_dir(package).into_iter().flatten().flatten() {
            dirs.push(unit.path().join("out"));
            dirs.push(unit.path().join("out").join("examples"));
        }
    }
    let found = dirs.iter().find_map(|dir| {
        let mut libs: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                match file.rsplit_once('.') {
                    Some((stem, "so" | "dylib")) => stem.strip_prefix("lib").is_some_and(|s| s == "example_plugin" || s.starts_with("example_plugin-")),
                    _ => false,
                }
            })
            .collect();
        libs.sort();
        libs.into_iter().next()
    });
    if found.is_none() {
        let required = ["CI", "GREENLIGHT_REQUIRE_CLASSPATH"].iter().any(|v| std::env::var(v).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false")));
        assert!(!required, "the example example_plugin was not found, and CI or GREENLIGHT_REQUIRE_CLASSPATH is set");
        eprintln!("lint_tests_export: skipped (example example_plugin not built; run `cargo build --examples`)");
    }
    found
}

/// The export keeps what the cases need, and the unsupported ones keep their reason in the manifest.
#[test]
fn the_committed_export_keeps_modules_reasons_and_clean_cases() {
    let root = export();
    let case = |name: &str| root.join(format!("{SUITE}.{}", name.split('/').next().unwrap())).join(name.split('/').nth(1).unwrap());
    let manifest = |name: &str| std::fs::read_to_string(case(name).join("case.json")).unwrap();
    // Module boundaries are visible, though the case is not compared.
    let two = "UnsupportedCasesTest/testTwoModules";
    let m = manifest(two);
    assert!(m.contains("\"status\": \"unsupported\"") && m.contains("\"modules\": [\"lib\", \"app\"]"), "{m}");
    assert!(case(two).join("tree/app/src/test/pkg/test.kt").is_file() && case(two).join("tree/lib/src/test/lib/test.kt").is_file());
    for (name, reason) in UNSUPPORTED {
        let m = manifest(name);
        assert!(m.contains("\"status\": \"unsupported\"") && m.contains("\"test\": \"passed\"") && m.contains(&format!("\"{reason}: ")), "{name}: {m}");
    }
    // A clean case is exported, with an empty report.
    let clean = manifest(CLEAN_COLOURS);
    assert!(clean.contains("\"status\": \"clean\"") && clean.contains("\"findings\": {}"), "{clean}");
    assert!(case(CLEAN_COLOURS).join("lint-results.xml").is_file());
}

/// Issue #223 fixture matrix: option-bearing cases, Java stubs, and multi-module out-of-root
/// report locations keep explicit unsupported reasons and never drop flags silently.
#[test]
fn fixture_matrix_unsupported_cases_preserve_explicit_reasons() {
    let root = export();
    let manifest = |name: &str| {
        let (class, method) = name.split_once('/').unwrap();
        std::fs::read_to_string(root.join(format!("{SUITE}.{class}")).join(method).join("case.json")).unwrap()
    };
    for name in [
        "UnsupportedCasesTest/testAllowMissingSdkPositive",
        "UnsupportedCasesTest/testAllowMissingSdkClean",
        "UnsupportedCasesTest/testAllowMissingSdkSuppressed",
    ] {
        let m = manifest(name);
        assert!(m.contains("\"status\": \"unsupported\""), "{name}: {m}");
        assert!(m.contains("lint-config: allowMissingSdk"), "{name}: {m}");
        assert!(!m.contains("\"removableOptions\""), "{name}: default export must not emit opt-in validation fields: {m}");
    }
    for name in ["UnsupportedCasesTest/testAllowCompilationErrors", "UnsupportedCasesTest/testAllowCompilationErrorsUnresolved"] {
        let m = manifest(name);
        assert!(m.contains("\"status\": \"unsupported\"") && m.contains("lint-config: allowCompilationErrors"), "{name}: {m}");
    }
    let dup = manifest("UnsupportedCasesTest/testAllowDuplicates");
    assert!(dup.contains("\"status\": \"unsupported\"") && dup.contains("lint-config: allowDuplicates"), "{dup}");

    let rf = manifest("UnsupportedCasesTest/testReportFromSingleModule");
    assert!(rf.contains("\"status\": \"unsupported\"") && rf.contains("lint-config: reportFrom"), "{rf}");

    let java_stub = manifest("UnsupportedCasesTest/testJavaStubWithAllowMissingSdk");
    assert!(
        java_stub.contains("\"status\": \"unsupported\"")
            && java_stub.contains("java-source:")
            && java_stub.contains("lint-config: allowMissingSdk"),
        "{java_stub}"
    );

    let multi_out = manifest("UnsupportedCasesTest/testMultiModuleOutOfRootReport");
    assert!(
        multi_out.contains("\"status\": \"unsupported\"")
            && multi_out.contains("multi-module:")
            && multi_out.contains("path-outside-root:"),
        "{multi_out}"
    );
}

/// Opt-in migration diagnostics in case.json surface removable options in parity-cases.sh,
/// while keeping unsupported cases UNSUPPORTED (never counted as PASS, failing --strict).
#[test]
fn migration_diagnostics_never_count_unsupported_cases_as_pass() {
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    let export = Damaged::new("migration-diag");
    let inject = |name: &str, removable: &str, retained: &str, eligible: bool| {
        export.edit(
            name,
            "case.json",
            "  \"files\": [",
            &format!(
                "  \"removableOptions\": {removable},\n  \"retainedOptions\": {retained},\n  \"eligibleAfterOptionRemoval\": {eligible},\n  \"files\": ["
            ),
        );
    };
    inject("UnsupportedCasesTest/testAllowMissingSdkPositive", "[\"allowMissingSdk\"]", "[]", true);
    inject("UnsupportedCasesTest/testAllowMissingSdkClean", "[\"allowMissingSdk\"]", "[]", true);
    inject("UnsupportedCasesTest/testJavaStubWithAllowMissingSdk", "[\"allowMissingSdk\"]", "[]", false);
    inject(
        "UnsupportedCasesTest/testAllowCompilationErrorsUnresolved",
        "[]",
        "[\"allowCompilationErrors: rerun failed\"]",
        false,
    );

    let (status, out) = driver(&export.0, &["--diagnose"], &good);
    assert_eq!(status, 0, "{out}");
    assert!(out.contains("28 cases: 12 compared, 12 passed, 0 failed, 16 unsupported, 0 unverified, 0 not ported, 0 errors"), "{out}");
    assert!(out.contains("migration: removable=[\"allowMissingSdk\"] retained=[] eligible=true"), "{out}");
    assert!(out.contains("migration: removable=[\"allowMissingSdk\"] retained=[] eligible=false"), "{out}");
    assert!(out.contains("migration: 2 unsupported case(s) eligible for comparison after removing validated options"), "{out}");
    assert_eq!(out.lines().filter(|l| l.starts_with("PASS")).count(), POSITIVE.len() + CLEAN.len(), "{out}");

    // Even with --diagnose, --strict still fails on unsupported cases.
    let (status, out) = driver(&export.0, &["--strict", "--diagnose"], &good);
    assert_eq!(status, 1, "{out}");

    // Selecting a migratable unsupported case alone is never a pass.
    let (status, out) = driver(&export.0, &["--diagnose", "--case", &format!("{SUITE}.UnsupportedCasesTest/testAllowMissingSdkPositive")], &good);
    assert_eq!(status, 1, "{out}");
    assert!(out.contains("0 compared, 0 passed"), "{out}");
    assert!(out.contains("1 unsupported"), "{out}");
}

/// Safety invariant: parity-cases.sh rejects report locations and manifest file paths that
/// attempt to escape the export root.
#[test]
fn report_and_manifest_paths_cannot_escape_export_root() {
    let Some(good) = example("ported_greenlight") else { return };
    if windows() {
        return;
    }
    let only = format!("{SUITE}.{MATERIAL}");

    // Report location with ../ traversal.
    let dotdot = Damaged::new("loc-dotdot");
    dotdot.edit(MATERIAL, "lint-results.xml", "file=\"src/test/pkg/test.kt\"", "file=\"../outside.kt\"");
    let (status, out) = driver(&dotdot.0, &["--case", &only], &good);
    assert_eq!(status, 2, "{out}");
    assert_verdict(&out, MATERIAL, "ERROR");
    assert!(verdict(&out, MATERIAL).contains("escapes"), "{out}");

    // Report location with absolute path.
    let abs = Damaged::new("loc-abs");
    abs.edit(MATERIAL, "lint-results.xml", "file=\"src/test/pkg/test.kt\"", "file=\"/etc/hosts\"");
    let (status, out) = driver(&abs.0, &["--case", &only], &good);
    assert_eq!(status, 2, "{out}");
    assert_verdict(&out, MATERIAL, "ERROR");
    assert!(verdict(&out, MATERIAL).contains("escapes"), "{out}");

    // Manifest files list with ../ traversal.
    let file_escape = Damaged::new("file-escape");
    file_escape.edit(MATERIAL, "case.json", "\"files\": [", "\"files\": [\"../escape.kt\", ");
    let (status, out) = driver(&file_escape.0, &["--case", &only], &good);
    assert_eq!(status, 2, "{out}");
    assert_verdict(&out, MATERIAL, "ERROR");
    assert!(verdict(&out, MATERIAL).contains("escapes"), "{out}");
}
