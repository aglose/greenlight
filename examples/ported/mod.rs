//! Four in-house rules ported to greenlight's Detector- and Rule-shaped API (`greenlight::api`),
//! one of each kind: a Kotlin call (`design_system`), a class and its annotations
//! (`no_init_with_inject`), an XML attribute (`semantic_colors`), a dependency declaration of a
//! build script (`sample_only_dependency`, a lint `GradleScanner`). Each file starts with the
//! original Kotlin (a fifth, `dependency_probe`, is what the reference comparison of the last one
//! runs, `tests/ported_gradle_lint.rs`: off unless asked for); `docs/CUSTOM-RULES.md` (section 5) sets them side by side.
//!
//! The same four run in a `greenlight` of their own (`examples/ported_greenlight.rs`) and in the
//! example plugin (`examples/example_plugin.rs`); `tests/ported_rules.rs` and `tests/plugin.rs`
//! run them on `tests/fixtures/ported` (the Gradle one on `tests/fixtures/ported-gradle`).

pub mod dependency_probe;
pub mod design_system;
pub mod no_init_with_inject;
pub mod sample_only_dependency;
pub mod semantic_colors;

use greenlight::api::{detekt, lint};
use greenlight::rules::Registry;

/// Add the four to a registry.
pub fn register(registry: &mut Registry) {
    registry.checks.push(lint::detector(design_system::DesignSystemDetector));
    registry.kt.push(detekt::rule(no_init_with_inject::NoInitBlockWithInject::default()));
    registry.checks.push(lint::detector(semantic_colors::SemanticColorDetector));
    registry.checks.push(lint::detector(sample_only_dependency::SampleOnlyDependencyDetector));
    registry.checks.push(lint::detector(dependency_probe::DependencyProbeDetector));
}
