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

    /** A call the suppression silences: not in lint's report, and not in the port's. */
    fun testSuppressLint() {
        lint().files(
            material,
            kotlin(
                """
                package test.pkg

                import android.annotation.SuppressLint
                import androidx.compose.material3.Button
                import androidx.compose.material3.Text

                @SuppressLint("DesignSystemComposable")
                fun Screen() {
                    Button(onClick = {}) { Text("ok") }
                }
                """
            ).indented()
        ).run().expectClean()
    }

    /** The unsuppressed twin of testSuppressLint (another id suppressed): the findings it hides. */
    fun testSuppressLintTwinReports() {
        lint().files(
            material,
            kotlin(
                """
                package test.pkg

                import android.annotation.SuppressLint
                import androidx.compose.material3.Button
                import androidx.compose.material3.Text

                @SuppressLint("DesignSystemDialog")
                fun Screen() {
                    Button(onClick = {}) { Text("ok") }
                }
                """
            ).indented()
        ).run().expect(
            """
            src/test/pkg/test.kt:9: Warning: Use DsButton from the design system instead of Material's Button [DesignSystemComposable]
                Button(onClick = {}) { Text("ok") }
                ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
            src/test/pkg/test.kt:9: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                Button(onClick = {}) { Text("ok") }
                                       ~~~~~~~~~~
            0 errors, 2 warnings
            """
        )
    }

    /** The design system's own `Button`, called with Material's name and arguments: not Material's. */
    fun testDesignSystemButtonIsClean() {
        lint().files(
            material,
            kotlin(
                """
                package test.pkg

                fun Button(onClick: () -> Unit, content: () -> Unit) {}

                fun Screen() {
                    Button(onClick = {}) {}
                }
                """
            ).indented()
        ).run().expectClean()
    }

    /**
     * Same names as Material's, a different class: a member `Button`, a member `Text`.
     *
     * Not a case that tells a right port from a wrong one: greenlight's resolver does not resolve a
     * member call on a class declared in the sources, so no port's `visit_method_call` is ever
     * called for these (docs/KNOWN-GAPS.md, "Ported detectors"), and the case passes for every
     * port. The cases that do are the two top-level ones above, a design system's own `Button`
     * and `Text` (functions of another package).
     */
    fun testSameNamedMemberMethodsAreClean() {
        lint().files(
            material,
            kotlin(
                """
                package test.pkg

                class Toolkit {
                    fun Button(label: String) {}
                    fun Text(text: String) {}
                }

                fun Screen(toolkit: Toolkit) {
                    toolkit.Button("go")
                    toolkit.Text("ok")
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
