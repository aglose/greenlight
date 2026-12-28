//! Offline lintDebug (AGP 9.6.0-alpha08). The custom configuration lets lint
//! inspect old versions without resolving or loading them into the build.
use greenlight::{config::Config, engine::Engine, oracle};
use std::path::Path;

#[test]
fn agp_updates_match_offline_lint() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint/gradle/agp-updates");
    let expected = oracle::read_lint(&root.join("expected.xml"), &root, Some("")).unwrap();
    assert_eq!(expected.len(), 6);
    let mut cfg = Config::new(root);
    cfg.detekt_enabled = false;
    cfg.exclude.push("expected.xml".into());
    // Use the build script's checkOnly, including its effect on GradlePluginVersion.
    let run = Engine::new(cfg).run();
    assert_eq!(run.findings.len(), expected.len());
    let parity = oracle::compare(&run, &expected, &|_| true, false);
    assert!(parity["AndroidGradlePluginVersion"].exact());
}
