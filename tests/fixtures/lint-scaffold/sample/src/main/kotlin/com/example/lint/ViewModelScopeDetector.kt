package com.example.lint

import com.android.tools.lint.client.api.UElementHandler
import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.JavaContext
import com.android.tools.lint.detector.api.LintFix
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import com.android.tools.lint.detector.api.SourceCodeScanner
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement

class ViewModelScopeDetector : Detector(), SourceCodeScanner {
    override fun getApplicableUastTypes(): List<Class<out UElement>> = listOf(UClass::class.java)

    override fun createUastHandler(context: JavaContext): UElementHandler = object : UElementHandler() {
        override fun visitClass(node: UClass) {
            context.report(ISSUE, node, context.getNameLocation(node), "message", LintFix.create().replace().build())
        }
    }

    override fun applicableSuperClasses(): List<String> = listOf("androidx.lifecycle.ViewModel")

    companion object {
        val ISSUE = Issue.create(
            "ViewModelScope",
            "ViewModels must be scoped",
            "Obtain ViewModels from the navigation graph.",
            Category.CORRECTNESS,
            6,
            Severity.WARNING,
            Implementation(ViewModelScopeDetector::class.java, Scope.JAVA_FILE_SCOPE),
        )
    }
}
