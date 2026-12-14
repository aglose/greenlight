package com.example.lint

import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.GradleContext
import com.android.tools.lint.detector.api.GradleScanner
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity

class GradleDependencyDetector : Detector(), GradleScanner {
    override fun checkDslPropertyAssignment(
        context: GradleContext,
        property: String,
        value: String,
        parent: String,
        parentParent: String?,
        propertyCookie: Any,
        valueCookie: Any,
        statementCookie: Any,
    ) {
        if (parent != "dependencies") return
        if (value == "libs.internal.debug") {
            context.report(ISSUE, valueCookie, context.getLocation(valueCookie), "Avoid internal debug dependency")
        }
    }

    override fun checkMethodCall(
        context: GradleContext,
        statement: String,
        parent: String?,
        parentParent: String?,
        namedArguments: Map<String, String>,
        unnamedArguments: List<String>,
        cookie: Any,
    ) {
        if (parent !in CALL_BLOCKS && parentParent != "dependencies") return
        if (statement == "exclude") {
            context.report(ISSUE, cookie, context.getLocation(cookie), "Review dependency exclusion")
        }
    }

    companion object {
        private val CALL_BLOCKS = setOf("dependencies", "declarativeDependencies")

        val ISSUE = Issue.create(
            id = "ForbiddenGradleDependency",
            briefDescription = "Forbidden Gradle dependency",
            explanation = "Do not depend on internal debug libraries.",
            category = Category.CORRECTNESS,
            priority = 6,
            severity = Severity.ERROR,
            implementation = Implementation(GradleDependencyDetector::class.java, Scope.GRADLE_SCOPE),
        )
    }
}
