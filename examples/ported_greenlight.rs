//! A `greenlight` with four ported in-house rules (`examples/ported/`), written against the
//! Detector- and Rule-shaped API (`greenlight::api`). Build and run it as you would `greenlight`:
//!
//!     cargo run --release --example ported_greenlight -- check tests/fixtures/ported --only DesignSystemComposable,DesignSystemDialog,NoInitBlockWithInject,SemanticColorToken
//!
//!     cargo run --release --example ported_greenlight -- check tests/fixtures/ported-gradle --only SampleOnlyDependency
//!
//! and compare it with the original rules' reports:
//!
//!     cargo run --release --example ported_greenlight -- parity tests/fixtures/ported \
//!         --only DesignSystemComposable,DesignSystemDialog,SemanticColorToken \
//!         --lint-report tests/fixtures/ported/lint-results.xml --examples

#[path = "ported/mod.rs"]
mod ported;

fn main() {
    std::process::exit(greenlight::cli::run_with(std::env::args().collect(), ported::register));
}
