package com.example.lint

import com.android.tools.lint.checks.infrastructure.TestFiles.kotlin
import greenlight.lintexport.GreenlightLintExport
import org.junit.Rule
import org.junit.Test

/**
 * A JUnit 4 test that calls lint-tests itself, not a LintDetectorTest: GreenlightLintExport.lint()
 * in place of TestLintTask.lint(), and the rule that names the case and records its outcome.
 */
class Junit4StyleTest {
    @get:Rule
    val export = GreenlightLintExport.rule()

    @Test
    fun outlinedButtonIsReported() {
        GreenlightLintExport.lint()
            .files(
                kotlin(
                    "src/androidx/compose/material3/Outlined.kt",
                    """
                    package androidx.compose.material3

                    fun OutlinedButton(onClick: () -> Unit, content: () -> Unit) {}
                    """
                ).indented(),
                kotlin(
                    """
                    package test.pkg

                    import androidx.compose.material3.OutlinedButton

                    fun Screen() {
                        OutlinedButton(onClick = {}) {}
                    }
                    """
                ).indented()
            )
            .issues(DesignSystemDetector.COMPOSABLE)
            .run()
            .expect(
                """
                src/test/pkg/test.kt:6: Warning: Use DsOutlinedButton from the design system instead of Material's OutlinedButton [DesignSystemComposable]
                    OutlinedButton(onClick = {}) {}
                    ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
                0 errors, 1 warning
                """
            )
    }
}
