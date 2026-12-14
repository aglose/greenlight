package com.example.lint

import com.android.tools.lint.client.api.IssueRegistry
import com.android.tools.lint.client.api.Vendor
import com.android.tools.lint.detector.api.CURRENT_API
import com.android.tools.lint.detector.api.Issue

class SampleIssueRegistry : IssueRegistry() {
    override val issues: List<Issue>
        get() = listOf(
            DesignSystemDetector.COMPOSABLE,
            DesignSystemDetector.DIALOG,
            SemanticColorDetector.RAW_COLOR,
            SemanticColorDetector.RAW_COLOR_TEXT,
            ExternalConstantDetector.ISSUE,
            ClassNamingDetector.ISSUE,
            GradleDependencyDetector.ISSUE,
            ViewModelScopeDetector.ISSUE,
            TaskWiringDetector.ISSUE,
            LegacyDetector.ISSUE,
            MissingDetector.ISSUE,
        )

    override val api: Int = CURRENT_API

    override val vendor = Vendor(vendorName = "Example", identifier = "com.example:lint")
}
