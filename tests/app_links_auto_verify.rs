//! Dedicated tests for `AppLinksAutoVerify` (`src/rules/lint/app_links_auto_verify.rs`):
//! - Metadata, aliases, default-off status, and fast no-op gating without an explicit responses file.
//! - Exact parity against real Android lint 9.6.0-alpha08 `expected.xml` oracles under
//!   `tests/fixtures/lint/app_links_auto_verify/*`.
//! - Redirect depth cap, `json_parse_fail`, shorthand formats, Gradle `namespace`, and
//!   `.greenlight/model` `manifestPlaceholders` resolution.

use greenlight::config::{Config, RuleConfig};
use greenlight::engine::Engine;
use greenlight::oracle;
use greenlight::rules::{LintCheck, Severity};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-app-links-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_with_lint_xml_and_model(
    root: &Path,
    only: bool,
    model: Option<std::sync::Arc<greenlight::model::Model>>,
) -> Vec<(String, u32, u32, Severity, String)> {
    let mut cfg = Config::new(root.to_path_buf());
    cfg.detekt_enabled = false;
    cfg.model = model;
    let lint_xml = root.join("lint.xml");
    if lint_xml.is_file() {
        cfg.load_lint_xml(&lint_xml).unwrap();
    }
    if only {
        cfg.only = vec!["AppLinksAutoVerify".into()];
    }
    cfg.exclude.push("expected.xml".into());
    cfg.exclude.push("greenlight.toml".into());
    let engine = Engine::new(cfg);
    let run = engine.run();
    run.findings
        .iter()
        .filter(|f| run.metas[f.rule as usize].id == "AppLinksAutoVerify")
        .map(|f| {
            (
                run.files[f.file as usize].rel.clone(),
                f.line,
                f.col,
                run.severity(f),
                f.msg.clone(),
            )
        })
        .collect()
}

fn run_with_lint_xml(root: &Path, only: bool) -> Vec<(String, u32, u32, Severity, String)> {
    run_with_lint_xml_and_model(root, only, None)
}

#[test]
fn app_links_auto_verify_registered_with_expected_metadata() {
    let known = greenlight::rules::lint::known();
    let (meta, implemented) = known
        .iter()
        .find(|(m, _)| m.id == "AppLinksAutoVerify")
        .expect("AppLinksAutoVerify missing from known lint rules");
    assert!(*implemented);
    assert!(!meta.default_active, "AppLinksAutoVerify must remain off by default");
    assert_eq!(meta.set, "Correctness");
    assert_eq!(meta.severity, Severity::Error);
    assert_eq!(meta.aliases, &["AppLinksAutoVerifyError", "AppLinksAutoVerifyWarning"]);
    assert!(
        !greenlight::rules::lint::unported().iter().any(|(id, _)| *id == "AppLinksAutoVerify"),
        "AppLinksAutoVerify should not be in unported()"
    );
}

#[test]
fn unconfigured_check_is_fast_noop() {
    let mut check = greenlight::rules::lint::app_links_auto_verify::Check::default();
    check.configure(&RuleConfig::empty());
    assert!(check.xml_kinds().is_empty());
    assert!(!check.wants_xml_file());
    assert!(check.gradle_kinds().is_empty());
    assert!(!check.wants_project());
    assert!(!check.wants_model());

    // Even when explicitly enabled via `--only AppLinksAutoVerify` with no `responses` option,
    // no network calls are made and no findings are emitted.
    let dir = temp_dir("unconfigured");
    fs::write(
        dir.join("AndroidManifest.xml"),
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.example.app">
    <application>
        <activity android:name=".MainActivity">
            <intent-filter android:autoVerify="true">
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="https" android:host="nonexistent.invalid" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#,
    )
    .unwrap();

    assert!(run_with_lint_xml(&dir, false).is_empty(), "default run must not report");
    assert!(run_with_lint_xml(&dir, true).is_empty(), "--only without responses option must stay silent");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn app_links_auto_verify_fixtures_match_lint_96() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint/app_links_auto_verify");
    let mut cases: Vec<PathBuf> = fs::read_dir(&base)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("expected.xml").is_file())
        .collect();
    cases.sort();
    assert!(cases.len() >= 4, "expected at least 4 app_links_auto_verify fixtures, got {}", cases.len());

    let mut failures = Vec::new();
    for case in cases {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let toml = case.join("greenlight.toml");
        let mut cfg = Config::load(case.clone(), &toml).unwrap();
        cfg.detekt_enabled = false;
        cfg.only = vec!["AppLinksAutoVerify".into()];
        cfg.exclude.push("expected.xml".into());
        cfg.exclude.push("greenlight.toml".into());
        let expected = oracle::read_lint(&case.join("expected.xml"), &case, Some("")).unwrap();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
        let table = oracle::compare(&run, &expected, &active, false);
        for (rule, p) in &table {
            if !p.exact() {
                failures.push(format!(
                    "{name}/{rule}: both={} missed={} extra={} col_ok={} msg_ok={} sev_ok={} missed={:?} extra={:?} msg={:?} sev={:?}",
                    p.both,
                    p.missed,
                    p.extra,
                    p.same_col,
                    p.same_msg,
                    p.same_sev,
                    p.missed_examples,
                    p.extra_examples,
                    p.msg_examples,
                    p.sev_examples
                ));
            }
        }
    }
    assert!(failures.is_empty(), "AppLinksAutoVerify fixture mismatches:\n{}", failures.join("\n"));
}

