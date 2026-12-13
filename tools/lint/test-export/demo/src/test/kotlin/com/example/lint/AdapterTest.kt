package com.example.lint

import com.android.tools.lint.checks.infrastructure.TestFiles.kotlin
import com.android.tools.lint.checks.infrastructure.TestLintTask
import com.android.tools.lint.detector.api.Desugaring
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.Platform
import greenlight.lintexport.GreenlightLintDetectorTest
import greenlight.lintexport.GreenlightLintExport
import java.io.File
import java.util.EnumSet
import junit.framework.TestResult
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * The adapter itself: what it records about a test's outcome, which of a task's settings make a
 * case unsupported, and that no two cases share a directory. These run in the demo's ordinary
 * `gradle test` (no export directory is needed: each test points the adapter at a temporary one).
 */
class AdapterTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun <T> exporting(dir: File, body: () -> T): T {
        val before = System.getProperty(GreenlightLintExport.PROPERTY)
        System.setProperty(GreenlightLintExport.PROPERTY, dir.absolutePath)
        try {
            return body()
        } finally {
            if (before == null) System.clearProperty(GreenlightLintExport.PROPERTY) else System.setProperty(GreenlightLintExport.PROPERTY, before)
        }
    }

    private val plain = kotlin(
        """
        package test.pkg

        fun Screen() {}
        """
    ).indented()

    private fun manifest(root: File, case: String): String = File(root, "$case/case.json").readText()

    /** One lint run of a test of that name, ended with `passed`. */
    private fun run(configure: (TestLintTask) -> TestLintTask, cls: String, method: String, passed: Boolean = true) {
        GreenlightLintExport.begin(cls, method)
        try {
            configure(GreenlightLintExport.lint().files(plain).issues(DesignSystemDetector.COMPOSABLE)).run().expectClean()
        } finally {
            GreenlightLintExport.end(passed)
        }
    }

    @Test
    fun aTearDownThatFailsMakesTheRecordedTestFailed() {
        val root = tmp.newFolder("export")
        val test = object : GreenlightLintDetectorTest() {
            override fun getDetector(): Detector = DesignSystemDetector()

            override fun getIssues(): List<Issue> = listOf(DesignSystemDetector.COMPOSABLE)

            override fun tearDown() {
                super.tearDown()
                throw IllegalStateException("tearDown failed")
            }

            fun testBodyPasses() {
                lint().files(plain).run().expectClean()
            }
        }
        test.name = "testBodyPasses"
        val result = TestResult()
        exporting(root) { test.run(result) }
        assertEquals("the tearDown error is the test's", 1, result.errorCount())
        val m = manifest(root, "${test.javaClass.name}/testBodyPasses")
        assertTrue(m, "\"test\": \"failed\"" in m)
    }

    @Test
    fun aPassingTestIsRecordedPassed() {
        val root = tmp.newFolder("export")
        val test = object : GreenlightLintDetectorTest() {
            override fun getDetector(): Detector = DesignSystemDetector()

            override fun getIssues(): List<Issue> = listOf(DesignSystemDetector.COMPOSABLE)

            fun testBodyPasses() {
                lint().files(plain).run().expectClean()
            }
        }
        test.name = "testBodyPasses"
        val result = TestResult()
        exporting(root) { test.run(result) }
        assertEquals(0, result.errorCount() + result.failureCount())
        val m = manifest(root, "${test.javaClass.name}/testBodyPasses")
        assertTrue(m, "\"test\": \"passed\"" in m && "\"status\": \"clean\"" in m)
    }

    @Test
    fun settingsThatChangeLintsResultsMakeTheCaseUnsupported() {
        val root = tmp.newFolder("export")
        val settings: List<Pair<String, (TestLintTask) -> TestLintTask>> = listOf(
            "allowCompilationErrors" to { t -> t.allowCompilationErrors() },
            "forceSymbolResolutionErrors" to { t -> t.apply { forceSymbolResolutionErrors = true } },
            "sdkHome" to { t -> t.sdkHome(tmp.newFolder("sdk")) },
            "requireCompileSdk" to { t -> t.requireCompileSdk() },
            "javaLanguageLevel" to { t -> t.javaLanguageLevel("11") },
            "kotlinLanguageLevel" to { t -> t.kotlinLanguageLevel("1.9") },
            "platforms" to { t -> t.platforms(EnumSet.of(Platform.JDK)) },
            "desugaring" to { t -> t.desugaring(Desugaring.NONE) },
            "allowDuplicates" to { t -> t.allowDuplicates() },
            "allowExceptions" to { t -> t.allowExceptions(true) },
            "allowMissingSdk" to { t -> t.allowMissingSdk() },
            "allowKotlinClassStubs" to { t -> t.allowKotlinClassStubs(true) },
            "ignoreUnknownGradleConstructs" to { t -> t.ignoreUnknownGradleConstructs() },
            "useTestProject" to { t -> t.useTestProjectImplementation(true) },
        )
        for ((field, configure) in settings) {
            // Not run: the setting alone must show.
            val changed = GreenlightLintExport.changedSettings(configure(GreenlightLintExport.Task()))
            assertTrue("$field: $changed", changed.any { field in it })
        }
        assertEquals("a task of lint-tests' defaults has none", emptyList<String>(), GreenlightLintExport.changedSettings(GreenlightLintExport.Task()))
        // And through a run: the case is unsupported with the reason, though its test passed.
        exporting(root) { run({ it.allowCompilationErrors() }, "C", "withSetting") }
        val m = manifest(root, "C/withSetting")
        assertTrue(m, "\"status\": \"unsupported\"" in m && "\"test\": \"passed\"" in m && "lint-config: allowCompilationErrors" in m)
        exporting(root) { run({ it }, "C", "plain") }
        assertTrue(manifest(root, "C/plain"), "\"status\": \"clean\"" in manifest(root, "C/plain"))
    }

    @Test
    fun testNamesThatSanitiseAlikeDoNotShareADirectory() {
        val root = tmp.newFolder("export")
        exporting(root) {
            run({ it }, "C", "test[a b]")
            run({ it }, "C", "test[a_b]")
            run({ it }, "C", "test[a:b]")
        }
        val dirs = File(root, "C").list()!!.sorted()
        assertEquals(dirs.toString(), 3, dirs.size)
        for (d in dirs) assertTrue(File(root, "C/$d/case.json").isFile)
        // Each manifest names its own case.
        assertEquals(3, dirs.map { manifest(root, "C/$it") }.toSet().size)
    }

    @Test
    fun aNameThatMeetsAnotherCasesDirectoryIsAnErrorNotAnOverwrite() {
        val root = tmp.newFolder("export")
        exporting(root) {
            // `foo` run twice is `foo` and `foo-2`; a test called `foo-2` wants `foo-2` too.
            GreenlightLintExport.begin("D", "foo")
            GreenlightLintExport.lint().files(plain).issues(DesignSystemDetector.COMPOSABLE).run().expectClean()
            GreenlightLintExport.lint().files(plain).issues(DesignSystemDetector.COMPOSABLE).run().expectClean()
            GreenlightLintExport.end(true)
            val first = manifest(root, "D/foo-2")
            try {
                run({ it }, "D", "foo-2")
                fail("the second case of the directory was exported")
            } catch (expected: IllegalStateException) {
                assertTrue(expected.message, "claimed by two cases" in expected.message!!)
            }
            assertEquals("the first case's manifest is untouched", first, manifest(root, "D/foo-2"))
            // Names that differ by case only: a case-insensitive file system folds them.
            run({ it }, "D", "testA")
            try {
                run({ it }, "D", "testa")
                fail("testa shares testA's directory on a case-insensitive file system")
            } catch (expected: IllegalStateException) {
                assertNotEquals(null, expected.message)
            }
            assertFalse(File(root, "D/testa").isDirectory && !File(root, "D/testA").isDirectory)
        }
    }
}
