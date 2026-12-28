//! The positive cases in fixtures/lint/gradle_context use lint-tests' XML
//! output. Check the absent inputs and the interaction with Expired separately.
use greenlight::{config::Config, engine::Engine};
use std::path::Path;

fn run(cfg: Config) -> Vec<(&'static str, String)> {
    let result = Engine::new(cfg).run();
    result
        .findings
        .iter()
        .map(|f| (result.metas[f.rule as usize].id, f.msg.clone()))
        .collect()
}

#[test]
fn context_is_opt_in_and_history_is_file_specific() {
    for case in ["studio", "studio-kts"] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/lint/gradle_context")
            .join(case);
        let mut cfg = Config::new(root.clone());
        cfg.only = [
            "DevModeObsolete",
            "R8GradualApi",
            "EditedTargetSdkVersion",
            "ExpiringTargetSdkVersion",
        ]
        .map(String::from)
        .into();
        assert!(run(cfg).is_empty());
        let mut cfg = Config::new(root.clone());
        cfg.load_lint_xml(&root.join("lint.xml")).unwrap();
        cfg.only = vec!["EditedTargetSdkVersion".into()];
        let history = cfg
            .lint_issues
            .iter_mut()
            .find(|i| i.id == "EditedTargetSdkVersion")
            .unwrap();
        history
            .options
            .push(("file".into(), "other/build.gradle".into()));
        assert!(run(cfg).is_empty());
    }
}

#[test]
fn historical_target_replaces_current_error_and_excludes_wear() {
    let root =
        std::env::temp_dir().join(format!("greenlight-gradle-context-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src/main")).unwrap();
    std::fs::write(
        root.join("build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { targetSdk = 32 } }",
    )
    .unwrap();
    let manifest = root.join("src/main/AndroidManifest.xml");
    let write = |feature: &str| {
        std::fs::write(&manifest, format!(r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">{feature}<uses-sdk android:targetSdkVersion="31"/></manifest>"#)).unwrap()
    };
    write("");
    let config = || {
        let mut cfg = Config::new(root.clone());
        cfg.only = vec![
            "ExpiredTargetSdkVersion".into(),
            "ExpiringTargetSdkVersion".into(),
        ];
        cfg
    };
    let current = run(config());
    assert_eq!(current.len(), 2);
    assert!(current
        .iter()
        .all(|(id, _)| *id == "ExpiredTargetSdkVersion"));
    let old_config = || {
        let mut cfg = config();
        cfg.load_lint_xml(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/lint/gradle_context/studio/lint.xml"),
        )
        .unwrap();
        cfg
    };
    let historical = run(old_config());
    assert_eq!(historical.len(), 2);
    assert!(historical
        .iter()
        .all(|(id, _)| *id == "ExpiringTargetSdkVersion"));
    write(r#"<uses-feature android:name="android.hardware.type.watch"/>"#);
    assert!(run(old_config()).is_empty());
    std::fs::remove_dir_all(root).unwrap();
}
