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

/// The driver on `export`, with `args` before it: (exit status, stdout).
fn driver(export: &Path, args: &[&str], greenlight: &Path) -> (i32, String) {
    let o = Command::new("sh")
        .arg(manifest_dir().join("tools/lint/parity-cases.sh"))
        .args(args)
        .arg(export)
        .arg("--")
        .arg(greenlight)
        .output()
        .expect("sh");
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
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
    ("UnsupportedCasesTest/testImageFile", "binary"),
    ("UnsupportedCasesTest/testJarLibrary", "compiled"),
    ("UnsupportedCasesTest/testNoDefaultTestMode", "test-mode"),
    ("UnsupportedCasesTest/testOverrideConfig", "lint-config"),
    ("UnsupportedCasesTest/testTwoModules", "multi-module"),
];

const SUMMARY: &str = "17 cases: 11 compared";

#[test]
fn the_good_port_passes_every_compared_case_and_no_unsupported_case_counts() {
    let Some(good) = example("ported_greenlight") else { return };
    if cfg!(windows) {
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
    assert!(out.contains(&format!("{SUMMARY}, 11 passed, 0 failed, 6 unsupported, 0 unverified, 0 errors")), "{out}");
    // Two unsupported cases would have passed had they been compared (all are clean): not counted.
    assert_eq!(out.lines().filter(|l| l.starts_with("PASS")).count(), POSITIVE.len() + CLEAN.len(), "{out}");
}

#[test]
fn the_broken_port_fails_on_a_missed_finding_and_on_an_extra_one_in_a_clean_case() {
    let Some(broken) = example("broken_ported_greenlight") else { return };
    if cfg!(windows) {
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
    assert!(out.contains(&format!("{SUMMARY}, 8 passed, 3 failed, 6 unsupported, 0 unverified, 0 errors")), "{out}");
    for (name, _) in UNSUPPORTED {
        assert_verdict(&out, name, "UNSUPPORTED");
    }
}

#[test]
fn one_issue_id_selects_its_cases_and_an_unchecked_id_verifies_nothing() {
    let Some(good) = example("ported_greenlight") else { return };
    if cfg!(windows) {
        return;
    }
    let (status, out) = driver(&export(), &["--issue", "SemanticColorToken"], &good);
    assert_eq!(status, 0, "{out}");
    assert!(out.contains("4 cases for SemanticColorToken: 4 compared, 4 passed"), "{out}");
    // The broken port has the other detector's bugs only: it passes the XML id.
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
    if cfg!(windows) {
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
    assert!(out.contains("11 passed"), "{out}");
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
    let clean = manifest("SemanticColorDetectorTest/testToolsIgnore");
    assert!(clean.contains("\"status\": \"clean\"") && clean.contains("\"findings\": {}"), "{clean}");
    assert!(case("SemanticColorDetectorTest/testToolsIgnore").join("lint-results.xml").is_file());
}
