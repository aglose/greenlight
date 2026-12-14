package com.example.lint

import com.android.tools.lint.checks.infrastructure.ProjectDescription
import com.android.tools.lint.checks.infrastructure.TestFiles.java
import com.android.tools.lint.checks.infrastructure.TestFiles.kotlin
import com.android.tools.lint.checks.infrastructure.TestLintTask
import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Desugaring
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.JavaContext
import com.android.tools.lint.detector.api.Platform
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import com.android.tools.lint.detector.api.SourceCodeScanner
import com.intellij.psi.PsiMethod
import greenlight.lintexport.GreenlightLintDetectorTest
import greenlight.lintexport.GreenlightLintExport
import java.io.File
import java.util.EnumSet
import junit.framework.TestResult
import org.jetbrains.uast.UCallExpression
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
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

    private fun <T> exporting(dir: File, validateOptions: Boolean = false, body: () -> T): T {
        val before = System.getProperty(GreenlightLintExport.PROPERTY)
        val beforeValidate = System.getProperty(GreenlightLintExport.VALIDATE_OPTIONS_PROPERTY)
        System.setProperty(GreenlightLintExport.PROPERTY, dir.absolutePath)
        if (validateOptions) {
            System.setProperty(GreenlightLintExport.VALIDATE_OPTIONS_PROPERTY, "true")
        } else {
            System.clearProperty(GreenlightLintExport.VALIDATE_OPTIONS_PROPERTY)
        }
        try {
            return body()
        } finally {
            if (before == null) System.clearProperty(GreenlightLintExport.PROPERTY) else System.setProperty(GreenlightLintExport.PROPERTY, before)
            if (beforeValidate == null) System.clearProperty(GreenlightLintExport.VALIDATE_OPTIONS_PROPERTY) else System.setProperty(GreenlightLintExport.VALIDATE_OPTIONS_PROPERTY, beforeValidate)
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

    /** A test-only detector that reports the same issue twice at one call site (to exercise allowDuplicates). */
    class DuplicateReportingDetector : Detector(), SourceCodeScanner {
        override fun getApplicableMethodNames() = listOf("Button")

        override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {
            context.report(DUP_ISSUE, node, context.getLocation(node), "Duplicate report")
            context.report(DUP_ISSUE, node, context.getLocation(node), "Duplicate report")
        }

        companion object {
            @JvmField
            val DUP_ISSUE = Issue.create(
                "DuplicateDemoIssue",
                "Duplicate demo issue",
                "Reports twice at the same location.",
                Category.CORRECTNESS,
                5,
                Severity.WARNING,
                Implementation(DuplicateReportingDetector::class.java, Scope.JAVA_FILE_SCOPE)
            )
        }
    }

    @Test
    fun differentialValidationIdentifiesRemovableAllowMissingSdkWithoutDroppingFlagsSilently() {
        val positive = kotlin(
            """
            package test.pkg

            import androidx.compose.material3.Button
            import androidx.compose.material3.Text

            fun Screen() {
                Button(onClick = {}) { Text("ok") }
            }
            """
        ).indented()
        val clean = kotlin(
            """
            package test.pkg

            fun Button(onClick: () -> Unit, content: () -> Unit) {}

            fun Screen() {
                Button(onClick = {}) {}
            }
            """
        ).indented()
        val suppressed = kotlin(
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

        // Default mode (validateOptions = false): allowMissingSdk is never dropped silently and no validation fields are written.
        val defaultRoot = tmp.newFolder("export-default-sdk")
        exporting(defaultRoot, validateOptions = false) {
            GreenlightLintExport.begin("SdkMatrix", "positiveDefault")
            GreenlightLintExport.lint().files(material, positive).issues(DesignSystemDetector.COMPOSABLE).allowMissingSdk().run()
            GreenlightLintExport.end(true)
        }
        val mDefault = manifest(defaultRoot, "SdkMatrix/positiveDefault")
        assertTrue(mDefault, "\"status\": \"unsupported\"" in mDefault)
        assertTrue(mDefault, "lint-config: allowMissingSdk" in mDefault)
        assertFalse(mDefault, "\"removableOptions\"" in mDefault)

        // Opt-in validation mode (validateOptions = true) with a real SDK:
        // positive, clean, and suppressed cases all stay unsupported, but identify allowMissingSdk as removable.
        val validatedRoot = tmp.newFolder("export-validated-sdk")
        exporting(validatedRoot, validateOptions = true) {
            for ((name, src) in listOf("positive" to positive, "clean" to clean, "suppressed" to suppressed)) {
                GreenlightLintExport.begin("SdkMatrix", "${name}WithOpt")
                GreenlightLintExport.lint().files(material, src).issues(DesignSystemDetector.COMPOSABLE).allowMissingSdk().run()
                GreenlightLintExport.end(true)

                GreenlightLintExport.begin("SdkMatrix", "${name}WithoutOpt")
                GreenlightLintExport.lint().files(material, src).issues(DesignSystemDetector.COMPOSABLE).run()
                GreenlightLintExport.end(true)
            }
        }
        for ((name, expectedStatus) in listOf("positive" to "findings", "clean" to "clean", "suppressed" to "clean")) {
            val withOpt = manifest(validatedRoot, "SdkMatrix/${name}WithOpt")
            assertTrue(withOpt, "\"status\": \"unsupported\"" in withOpt)
            assertTrue(withOpt, "lint-config: allowMissingSdk" in withOpt)
            assertTrue(withOpt, "\"removableOptions\": [\"allowMissingSdk\"]" in withOpt)
            assertTrue(withOpt, "\"retainedOptions\": []" in withOpt)
            assertTrue(withOpt, "\"eligibleAfterOptionRemoval\": true" in withOpt)

            val withoutOpt = manifest(validatedRoot, "SdkMatrix/${name}WithoutOpt")
            assertTrue(withoutOpt, "\"status\": \"$expectedStatus\"" in withoutOpt)
            assertFalse(withoutOpt, "\"removableOptions\"" in withoutOpt)

            // Reference XML reports match exactly across IDs, locations, messages and severities.
            val xmlWith = File(validatedRoot, "SdkMatrix/${name}WithOpt/lint-results.xml").readText()
            val xmlWithout = File(validatedRoot, "SdkMatrix/${name}WithoutOpt/lint-results.xml").readText()
            assertNull(GreenlightLintExport.diffXmlReports(xmlWith, xmlWithout))
        }
    }

    @Test
    fun differentialValidationDistinguishesHarmlessAndRequiredCompilationErrorsAndDuplicates() {
        val root = tmp.newFolder("export-validated-opts")
        val unresolved = kotlin(
            """
            package test.pkg

            import androidx.compose.material3.Button

            fun broken(x: UnresolvedType = ) {}

            fun Screen() {
                Button(onClick = {}) {}
            }
            """
        ).indented()
        val buttonCall = kotlin(
            """
            package test.pkg

            import androidx.compose.material3.Button

            fun Screen() {
                Button(onClick = {}) {}
            }
            """
        ).indented()

        exporting(root, validateOptions = true) {
            // Valid code + allowCompilationErrors() -> removable
            GreenlightLintExport.begin("OptMatrix", "compilationErrorsValid")
            GreenlightLintExport.lint().files(plain).issues(DesignSystemDetector.COMPOSABLE).allowCompilationErrors().run().expectClean()
            GreenlightLintExport.end(true)

            // Unresolved reference + allowCompilationErrors() -> retained (rerun fails without it)
            GreenlightLintExport.begin("OptMatrix", "compilationErrorsUnresolved")
            GreenlightLintExport.lint().files(material, unresolved).issues(DesignSystemDetector.COMPOSABLE).allowCompilationErrors().run()
            GreenlightLintExport.end(true)

            // No duplicate findings + allowDuplicates() -> removable
            GreenlightLintExport.begin("OptMatrix", "allowDuplicatesHarmless")
            GreenlightLintExport.lint().files(plain).issues(DesignSystemDetector.COMPOSABLE).allowDuplicates().run().expectClean()
            GreenlightLintExport.end(true)

            // Genuine duplicate findings + allowDuplicates() -> retained (rerun fails or deduplicates)
            GreenlightLintExport.begin("OptMatrix", "allowDuplicatesNeeded")
            GreenlightLintExport.lint().files(material, buttonCall).issues(DuplicateReportingDetector.DUP_ISSUE).allowDuplicates().run()
            GreenlightLintExport.end(true)
        }

        val validCe = manifest(root, "OptMatrix/compilationErrorsValid")
        assertTrue(validCe, "\"status\": \"unsupported\"" in validCe)
        assertTrue(validCe, "\"removableOptions\": [\"allowCompilationErrors\"]" in validCe)
        assertTrue(validCe, "\"eligibleAfterOptionRemoval\": true" in validCe)

        val unresolvedCe = manifest(root, "OptMatrix/compilationErrorsUnresolved")
        assertTrue(unresolvedCe, "\"status\": \"unsupported\"" in unresolvedCe)
        assertTrue(unresolvedCe, "\"removableOptions\": []" in unresolvedCe)
        assertTrue(unresolvedCe, "\"retainedOptions\": [\"allowCompilationErrors:" in unresolvedCe)
        assertTrue(unresolvedCe, "\"eligibleAfterOptionRemoval\": false" in unresolvedCe)

        val dupHarmless = manifest(root, "OptMatrix/allowDuplicatesHarmless")
        assertTrue(dupHarmless, "\"status\": \"unsupported\"" in dupHarmless)
        assertTrue(dupHarmless, "\"removableOptions\": [\"allowDuplicates\"]" in dupHarmless)
        assertTrue(dupHarmless, "\"eligibleAfterOptionRemoval\": true" in dupHarmless)

        val dupNeeded = manifest(root, "OptMatrix/allowDuplicatesNeeded")
        assertTrue(dupNeeded, "\"status\": \"unsupported\"" in dupNeeded)
        assertTrue(dupNeeded, "\"removableOptions\": []" in dupNeeded)
        assertTrue(dupNeeded, "\"retainedOptions\": [\"allowDuplicates:" in dupNeeded)
        assertTrue(dupNeeded, "\"eligibleAfterOptionRemoval\": false" in dupNeeded)
    }

    @Test
    fun differentialValidationPreservesJavaAndMultiModuleOutOfRootBlockers() {
        val root = tmp.newFolder("export-validated-blockers")
        val appCallingMaterial = kotlin(
            """
            package test.pkg

            import androidx.compose.material3.Text

            fun Screen() {
                Text("ok")
            }
            """
        ).indented()

        exporting(root, validateOptions = true) {
            // Single-module reportFrom(app): removable
            val singleApp = ProjectDescription(plain).name("app")
            GreenlightLintExport.begin("BlockerMatrix", "reportFromSingle")
            GreenlightLintExport.lint().projects(singleApp).reportFrom(singleApp).issues(DesignSystemDetector.COMPOSABLE).run().expectClean()
            GreenlightLintExport.end(true)

            // Multi-module with out-of-root reportFrom(lib) while finding is in app:
            // removing reportFrom changes location from ../app/... to src/... -> retained, plus multi-module & path-outside-root!
            val lib = ProjectDescription(material).name("lib")
            val app = ProjectDescription(appCallingMaterial).name("app").dependsOn(lib)
            GreenlightLintExport.begin("BlockerMatrix", "multiModuleReportFromLib")
            GreenlightLintExport.lint().projects(lib, app).reportFrom(lib).issues(DesignSystemDetector.COMPOSABLE).run()
            GreenlightLintExport.end(true)

            // Multi-module with finding in app (default reportFrom = app): XML writes src/test/pkg/test.kt
            // relative to app, which is not a file under root=tree -> multi-module + path-outside-root!
            val libBase = ProjectDescription(material).name("lib")
            val appWithFinding = ProjectDescription(appCallingMaterial).name("app").dependsOn(libBase)
            GreenlightLintExport.begin("BlockerMatrix", "multiModuleOutOfRoot")
            GreenlightLintExport.lint().projects(libBase, appWithFinding).issues(DesignSystemDetector.COMPOSABLE).run()
            GreenlightLintExport.end(true)

            // Java stub + allowMissingSdk(): allowMissingSdk is removable, but java-source keeps eligibleAfterOptionRemoval=false!
            GreenlightLintExport.begin("BlockerMatrix", "javaStubWithAllowMissingSdk")
            GreenlightLintExport.lint().files(
                material,
                java(
                    """
                    package test.stub;

                    public class StubHelper {
                        public static void noop() {}
                    }
                    """
                ).indented(),
                appCallingMaterial
            ).issues(DesignSystemDetector.COMPOSABLE).allowMissingSdk().run()
            GreenlightLintExport.end(true)
        }

        val single = manifest(root, "BlockerMatrix/reportFromSingle")
        assertTrue(single, "\"status\": \"unsupported\"" in single)
        assertTrue(single, "\"removableOptions\": [\"reportFrom\"]" in single)
        assertTrue(single, "\"eligibleAfterOptionRemoval\": true" in single)

        val multiFromLib = manifest(root, "BlockerMatrix/multiModuleReportFromLib")
        assertTrue(multiFromLib, "\"status\": \"unsupported\"" in multiFromLib)
        assertTrue(multiFromLib, "multi-module:" in multiFromLib)
        assertTrue(multiFromLib, "\"retainedOptions\": [\"reportFrom: findings differed in location" in multiFromLib)
        assertTrue(multiFromLib, "\"eligibleAfterOptionRemoval\": false" in multiFromLib)

        val multiOut = manifest(root, "BlockerMatrix/multiModuleOutOfRoot")
        assertTrue(multiOut, "\"status\": \"unsupported\"" in multiOut)
        assertTrue(multiOut, "multi-module:" in multiOut)
        assertTrue(multiOut, "path-outside-root: src/test/pkg/test.kt" in multiOut)

        val javaStub = manifest(root, "BlockerMatrix/javaStubWithAllowMissingSdk")
        assertTrue(javaStub, "\"status\": \"unsupported\"" in javaStub)
        assertTrue(javaStub, "java-source:" in javaStub)
        assertTrue(javaStub, "lint-config: allowMissingSdk" in javaStub)
        assertTrue(javaStub, "\"removableOptions\": [\"allowMissingSdk\"]" in javaStub)
        assertTrue(javaStub, "\"eligibleAfterOptionRemoval\": false" in javaStub)
    }

    @Test
    fun diffXmlReportsChecksIdsLocationsMessagesSeveritiesAndMultiplicity() {
        val base = """
            <?xml version="1.0" encoding="UTF-8"?>
            <issues format="6" by="lint unittest">
                <issue id="IdA" severity="Warning" message="Msg A">
                    <location file="src/A.kt" line="3" column="5"/>
                </issue>
            </issues>
        """.trimIndent()

        assertNull(GreenlightLintExport.diffXmlReports(base, base))

        val diffId = base.replace("id=\"IdA\"", "id=\"IdB\"")
        assertTrue(GreenlightLintExport.diffXmlReports(base, diffId)!!.contains("id"))

        val diffLoc = base.replace("column=\"5\"", "column=\"9\"")
        assertTrue(GreenlightLintExport.diffXmlReports(base, diffLoc)!!.contains("location"))

        val diffFile = base.replace("src/A.kt", "../lib/src/A.kt")
        assertTrue(GreenlightLintExport.diffXmlReports(base, diffFile)!!.contains("location"))

        val diffMsg = base.replace("Msg A", "Msg B")
        assertTrue(GreenlightLintExport.diffXmlReports(base, diffMsg)!!.contains("message"))

        val diffSev = base.replace("severity=\"Warning\"", "severity=\"Error\"")
        assertTrue(GreenlightLintExport.diffXmlReports(base, diffSev)!!.contains("severity"))

        val dup = """
            <?xml version="1.0" encoding="UTF-8"?>
            <issues format="6" by="lint unittest">
                <issue id="IdA" severity="Warning" message="Msg A">
                    <location file="src/A.kt" line="3" column="5"/>
                </issue>
                <issue id="IdA" severity="Warning" message="Msg A">
                    <location file="src/A.kt" line="3" column="5"/>
                </issue>
            </issues>
        """.trimIndent()
        assertNotNull(GreenlightLintExport.diffXmlReports(base, dup))
        assertTrue(GreenlightLintExport.diffXmlReports(base, dup)!!.contains("count"))
    }
}
