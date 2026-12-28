//! Oracle from tools/lint/oracle.sh with AndroidX core 1.15.0, compile SDK 35,
//! --java-language-level 17 --jdk-home "$JAVA_HOME" --classpath <javac output>.
use greenlight::{config::Config, engine::Engine, oracle};
use std::path::Path;

#[test]
fn java_android_matches_lint() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/java_android");
    let expected = oracle::read_lint(&root.join("expected.xml"), &root, Some("")).unwrap();
    for id in ["NotificationTrampoline", "FindViewByIdCast"] {
        let mut cfg = Config::new(root.clone());
        cfg.only = vec![id.to_owned()];
        let run = Engine::new(cfg).run();
        let mut want: Vec<_> = expected
            .iter()
            .filter(|e| e.rule == id)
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
        assert!(!want.is_empty());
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
        assert_eq!(want, got, "{id}");
    }
}
