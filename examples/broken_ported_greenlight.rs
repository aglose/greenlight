//! DELIBERATELY BROKEN. A `greenlight` whose port of the design-system detector
//! (`examples/ported/design_system.rs`) has two bugs, to show that the lint-tests export
//! (`tools/lint/parity-cases.sh`, docs/CUSTOM-RULES.md section 5) catches a wrong port. It is
//! here for `tests/lint_tests_export.rs`; never load it, copy from it, or register its detector.
//!
//! - missed finding: it never reports `Text` (the replacement table lacks it), so the positive
//!   case `testMaterialButton` misses a finding;
//! - extra finding in a clean case: it does not check that the called function is Material's,
//!   so the design system's own `Button` (`testDesignSystemButtonIsClean`) is reported.
//!
//! Compare it with the good port:
//!
//!     cargo build --release --example ported_greenlight --example broken_ported_greenlight
//!     tools/lint/parity-cases.sh EXPORT_DIR -- ./target/release/examples/broken_ported_greenlight

use greenlight::api::lint::*;
use greenlight::rules::Registry;

static COMPOSABLE: Issue = Issue::create(
    "DesignSystemComposable",
    "Use the design system's composable",
    "The design system wraps Material's components with the app's theme, spacing and accessibility defaults; use its composable instead.",
    Category::CORRECTNESS,
    6,
    Severity::Warning,
);

static ISSUES: &[&Issue] = &[&COMPOSABLE];

/// BUG 1: `("Text", "DsText")` is missing.
const REPLACEMENTS: &[(&str, &str)] = &[("Button", "DsButton"), ("OutlinedButton", "DsOutlinedButton")];

struct BrokenDesignSystemDetector;

impl Detector for BrokenDesignSystemDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        ISSUES
    }

    fn applicable_method_names(&self) -> &'static [&'static str] {
        &["Button", "OutlinedButton", "Text"]
    }

    fn visit_method_call(&self, cx: &mut JavaContext, call: u32, method: &Method) {
        // BUG 2: the check `method.package() == Some("androidx.compose.material3")` is gone.
        let Some((_, ds)) = REPLACEMENTS.iter().find(|(m, _)| *m == method.name) else { return };
        let at = cx.location(call);
        cx.report(&COMPOSABLE, at, format!("Use `{ds}` from the design system instead of Material's `{}`", method.name));
    }
}

fn register(registry: &mut Registry) {
    registry.checks.push(detector(BrokenDesignSystemDetector));
}

fn main() {
    std::process::exit(greenlight::cli::run_with(std::env::args().collect(), register));
}
