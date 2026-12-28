//! Dedicated tests for Java interoperability lint checks (`src/rules/lint/java_interop.rs`):
//! - `KotlinPropertyAccess`
//! - `LambdaLast`
//! - `NoHardKeywords`
//!
//! Fixtures under `tests/fixtures/java_interop/*` carry real Android lint 9.6 (`tools/lint/oracle.sh`)
//! reports as `expected.xml`.

use greenlight::config::Config;
use greenlight::engine::Engine;
use greenlight::oracle;
use greenlight::rules::Severity;
use std::fs;
use std::path::Path;

const INTEROP_IDS: &[&str] = &["KotlinPropertyAccess", "LambdaLast", "NoHardKeywords"];

fn run_case(case: &str, ids: &[&str]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/java_interop")
        .join(case);
    let expected = oracle::read_lint(&root.join("expected.xml"), &root, Some("")).unwrap();
    let mut want: Vec<_> = expected
        .iter()
        .filter(|e| ids.contains(&e.rule.as_str()))
        .map(|e| {
            (
                e.rule.as_str(),
                e.file.as_str(),
                e.line,
                e.col,
                e.msg.as_str(),
                e.severity.clone(),
            )
        })
        .collect();
    assert!(!want.is_empty(), "expected non-empty lint oracle for {case}");

    let mut cfg = Config::new(root);
    cfg.detekt_enabled = false;
    cfg.only = ids.iter().map(|&s| s.to_owned()).collect();
    cfg.exclude.push("expected.xml".into());
    let run = Engine::new(cfg).run();
    let mut got: Vec<_> = run
        .findings
        .iter()
        .map(|f| {
            (
                run.metas[f.rule as usize].id,
                run.files[f.file as usize].rel.as_str(),
                f.line,
                f.col,
                f.msg.as_str(),
                format!("{:?}", run.severity(f)),
            )
        })
        .collect();

    want.sort();
    got.sort();
    assert_eq!(got, want, "mismatch in fixture {case}");
}

#[test]
fn no_hard_keywords_matches_lint() {
    run_case("no_hard_keywords", &["NoHardKeywords"]);
}

#[test]
fn lambda_last_matches_lint() {
    run_case("lambda_last", &["LambdaLast"]);
}

#[test]
fn kotlin_property_access_matches_lint() {
    run_case("kotlin_property_access", &["KotlinPropertyAccess"]);
}

#[test]
fn combined_java_interop_matches_lint() {
    run_case("combined", INTEROP_IDS);
}

#[test]
fn default_scan_leaves_java_interop_inactive() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/java_interop/combined");
    let mut cfg = Config::new(root);
    cfg.detekt_enabled = false;
    cfg.exclude.push("expected.xml".into());
    let run = Engine::new(cfg).run();
    for f in &run.findings {
        let id = run.metas[f.rule as usize].id;
        assert!(
            !INTEROP_IDS.contains(&id),
            "opt-in Java interop rule {id} fired during default scan"
        );
    }
}

#[test]
fn test_sources_are_skipped() {
    let dir = std::env::temp_dir().join(format!(
        "greenlight-java-interop-tests-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("app/src/test/java/test/pkg")).unwrap();
    fs::create_dir_all(dir.join("app/src/androidTest/java/test/pkg")).unwrap();
    fs::write(dir.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    fs::write(
        dir.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\n",
    )
    .unwrap();
    let sample = "package test.pkg;\npublic class Sample {\n    public void when() {}\n    public void run(Runnable r, int x) {}\n    int getVal() { return 0; }\n    public void setVal(int v) {}\n}\n";
    fs::write(dir.join("app/src/test/java/test/pkg/Sample.java"), sample).unwrap();
    fs::write(
        dir.join("app/src/androidTest/java/test/pkg/Sample.java"),
        sample,
    )
    .unwrap();

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = INTEROP_IDS.iter().map(|&s| s.to_owned()).collect();
    let run = Engine::new(cfg).run();
    let _ = fs::remove_dir_all(&dir);
    assert!(
        run.findings.is_empty(),
        "expected no findings in test sources, got {:?}",
        run.findings
    );
}

#[test]
fn metadata_and_registration() {
    let known = greenlight::rules::lint::known();
    let unported = greenlight::rules::lint::unported();
    for &id in INTEROP_IDS {
        let &(meta, implemented) = known
            .iter()
            .find(|(m, _)| m.id == id)
            .unwrap_or_else(|| panic!("{id} missing from known lint rules"));
        assert!(implemented, "{id} should be marked implemented");
        assert!(!meta.default_active, "{id} should be opt-in");
        assert_eq!(meta.set, "Interoperability:Kotlin Interoperability");
        assert_eq!(meta.severity, Severity::Warning);
        assert!(
            !unported.iter().any(|(u, _)| *u == id),
            "{id} should not be in unported()"
        );
    }
}
