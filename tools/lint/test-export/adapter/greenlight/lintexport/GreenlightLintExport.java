package greenlight.lintexport;

import com.android.tools.lint.checks.infrastructure.ProjectDescription;
import com.android.tools.lint.checks.infrastructure.TestFile;
import com.android.tools.lint.checks.infrastructure.TestLintClient;
import com.android.tools.lint.checks.infrastructure.TestLintResult;
import com.android.tools.lint.checks.infrastructure.TestLintTask;
import com.android.tools.lint.checks.infrastructure.TestMode;
import com.android.tools.lint.checks.infrastructure.TestResultChecker;
import com.android.tools.lint.checks.infrastructure.MultiRun;
import com.android.tools.lint.client.api.LintListener;
import com.android.tools.lint.detector.api.Issue;
import com.android.tools.lint.detector.api.Scope;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.Array;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.junit.rules.TestRule;
import org.junit.rules.TestWatcher;
import org.junit.runner.Description;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.NodeList;

/**
 * Exports the cases of a lint-tests ({@code LintDetectorTest}) suite for {@code greenlight parity
 * --custom}: each run of a test's lint task becomes a directory holding the input tree lint
 * analysed, lint's own XML report of what the detector found there, and a manifest
 * ({@code case.json}). The format and the workflow are docs/CUSTOM-RULES.md, section 5,
 * "Exporting lint-tests cases".
 *
 * <p>Off unless the system property {@code greenlight.lintExport} names the export directory:
 * without it the task below is lint-tests' own and the tests run exactly as before.
 *
 * <p>The findings are those of the test run itself, rendered by lint's XmlReporter from the
 * default test mode's incidents (what {@code expect(...)} compares); nothing is read from the
 * test's expected text. A case is counted as a pass by nothing unless its test passed.
 */
public final class GreenlightLintExport {
    /** The system property naming the export directory. */
    public static final String PROPERTY = "greenlight.lintExport";

    /**
     * Opt-in differential validation of lint-tests task options ({@code true} or {@code 1}).
     * Off by default: flags are never dropped silently, and unsupported cases stay unsupported.
     */
    public static final String VALIDATE_OPTIONS_PROPERTY = "greenlight.lintExport.validateOptions";

    /** The version of the export format, {@code "format"} in every manifest. */
    public static final int FORMAT = 1;

    private GreenlightLintExport() {}

    /** The export directory, or null when the export is off. */
    public static File exportRoot() {
        String dir = System.getProperty(PROPERTY);
        return dir == null || dir.isEmpty() ? null : new File(dir).getAbsoluteFile();
    }

    /** Whether opt-in differential option validation is enabled. */
    public static boolean validateOptionsEnabled() {
        String v = System.getProperty(VALIDATE_OPTIONS_PROPERTY);
        return v != null && (v.equalsIgnoreCase("true") || v.equals("1"));
    }

    /** A lint task that exports its run: in place of {@code TestLintTask.lint()}. */
    public static TestLintTask lint() {
        return new Task();
    }

    /**
     * For JUnit 4 tests that call {@link #lint()} directly: {@code @get:Rule val export =
     * GreenlightLintExport.rule()}. It names each case after its test and records whether the
     * test passed. ({@link GreenlightLintDetectorTest} does the same for a LintDetectorTest.)
     */
    public static TestRule rule() {
        return new TestWatcher() {
            @Override
            protected void starting(Description d) {
                begin(d.getClassName(), d.getMethodName());
            }

            @Override
            protected void succeeded(Description d) {
                end(true);
            }

            @Override
            protected void failed(Throwable e, Description d) {
                end(false);
            }

            @Override
            protected void skipped(org.junit.AssumptionViolatedException e, Description d) {
                end(false);
            }
        };
    }

    // ---- The test being run, and the cases it exported -----------------------------------------

    private static final class Current {
        final String className;
        final String method;
        int runs;
        final List<Case> cases = new ArrayList<>();

        Current(String className, String method) {
            this.className = className;
            this.method = method;
        }
    }

    private static final ThreadLocal<Current> CURRENT = new ThreadLocal<>();

    /** A test starts: its lint runs become cases named after it. */
    public static void begin(String className, String method) {
        CURRENT.set(new Current(className, method));
    }

    /** The test ended: its cases record whether it passed. */
    public static void end(boolean passed) {
        Current c = CURRENT.get();
        CURRENT.remove();
        if (c == null) {
            return;
        }
        for (Case k : c.cases) {
            k.test = passed ? "passed" : "failed";
            k.writeManifest();
        }
    }

    // ---- The task ------------------------------------------------------------------------------

    /**
     * lint-tests' own task, which also notes what of its configuration the export cannot carry
     * and, when the export is on, captures each run. Every DSL method behaves as lint-tests' own.
     */
    public static class Task extends TestLintTask {
        private final TreeSet<String> reasons = new TreeSet<>();
        private boolean defaultModeRuns = true;

        @Override
        public TestLintTask files(TestFile... files) {
            note(files);
            return super.files(files);
        }

