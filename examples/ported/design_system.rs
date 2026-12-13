//! A lint detector ported to `greenlight::api::lint`: "use the design system's component instead of
//! a platform or third-party one". Method calls and constructor calls, resolved.
//!
//! The original (Kotlin, lint 8.x):
//!
//! ```kotlin
//! class DesignSystemDetector : Detector(), SourceCodeScanner {
//!     override fun getApplicableMethodNames() = REPLACEMENTS.keys.toList()
//!
//!     override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {
//!         val facade = method.containingClass?.qualifiedName ?: return
//!         if (!facade.startsWith("androidx.compose.material3.")) return
//!         val ds = REPLACEMENTS[method.name] ?: return
//!         context.report(COMPOSABLE, node, context.getLocation(node),
//!             "Use `$ds` from the design system instead of Material's `${method.name}`")
//!     }
//!
//!     override fun getApplicableConstructorTypes() =
//!         listOf("android.app.AlertDialog.Builder", "androidx.appcompat.app.AlertDialog.Builder")
//!
//!     override fun visitConstructor(context: JavaContext, node: UCallExpression, constructor: PsiMethod) {
//!         context.report(DIALOG, node, context.getCallLocation(node, includeReceiver = true, includeArguments = true),
//!             "Use `DsDialog` instead of `AlertDialog.Builder`")
//!     }
//!
//!     companion object {
//!         private val REPLACEMENTS = mapOf("Button" to "DsButton", "OutlinedButton" to "DsOutlinedButton", "Text" to "DsText")
//!         val COMPOSABLE = Issue.create("DesignSystemComposable", "Use the design system's composable", "…",
//!             Category.CORRECTNESS, 6, Severity.WARNING, Implementation(DesignSystemDetector::class.java, Scope.JAVA_FILE_SCOPE))
//!         val DIALOG = Issue.create("DesignSystemDialog", "Use the design system's dialog", "…",
//!             Category.CORRECTNESS, 6, Severity.ERROR, Implementation(DesignSystemDetector::class.java, Scope.JAVA_FILE_SCOPE))
//!     }
//! }
//! ```

use greenlight::api::lint::*;

pub static COMPOSABLE: Issue = Issue::create(
    "DesignSystemComposable",
    "Use the design system's composable",
    "The design system wraps Material's components with the app's theme, spacing and accessibility defaults; use its composable instead.",
    Category::CORRECTNESS,
    6,
    Severity::Warning,
);

pub static DIALOG: Issue = Issue::create(
    "DesignSystemDialog",
    "Use the design system's dialog",
    "Dialogs built with `AlertDialog.Builder` do not follow the design system; use `DsDialog`.",
    Category::CORRECTNESS,
    6,
    Severity::Error,
);

static ISSUES: &[&Issue] = &[&COMPOSABLE, &DIALOG];

const REPLACEMENTS: &[(&str, &str)] = &[("Button", "DsButton"), ("OutlinedButton", "DsOutlinedButton"), ("Text", "DsText")];

pub struct DesignSystemDetector;

impl Detector for DesignSystemDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        ISSUES
    }

    fn applicable_method_names(&self) -> &'static [&'static str] {
        &["Button", "OutlinedButton", "Text"]
    }

    fn visit_method_call(&self, cx: &mut JavaContext, call: u32, method: &Method) {
        // `containingClass?.qualifiedName`: a member's class (`androidx.compose.material3.Kit`),
        // or for a top-level function the facade class of its file (`…material3.ButtonKt`),
        // which greenlight does not name: it is in the function's package.
        let in_material = match method.containing_class() {
            Some(class) => class.starts_with("androidx.compose.material3."),
            None => method.package().is_some_and(|p| format!("{p}.").starts_with("androidx.compose.material3.")),
        };
        if !in_material {
            return;
        }
        let Some((_, ds)) = REPLACEMENTS.iter().find(|(m, _)| *m == method.name) else { return };
        let at = cx.location(call);
        cx.report(&COMPOSABLE, at, format!("Use `{ds}` from the design system instead of Material's `{}`", method.name));
    }

    fn applicable_constructor_types(&self) -> &'static [&'static str] {
        &["android.app.AlertDialog.Builder", "androidx.appcompat.app.AlertDialog.Builder"]
    }

    fn visit_constructor(&self, cx: &mut JavaContext, call: u32, _constructor: &Method) {
        let at = cx.call_location(call, true);
        cx.report(&DIALOG, at, "Use `DsDialog` instead of `AlertDialog.Builder`");
    }
}
