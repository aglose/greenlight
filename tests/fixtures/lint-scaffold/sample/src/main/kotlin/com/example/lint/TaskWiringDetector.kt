package com.example.lint

import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.ClassContext
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import org.objectweb.asm.tree.ClassNode

class TaskWiringDetector : Detector(), Detector.ClassScanner, Detector.GradleScanner {
    override fun checkClass(context: ClassContext, classNode: ClassNode) {
    }

    companion object {
        val ISSUE = Issue.create(
            id = "TaskWiring",
            briefDescription = "Eager task wiring",
            explanation = "Wire tasks lazily.",
            category = Category.PERFORMANCE,
            priority = 5,
            severity = Severity.WARNING,
            implementation = Implementation(TaskWiringDetector::class.java, Scope.CLASS_FILE_SCOPE),
        )
    }
}