        @Override
        public TestLintTask projects(ProjectDescription... projects) {
            for (ProjectDescription p : projects) {
                note(p.getFiles());
            }
            return super.projects(projects);
        }

        private void note(TestFile[] files) {
            for (TestFile f : files) {
                String kind = f.getClass().getSimpleName();
                if (kind.contains("Bytecode") || kind.contains("Compiled") || kind.contains("Klib") || kind.contains("Jar") || kind.equals("MavenLibrary")) {
                    reasons.add("compiled: " + f.getTargetPath() + " (" + kind + ")");
                } else if (kind.contains("Stub")) {
                    reasons.add("generated-stub: " + f.getTargetPath() + " (" + kind + ")");
                } else if (kind.equals("BinaryTestFile") || kind.equals("ImageTestFile")) {
                    reasons.add("binary: " + f.getTargetPath());
                } else if (kind.equals("GradleTestFile")) {
                    reasons.add("gradle-model: " + f.getTargetPath() + " (lint-tests mocks a Gradle model from it)");
                }
            }
        }

        @Override
        public TestLintTask testModes(TestMode... modes) {
            defaultModeRuns = Arrays.asList(modes).contains(TestMode.DEFAULT);
            return super.testModes(modes);
        }

        @Override
        public TestLintTask testModes(Collection<TestMode> modes) {
            defaultModeRuns = modes.contains(TestMode.DEFAULT);
            return super.testModes(modes);
        }

        @Override
        public TestLintTask skipTestModes(TestMode... modes) {
            if (Arrays.asList(modes).contains(TestMode.DEFAULT)) {
                defaultModeRuns = false;
            }
            return super.skipTestModes(modes);
        }

        @Override
        public TestLintTask incremental(String currentFileName) {
            reasons.add("incremental: lint analysed " + currentFileName + " alone");
            return super.incremental(currentFileName);
        }

        @Override
        public TestLintTask incremental() {
            reasons.add("incremental: lint analysed one file alone");
            return super.incremental();
        }

        @Override
        public TestLintTask isolated(String currentFileName) {
            reasons.add("incremental: lint analysed " + currentFileName + " alone");
            return super.isolated(currentFileName);
        }

        @Override
        public TestLintTask isolated() {
            reasons.add("incremental: lint analysed one file alone");
            return super.isolated();
        }

        @Override
        public TestLintTask baseline(TestFile baseline) {
            reasons.add("lint-config: baseline()");
            return super.baseline(baseline);
        }

        @Override
        public TestLintTask overrideConfig(TestFile overrideConfig) {
            reasons.add("lint-config: overrideConfig()");
            return super.overrideConfig(overrideConfig);
        }

        @Override
        public TestLintTask configureOption(String key, String value) {
            reasons.add("lint-config: configureOption(" + key + ")");
            return super.configureOption(key, value);
        }

        @Override
        public TestLintTask configureOptions(OptionSetter setter) {
            reasons.add("lint-config: configureOptions()");
            return super.configureOptions(setter);
        }

        @Override
        public TestLintTask customScope(EnumSet<Scope> customScope) {
            if (customScope != null) {
                reasons.add("lint-config: customScope()");
            }
            return super.customScope(customScope);
        }

        @Override
        public TestLintTask configureDriver(LintDriverConfigurator configurator) {
            reasons.add("lint-config: configureDriver()");
            return super.configureDriver(configurator);
        }

        @Override
        public TestLintTask variant(String variantName) {
            reasons.add("lint-config: variant(" + variantName + ")");
            return super.variant(variantName);
        }

        @Override
        public TestLintTask vital(boolean vital) {
            if (vital) {
                reasons.add("lint-config: vital(true)");
            }
            return super.vital(vital);
        }

        @Override
        public TestLintTask clientFactory(ClientFactory factory) {
            if (factory != null) {
                reasons.add("custom-client: clientFactory()");
            }
            return super.clientFactory(factory);
        }

        @Override
        @SuppressWarnings("deprecation")
        public TestLintTask client(TestLintClient client) {
            reasons.add("custom-client: client()");
            return super.client(client);
        }

        @Override
        public MultiRun multi() {
            // MultiRun runs copies of this task that are lint-tests' own: none of them is
            // captured. Say so rather than leave the case out without a word.
            if (exportRoot() != null) {
                Case k = Case.next(this);
                k.reasons.add("multi-run: multi() runs copies of the task the export cannot see");
                k.status = "unsupported";
                k.write(null);
            }
            return super.multi();
        }

        @Override
        public TestLintResult run() {
            File root = exportRoot();
            if (root == null) {
                return super.run();
            }
            Case k = Case.next(this);
            Capture capture = new Capture(k.dir.toPath().resolve("tree"));
            // Before the run: lint-tests sets some of these fields itself while it runs.
            List<ChangedSetting> changed = changedSettingDetails(this);
            for (ChangedSetting cs : changed) {
                reasons.add(cs.reason);
            }
            Map<String, Object> snapshot = (validateOptionsEnabled() && !changed.isEmpty() && defaultModeRuns)
                    ? snapshotTask(this)
                    : null;
            listener(capture);
            TestLintResult result = super.run();
            try {
                k.reasons.addAll(reasons);
                if (!defaultModeRuns) {
                    k.reasons.add("test-mode: TestMode.DEFAULT does not run; its results are the ones exported");
                }
                export(k, capture, result, changed, snapshot);
            } catch (Throwable t) {
                k.reasons.add("export-error: " + t);
                k.status = "unsupported";
                k.write(null);
            }
            return result;
        }

