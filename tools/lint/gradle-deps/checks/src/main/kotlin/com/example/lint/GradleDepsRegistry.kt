package com.example.lint

import com.android.tools.lint.client.api.IssueRegistry
import com.android.tools.lint.client.api.Vendor
import com.android.tools.lint.detector.api.CURRENT_API
import com.android.tools.lint.detector.api.Issue

class GradleDepsRegistry : IssueRegistry() {
    override val issues: List<Issue> = listOf(
        SampleOnlyDependencyDetector.ISSUE,
        DependencyProbeDetector.AT_VALUE,
        DependencyProbeDetector.AT_PROPERTY,
        DependencyProbeDetector.AT_STATEMENT,
        DependencyProbeDetector.NESTED,
        DependencyProbeDetector.CALL,
    )
    override val api: Int = CURRENT_API
    override val minApi: Int = 8
    override val vendor: Vendor = Vendor(vendorName = "greenlight reference")
}
