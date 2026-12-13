package com.example.lint

import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.GradleContext
import com.android.tools.lint.detector.api.GradleScanner
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import java.io.File

/** The original of `examples/ported/sample_only_dependency.rs`, as its header quotes it. */
class SampleOnlyDependencyDetector : Detector(), GradleScanner {
    override fun checkDslPropertyAssignment(
        context: GradleContext, property: String, value: String, parent: String,
        parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any,
    ) {
        if (parent != "dependencies") return
        if (value !in SAMPLE_ONLY) return
        // The root of the lint run (the fixture's root), not the module's directory.
        val root = context.client.getRootDir() ?: return
        val path = context.file.toRelativeString(root).replace(File.separatorChar, '/')
        if (path.startsWith("samples/")) return
        context.report(ISSUE, valueCookie, context.getLocation(valueCookie),
            "`$value` is for the samples only: declare it in a module under `samples/`")
    }

    companion object {
        private val SAMPLE_ONLY = setOf("libs.example.images")
        val ISSUE = Issue.create("SampleOnlyDependency", "Sample-only dependency outside the samples", "…",
            Category.CORRECTNESS, 6, Severity.ERROR, Implementation(SampleOnlyDependencyDetector::class.java, Scope.GRADLE_SCOPE))
    }
}
