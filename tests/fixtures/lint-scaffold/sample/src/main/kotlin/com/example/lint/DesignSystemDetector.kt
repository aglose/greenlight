package com.example.lint

import com.android.tools.lint.client.api.UElementHandler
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

/** Prefer the design system's component over Material's, and its dialog over the platform's. */
class DesignSystemDetector : Detector(), SourceCodeScanner {
    override fun getApplicableMethodNames(): List<String> = listOf("Button", "OutlinedButton", "Text")

    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {
        val facade = method.containingClass?.qualifiedName ?: return
        if (!facade.startsWith("androidx.compose.material3.")) return
        context.report(
            COMPOSABLE,
            node,
            context.getLocation(node),
            "Use the design system's `Ds${method.name}`",
        )
    }

    companion object {
        private const val MORE = "The design system wraps Material's components " +
            "with the app's theme, spacing and accessibility defaults."

        private val IMPLEMENTATION = Implementation(
            DesignSystemDetector::class.java,
            Scope.JAVA_FILE_SCOPE,
        )

        @JvmField
        val COMPOSABLE: Issue = Issue.create(
            id = "DesignSystemComposable",
            briefDescription = "Use the design system's composable",
            explanation = """
                $MORE
                Use the design system's composable instead, so that it \n stays
                consistent: "quoted" and tab\there.
            """.trimIndent(),
            category = Category.CORRECTNESS,
            priority = 6,
            severity = Severity.WARNING,
            implementation = IMPLEMENTATION,
        )

        val DIALOG = Issue.create(
            "DesignSystemDialog",
            "Use the design system's dialog",
            "Dialogs built with `AlertDialog.Builder` do not follow the design system; " + "use `DsDialog`.",
            Category.CORRECTNESS,
            5,
            Severity.ERROR,
            Implementation(DesignSystemDetector::class.java, Scope.JAVA_FILE_SCOPE),
            enabledByDefault = false,
        )
    }
}
