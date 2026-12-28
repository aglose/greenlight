//! GradleIdeError uses AGP 0.12.0's GroovyGradleDetector and lint-checks
//! 23.0.0. Its XML writer prints the installed SDK tools revision.
//! PlaySdkIndexGenericIssues uses lint-tests 31.2.2 with the same offline
//! snapshot as ExportSdkIndex.java. The second coordinate is a negative
//! control because policy flags are disabled in the 8.2.2 client.
use greenlight::{config::Config, engine::Engine, oracle};
use std::path::Path;

#[test]
fn legacy_checks_match_the_versions_that_reported_them() {
    for (case, id, count) in [("ide", "GradleIdeError", 3), ("sdk_index", "PlaySdkIndexGenericIssues", 3)] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/legacy_gradle")
            .join(case);
        let mut cfg = Config::new(root.clone());
        cfg.only.push(id.to_owned());
        let run = Engine::new(cfg).run();
        let expected = oracle::read_lint(&root.join("expected.xml"), &root, Some("")).unwrap();
        assert_eq!(expected.len(), count);
        assert_eq!(run.findings.len(), count, "{id}");
        for (f, e) in run.findings.iter().zip(expected) {
            assert_eq!(run.metas[f.rule as usize].id, e.rule);
            assert_eq!(run.files[f.file as usize].rel, e.file);
            assert_eq!((f.line, f.col), (e.line, e.col));
            assert_eq!(f.msg, e.msg);
            assert_eq!(format!("{:?}", run.severity(f)), e.severity);
        }
    }
}
