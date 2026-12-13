package com.example.lint

import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.GradleContext
import com.android.tools.lint.detector.api.GradleScanner
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity

/**
 * Reports every dependency declaration lint hands to `checkDslPropertyAssignment` (what a script's
 * `dependencies { }`, `constraints { }` or `declarativeDependencies { }` holds; lint hands over
 * every other call and assignment of a script too, `namespace = "…"`, `alias(…)`), at each of its
 * three cookies (one issue per cookie, so that lint reports all three), with what lint passed: the reference
 * greenlight's `DependencyProbe` (tests/ported_rules.rs) is compared with. A fourth issue,
 * `DependencyProbeNested`, reports what lint hands over from any block directly inside
 * `dependencies { }` (`constraints { }`, `add { }`, a declaration's own lambda), with the
 * `parent` it passed.
 */
class DependencyProbeDetector : Detector(), GradleScanner {
    override fun checkDslPropertyAssignment(
        context: GradleContext, property: String, value: String, parent: String,
        parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any,
    ) {
        if (parentParent == "dependencies") {
            context.report(NESTED, valueCookie, context.getLocation(valueCookie), "nested $property $value $parent/$parentParent")
        }
        if (parent !in DECLARATION_BLOCKS) return
        val what = "$property $value $parent/${parentParent ?: "-"}"
        context.report(AT_VALUE, valueCookie, context.getLocation(valueCookie), "value $what")
        context.report(AT_PROPERTY, propertyCookie, context.getLocation(propertyCookie), "property $what")
        context.report(AT_STATEMENT, statementCookie, context.getLocation(statementCookie), "statement $what")
    }

    companion object {
        private val DECLARATION_BLOCKS = setOf("dependencies", "constraints", "declarativeDependencies")

        private fun issue(id: String) = Issue.create(id, "Dependency probe", "Reports every dependency declaration lint hands over.",
            Category.LINT, 1, Severity.INFORMATIONAL, Implementation(DependencyProbeDetector::class.java, Scope.GRADLE_SCOPE))
        val AT_VALUE = issue("DependencyProbeValue")
        val AT_PROPERTY = issue("DependencyProbeProperty")
        val AT_STATEMENT = issue("DependencyProbeStatement")
        val NESTED = issue("DependencyProbeNested")
    }
}
