package com.example.lint

import com.android.tools.lint.checks.infrastructure.TestFiles.image
import com.android.tools.lint.checks.infrastructure.TestFiles.jar
import com.android.tools.lint.checks.infrastructure.TestFiles.java
import com.android.tools.lint.checks.infrastructure.TestFiles.kotlin
import com.android.tools.lint.checks.infrastructure.TestFiles.xml
import com.android.tools.lint.checks.infrastructure.TestLintTask.lint
import com.android.tools.lint.checks.infrastructure.TestMode
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Issue
import greenlight.lintexport.GreenlightLintDetectorTest

/**
 * Cases the export keeps but does not compare: each uses something of lint-tests that greenlight
 * does not have. Every one is clean, so that if the export compared it, it would pass: it must be
 * reported as unsupported, with its reason, and never as a pass.
 */
class UnsupportedCasesTest : GreenlightLintDetectorTest() {
    override fun getDetector(): Detector = DesignSystemDetector()

    override fun getIssues(): List<Issue> = listOf(DesignSystemDetector.COMPOSABLE)

    private val plain = kotlin(
        """
        package test.pkg

        fun Screen() {}
        """
    ).indented()

    /** multi-module: two projects; the tree keeps both, under tree/app and tree/lib. */
    fun testTwoModules() {
        lint().projects(
            project(plain).name("app").dependsOn("lib"),
            project(
                kotlin(
                    """
                    package test.lib

                    fun Helper() {}
                    """
                ).indented()
            ).name("lib")
        ).run().expectClean()
    }

    /** binary: an image file. */
    fun testImageFile() {
        lint().files(plain, image("res/drawable/icon.png", 8, 8)).run().expectClean()
    }

    /** compiled: a library jar. */
    fun testJarLibrary() {
        lint().files(plain, jar("libs/empty.jar")).run().expectClean()
    }

    /** test-mode: a suite that does not run the default test mode. */
    fun testNoDefaultTestMode() {
        lint().files(plain).testModes(TestMode.PARTIAL).run().expectClean()
    }

    /** lint-config: a configuration of the test's own. */
    fun testOverrideConfig() {
        lint().files(plain).overrideConfig(
            xml("lint.xml", "<lint><issue id=\"DesignSystemComposable\" severity=\"error\"/></lint>")
        ).run().expectClean()
    }

    /** lint-config: a setting that changes what lint reports (compilation errors tolerated). */
    fun testAllowCompilationErrors() {
        lint().files(plain).allowCompilationErrors().run().expectClean()
    }

    /** lint-config: the language level lint analyses the Kotlin sources at. */
    fun testKotlinLanguageLevel() {
        lint().files(plain).kotlinLanguageLevel("1.9").run().expectClean()
    }

    /** lint-config: duplicate reports kept. */
    fun testAllowDuplicates() {
        lint().files(plain).allowDuplicates().run().expectClean()
    }

    /** lint-config: allowMissingSdk() on the positive Kotlin case (same code as DesignSystemDetectorTest.testMaterialButton). */
    fun testAllowMissingSdkPositive() {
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
        ).allowMissingSdk().run().expect(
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

    /** lint-config: allowMissingSdk() on the clean Kotlin case. */
    fun testAllowMissingSdkClean() {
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
        ).allowMissingSdk().run().expectClean()
    }

    /** lint-config: allowMissingSdk() on the suppressed Kotlin case. */
    fun testAllowMissingSdkSuppressed() {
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
        ).allowMissingSdk().run().expectClean()
    }

    /** lint-config: allowCompilationErrors() with a genuine compilation error and unresolved reference. */
    fun testAllowCompilationErrorsUnresolved() {
        lint().files(
            material,
            kotlin(
                """
                package test.pkg

                import androidx.compose.material3.Button

                fun broken(x: UnresolvedType = ) {}

                fun Screen() {
                    Button(onClick = {}) {}
                }
                """
            ).indented()
        ).allowCompilationErrors().run().expect(
            """
            src/test/pkg/test.kt:8: Warning: Use DsButton from the design system instead of Material's Button [DesignSystemComposable]
                Button(onClick = {}) {}
                ~~~~~~~~~~~~~~~~~~~~~~~
            0 errors, 1 warning
            """
        )
    }

    /** lint-config: reportFrom() set on a single-module project. */
    fun testReportFromSingleModule() {
        val app = project(plain).name("app")
        lint().projects(app).reportFrom(app).run().expectClean()
    }

    /** java-source + lint-config: a Java stub alongside Kotlin and allowMissingSdk(). */
    fun testJavaStubWithAllowMissingSdk() {
        lint().files(
            material,
            java(
                """
                package test.stub;

                public class StubHelper {
                    public static void noop() {}
                }
                """
            ).indented(),
            kotlin(
                """
                package test.pkg

                import androidx.compose.material3.Text
                import test.stub.StubHelper

                fun Screen() {
                    StubHelper.noop()
                    Text("ok")
                }
                """
            ).indented()
        ).allowMissingSdk().run().expect(
            """
            src/test/pkg/test.kt:8: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                Text("ok")
                ~~~~~~~~~~
            0 errors, 1 warning
            """
        )
    }

    /** multi-module + path-outside-root: finding in app with default multi-module report path outside root=tree. */
    fun testMultiModuleOutOfRootReport() {
        val lib = project(material).name("lib")
        val app = project(
            kotlin(
                """
                package test.pkg

                import androidx.compose.material3.Text

                fun Screen() {
                    Text("ok")
                }
                """
            ).indented()
        ).name("app").dependsOn(lib)
        lint().projects(lib, app).run().expect(
            """
            src/test/pkg/test.kt:6: Warning: Use DsText from the design system instead of Material's Text [DesignSystemComposable]
                Text("ok")
                ~~~~~~~~~~
            0 errors, 1 warning
            """
        )
    }
}
