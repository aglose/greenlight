package com.example.lint

import com.android.tools.lint.client.api.UElementHandler
import com.android.tools.lint.detector.api.Category.CORRECTNESS
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.JavaContext
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity.ERROR
import com.android.tools.lint.detector.api.SourceCodeScanner
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement

class ClassNamingDetector : Detector(), SourceCodeScanner {
    override fun getApplicableUastTypes(): List<Class<out UElement>> = listOf(UClass::class.java)

    override fun createUastHandler(context: JavaContext): UElementHandler = object : UElementHandler() {
        override fun visitClass(node: UClass) {
            if (node.name?.startsWith("Legacy") == true) {
                context.report(ISSUE, node, context.getNameLocation(node), "Rename legacy class")
            }
        }
    }

    companion object {
        val ISSUE = Issue.create(
            "LegacyClassName",
            "Avoid Legacy class prefix",
            "Classes should not use the Legacy prefix.",
            CORRECTNESS,
            6,
            ERROR,
            Implementation(ClassNamingDetector::class.java, Scope.JAVA_FILE_SCOPE),
        )
    }
}
