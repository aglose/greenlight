//! The supported starters of the lint scaffold's golden output (`tests/fixtures/lint-scaffold/expected`)
//! are compiled here, with warnings denied: a change to the generator or to `greenlight::api::lint`
//! that breaks the code the tool writes fails this test (issue #193). The starter with unresolved
//! values (`external_constant_detector.rs`) is deliberately not included: it holds `compile_error!`
//! placeholders, and the test below pins that it does.

#![deny(warnings)]

use greenlight::api::lint::{Detector, Uast};

#[path = "fixtures/lint-scaffold/expected/class_naming_detector.rs"]
mod class_naming_detector;
#[path = "fixtures/lint-scaffold/expected/design_system_detector.rs"]
mod design_system_detector;
#[path = "fixtures/lint-scaffold/expected/gradle_dependency_detector.rs"]
mod gradle_dependency_detector;
#[path = "fixtures/lint-scaffold/expected/semantic_color_detector.rs"]
mod semantic_color_detector;

#[test]
fn the_supported_starters_compile_and_describe_their_issues() {
    let ds = design_system_detector::DesignSystemDetector;
    let ids: Vec<&str> = ds.issues().iter().map(|i| i.id()).collect();
    assert_eq!(ids, ["DesignSystemComposable", "DesignSystemDialog"]);
    assert!(!ds.issues()[1].meta.default_active, "enabledByDefault = false is kept");
    assert_eq!(ds.applicable_method_names(), ["Button", "OutlinedButton", "Text"]);

    let sc = semantic_color_detector::SemanticColorDetector;
    let ids: Vec<&str> = sc.issues().iter().map(|i| i.id()).collect();
    assert_eq!(ids, ["RawPaletteColor", "RawPaletteColorText"]);
    assert_eq!(sc.applicable_attributes(), ["textColor", "background", "tint"]);

    let cn = class_naming_detector::ClassNamingDetector;
    let ids: Vec<&str> = cn.issues().iter().map(|i| i.id()).collect();
    assert_eq!(ids, ["LegacyClassName"]);
    assert_eq!(cn.applicable_uast_types(), [Uast::Class]);

    let gd = gradle_dependency_detector::GradleDependencyDetector;
    let ids: Vec<&str> = gd.issues().iter().map(|i| i.id()).collect();
    assert_eq!(ids, ["ForbiddenGradleDependency"]);
    assert!(gd.wants_gradle_dependencies());
    assert!(gd.wants_gradle_method_calls());
}

#[test]
fn the_starter_with_unresolved_values_holds_placeholders_not_guesses() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-scaffold/expected");
    let rs = std::fs::read_to_string(dir.join("external_constant_detector.rs")).unwrap();
    for what in ["briefDescription", "explanation", "priority", "getApplicableAttributes"] {
        assert!(rs.contains(&format!("compile_error!(\"lint_scaffold: {what} unresolved at src/main/kotlin/com/example/lint/ExternalConstantDetector.kt:")), "no placeholder for {what}:\n{rs}");
    }
    // The golden files of the supported detectors are free of placeholders.
    for ok in ["class_naming_detector.rs", "design_system_detector.rs", "gradle_dependency_detector.rs", "semantic_color_detector.rs"] {
        assert!(!std::fs::read_to_string(dir.join(ok)).unwrap().contains("compile_error!"), "{ok}");
    }
}
