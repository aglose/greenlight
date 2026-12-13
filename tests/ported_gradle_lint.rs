//! Issue #192, through a rule crate's own `greenlight` (`examples/ported_greenlight.rs`): the
//! ports of a lint `GradleScanner` (`examples/ported/`) handed the dependency declarations of
//! Kotlin build scripts, against the report the real Android lint made of the original Kotlin
//! detectors on `tests/fixtures/ported-gradle-lint` and `tests/fixtures/ported-gradle-lint-conventions` (regenerate them with
//! `tools/lint/gradle-deps/regenerate.sh`, on demand only: nothing here runs a JVM). The suite
//! is `tests/gradle_reference/mod.rs`; `tests/plugin.rs` runs the same through the example plugin.

#[path = "../examples/ported/mod.rs"]
mod ported;

#[path = "gradle_reference/mod.rs"]
mod gradle_reference;

use gradle_reference::*;
use greenlight::config::Config;
use greenlight::engine::Engine;
use std::path::Path;

fn run(root: &Path, only: &[&str]) -> Vec<Found> {
    run_with(root, only, None)
}

fn run_with_model(root: &Path, only: &[&str], model: &str) -> Vec<Found> {
    run_with(root, only, Some(model))
}

fn run_with(root: &Path, only: &[&str], model: Option<&str>) -> Vec<Found> {
    greenlight::rules::extend_registry(ported::register);
    let mut cfg = Config::new(root.to_path_buf());
    cfg.only = only.iter().map(|s| s.to_string()).collect();
    cfg.model = model.map(|m| std::sync::Arc::new(greenlight::model::Model::parse(m).unwrap()));
    let run = Engine::new(cfg).run();
    let mut found: Vec<Found> =
        run.findings.iter().map(|f| Found { file: run.files[f.file as usize].rel.to_string(), line: f.line, col: f.col, rule: run.metas[f.rule as usize].id.to_string(), msg: f.msg.to_string() }).collect();
    found.sort();
    found
}

fn cli(args: &[String]) -> i32 {
    let mut argv = vec!["greenlight".to_string()];
    argv.extend(args.iter().cloned());
    greenlight::cli::run_with(argv, ported::register)
}

#[test]
fn the_port_matches_the_real_lint_on_the_reference_fixture() {
    matches_the_lint_reference(&run);
}

#[test]
fn parity_with_the_real_lints_report_is_exact() {
    parity_with_the_report_is_exact(&cli);
}

#[test]
fn allowed_and_forbidden_paths_are_the_rules_directory_condition() {
    allowed_and_forbidden_paths(&run);
}

#[test]
fn every_variant_configuration_is_handed_over() {
    variant_configurations(&run);
}

#[test]
fn aliases_and_coordinates_are_handed_over_as_written() {
    aliases(&run);
}

#[test]
fn comments_move_no_location() {
    comments(&run);
}

#[test]
fn the_three_report_locations_are_lints() {
    report_locations(&run);
}

#[test]
fn suppression_in_a_build_script_is_lints() {
    suppression(&run, &cli);
}

#[test]
fn the_forms_of_the_documentation_table_are_delivered_or_not_as_it_says() {
    the_forms_of_the_table(&run);
}

#[test]
fn the_calls_of_the_documentation_table_are_handed_over_as_it_says() {
    the_calls_of_the_table(&run);
}

#[test]
fn the_ports_stay_with_lint_in_the_lint_handoff() {
    the_ports_stay_with_lint_in_the_handoff(&cli);
}

#[test]
fn only_scripts_of_modules_lint_analyses_have_declarations() {
    the_convention_plugin_layout(&run);
}

#[test]
fn with_a_model_its_module_kinds_decide_which_scripts_have_declarations() {
    the_convention_plugin_layout_with_a_model(&run_with_model);
}

#[test]
fn a_lint_baseline_entry_holds_the_ports_finding() {
    lint_baseline_import(&cli);
}

#[test]
fn a_groovy_script_has_no_events() {
    groovy_scripts_have_no_events(&run);
}
