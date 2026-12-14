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
 * `parent` it passed. A fifth, `DependencyProbeCall`, reports what lint hands to `checkMethodCall`
 * from a dependency block (lint calls it for every call of a script): a call whose `parent` is
 * `dependencies` or `declarativeDependencies`, or whose `parentParent` is `dependencies`, at its
 * cookie, with its name, both blocks, the named arguments in order and the unnamed ones (line
 * ends and tabs written `\n`, `\t`, so that the report keeps them).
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

    override fun checkMethodCall(
        context: GradleContext, statement: String, parent: String?, parentParent: String?,
        namedArguments: Map<String, String>, unnamedArguments: List<String>, cookie: Any,
    ) {
        if (parent !in CALL_BLOCKS && parentParent != "dependencies") return
        val named = namedArguments.entries.joinToString(" | ") { "${it.key}=${escape(it.value)}" }
        val unnamed = unnamedArguments.joinToString(" | ") { escape(it) }
        context.report(CALL, cookie, context.getLocation(cookie), "call $statement $parent/${parentParent ?: "-"} named($named) unnamed($unnamed)")
    }

    companion object {
        private val CALL_BLOCKS = setOf("dependencies", "declarativeDependencies")

        private fun escape(s: String) = s.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")

        private val DECLARATION_BLOCKS = setOf("dependencies", "constraints", "declarativeDependencies")

        private fun issue(id: String) = Issue.create(id, "Dependency probe", "Reports every dependency declaration lint hands over.",
            Category.LINT, 1, Severity.INFORMATIONAL, Implementation(DependencyProbeDetector::class.java, Scope.GRADLE_SCOPE))
        val AT_VALUE = issue("DependencyProbeValue")
        val AT_PROPERTY = issue("DependencyProbeProperty")
        val AT_STATEMENT = issue("DependencyProbeStatement")
        val NESTED = issue("DependencyProbeNested")
        val CALL = issue("DependencyProbeCall")
    }
}
