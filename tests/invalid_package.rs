//! Run the real lint 9.6 reports even on hosts without the Android SDK. The
//! miniature SDK lists the valid packages used by these two sets of jars.
use greenlight::{config::Config, engine::Engine, oracle};
use std::path::Path;

#[test]
fn invalid_package_matches_lint() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-types/invalid_package");
    for (case, count) in [("references", 5), ("exceptions", 1)] {
        let root = base.join(case);
        let mut cfg = Config::new(root.clone());
        cfg.only = vec!["InvalidPackage".into()];
        cfg.detekt_enabled = false;
        cfg.sdk_home = Some(base.join("sdk"));
        let run = Engine::new(cfg).run();
        let mut got: Vec<_> = run
            .findings
            .iter()
            .map(|f| {
                (
                    run.metas[f.rule as usize].id.to_owned(),
                    run.files[f.file as usize].rel.clone(),
                    f.line,
                    f.col,
                    f.msg.clone(),
                    format!("{:?}", run.severity(f)),
                )
            })
            .collect();
        let mut expected: Vec<_> = oracle::read_lint(&root.join("expected.xml"), &root, Some(""))
            .unwrap()
            .into_iter()
            .map(|e| (e.rule, e.file, e.line, e.col, e.msg, e.severity))
            .collect();
        assert_eq!(expected.len(), count);
        expected.sort();
        got.sort();
        assert_eq!(got, expected, "{case}");
    }
}
