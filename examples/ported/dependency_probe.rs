//! A probe: every dependency declaration a rule is handed, reported at each of lint's three
//! cookies (one issue each, so that all three are reported). It is the Rust side of the reference
//! comparison of issue #192: `tools/lint/gradle-deps/checks/` holds the Kotlin detector that the
//! real lint runs on `tests/fixtures/ported-gradle-lint`, and `tests/ported_gradle_lint.rs`
//! compares the two reports. The original:
//!
//! ```kotlin
//! override fun checkDslPropertyAssignment(
//!     context: GradleContext, property: String, value: String, parent: String,
//!     parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any,
//! ) {
//!     if (parentParent == "dependencies") {
//!         context.report(NESTED, valueCookie, context.getLocation(valueCookie), "nested $property $value $parent/$parentParent")
//!     }
//!     if (parent !in DECLARATION_BLOCKS) return
//!     val what = "$property $value $parent/${parentParent ?: "-"}"
//!     context.report(AT_VALUE, valueCookie, context.getLocation(valueCookie), "value $what")
//!     context.report(AT_PROPERTY, propertyCookie, context.getLocation(propertyCookie), "property $what")
//!     context.report(AT_STATEMENT, statementCookie, context.getLocation(statementCookie), "statement $what")
//! }
//!
//! private val DECLARATION_BLOCKS = setOf("dependencies", "constraints", "declarativeDependencies")
//! ```
//!
//! The fourth issue, `DependencyProbeNested`, is what lint hands over from any block directly
//! inside `dependencies { }` (`constraints { }`, `add { }`, …): `parent` is that block's name.
//! Together with the value probe it sees every declaration a rule is handed.
//!
//! All four issues are off unless asked for (`--only`), as a probe should be.

use greenlight::api::lint::*;

pub static AT_VALUE: Issue = Issue::create("DependencyProbeValue", "Dependency probe", "Reports every dependency declaration lint hands over.", Category::LINT, 1, Severity::Info).disabled_by_default();
pub static AT_PROPERTY: Issue = Issue::create("DependencyProbeProperty", "Dependency probe", "Reports every dependency declaration lint hands over.", Category::LINT, 1, Severity::Info).disabled_by_default();
pub static AT_STATEMENT: Issue = Issue::create("DependencyProbeStatement", "Dependency probe", "Reports every dependency declaration lint hands over.", Category::LINT, 1, Severity::Info).disabled_by_default();
pub static NESTED: Issue = Issue::create("DependencyProbeNested", "Dependency probe", "Reports every dependency declaration lint hands over.", Category::LINT, 1, Severity::Info).disabled_by_default();

static ISSUES: &[&Issue] = &[&AT_VALUE, &AT_PROPERTY, &AT_STATEMENT, &NESTED];

/// The blocks the original reports in (`DECLARATION_BLOCKS`).
const DECLARATION_BLOCKS: &[&str] = &["dependencies", "constraints", "declarativeDependencies"];

pub struct DependencyProbeDetector;

impl Detector for DependencyProbeDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        ISSUES
    }

    fn wants_gradle_dependencies(&self) -> bool {
        true
    }

    fn check_dsl_property_assignment(&self, cx: &mut GradleContext, dep: &GradleDependency) {
        if dep.parent_parent == Some("dependencies") {
            let at = cx.value_location(dep);
            cx.report(&NESTED, at, format!("nested {} {} {}/dependencies", dep.property, dep.value, dep.parent));
        }
        if !DECLARATION_BLOCKS.contains(&dep.parent) {
            return;
        }
        let what = format!("{} {} {}/{}", dep.property, dep.value, dep.parent, dep.parent_parent.unwrap_or("-"));
        let (value, property, statement) = (cx.value_location(dep), cx.property_location(dep), cx.statement_location(dep));
        cx.report(&AT_VALUE, value, format!("value {what}"));
        cx.report(&AT_PROPERTY, property, format!("property {what}"));
        cx.report(&AT_STATEMENT, statement, format!("statement {what}"));
    }
}
