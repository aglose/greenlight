package com.example.lint

import com.android.SdkConstants.ATTR_TEXT_SIZE
import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.JavaContext
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import com.android.tools.lint.detector.api.SourceCodeScanner
import com.android.tools.lint.detector.api.XmlContext
import com.android.tools.lint.detector.api.XmlScanner
import org.w3c.dom.Attr

class ExternalConstantDetector : Detector(), XmlScanner {
    override fun getApplicableAttributes() = listOf(ATTR_TEXT_SIZE, "fontFamily")

    override fun visitAttribute(context: XmlContext, attribute: Attr) {
        context.report(ISSUE, attribute, context.getLocation(attribute), MESSAGE)
    }

    companion object {
        private val MESSAGE = buildMessage()

        val ISSUE = Issue.create(
            id = "ExternalConstants",
            briefDescription = Strings.BRIEF,
            explanation = computeExplanation(),
            category = Category.TYPOGRAPHY,
            priority = Priorities.NORMAL,
            severity = Severity.WARNING,
            implementation = Implementation(ExternalConstantDetector::class.java, Scope.RESOURCE_FILE_SCOPE),
        )

        private fun buildMessage() = "Text size is set with a raw value"

        private fun computeExplanation() = "Computed at runtime."
    }
}
