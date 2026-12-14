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
     * Member calls on classes of Material's package declared in the sources: on a constructor
     * call, an object, a typed local, an inferred one, a property and a companion. Their
     * containing class is in `androidx.compose.material3`, so the detector reports them.
     */
    fun testMaterialMemberCalls() {
        lint().files(
            material,
            kotlin(
                "src/androidx/compose/material3/Toolbox.kt",
                """
                package androidx.compose.material3

                class Toolbox {
                    fun Text(text: String) {}

                    companion object {
                        fun Button(label: String) {}
                    }
                }

                object Kit {
                    fun Button(label: String) {}
                }
                """
            ).indented(),
            kotlin(
                """
                package test.pkg

                import androidx.compose.material3.Kit
                import androidx.compose.material3.Toolbox

                class Holder(val toolbox: Toolbox)

                fun Screen(holder: Holder) {
                    Toolbox().Text("x")
                    Kit.Button("x")
                    val toolbox: Toolbox = Toolbox()
                    toolbox.Text("x")
                    val inferred = Toolbox()
                    inferred.Text("x")
                    holder.toolbox.Text("x")
                    Toolbox.Button("x")
                }
                """
            ).indented()
        ).run().expect(
            """
            src/test/pkg/Holder.kt:9: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                Toolbox().Text("x")
                ~~~~~~~~~~~~~~~~~~~
            src/test/pkg/Holder.kt:10: Warning: Use DsButton from the design system instead of Material's Button [DesignSystemComposable]
                Kit.Button("x")
                ~~~~~~~~~~~~~~~
            src/test/pkg/Holder.kt:12: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                toolbox.Text("x")
                ~~~~~~~~~~~~~~~~~
            src/test/pkg/Holder.kt:14: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                inferred.Text("x")
                ~~~~~~~~~~~~~~~~~~
            src/test/pkg/Holder.kt:15: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                holder.toolbox.Text("x")
                ~~~~~~~~~~~~~~~~~~~~~~~~
            src/test/pkg/Holder.kt:16: Warning: Use DsButton from the design system instead of Material's Button [DesignSystemComposable]
                Toolbox.Button("x")
                ~~~~~~~~~~~~~~~~~~~
            0 errors, 6 warnings
            """
        )
    }

    /**
     * Same names as Material's, a different class: a member `Button`, a member `Text` of a class
     * of `test.pkg`. Clean in lint; a port that does not check the method's class (the broken
     * one) reports `toolkit.Button(…)`.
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
