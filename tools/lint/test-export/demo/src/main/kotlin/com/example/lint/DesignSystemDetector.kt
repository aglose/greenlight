package com.example.lint

import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.JavaContext
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import com.android.tools.lint.detector.api.SourceCodeScanner
import com.intellij.psi.PsiMethod
import org.jetbrains.uast.UCallExpression

/** The original of examples/ported/design_system.rs, as that file's header gives it. */
class DesignSystemDetector : Detector(), SourceCodeScanner {
    override fun getApplicableMethodNames() = REPLACEMENTS.keys.toList()

    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {
        val facade = method.containingClass?.qualifiedName ?: return
        if (!facade.startsWith("androidx.compose.material3.")) return
        val ds = REPLACEMENTS[method.name] ?: return
        context.report(COMPOSABLE, node, context.getLocation(node),
            "Use `$ds` from the design system instead of Material's `${method.name}`")
    }

    override fun getApplicableConstructorTypes() =
        listOf("android.app.AlertDialog.Builder", "androidx.appcompat.app.AlertDialog.Builder")

    override fun visitConstructor(context: JavaContext, node: UCallExpression, constructor: PsiMethod) {
        context.report(DIALOG, node, context.getCallLocation(node, includeReceiver = true, includeArguments = true),
            "Use `DsDialog` instead of `AlertDialog.Builder`")
    }

    companion object {
        private val REPLACEMENTS = mapOf("Button" to "DsButton", "OutlinedButton" to "DsOutlinedButton", "Text" to "DsText")
        @JvmField
        val COMPOSABLE = Issue.create("DesignSystemComposable", "Use the design system's composable",
            "The design system wraps Material's components with the app's theme, spacing and accessibility defaults; use its composable instead.",
            Category.CORRECTNESS, 6, Severity.WARNING, Implementation(DesignSystemDetector::class.java, Scope.JAVA_FILE_SCOPE))
        @JvmField
        val DIALOG = Issue.create("DesignSystemDialog", "Use the design system's dialog",
            "Dialogs built with `AlertDialog.Builder` do not follow the design system; use `DsDialog`.",
            Category.CORRECTNESS, 6, Severity.ERROR, Implementation(DesignSystemDetector::class.java, Scope.JAVA_FILE_SCOPE))
    }
}