#[test]
fn responses_options_shorthands_and_edge_cases() {
    let dir = temp_dir("edge-cases");
    fs::write(
        dir.join("AndroidManifest.xml"),
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.example.app">
    <application>
        <activity android:name=".MainActivity">
            <intent-filter android:autoVerify="true">
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="http" />
                <data android:scheme="https" />
                <data android:host="origin-ok.example.com" />
                <data android:host="parse-fail.example.com" />
                <data android:host="unlisted.example.com" />
                <data android:host="raw-403.example.com" />
                <data android:host="loop.example.com" />
                <data android:host="four-hops.example.com" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#,
    )
    .unwrap();
    fs::write(
        dir.join("lint.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<lint>
    <issue id="AppLinksAutoVerify">
        <option name="responses" value="responses.json" />
    </issue>
</lint>
"#,
    )
    .unwrap();
    fs::write(
        dir.join("responses.json"),
        r#"{
    "https://origin-ok.example.com": [
        {"target": {"namespace": "android_app", "package_name": "com.example.app"}}
    ],
    "http://origin-ok.example.com": {
        "status": 200,
        "json": [{"target": {"namespace": "android_app", "package_name": "com.other.app"}}]
    },
    "https://parse-fail.example.com/.well-known/assetlinks.json": {
        "error": "json_parse_fail"
    },
    "https://raw-403.example.com/.well-known/assetlinks.json": {
        "status": 403,
        "raw_status": true
    },
    "https://loop.example.com/.well-known/assetlinks.json": {
        "status": 301,
        "location": "https://loop.example.com/.well-known/assetlinks.json"
    },
    "https://four-hops.example.com/.well-known/assetlinks.json": {
        "status": 301,
        "location": "https://hop1.example.com/.well-known/assetlinks.json"
    },
    "https://hop1.example.com/.well-known/assetlinks.json": {
        "status": 302,
        "location": "https://hop2.example.com/.well-known/assetlinks.json"
    },
    "https://hop2.example.com/.well-known/assetlinks.json": {
        "status": 301,
        "location": "https://hop3.example.com/.well-known/assetlinks.json"
    },
    "https://hop3.example.com/.well-known/assetlinks.json": {
        "status": 302,
        "location": "https://hop4.example.com/.well-known/assetlinks.json"
    },
    "https://hop4.example.com/.well-known/assetlinks.json": {
        "status": 404
    }
}
"#,
    )
    .unwrap();

    let findings = run_with_lint_xml(&dir, true);
    assert_eq!(
        findings,
        vec![
            (
                "AndroidManifest.xml".to_string(),
                10,
                23,
                Severity::Error,
                "This host does not support app links to your app. Checks the Digital Asset Links JSON file: http://origin-ok.example.com/.well-known/assetlinks.json".to_string(),
            ),
            (
                "AndroidManifest.xml".to_string(),
                11,
                23,
                Severity::Error,
                "Parsing JSON file https://parse-fail.example.com/.well-known/assetlinks.json fails".to_string(),
            ),
            (
                "AndroidManifest.xml".to_string(),
                13,
                23,
                Severity::Warning,
                "HTTP request for Digital Asset Links JSON file https://raw-403.example.com/.well-known/assetlinks.json fails. HTTP response code: 403".to_string(),
            ),
        ]
    );

    // Missing responses file stays silent.
    fs::remove_file(dir.join("responses.json")).unwrap();
    assert!(run_with_lint_xml(&dir, true).is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn gradle_namespace_and_manifest_placeholders() {
    use greenlight::model::{key, Model, Module, Placeholder};

    let dir = temp_dir("gradle-ns-placeholders");
    fs::create_dir_all(dir.join("app/src/main")).unwrap();
    fs::write(dir.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    fs::write(
        dir.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid {\n    namespace = \"com.example.gradle\"\n}\n",
    )
    .unwrap();
    let model = std::sync::Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            placeholders: vec![
                Placeholder {
                    scope: "defaultConfig".into(),
                    name: "goodHost".into(),
                    value: "good.example.com".into(),
                },
                Placeholder {
                    scope: "buildType:debug".into(),
                    name: "badHost".into(),
                    value: "bad.example.com".into(),
                },
            ],
            ..Module::default()
        }],
        ..Model::default()
    });
    fs::write(
        dir.join("app/src/main/AndroidManifest.xml"),
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application>
        <activity android:name=".MainActivity">
            <intent-filter android:autoVerify="true">
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="https" android:host="${goodHost}" />
                <data android:host="${badHost}" />
                <data android:host="${unknownHost}" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#,
    )
    .unwrap();
    fs::write(
        dir.join("lint.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<lint>
    <issue id="AppLinksAutoVerify">
        <option name="responses" value="responses.json" />
    </issue>
</lint>
"#,
    )
    .unwrap();
    fs::write(
        dir.join("responses.json"),
        r#"{
    "https://good.example.com/.well-known/assetlinks.json": [
        {"target": {"namespace": "android_app", "package_name": "com.example.gradle"}}
    ],
    "https://bad.example.com/.well-known/assetlinks.json": [
        {"target": {"namespace": "android_app", "package_name": "com.wrong.pkg"}}
    ]
}
"#,
    )
    .unwrap();

    let findings = run_with_lint_xml_and_model(&dir, true, Some(model));
    assert_eq!(
        findings,
        vec![(
            "app/src/main/AndroidManifest.xml".to_string(),
            9,
            23,
            Severity::Error,
            "This host does not support app links to your app. Checks the Digital Asset Links JSON file: https://bad.example.com/.well-known/assetlinks.json".to_string(),
        )]
    );
    let _ = fs::remove_dir_all(&dir);
}
