//! The lint scaffold developer tool (`examples/lint_scaffold`, issue #193): what it reads out of
//! Kotlin detector sources, what it refuses to guess, and that its output is deterministic and
//! never lands in the scanned project.
//!
//! The tool is a cargo example; its modules are included here so that its tests run with
//! `cargo test --test lint_scaffold`. The sample sources are `tests/fixtures/lint-scaffold/sample`
//! (not a fixture of the rule tests: nothing else reads that directory) and the output a run on them
//! gives is kept in `tests/fixtures/lint-scaffold/expected`; regenerate with
//! `UPDATE_LINT_SCAFFOLD=1 cargo test --test lint_scaffold`.

#[allow(dead_code)]
#[path = "../examples/lint_scaffold/scaffold/mod.rs"]
mod scaffold;

use scaffold::model::DiagKind;
use scaffold::Generated;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn manifest(p: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(p)
}

/// A scratch directory, removed afterwards.
struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!("greenlight-lint-scaffold-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }

    fn put(&self, rel: &str, content: &str) -> &Tmp {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
        self
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Sources written to a scratch directory and scanned.
fn scan(name: &str, files: &[(&str, &str)]) -> Generated {
    let tmp = Tmp::new(name);
    for (rel, content) in files {
        tmp.put(rel, content);
    }
    scaffold::generate(&[tmp.path().to_path_buf()]).unwrap()
}

const HEADER: &str = "package p\n\nimport com.android.tools.lint.client.api.IssueRegistry\nimport com.android.tools.lint.detector.api.*\n\n";

/// The one-detector project the literal tests use: `companion` is the companion object's content.
fn one_detector(extra_members: &str, companion: &str, issues: &str) -> String {
    format!(
        "{HEADER}class R : IssueRegistry() {{\n    override val issues = listOf({issues})\n}}\n\nclass D : Detector(), SourceCodeScanner {{\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {{}}\n{extra_members}\n    companion object {{\n{companion}\n    }}\n}}\n"
    )
}

fn diags(g: &Generated, kind: DiagKind) -> Vec<String> {
    g.model.diags.iter().filter(|d| d.kind == kind).map(|d| format!("{} {}", d.loc, d.message)).collect()
}

// --- The sample project ----------------------------------------------------------------------------

fn sample() -> Generated {
    scaffold::generate(&[manifest("tests/fixtures/lint-scaffold/sample")]).unwrap()
}

#[test]
fn sample_has_the_inventory_and_the_supported_starters() {
    let g = sample();
    let names: Vec<&str> = g.files.keys().map(String::as_str).collect();
    assert_eq!(names, ["INVENTORY.md", "design_system_detector.rs", "external_constant_detector.rs", "inventory.json", "semantic_color_detector.rs"]);
    let m = &g.model;
    assert_eq!(m.issues.len(), 7);
    assert_eq!(m.detectors.len(), 5);
    // One detector, several issues; every issue's metadata as written.
    let ds = m.detectors.iter().find(|d| d.name == "DesignSystemDetector").unwrap();
    assert_eq!(ds.issues.len(), 2);
    let md = &g.files["INVENTORY.md"];
    for needle in [
        "- id: `DesignSystemComposable`",
        "- category: `Category.CORRECTNESS` → `Category::CORRECTNESS`",
        "- severity: `Severity.FATAL` → `Severity::Error` (greenlight has one error severity: docs/CUSTOM-RULES.md section 5)",
        "- enabledByDefault: false",
        "- Scope: `Scope.JAVA_FILE_SCOPE`",
        "- Scanner callbacks overridden: `getApplicableMethodNames`, `visitMethodCall`",
        "- Registered: src/main/kotlin/com/example/lint/SampleIssueRegistry.kt:11:13",
    ] {
        assert!(md.contains(needle), "INVENTORY.md lacks {needle:?}:\n{md}");
    }
    let rs = &g.files["design_system_detector.rs"];
    for needle in [
        "pub static COMPOSABLE: Issue = Issue::create(",
        "static ISSUES: &[&Issue] = &[&COMPOSABLE, &DIALOG];",
        "&[\"Button\", \"OutlinedButton\", \"Text\"]",
        ")\n.disabled_by_default();",
        "// TODO(port): translate by hand. This starter reports nothing.",
        "//     override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {",
        "\"Dialogs built with `AlertDialog.Builder` do not follow the design system; use `DsDialog`.\"",
    ] {
        assert!(rs.contains(needle), "starter lacks {needle:?}:\n{rs}");
    }
    let sc = &g.files["semantic_color_detector.rs"];
    assert!(sc.contains("&[XmlKind::Layout, XmlKind::Drawable]"), "{sc}");
    assert!(sc.contains("&[\"textColor\", \"background\", \"tint\"]"), "{sc}");
    assert!(sc.contains("Severity::Error, // lint: Severity.FATAL"), "{sc}");
}

#[test]
fn sample_flags_what_it_does_not_translate_with_places() {
    let g = sample();
    let unresolved = diags(&g, DiagKind::Unresolved);
    for expect in [
        "src/main/kotlin/com/example/lint/ExternalConstantDetector.kt:17:53 getApplicableAttributes: `ATTR_TEXT_SIZE` is not defined in the given sources",
        "src/main/kotlin/com/example/lint/ExternalConstantDetector.kt:28:32 briefDescription: `Strings` is not defined in the given sources",
        "src/main/kotlin/com/example/lint/ExternalConstantDetector.kt:29:27 explanation: call to `computeExplanation(…)` is not evaluated",
        "src/main/kotlin/com/example/lint/ExternalConstantDetector.kt:31:24 priority: `Priorities` is not defined in the given sources",
        "src/main/kotlin/com/example/lint/SampleIssueRegistry.kt:19:13 `MissingDetector` is not defined in the given sources",
    ] {
        assert!(unresolved.iter().any(|u| u == expect), "missing unresolved {expect:?} in {unresolved:#?}");
    }
    assert!(
        unresolved.iter().any(|u| u.starts_with("src/main/kotlin/com/example/lint/SampleIssueRegistry.kt:18:13 `LegacyDetector` is not defined") && u.contains("LegacyDetector.java` is Java, which is not read")),
        "{unresolved:#?}"
    );

    let unsupported = diags(&g, DiagKind::Unsupported);
    for expect in [
        "src/main/java/com/example/lint/LegacyDetector.java:1:1 Java source: greenlight does not parse Java or Groovy; the file was not read (port it by hand, or leave the detector to Android Lint)",
        "src/main/java/com/example/lint/legacy.gradle:1:1 Groovy source: greenlight does not parse Java or Groovy; the file was not read (port it by hand, or leave the detector to Android Lint)",
    ] {
        assert!(unsupported.iter().any(|u| u == expect), "missing {expect:?} in {unsupported:#?}");
    }
    let has = |loc: &str, what: &str| unsupported.iter().any(|u| u.starts_with(loc) && u.contains(what));
    assert!(has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:17:18", "`getApplicableUastTypes`"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:19:18", "`createUastHandler`"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:25:18", "`applicableSuperClasses`"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:21:83", "quick fix"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/TaskWiringDetector.kt:12:40", "scanner interface `ClassScanner`"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/TaskWiringDetector.kt:12:63", "scanner interface `GradleScanner`"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/TaskWiringDetector.kt:13:18", "`checkClass`"), "{unsupported:#?}");
}

#[test]
fn unsupported_detectors_get_no_rust_and_unresolved_ones_do_not_compile_silently() {
    let g = sample();
    // No file for a detector with a UAST handler or a class-file scanner.
    assert!(!g.files.keys().any(|k| k.contains("view_model") || k.contains("task_wiring")), "{:?}", g.files.keys());
    // A starter that holds an unresolved value holds a `compile_error!` there, with the place.
    let ext = &g.files["external_constant_detector.rs"];
    assert_eq!(ext.matches("compile_error!(").count(), 4, "{ext}");
    assert!(ext.contains("compile_error!(\"lint_scaffold: priority unresolved at src/main/kotlin/com/example/lint/ExternalConstantDetector.kt:31:24:"), "{ext}");
    assert!(ext.contains("\"ExternalConstants\","), "the id is a literal and stays: {ext}");
    // The supported starters are free of them.
    assert!(!g.files["design_system_detector.rs"].contains("compile_error!"));
    assert!(!g.files["semantic_color_detector.rs"].contains("compile_error!"));
}

#[test]
fn starters_register_nothing_and_touch_no_handoff() {
    let g = sample();
    for (name, content) in g.files.iter().filter(|(n, _)| n.ends_with(".rs")) {
        let code: String = content.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for banned in ["extend_registry", "registry", "detector(", "lint_handoff", "run_with", "fn main"] {
            assert!(!code.contains(banned), "{name} has {banned:?} outside comments:\n{code}");
        }
        assert!(content.starts_with("// @generated by lint_scaffold"), "{name}");
    }
}

#[test]
fn sample_output_matches_the_kept_expectation() {
    let g = sample();
    let dir = manifest("tests/fixtures/lint-scaffold/expected");
    if std::env::var_os("UPDATE_LINT_SCAFFOLD").is_some() {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (n, c) in &g.files {
            std::fs::write(dir.join(n), c).unwrap();
        }
        return;
    }
    let mut kept: BTreeMap<String, String> = BTreeMap::new();
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        kept.insert(e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).unwrap());
    }
    assert_eq!(kept.keys().collect::<Vec<_>>(), g.files.keys().collect::<Vec<_>>(), "files differ (UPDATE_LINT_SCAFFOLD=1 regenerates)");
    for (n, c) in &g.files {
        assert_eq!(&kept[n], c, "{n} differs from tests/fixtures/lint-scaffold/expected (UPDATE_LINT_SCAFFOLD=1 regenerates)");
    }
}

// --- Determinism, and where output goes -------------------------------------------------------------

#[test]
fn output_is_the_same_for_any_input_order_and_location() {
    let src = manifest("tests/fixtures/lint-scaffold/sample/src/main");
    let a = scaffold::generate(&[src.join("kotlin"), src.join("java")]).unwrap();
    let b = scaffold::generate(&[src.join("java"), src.join("kotlin")]).unwrap();
    assert_eq!(a.files, b.files, "input order must not matter");
    // The same files elsewhere (and given as individual files, in another order).
    let tmp = Tmp::new("moved");
    let mut paths = Vec::new();
    for rel in [
        "kotlin/com/example/lint/ViewModelScopeDetector.kt",
        "kotlin/com/example/lint/TaskWiringDetector.kt",
        "kotlin/com/example/lint/SampleIssueRegistry.kt",
        "kotlin/com/example/lint/SemanticColorDetector.kt",
        "kotlin/com/example/lint/DesignSystemDetector.kt",
        "kotlin/com/example/lint/ExternalConstantDetector.kt",
        "java/com/example/lint/LegacyDetector.java",
        "java/com/example/lint/legacy.gradle",
    ] {
        tmp.put(&format!("elsewhere/{rel}"), &std::fs::read_to_string(src.join(rel)).unwrap());
        paths.push(tmp.path().join("elsewhere").join(rel));
    }
    let c = scaffold::generate(&paths).unwrap();
    assert_eq!(c.model.issues.len(), a.model.issues.len());
    let d = scaffold::generate(&paths.iter().rev().cloned().collect::<Vec<_>>()).unwrap();
    assert_eq!(c.files, d.files, "file order must not matter");
    // The same directory moved elsewhere gives the same bytes.
    let moved = Tmp::new("moved2");
    for rel in ["kotlin/com/example/lint/DesignSystemDetector.kt", "kotlin/com/example/lint/SampleIssueRegistry.kt"] {
        moved.put(&format!("deep/er/{rel}"), &std::fs::read_to_string(src.join(rel)).unwrap());
    }
    let moved2 = Tmp::new("moved3");
    for rel in ["kotlin/com/example/lint/DesignSystemDetector.kt", "kotlin/com/example/lint/SampleIssueRegistry.kt"] {
        moved2.put(&format!("x/{rel}"), &std::fs::read_to_string(src.join(rel)).unwrap());
    }
    let e = scaffold::generate(&[moved.path().join("deep/er")]).unwrap();
    let f = scaffold::generate(&[moved2.path().join("x")]).unwrap();
    assert_eq!(e.files, f.files, "where the sources live must not matter");
    assert_eq!(a.files, scaffold::generate(&[src.join("kotlin"), src.join("java")]).unwrap().files, "a second run");
}

#[test]
fn writing_never_goes_into_the_scanned_project_and_cleans_only_its_own_stale_starters() {
    let tmp = Tmp::new("write");
    tmp.put("proj/A.kt", &one_detector("", "        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))", "D.A"));
    let proj = tmp.path().join("proj");
    let before: Vec<_> = std::fs::read_dir(&proj).unwrap().flatten().map(|e| e.file_name()).collect();
    let g = scaffold::generate(&[proj.clone()]).unwrap();
    for out in [proj.join("out"), proj.clone(), proj.join("a/b"), tmp.path().join("proj/../proj/gen")] {
        let err = scaffold::write(&out, &[proj.clone()], &g.files).unwrap_err();
        assert!(err.contains("nothing is written into the scanned project"), "{err}");
    }
    let after: Vec<_> = std::fs::read_dir(&proj).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(before, after, "the scanned directory was left alone");
    // Elsewhere: written, a stale starter of the tool removed, a foreign file kept.
    let out = tmp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("old_detector.rs"), "// @generated by lint_scaffold: stale\n").unwrap();
    std::fs::write(out.join("mine.rs"), "// hand-written\n").unwrap();
    scaffold::write(&out, &[proj.clone()], &g.files).unwrap();
    assert!(out.join("d.rs").is_file() && out.join("INVENTORY.md").is_file() && out.join("inventory.json").is_file());
    assert!(!out.join("old_detector.rs").exists());
    assert!(out.join("mine.rs").exists());
}

#[test]
fn bad_input_is_an_error_not_an_empty_inventory() {
    let tmp = Tmp::new("bad");
    tmp.put("x.txt", "nothing");
    tmp.put("empty/readme.md", "nothing");
    assert!(scaffold::generate(&[tmp.path().join("x.txt")]).err().unwrap().contains("not a Kotlin"));
    assert!(scaffold::generate(&[tmp.path().join("empty")]).err().unwrap().contains("no .kt sources"));
    assert!(scaffold::generate(&[tmp.path().join("missing")]).is_err());
}

// --- Literals ---------------------------------------------------------------------------------------

fn issue_with(args: &str) -> String {
    format!("        val A = Issue.create({args}, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))")
}

#[test]
fn string_literals_keep_their_escapes_and_raw_text() {
    let companion = [
        "        const val PREFIX = \"pre\"",
        "        private const val NUM = 7",
        "        const val FULL = PREFIX + \"-\" + \"x\"",
        &issue_with(
            r##""A1", "tab\tq\" dollar\$ \u00e9 \uD83D\uDE00 \\ \n.", """
            |margin $PREFIX
            |  indented ${PREFIX}x ${NUM} $FULL
            |  raw \n \u00e9 "q" $ 5
        """.trimMargin(), Category.SECURITY, 10, Severity.WARNING"##,
        ),
    ]
    .join("\n");
    let g = scan("literals", &[("A.kt", &one_detector("", &companion, "D.A"))]);
    let i = &g.model.issues[0];
    assert_eq!(i.id.as_deref(), Ok("A1"));
    assert_eq!(i.brief.as_deref(), Ok("tab\tq\" dollar$ \u{e9} \u{1F600} \\ \n."));
    assert_eq!(i.explanation.as_deref(), Ok("margin pre\n  indented prex 7 pre-x\n  raw \\n \\u00e9 \"q\" $ 5"));
    let rs = &g.files["d.rs"];
    // What the compiler gets is what the reviewer reads: escapes written out, lines kept.
    assert!(rs.contains("concat!(\n        \"tab\\tq\\\" dollar$ é 😀 \\\\ \\n\",\n        \".\",\n    ),"), "{rs}");
    assert!(rs.contains("\"margin pre\\n\",\n        \"  indented prex 7 pre-x\\n\",\n        \"  raw \\\\n \\\\u00e9 \\\"q\\\" $ 5\","), "{rs}");
}

#[test]
fn trim_indent_and_concatenation_as_lint_sees_them() {
    let companion = [
        "        val A = Issue.create(\"A\", \"line one \" +",
        "            \"line two\", \"\"\"",
        "                First",
        "                  second",
        "",
        "                third",
        "            \"\"\".trimIndent(), Category.PERFORMANCE, 3, Severity.INFORMATIONAL, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))",
    ]
    .join("\n");
    let g = scan("trim", &[("A.kt", &one_detector("", &companion, "D.A"))]);
    let i = &g.model.issues[0];
    assert_eq!(i.brief.as_deref(), Ok("line one line two"));
    assert_eq!(i.explanation.as_deref(), Ok("First\n  second\n\nthird"));
}

#[test]
fn crlf_sources_read_as_the_compiler_reads_them() {
    let src = one_detector("", &issue_with("\"A\", \"b\", \"\"\"\n            one\n            two\n        \"\"\".trimIndent(), Category.CORRECTNESS, 5, Severity.WARNING"), "D.A").replace('\n', "\r\n");
    let g = scan("crlf", &[("A.kt", &format!("\u{feff}{src}"))]);
    assert_eq!(g.model.issues[0].explanation.as_deref(), Ok("one\ntwo"));
    // Lines and columns are those of the file as written; a byte-order mark is not counted.
    let at: Vec<String> = g.model.issues.iter().map(|i| i.loc.to_string()).collect();
    assert_eq!(at, ["A.kt:15:9"]);
}

#[test]
fn constants_come_from_the_given_sources_wherever_they_are() {
    let g = scan(
        "consts",
        &[
            ("Strings.kt", "package p\n\nconst val TOP = \"top\"\nobject Msg {\n    const val OBJ = \"obj\"\n    object Inner { const val DEEP = \"deep\" }\n}\n"),
            ("A.kt", &one_detector("", &issue_with("\"A\", TOP + Msg.OBJ, \"${Msg.Inner.DEEP} / $TOP / ${p.Msg.OBJ}\", Category.CORRECTNESS, 5, Severity.WARNING"), "D.A")),
        ],
    );
    let i = &g.model.issues[0];
    assert_eq!(i.brief.as_deref(), Ok("topobj"));
    assert_eq!(i.explanation.as_deref(), Ok("deep / top / obj"));
}

#[test]
fn things_that_are_not_literals_are_flagged_with_their_place_never_guessed() {
    let companion = [
        "        private var mutable = \"m\"",
        "        val A = Issue.create(\"A\", mutable, \"x${'$'}y\", Category.create(\"Mine\", 90), 11, Severity.IGNORE, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE), enabledByDefault = flag())",
        "        fun flag() = true",
    ]
    .join("\n");
    let g = scan("unres", &[("A.kt", &one_detector("", &companion, "D.A"))]);
    let i = &g.model.issues[0];
    assert!(i.id.is_ok());
    assert!(i.brief.as_ref().unwrap_err().reason.contains("`var`"), "{:?}", i.brief);
    assert_eq!(i.brief.as_ref().unwrap_err().loc.to_string(), "A.kt:16:35");
    assert!(i.explanation.is_err(), "a char-literal template is not read");
    assert!(i.category.is_err() && i.priority.is_err() && i.severity.is_err() && i.enabled_by_default.is_err());
    let rs = &g.files["d.rs"];
    assert_eq!(rs.matches("compile_error!").count(), 5 + 1, "{rs}");
    assert!(rs.contains("\"A\","), "{rs}");
}

#[test]
fn argument_layouts_named_old_positional_and_new_positional() {
    let companion = [
        "        private val IMPL = Implementation(D::class.java, EnumSet.of(Scope.JAVA_FILE, Scope.TEST_SOURCES), Scope.RESOURCE_FILE_SCOPE)",
        "        val A = Issue.create(severity = Severity.ERROR, id = \"A\", implementation = IMPL, explanation = \"e\", briefDescription = \"b\", priority = 7, category = Category.MESSAGES)",
        "        val B = Issue.create(\"B\", \"b\", \"e\", IMPL, Category.TESTING, 2, Severity.WARNING, false, moreInfo = \"https://example.com\")",
        "        val C = Issue.create(\"C\", \"b\", \"e\", Category.LINT, 1, Severity.WARNING, IMPL)",
    ]
    .join("\n");
    let g = scan("layouts", &[("A.kt", &one_detector("", &companion, "D.A, D.B, D.C"))]);
    let got: Vec<_> = g.model.issues.iter().map(|i| (i.id.clone().unwrap(), i.category.clone().unwrap().rust, i.priority.clone().unwrap(), i.severity.clone().unwrap().rust, i.enabled_by_default.clone().unwrap())).collect();
    assert_eq!(got, [("A".to_string(), "MESSAGES", 7, "Error", true), ("B".to_string(), "TESTING", 2, "Warning", false), ("C".to_string(), "LINT", 1, "Warning", true)]);
    let imp = g.model.issues[0].implementation.clone().unwrap();
    assert_eq!(imp.class, "D");
    assert_eq!(imp.scopes, vec![Ok(vec!["JAVA_FILE".to_string(), "TEST_SOURCES".to_string()]), Ok(vec!["RESOURCE_FILE_SCOPE".to_string()])]);
    assert_eq!(g.model.issues[1].ignored_args, ["moreInfo"]);
    assert_eq!(g.model.detectors.len(), 1, "three issues, one detector");
    assert_eq!(g.model.detectors[0].issues.len(), 3);
}

#[test]
fn issues_not_in_a_registry_are_listed_as_such() {
    let companion = issue_with("\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING");
    let src = one_detector("", &companion, "");
    let g = scan("unregistered", &[("A.kt", &src)]);
    assert!(g.files["INVENTORY.md"].contains("- Registered: **no**"));
    assert_eq!(g.model.issues.len(), 1);
}

// --- Shapes -----------------------------------------------------------------------------------------

#[test]
fn method_and_attribute_shapes_read_their_lists() {
    let src = format!(
        "{HEADER}import com.android.tools.lint.detector.api.XmlScannerConstants\n\nclass R : IssueRegistry() {{\n    override val issues: List<Issue>\n        get() {{ return listOf(M.A, X.B, X.C) }}\n}}\n\n\
class M : Detector(), SourceCodeScanner {{\n    override fun getApplicableMethodNames(): List<String>? {{\n        return Companion.NAMES\n    }}\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {{ }}\n    companion object {{\n        val NAMES = listOf(\"x\", \"y\")\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(M::class.java, Scope.JAVA_FILE_SCOPE))\n    }}\n}}\n\n\
class X : LayoutDetector() {{\n    override fun getApplicableAttributes() = XmlScannerConstants.ALL\n    override fun visitAttribute(context: XmlContext, attribute: Attr) {{ }}\n    companion object {{\n        val B = Issue.create(\"B\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(X::class.java, Scope.RESOURCE_FILE_SCOPE))\n        val C = Issue.create(\"C\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(Y::class.java, Scope.RESOURCE_FILE_SCOPE))\n    }}\n}}\n\n\
class Y : Detector(), XmlScanner {{\n    override fun appliesTo(folderType: ResourceFolderType): Boolean {{\n        return folderType in setOf(ResourceFolderType.MENU, ResourceFolderType.LAYOUT, ResourceFolderType.MENU)\n    }}\n    override fun getApplicableAttributes() = listOf(\"a\")\n    override fun visitAttribute(context: XmlContext, attribute: Attr) {{ }}\n}}\n"
    );
    let g = scan("shapes", &[("A.kt", &src)]);
    let m = &g.files["m.rs"];
    assert!(m.contains("&[\"x\", \"y\"]"), "{m}");
    let x = &g.files["x.rs"];
    assert!(x.contains("fn applicable_attributes(&self) -> &'static [&'static str] {\n        ALL\n    }"), "{x}");
    assert!(x.contains("fn applies_to(&self) -> &'static [XmlKind] {\n        &[XmlKind::Layout]\n    }"), "LayoutDetector looks at layouts: {x}");
    let y = &g.files["y.rs"];
    assert!(y.contains("&[XmlKind::Menu, XmlKind::Layout]"), "{y}");
    assert!(x.contains("pub static B: Issue") && !x.contains("pub static C: Issue"), "{x}");
    assert_eq!(g.model.registries[0].entries.len(), 3, "a block getter with one return is read");
}

#[test]
fn shapes_it_is_unsure_of_get_no_starter() {
    let cases: &[(&str, &str, &str)] = &[
        ("constructor visits", "override fun getApplicableConstructorTypes() = listOf(\"a.B\")\n    override fun visitConstructor(context: JavaContext, node: UCallExpression, constructor: PsiMethod) {}", "`getApplicableConstructorTypes`"),
        ("a half pair", "override fun getApplicableMethodNames() = listOf(\"a\")", "method visitor is incomplete"),
        ("wrong parameters", "override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression) {}", "`visitMethodCall` does not take"),
        ("unknown override", "override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}\n    override fun afterCheckFile(context: Context) {}", "`afterCheckFile`"),
        ("a nested class is fine", "override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}\n    class Q", ""),
    ];
    for (name, members, expect) in cases {
        let src = format!(
            "{HEADER}class R : IssueRegistry() {{ override val issues = listOf(D.A) }}\nclass D : Detector(), SourceCodeScanner {{\n    {members}\n    companion object {{\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))\n    }}\n}}\n"
        );
        let g = scan("unsure", &[("A.kt", &src)]);
        if expect.is_empty() {
            assert!(g.files.contains_key("d.rs"), "{name}");
            continue;
        }
        assert!(!g.files.contains_key("d.rs"), "{name}: starter written:\n{}", g.files.get("d.rs").cloned().unwrap_or_default());
        assert!(diags(&g, DiagKind::Unsupported).iter().any(|d| d.contains(expect)), "{name}: {:?}", diags(&g, DiagKind::Unsupported));
    }
    // A superclass that is not a lint one, and a detector defined in another module.
    let src = format!(
        "{HEADER}class R : IssueRegistry() {{ override val issues = listOf(D.A, E.A) }}\nabstract class Base : Detector()\nclass D : Base(), SourceCodeScanner {{\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {{}}\n    companion object {{\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))\n    }}\n}}\nclass E {{ companion object {{ val A = Issue.create(\"E\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(Elsewhere::class.java, Scope.JAVA_FILE_SCOPE)) }} }}\n"
    );
    let g = scan("supers", &[("A.kt", &src)]);
    assert!(g.files.keys().all(|k| !k.ends_with(".rs")), "{:?}", g.files.keys());
    let un = diags(&g, DiagKind::Unsupported);
    assert!(un.iter().any(|d| d.contains("supertype `Base` is defined in the given sources")), "{un:#?}");
    assert!(un.iter().any(|d| d.contains("detector class: `Elsewhere` is not defined in the given sources")), "{un:#?}");
}

#[test]
fn no_registry_is_a_note_not_a_failure() {
    let src = format!("{HEADER}class D : Detector(), SourceCodeScanner {{\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {{}}\n    companion object {{\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))\n    }}\n}}\n");
    let g = scan("noreg", &[("A.kt", &src)]);
    assert!(g.files.contains_key("d.rs"));
    assert!(diags(&g, DiagKind::Note).iter().any(|n| n.contains("no class extending `IssueRegistry`")));
}

#[test]
fn json_is_well_formed_looking_and_carries_the_unresolved_places() {
    let g = sample();
    let json = &g.files["inventory.json"];
    assert!(json.starts_with("{\n  \"tool\": \"lint_scaffold\""), "{json}");
    assert!(json.contains("\"unresolved\": {"), "{json}");
    assert!(json.contains("\"line\": 28"), "{json}");
    // Balanced and ending in a newline: a cheap check without a JSON parser in the crate.
    assert_eq!(json.matches('{').count(), json.matches('}').count());
    assert_eq!(json.matches('[').count(), json.matches(']').count());
    assert!(json.ends_with("}\n"));
}

// --- Determinism of path spelling, and safety properties --------------------------------------------

#[test]
fn output_is_the_same_for_any_spelling_of_the_input_path() {
    let base = manifest("tests/fixtures/lint-scaffold/sample");
    let plain = scaffold::generate(&[base.clone()]).unwrap();
    let spellings = [
        PathBuf::from(format!("{}/", base.display())),
        base.join("src").join(".."),
        base.join(".").join("src").join("main").join("..").join(".."),
        base.parent().unwrap().join("sample"),
    ];

    for s in spellings {
        let g = scaffold::generate(&[s.clone()]).unwrap();
        assert_eq!(plain.files, g.files, "spelling {} changed the output", s.display());
    }
    // The same input twice is one input.
    assert_eq!(plain.files, scaffold::generate(&[base.clone(), base.clone()]).unwrap().files);
    // No absolute path of this machine reaches the output.
    let root = base.parent().unwrap().to_string_lossy().into_owned();
    for (n, c) in &plain.files {
        assert!(!c.contains(&root), "{n} holds a machine path");
    }
}

#[test]
fn a_refused_output_directory_is_not_created_and_nothing_is_written() {
    let tmp = Tmp::new("refuse");
    tmp.put("proj/A.kt", &one_detector("", "        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))", "D.A"));
    let proj = tmp.path().join("proj");
    let g = scaffold::generate(&[proj.clone()]).unwrap();
    let out = proj.join("new/deeper");
    assert!(scaffold::write(&out, &[proj.clone()], &g.files).is_err());
    assert!(!proj.join("new").exists(), "the refused directory was created");
    assert!(!proj.join("INVENTORY.md").exists());
}

#[test]
fn java_and_groovy_are_listed_and_never_read() {
    let tmp = Tmp::new("nojava");
    tmp.put("A.kt", &one_detector("", "        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))", "D.A"));
    // Bytes that are not text: reading them as a source would fail or find a detector.
    std::fs::write(tmp.path().join("Bad.java"), [0xff, 0xfe, 0x00, b'c', b'l', b'a', b's', b's']).unwrap();
    std::fs::write(tmp.path().join("Real.java"), "class X extends Detector { static Issue ISSUE = Issue.create(\"FromJava\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, null); }").unwrap();
    std::fs::write(tmp.path().join("build.gradle"), "task fromGroovy {}").unwrap();
    std::fs::write(tmp.path().join("Script.groovy"), "class G {}").unwrap();
    let g = scaffold::generate(&[tmp.path().to_path_buf()]).unwrap();
    assert_eq!(g.model.skipped.len(), 4);
    assert_eq!(g.model.issues.len(), 1);
    assert_eq!(diags(&g, DiagKind::Unsupported).len(), 4);
    for (n, c) in &g.files {
        assert!(!c.contains("FromJava") && !c.contains("fromGroovy"), "{n} holds text from a Java or Groovy file");
    }
}

#[test]
fn nothing_in_the_product_refers_to_the_tool_or_its_output() {
    // `greenlight check` cannot reach the tool: no source, manifest or registry names it or a starter.
    let names: Vec<String> = sample().files.keys().filter(|n| n.ends_with(".rs")).map(|n| n.trim_end_matches(".rs").to_string()).collect();
    let mut stack = vec![manifest("src")];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).unwrap();
                seen += 1;
                assert!(!t.contains("lint_scaffold") && !t.contains("lint-scaffold"), "{} names the scaffold tool", p.display());
                for n in &names {
                    assert!(!t.contains(&format!("mod {n}")), "{} refers to the starter {n}", p.display());
                }
            }
        }
    }
    assert!(seen > 50, "src/ was not walked");
    let cargo = std::fs::read_to_string(manifest("Cargo.toml")).unwrap();
    assert!(!cargo.contains("lint_scaffold"), "Cargo.toml registers the tool");
}
