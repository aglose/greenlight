package greenlight.lintexport;

import com.android.tools.lint.checks.infrastructure.LintDetectorTest;
import com.android.tools.lint.checks.infrastructure.TestLintTask;
import com.android.tools.lint.detector.api.Issue;

/**
 * A LintDetectorTest whose lint runs are exported for {@code greenlight parity --custom} when the
 * system property {@code greenlight.lintExport} is set (docs/CUSTOM-RULES.md, section 5,
 * "Exporting lint-tests cases"). Extend it in place of LintDetectorTest; nothing else of the
 * suite changes, and without the property the tests run as lint-tests' own.
 */
public abstract class GreenlightLintDetectorTest extends LintDetectorTest {
    /** As LintDetectorTest's own lint(), on a task that can export its run. */
    @Override
    protected TestLintTask lint() {
        TestLintTask task = new GreenlightLintExport.Task();
        task.testName(getClass().getSimpleName() + "_" + getName());
        task.issues(getIssues().toArray(new Issue[0]));
        return task;
    }

    /**
     * The whole of a JUnit 3 test: setUp, the test, tearDown. The outcome recorded is the test's
     * real one, so a tearDown that fails (or a setUp) makes it {@code failed}; wrapping
     * {@code runTest()} alone would call such a test passed.
     */
    @Override
    public void runBare() throws Throwable {
        GreenlightLintExport.begin(getClass().getName(), getName());
        boolean passed = false;
        try {
            super.runBare();
            passed = true;
        } finally {
            GreenlightLintExport.end(passed);
        }
    }
}
