package com.example.lint

import com.android.tools.lint.checks.infrastructure.TestFiles.java
import com.android.tools.lint.checks.infrastructure.TestFiles.kotlin
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Issue
import greenlight.lintexport.GreenlightLintDetectorTest

/**
 * An ordinary LintDetectorTest suite. The one change for the export: it extends
 * GreenlightLintDetectorTest instead of LintDetectorTest.
 */
class DesignSystemDetectorTest : GreenlightLintDetectorTest() {
    override fun getDetector(): Detector = DesignSystemDetector()

    override fun getIssues(): List<Issue> = listOf(DesignSystemDetector.COMPOSABLE, DesignSystemDetector.DIALOG)

    private val material = kotlin(
        "src/androidx/compose/material3/Material.kt",
        """
        package androidx.compose.material3

        fun Button(onClick: () -> Unit, content: () -> Unit) {}
        fun Text(text: String) {}
        """
    ).indented()

    fun testMaterialButton() {
        lint().files(
            material,
            kotlin(
                """
                package test.pkg

                import androidx.compose.material3.Button
                import androidx.compose.material3.Text

                fun Screen() {
                    Button(onClick = {}) { Text("ok") }
                }
                """
            ).indented()
        ).run().expect(
            """
            src/test/pkg/test.kt:7: Warning: Use DsButton from the design system instead of Material's Button [DesignSystemComposable]
                Button(onClick = {}) { Text("ok") }
                ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
            src/test/pkg/test.kt:7: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                Button(onClick = {}) { Text("ok") }
                                       ~~~~~~~~~~
            0 errors, 2 warnings
            """
        )
    }

    fun testDesignSystemTextIsClean() {
        lint().files(
            material,
            kotlin(
                """
                package test.pkg

                fun Text(text: String) {}

                fun Screen() {
                    Text("ok")
                }
                """
            ).indented()
        ).run().expectClean()
    }

    fun testJavaCaller() {
        lint().files(
            material,
            java(
                """
                package test.pkg;

                import static androidx.compose.material3.MaterialKt.Text;

                class Screen {
                    void show() { Text("ok"); }
                }
                """
            ).indented()
        ).run().expect(
            """
            src/test/pkg/Screen.java:6: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                void show() { Text("ok"); }
                              ~~~~~~~~~~
            0 errors, 1 warning
            """
        )
    }
}