        private void export(
                Case k,
                Capture capture,
                TestLintResult result,
                List<ChangedSetting> changed,
                Map<String, Object> snapshot) throws IOException {
            for (Issue issue : getCheckedIssues()) {
                k.issues.add(issue.getId());
            }
            if (capture.error != null) {
                k.reasons.add("export-error: copying the tree: " + capture.error);
            }
            if (capture.modules.isEmpty()) {
                k.reasons.add("no-capture: lint did not run in the default test mode");
            }
            // lint's own XML report of the default test mode's incidents: the same incidents
            // expect(...) compares, rendered by lint's XmlReporter. A run that
            // threw (and does not allowExceptions) rethrows here; the case is then unsupported.
            String[] xml = new String[1];
            try {
                result.checkXmlReport(new TestResultChecker[] {s -> xml[0] = s}, s -> s);
            } catch (Throwable t) {
                k.reasons.add("lint-error: " + firstLine(t));
            }
            // The files lint analysed: one directory per module under tree/.
            for (String module : capture.modules) {
                k.modules.add(module);
            }
            Path tree = k.dir.toPath().resolve("tree");
            if (Files.isDirectory(tree)) {
                Files.walkFileTree(tree, new SimpleFileVisitor<Path>() {
                    @Override
                    public FileVisitResult visitFile(Path file, BasicFileAttributes attrs) {
                        String rel = tree.relativize(file).toString().replace('\\', '/');
                        k.files.add(rel);
                        String why = unsupportedFile(rel);
                        if (why != null) {
                            k.reasons.add(why);
                        }
                        return FileVisitResult.CONTINUE;
                    }
                });
            }
            if (k.modules.size() > 1) {
                k.reasons.add("multi-module: " + String.join(", ", k.modules) + " (kept under tree/; greenlight's lint command-line layout is one module)");
            }
            k.root = k.modules.size() == 1 ? "tree/" + k.modules.get(0) : "tree";
            String report = null;
            if (xml[0] != null) {
                report = checkPaths(xml[0], k);
                Matcher m = ISSUE_ID.matcher(report);
                while (m.find()) {
                    k.findings.merge(m.group(1), 1, Integer::sum);
                }
            }
            if (snapshot != null && report != null && capture.error == null) {
                validateChangedOptions(k, changed, snapshot, report);
            }
            if (!k.reasons.isEmpty()) {
                k.status = "unsupported";
            } else if (report == null) {
                k.status = "unsupported";
                k.reasons.add("lint-error: no report");
            } else {
                k.status = k.findings.isEmpty() ? "clean" : "findings";
            }
            k.write(report);
        }

        /**
         * Checks that each path of the report names a file of the case's root. lint-tests writes
         * them relative to the project the report is from (its {@code reportFrom}): with one
         * module, that is {@code tree/<module>}, the root greenlight runs on, and they are kept
         * as they are. Another module's file is {@code ../<module>/…}.
         */
        private static String checkPaths(String report, Case k) {
            Path root = k.dir.toPath().resolve(k.root).normalize();
            Matcher m = FILE_ATTR.matcher(report);
            while (m.find()) {
                String path = m.group(2);
                Path resolved = root.resolve(path).normalize();
                if (path.isEmpty()
                        || path.startsWith("/")
                        || path.startsWith("\\")
                        || path.startsWith("../")
                        || path.contains("/../")
                        || path.equals("..")
                        || path.contains(":")
                        || !resolved.startsWith(root)
                        || !Files.isRegularFile(resolved)) {
                    k.reasons.add("path-outside-root: " + path);
                }
            }
            return report;
        }
    }

    /**
     * Fields of {@link TestLintTask} that do not change what lint reports, or that the task's
     * own overrides above already note: the files and issues under test, the assertions on the
     * output, how the output is written, lint-tests' own bookkeeping.
     */
    private static final java.util.Set<String> NEUTRAL_SETTINGS = new TreeSet<>(Arrays.asList(
            "projectMocks", "dirToProjectDescription", "runner", "checkedIssues", "projects",
            "issues", "issueIds", "detector", "listeners", "messageChecker", "projectInspector",
            "tempDir", "baselineFile", "overrideConfigFile", "testName", "testModesIdenticalOutput",
            "stripRoot", "allowAbsolutePathsInMessages", "allowNonAlphabeticalFixOrder",
            "verifyFixedFileSyntax", "showSecondaryLintContent", "textFormat",
            // handled by the overrides of Task, which say more
            "testModes", "ignoredTestModes", "incrementalFileName", "baseline", "overrideConfig",
            "configuredOptions", "optionSetter", "customScope", "driverConfigurator", "variantName",
            "vital", "clientFactory"));

