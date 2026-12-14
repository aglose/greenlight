package com.example.lint

import com.android.tools.lint.checks.infrastructure.TestFiles.image
import com.android.tools.lint.checks.infrastructure.TestFiles.jar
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
}
