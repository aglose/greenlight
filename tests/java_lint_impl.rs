use greenlight::{config::Config, engine::Engine, oracle};
use std::path::Path;

#[test]
fn lint_plugin_java_matches_agp() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/java_lint_impl");
    let mut cfg = Config::new(root.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["LintImplUseKotlin".into()];
    let run = Engine::new(cfg).run();
    let expected = oracle::read_lint(&root.join("expected.xml"), &root, Some("")).unwrap();
    assert_eq!(expected.len(), 3);
    assert_eq!(run.findings.len(), expected.len());
    for (f, e) in run.findings.iter().zip(expected) {
        assert_eq!(run.metas[f.rule as usize].id, e.rule);
        assert_eq!(run.files[f.file as usize].rel, e.file);
        assert_eq!((f.line, f.col), (e.line, e.col));
        assert_eq!(f.msg, e.msg);
        assert_eq!(format!("{:?}", run.severity(f)), e.severity);
    }
}

#[test]
fn java_and_groovy_checks_require_named_activation() {
    let mut cfg = Config::new(Path::new(env!("CARGO_MANIFEST_DIR")).to_owned());
    cfg.lint_opts.check_all_warnings = Some(true);
    let checks = greenlight::rules::lint::known();
    for id in [
        "AccidentalOctal",
        "GradleGetter",
        "NotInterpolated",
        "GradleIdeError",
        "NoHardKeywords",
        "LambdaLast",
        "KotlinPropertyAccess",
        "FindViewByIdCast",
        "NotificationTrampoline",
        "LintImplUseKotlin",
    ] {
        let &(meta, implemented) = checks.iter().find(|(m, _)| m.id == id).unwrap();
        assert!(implemented && !meta.default_active);
        assert!(!cfg.rule_state(meta).active, "{id}");
        cfg.lint_enable.push(id.to_owned());
        assert!(cfg.rule_state(meta).active, "{id}");
        cfg.lint_enable.clear();
    }
}