    private static final class ChangedSetting {
        final String field;
        final String reason;

        ChangedSetting(String field, String reason) {
            this.field = field;
            this.reason = reason;
        }
    }

    /**
     * What of the task's configuration differs from a fresh {@link TestLintTask}, apart from
     * {@link #NEUTRAL_SETTINGS}, as {@code lint-config} reasons. Every setting that is not known
     * to leave lint's findings alone counts, so a setting a later lint-tests adds is caught, not
     * skipped: {@code allowCompilationErrors()}, {@code forceSymbolResolutionErrors()}, {@code
     * sdkHome(…)}, {@code requireCompileSdk()}, {@code javaLanguageLevel(…)}, {@code
     * kotlinLanguageLevel(…)}, {@code platforms(…)}, {@code desugaring(…)}, {@code customRules(…)},
     * {@code allowExceptions(…)}, {@code allowDuplicates()}, … (public fields, which no override
     * can see, included). The fields are read by reflection; when that fails the case is
     * {@code unsupported} ({@code export-error}), never exported as comparable.
     */
    public static List<String> changedSettings(TestLintTask task) {
        List<String> out = new ArrayList<>();
        for (ChangedSetting cs : changedSettingDetails(task)) {
            out.add(cs.reason);
        }
        return out;
    }

    private static List<ChangedSetting> changedSettingDetails(TestLintTask task) {
        List<ChangedSetting> out = new ArrayList<>();
        try {
            TestLintTask fresh = new TestLintTask();
            for (Field f : TestLintTask.class.getDeclaredFields()) {
                if (Modifier.isStatic(f.getModifiers()) || f.isSynthetic() || NEUTRAL_SETTINGS.contains(f.getName())) {
                    continue;
                }
                f.setAccessible(true);
                if (!sameSetting(f.get(task), f.get(fresh))) {
                    out.add(new ChangedSetting(
                            f.getName(),
                            "lint-config: " + f.getName() + " is set (lint-tests' default differs)"));
                }
            }
        } catch (Throwable t) {
            out.add(new ChangedSetting(
                    null,
                    "export-error: the task's settings could not be compared: " + firstLine(t)));
        }
        return out;
    }

    /** Ephemeral fields populated during {@link TestLintTask#run()} that must not be copied to a reference rerun. */
    private static final Set<String> RUNTIME_TASK_FIELDS = new TreeSet<>(Arrays.asList(
            "listeners", "runner", "tempDir", "projectMocks", "dirToProjectDescription", "checkedIssues"));

    /** Snapshots the task's pre-run configuration for opt-in differential option validation. */
    private static Map<String, Object> snapshotTask(TestLintTask task) {
        Map<String, Object> snap = new LinkedHashMap<>();
        try {
            for (Field f : TestLintTask.class.getDeclaredFields()) {
                if (Modifier.isStatic(f.getModifiers())
                        || f.isSynthetic()
                        || RUNTIME_TASK_FIELDS.contains(f.getName())) {
                    continue;
                }
                f.setAccessible(true);
                snap.put(f.getName(), shallowCopy(f.get(task)));
            }
        } catch (Throwable t) {
            return null;
        }
        return snap;
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static void copyFieldValue(Field f, Object target, Object value) throws IllegalAccessException {
        if (Modifier.isFinal(f.getModifiers())) {
            Object existing = f.get(target);
            if (existing instanceof Collection && value instanceof Collection) {
                ((Collection) existing).clear();
                ((Collection) existing).addAll((Collection) value);
                return;
            }
            if (existing instanceof Map && value instanceof Map) {
                ((Map) existing).clear();
                ((Map) existing).putAll((Map) value);
                return;
            }
        }
        f.set(target, shallowCopy(value));
    }

    private static Object shallowCopy(Object value) {
        if (value == null) {
            return null;
        }
        Class<?> cls = value.getClass();
        if (cls.isArray()) {
            int len = Array.getLength(value);
            Object copy = Array.newInstance(cls.getComponentType(), len);
            System.arraycopy(value, 0, copy, 0, len);
            return copy;
        }
        if (value instanceof List<?>) {
            return new ArrayList<>((List<?>) value);
        }
        if (value instanceof EnumSet<?>) {
            return ((EnumSet<?>) value).clone();
        }
        if (value instanceof Set<?>) {
            return new LinkedHashSet<>((Set<?>) value);
        }
        if (value instanceof Map<?, ?>) {
            return new LinkedHashMap<>((Map<?, ?>) value);
        }
        return value;
    }

    /**
     * Opt-in differential validation: for each changed setting on the task, reruns a plain
     * {@link TestLintTask} in {@link TestMode#DEFAULT} with that setting reset to lint-tests'
     * default and compares the XML findings (issue IDs, locations, messages and severities).
     * Never mutates {@code k.reasons} or {@code k.status}: unsupported cases stay unsupported.
     */
    private static void validateChangedOptions(
            Case k,
            List<ChangedSetting> changed,
            Map<String, Object> snapshot,
            String originalXml) {
        k.optionValidationRan = true;
        List<String> individuallyRemovable = new ArrayList<>();
        Map<String, String> fieldToReason = new LinkedHashMap<>();
        for (ChangedSetting cs : changed) {
            if (cs.field == null) {
                continue;
            }
            fieldToReason.put(cs.field, cs.reason);
            String verdict = probeWithoutOptions(snapshot, Collections.singletonList(cs.field), originalXml);
            if (verdict == null) {
                individuallyRemovable.add(cs.field);
            } else {
                k.retainedOptions.add(cs.field + ": " + verdict);
            }
        }
        if (individuallyRemovable.size() == 1) {
            k.removableOptions.addAll(individuallyRemovable);
        } else if (individuallyRemovable.size() > 1) {
            String combined = probeWithoutOptions(snapshot, individuallyRemovable, originalXml);
            if (combined == null) {
                k.removableOptions.addAll(individuallyRemovable);
            } else {
                for (String field : individuallyRemovable) {
                    k.retainedOptions.add(field + ": combined removal failed (" + combined + ")");
                }
            }
        }
        Set<String> removableReasons = new HashSet<>();
        for (String field : k.removableOptions) {
            String r = fieldToReason.get(field);
            if (r != null) {
                removableReasons.add(r);
            }
        }
        k.eligibleAfterOptionRemoval = !k.removableOptions.isEmpty()
                && k.retainedOptions.isEmpty()
                && !k.reasons.isEmpty()
                && removableReasons.containsAll(k.reasons);
    }

    /**
     * Runs a fresh {@link TestLintTask} from {@code snapshot} with {@code resetFields} reset to
     * lint-tests' defaults. Returns {@code null} when the rerun succeeds and its XML findings
     * match {@code originalXml} on issue IDs, locations, messages and severities; otherwise
     * returns a human-readable reason why the option(s) cannot be removed.
     */
    private static String probeWithoutOptions(
            Map<String, Object> snapshot,
            List<String> resetFields,
            String originalXml) {
        try {
            TestLintTask fresh = new TestLintTask();
            TestLintTask probe = new TestLintTask();
            for (Map.Entry<String, Object> entry : snapshot.entrySet()) {
                Field f = TestLintTask.class.getDeclaredField(entry.getKey());
                f.setAccessible(true);
                copyFieldValue(f, probe, entry.getValue());
            }
            for (String fieldName : resetFields) {
                Field f = TestLintTask.class.getDeclaredField(fieldName);
                f.setAccessible(true);
                copyFieldValue(f, probe, f.get(fresh));
            }
            // Clear ignoredTestModes so TestMode.DEFAULT always runs in the probe.
            try {
                Field ignored = TestLintTask.class.getDeclaredField("ignoredTestModes");
                ignored.setAccessible(true);
                copyFieldValue(ignored, probe, ignored.get(fresh));
            } catch (NoSuchFieldException ignored) {
                // lint-tests version without ignoredTestModes
            }
            probe.testModes(TestMode.DEFAULT);
            TestLintResult probeResult = probe.run();
            String[] probeXml = new String[1];
            probeResult.checkXmlReport(new TestResultChecker[] {s -> probeXml[0] = s}, s -> s);
            if (probeXml[0] == null) {
                return "rerun produced no XML report";
            }
            return diffXmlReports(originalXml, probeXml[0]);
        } catch (Throwable t) {
            return "rerun failed (" + firstLine(t) + ")";
        }
    }

    /**
     * Compares two lint XML reports by issue IDs, locations (file, line, column), messages and
     * severities (multiset equality, preserving duplicate counts). Returns {@code null} if they
     * match exactly, or a concise description of the first difference.
     */
    public static String diffXmlReports(String originalXml, String rerunXml) {
        List<XmlFinding> orig;
        List<XmlFinding> rerun;
        try {
            orig = parseXmlFindings(originalXml);
            rerun = parseXmlFindings(rerunXml);
        } catch (Exception e) {
            return "XML report could not be parsed (" + firstLine(e) + ")";
        }
        if (orig.equals(rerun)) {
            return null;
        }
        if (orig.size() != rerun.size()) {
            return "finding count differed (original " + orig.size() + ", rerun " + rerun.size() + ")";
        }
        for (int i = 0; i < orig.size(); i++) {
            XmlFinding a = orig.get(i);
            XmlFinding b = rerun.get(i);
            if (!a.equals(b)) {
                List<String> diffs = new ArrayList<>();
                if (!a.id.equals(b.id)) {
                    diffs.add("id (" + a.id + " vs " + b.id + ")");
                }
                if (!a.locations.equals(b.locations)) {
                    diffs.add("location (" + a.locations + " vs " + b.locations + ")");
                }
                if (!a.severity.equals(b.severity)) {
                    diffs.add("severity (" + a.severity + " vs " + b.severity + ")");
                }
                if (!a.message.equals(b.message)) {
                    diffs.add("message (" + a.message + " vs " + b.message + ")");
                }
                return "findings differed in " + String.join(", ", diffs);
            }
        }
        return "findings differed";
    }

    private static List<XmlFinding> parseXmlFindings(String xml) throws Exception {
        DocumentBuilderFactory dbf = DocumentBuilderFactory.newInstance();
        dbf.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        dbf.setExpandEntityReferences(false);
        DocumentBuilder db = dbf.newDocumentBuilder();
        Document doc = db.parse(new ByteArrayInputStream(xml.getBytes(StandardCharsets.UTF_8)));
        NodeList nodes = doc.getElementsByTagName("issue");
        List<XmlFinding> out = new ArrayList<>(nodes.getLength());
        for (int i = 0; i < nodes.getLength(); i++) {
            Element el = (Element) nodes.item(i);
            String id = el.getAttribute("id");
            String severity = el.getAttribute("severity");
            String message = el.getAttribute("message");
            NodeList locNodes = el.getElementsByTagName("location");
            List<XmlLocation> locs = new ArrayList<>(locNodes.getLength());
            for (int j = 0; j < locNodes.getLength(); j++) {
                Element loc = (Element) locNodes.item(j);
                locs.add(new XmlLocation(
                        loc.getAttribute("file"),
                        loc.getAttribute("line"),
                        loc.getAttribute("column")));
            }
            out.add(new XmlFinding(id, severity, message, locs));
        }
        Collections.sort(out);
        return out;
    }

    private static final class XmlLocation implements Comparable<XmlLocation> {
        final String file;
        final String line;
        final String column;

        XmlLocation(String file, String line, String column) {
            this.file = file == null ? "" : file;
            this.line = line == null ? "" : line;
            this.column = column == null ? "" : column;
        }

        @Override
        public int compareTo(XmlLocation o) {
            int c = file.compareTo(o.file);
            if (c != 0) return c;
            c = line.compareTo(o.line);
            if (c != 0) return c;
            return column.compareTo(o.column);
        }

        @Override
        public boolean equals(Object obj) {
            if (!(obj instanceof XmlLocation)) return false;
            XmlLocation o = (XmlLocation) obj;
            return file.equals(o.file) && line.equals(o.line) && column.equals(o.column);
        }

        @Override
        public int hashCode() {
            return Objects.hash(file, line, column);
        }

        @Override
        public String toString() {
            return file + ":" + line + ":" + column;
        }
    }

    private static final class XmlFinding implements Comparable<XmlFinding> {
        final String id;
        final String severity;
        final String message;
        final List<XmlLocation> locations;

        XmlFinding(String id, String severity, String message, List<XmlLocation> locations) {
            this.id = id == null ? "" : id;
            this.severity = severity == null ? "" : severity;
            this.message = message == null ? "" : message;
            this.locations = locations;
        }

        @Override
        public int compareTo(XmlFinding o) {
            int c = id.compareTo(o.id);
            if (c != 0) return c;
            int min = Math.min(locations.size(), o.locations.size());
            for (int i = 0; i < min; i++) {
                c = locations.get(i).compareTo(o.locations.get(i));
                if (c != 0) return c;
            }
            c = Integer.compare(locations.size(), o.locations.size());
            if (c != 0) return c;
            c = severity.compareTo(o.severity);
            if (c != 0) return c;
            return message.compareTo(o.message);
        }

        @Override
        public boolean equals(Object obj) {
            if (!(obj instanceof XmlFinding)) return false;
            XmlFinding o = (XmlFinding) obj;
            return id.equals(o.id)
                    && severity.equals(o.severity)
                    && message.equals(o.message)
                    && locations.equals(o.locations);
        }

        @Override
        public int hashCode() {
            return Objects.hash(id, severity, message, locations);
        }
    }

    /** Equal settings: both unset, or both set and equal (an empty set is not an unset one). */
    private static boolean sameSetting(Object a, Object b) {
        if (a == null || b == null) {
            return a == b;
        }
        if (a.getClass().isArray() && b.getClass().isArray()) {
            return java.util.Objects.deepEquals(a, b);
        }
        return a.equals(b);
    }

    private static final Pattern ISSUE_ID = Pattern.compile("<issue\\s+id=\"([^\"]+)\"");
    private static final Pattern FILE_ATTR = Pattern.compile("(\\sfile=\")([^\"]*)\"");

    /** Why greenlight cannot take a file of the tree as lint did, or null. */
    static String unsupportedFile(String rel) {
        String name = rel.substring(rel.lastIndexOf('/') + 1);
        if (name.endsWith(".java")) {
            return "java-source: " + rel + " (greenlight does not parse Java)";
        }
        if (name.endsWith(".gradle") || name.endsWith(".groovy")) {
            return "groovy: " + rel + " (greenlight does not parse Groovy)";
        }
        if (name.endsWith(".gradle.kts")) {
            return "gradle-model: " + rel + " (lint-tests mocks a Gradle model from it)";
        }
        if (name.endsWith(".class") || name.endsWith(".jar") || name.endsWith(".aar") || name.endsWith(".klib") || name.endsWith(".dex")) {
            return "compiled: " + rel;
        }
        if (name.equals(".classpath") || name.equals("classpath")) {
            return "classpath: " + rel;
        }
        if (name.endsWith(".kt") || name.endsWith(".xml") || name.endsWith(".properties") || name.endsWith(".pro")
                || name.endsWith(".txt") || name.endsWith(".json") || name.endsWith(".toml") || name.endsWith(".kts")) {
            return null;
        }
        return "file-type: " + rel + " (not one greenlight is known to read as lint does)";
    }

    private static String firstLine(Throwable t) {
        String s = String.valueOf(t);
        int nl = s.indexOf('\n');
        return nl < 0 ? s : s.substring(0, nl);
    }

    // ---- Capturing the tree --------------------------------------------------------------------

    /**
     * Copies the projects of the first lint run of the default test mode: lint-tests writes them
     * under {@code <root>/default/<module>} and deletes them when the task ends. The listener is
     * lint's own ({@code TestLintTask.listener}) and changes nothing of the run.
     */
    private static final class Capture implements LintListener {
        private final Path target;
        final List<String> modules = new ArrayList<>();
        Throwable error;
        private boolean done;

        Capture(Path target) {
            this.target = target;
        }

        @Override
        public void update(
                com.android.tools.lint.client.api.LintDriver driver,
                EventType type,
                com.android.tools.lint.detector.api.Project project,
                com.android.tools.lint.detector.api.Context context) {
            if (done || type != EventType.STARTING) {
                return;
            }
            List<File> dirs = driver.getRequest().getFiles();
            if (dirs.isEmpty()) {
                return;
            }
            File folder = dirs.get(0).getParentFile();
            // Projects nested under another (ProjectDescription.under) sit deeper: find the mode's folder.
            while (folder != null && !folder.getName().equals("default")) {
                folder = folder.getParentFile();
            }
            if (folder == null) {
                return; // another test mode's tree
            }
            done = true;
            try {
                for (File d : dirs) {
                    modules.add(folder.toPath().relativize(d.toPath()).toString().replace('\\', '/'));
                }
                copy(folder.toPath(), target);
            } catch (Throwable t) {
                error = t;
            }
        }
    }

    private static void copy(Path from, Path to) throws IOException {
        Files.walkFileTree(from, new SimpleFileVisitor<Path>() {
            @Override
            public FileVisitResult preVisitDirectory(Path dir, BasicFileAttributes attrs) throws IOException {
                Files.createDirectories(to.resolve(from.relativize(dir).toString()));
                return FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult visitFile(Path file, BasicFileAttributes attrs) throws IOException {
                Files.copy(file, to.resolve(from.relativize(file).toString()), StandardCopyOption.REPLACE_EXISTING);
                return FileVisitResult.CONTINUE;
            }
        });
    }

    private static void delete(Path p) throws IOException {
        if (!Files.exists(p)) {
            return;
        }
        Files.walkFileTree(p, new SimpleFileVisitor<Path>() {
            @Override
            public FileVisitResult visitFile(Path file, BasicFileAttributes attrs) throws IOException {
                Files.delete(file);
                return FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult postVisitDirectory(Path dir, IOException e) throws IOException {
                Files.delete(dir);
                return FileVisitResult.CONTINUE;
            }
        });
    }

    // ---- A case and its manifest ---------------------------------------------------------------

    private static final class Case {
        final String name;
        final File dir;
        String test;
        String status = "unsupported";
        String root = "tree";
        final TreeSet<String> reasons = new TreeSet<>();
        final List<String> issues = new ArrayList<>();
        final List<String> modules = new ArrayList<>();
        final List<String> files = new ArrayList<>();
        final Map<String, Integer> findings = new TreeMap<>();
        String report;
        boolean optionValidationRan;
        final List<String> removableOptions = new ArrayList<>();
        final List<String> retainedOptions = new ArrayList<>();
        boolean eligibleAfterOptionRemoval;

        private Case(String name, String test) {
            this.name = name;
            this.test = test;
            this.dir = new File(exportRoot(), name);
        }

        /** The next case of the current test: {@code <class>/<method>}, then {@code -2}, {@code -3}… */
        static Case next(TestLintTask task) {
            Current c = CURRENT.get();
            Case k;
            if (c != null) {
                c.runs++;
                String n = safe(c.className) + "/" + safe(c.method) + (c.runs > 1 ? "-" + c.runs : "");
                k = new Case(n, "pending");
            } else {
                // No rule and no GreenlightLintDetectorTest: the test's outcome is not known.
                String n = "unknown/" + safe(task.testName != null ? task.testName : "task") + "-" + UNNAMED.incrementAndGet();
                k = new Case(n, "unknown");
            }
            // Two cases in one directory would silently replace each other: never. ({@code safe}
            // is injective, but a test named {@code foo-2} still meets the second run of {@code foo},
            // and a case-insensitive file system folds {@code testA} and {@code testa}.)
            String claim = k.dir.getAbsolutePath().toLowerCase(java.util.Locale.ROOT);
            String owner = c != null ? c.className + "#" + c.method + "#" + c.runs : "unnamed#" + UNNAMED.get();
            synchronized (CLAIMED) {
                // The same test run again in this JVM (a retry) reclaims its own directory.
                String earlier = CLAIMED.putIfAbsent(claim, owner);
                if (earlier != null && !earlier.equals(owner)) {
                    throw new IllegalStateException("greenlight export: the case directory " + k.dir + " is claimed by two cases (test names that differ only by case, or a test named like another's second run); rename one");
                }
            }
            if (c != null) {
                c.cases.add(k); // only now: a refused case must not write over its namesake's manifest
            }
            try {
                delete(k.dir.toPath());
                Files.createDirectories(k.dir.toPath());
            } catch (IOException e) {
                throw new RuntimeException(e);
            }
            return k;
        }

        void write(String report) {
            try {
                if (report != null) {
                    this.report = "lint-results.xml";
                    Files.write(dir.toPath().resolve(this.report), report.getBytes(StandardCharsets.UTF_8));
                }
            } catch (IOException e) {
                throw new RuntimeException(e);
            }
            writeManifest();
        }

        void writeManifest() {
            // One key per line, in this order: docs/CUSTOM-RULES.md documents the layout, and
            // tools/lint/parity-cases.sh reads it line by line.
            StringBuilder s = new StringBuilder("{\n");
            s.append("  \"format\": ").append(FORMAT).append(",\n");
            s.append("  \"case\": ").append(json(name)).append(",\n");
            String lt = lintTestsVersion();
            s.append("  \"lintTests\": ").append(lt == null ? "null" : json(lt)).append(",\n");
            s.append("  \"status\": ").append(json(status)).append(",\n");
            s.append("  \"test\": ").append(json(test)).append(",\n");
            s.append("  \"reasons\": ").append(json(new ArrayList<>(reasons))).append(",\n");
            s.append("  \"issues\": ").append(json(issues)).append(",\n");
            s.append("  \"findings\": {");
            boolean first = true;
            for (Map.Entry<String, Integer> e : findings.entrySet()) {
                s.append(first ? "" : ", ").append(json(e.getKey())).append(": ").append(e.getValue());
                first = false;
            }
            s.append("},\n");
            s.append("  \"root\": ").append(json(root)).append(",\n");
            s.append("  \"report\": ").append(report == null ? "null" : json(report)).append(",\n");
            s.append("  \"modules\": ").append(json(modules)).append(",\n");
            if (optionValidationRan) {
                s.append("  \"removableOptions\": ").append(json(removableOptions)).append(",\n");
                s.append("  \"retainedOptions\": ").append(json(retainedOptions)).append(",\n");
                s.append("  \"eligibleAfterOptionRemoval\": ").append(eligibleAfterOptionRemoval).append(",\n");
            }
            s.append("  \"files\": ").append(json(files)).append("\n");
            s.append("}\n");
            try {
                Files.write(dir.toPath().resolve("case.json"), s.toString().getBytes(StandardCharsets.UTF_8));
            } catch (IOException e) {
                throw new RuntimeException(e);
            }
        }
    }

    private static final java.util.concurrent.atomic.AtomicInteger UNNAMED = new java.util.concurrent.atomic.AtomicInteger();

    /** The version of lint-tests running, from its jar's name; null when it cannot be told. */
    private static String lintTestsVersion() {
        try {
            String jar = TestLintTask.class.getProtectionDomain().getCodeSource().getLocation().getPath();
            Matcher m = Pattern.compile("lint-tests-([^/]+)\\.jar$").matcher(jar);
            return m.find() ? m.group(1) : null;
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * A name as a directory name, injectively: a character outside {@code [A-Za-z0-9._$-]} (and
     * {@code ~} itself) becomes {@code ~<hex code point>~}, so no two test names (parameterized
     * ones, {@code test[a b]} and {@code test[a_b]}) share a directory.
     */
    static String safe(String s) {
        StringBuilder out = new StringBuilder();
        s.codePoints().forEach(c -> {
            if (c < 128 && (Character.isLetterOrDigit(c) || c == '.' || c == '_' || c == '$' || c == '-')) {
                out.append((char) c);
            } else {
                out.append('~').append(Integer.toHexString(c)).append('~');
            }
        });
        return out.toString();
    }

    /** The case directories this JVM has written, lower-cased (a file system may ignore case). */
    private static final Map<String, String> CLAIMED = new java.util.HashMap<>();

    private static String json(List<String> list) {
        StringBuilder s = new StringBuilder("[");
        for (int i = 0; i < list.size(); i++) {
            s.append(i == 0 ? "" : ", ").append(json(list.get(i)));
        }
        return s.append("]").toString();
    }

    private static String json(String v) {
        StringBuilder s = new StringBuilder("\"");
        for (char c : v.toCharArray()) {
            switch (c) {
                case '"': s.append("\\\""); break;
                case '\\': s.append("\\\\"); break;
                case '\n': s.append("\\n"); break;
                case '\r': s.append("\\r"); break;
                case '\t': s.append("\\t"); break;
                default:
                    if (c < 0x20) {
                        s.append(String.format("\\u%04x", (int) c));
                    } else {
                        s.append(c);
                    }
            }
        }
        return s.append('"').toString();
    }
}
