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
    assert_eq!(names, ["INVENTORY.md", "class_naming_detector.rs", "design_system_detector.rs", "external_constant_detector.rs", "gradle_dependency_detector.rs", "inventory.json", "semantic_color_detector.rs"]);
    let m = &g.model;
    assert_eq!(m.issues.len(), 9);
    assert_eq!(m.detectors.len(), 7);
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
        "src/main/kotlin/com/example/lint/SampleIssueRegistry.kt:21:13 `MissingDetector` is not defined in the given sources",
    ] {
        assert!(unresolved.iter().any(|u| u == expect), "missing unresolved {expect:?} in {unresolved:#?}");
    }
    assert!(
        unresolved.iter().any(|u| u.starts_with("src/main/kotlin/com/example/lint/SampleIssueRegistry.kt:20:13 `LegacyDetector` is not defined") && u.contains("LegacyDetector.java` is Java, which is not read")),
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
    assert!(!has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:17:18", "`getApplicableUastTypes`"), "{unsupported:#?}");
    assert!(!has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:19:18", "`createUastHandler`"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:25:18", "`applicableSuperClasses`"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/ViewModelScopeDetector.kt:21:83", "quick fix"), "{unsupported:#?}");
    assert!(has("src/main/kotlin/com/example/lint/TaskWiringDetector.kt:12:40", "scanner interface `ClassScanner`"), "{unsupported:#?}");
    assert!(!has("src/main/kotlin/com/example/lint/TaskWiringDetector.kt:12:63", "scanner interface `GradleScanner`"), "{unsupported:#?}");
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
    assert!(!g.files["class_naming_detector.rs"].contains("compile_error!"));
    assert!(!g.files["design_system_detector.rs"].contains("compile_error!"));
    assert!(!g.files["gradle_dependency_detector.rs"].contains("compile_error!"));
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
        "kotlin/com/example/lint/ClassNamingDetector.kt",
        "kotlin/com/example/lint/GradleDependencyDetector.kt",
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
    // A file input is scanned from the directory that holds it: that directory and everything in it is refused too.
    tmp.put("proj/src/Det.kt", &one_detector("", "        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))", "D.A"));
    let det = proj.join("src/Det.kt");
    let g_file = scaffold::generate(&[det.clone()]).unwrap();
    let src_before: Vec<_> = std::fs::read_dir(proj.join("src")).unwrap().flatten().map(|e| e.file_name()).collect();
    for out in [proj.join("src"), proj.join("src/gen/deeper"), proj.join("src/../src")] {
        let err = scaffold::write(&out, &[det.clone()], &g_file.files).unwrap_err();
        assert!(err.contains("nothing is written into the scanned project"), "{}: {err}", out.display());
    }
    let src_after: Vec<_> = std::fs::read_dir(proj.join("src")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(src_before, src_after, "a refused run created nothing next to the scanned file");
    assert!(!proj.join("src/gen").exists());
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
fn output_may_be_above_or_beside_what_is_scanned_for_files_and_directories_alike() {
    let tmp = Tmp::new("outside");
    tmp.put("proj/src/Det.kt", &one_detector("", "        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))", "D.A"));
    let det = tmp.path().join("proj/src/Det.kt");
    let src = tmp.path().join("proj/src");
    // A file is scanned from its directory, a directory from itself: the output may be beside either, or above it.
    for (name, out, input) in [("file, beside", "proj/beside", &det), ("file, above", "proj", &det), ("dir, beside", "proj/beside2", &src), ("dir, above", "proj/..", &src)] {
        let g = scaffold::generate(&[input.clone()]).unwrap();
        let out = tmp.path().join(out);
        scaffold::write(&out, &[input.clone()], &g.files).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(out.join("INVENTORY.md").is_file() && out.join("d.rs").is_file(), "{name}");
    }
    assert_eq!(std::fs::read_dir(&src).unwrap().count(), 1, "nothing landed in the scanned directory");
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

// --- Review fixes (issue #193): names, inheritance, delegation, manifest scope, defaults ---------------

/// A Kotlin file in `pkg` with the given imports (beside lint's star import) and body.
fn kt(pkg: &str, imports: &[&str], body: &str) -> String {
    let imps: String = imports.iter().map(|i| format!("import {i}\n")).collect();
    format!("package {pkg}\n\nimport com.android.tools.lint.client.api.IssueRegistry\nimport com.android.tools.lint.detector.api.*\n{imps}\n{body}\n")
}

/// A detector `Det` whose one issue has `id_expr` as its id.
fn det_with_id(id_expr: &str) -> String {
    format!(
        "class Det : Detector(), SourceCodeScanner {{\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {{}}\n    companion object {{\n        val A = Issue.create(id = {id_expr}, briefDescription = \"b\", explanation = \"e\", category = Category.CORRECTNESS, priority = 5, severity = Severity.WARNING, implementation = Implementation(Det::class.java, Scope.JAVA_FILE_SCOPE))\n    }}\n}}"
    )
}

/// The id of the one issue in the files, or why it is not read.
fn id_of(name: &str, files: &[(&str, String)]) -> Result<String, String> {
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(a, b)| (*a, b.as_str())).collect();
    scan(name, &borrowed).model.issues[0].id.clone().map_err(|u| u.reason)
}

#[test]
fn a_name_is_read_only_through_the_package_and_imports_the_file_has() {
    let consts = |pkg: &str, v: &str| kt(pkg, &[], &format!("object Constants {{ const val ID = \"{v}\" }}"));
    // The reported case: the file imports `com.c.Constants`, which is not among the inputs; a class of that name
    // in another package of the inputs is not it.
    let files = [("a/Consts.kt", consts("com.a", "WrongFromA")), ("b/Det.kt", kt("com.b", &["com.c.Constants"], &det_with_id("Constants.ID")))];
    let err = id_of("names-1", &files).unwrap_err();
    assert!(err.contains("`com.c.Constants`") && err.contains("not in the given sources"), "{err}");
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(a, b)| (*a, b.as_str())).collect();
    let g = scan("names-1b", &borrowed);
    assert!(g.files.values().all(|c| !c.contains("WrongFromA")), "a value from the wrong package reached the output");
    assert!(g.files["det.rs"].contains("compile_error!(\"lint_scaffold: id unresolved at b/Det.kt:"), "{}", g.files["det.rs"]);
    // No import and another package: unresolved too. The same package, an explicit import, an alias, a star import: read.
    assert!(id_of("names-2", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.b", &[], &det_with_id("Constants.ID")))]).is_err());
    assert_eq!(id_of("names-3", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.a", &[], &det_with_id("Constants.ID")))]), Ok("A".into()));
    assert_eq!(id_of("names-4", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.b", &["com.a.Constants"], &det_with_id("Constants.ID")))]), Ok("A".into()));
    assert_eq!(id_of("names-5", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.b", &["com.a.Constants as K"], &det_with_id("K.ID")))]), Ok("A".into()));
    assert_eq!(id_of("names-6", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.b", &["com.a.*"], &det_with_id("Constants.ID")))]), Ok("A".into()));
    // An alias is the name in that file, and the original name is not imported by that line.
    assert!(id_of("names-7", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.b", &["com.a.Constants as K"], &det_with_id("Constants.ID")))]).is_err());
    // A fully qualified name is that package exactly.
    assert_eq!(id_of("names-8", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.b", &[], &det_with_id("com.a.Constants.ID")))]), Ok("A".into()));
    assert!(id_of("names-9", &[("a/Consts.kt", consts("com.a", "A")), ("b/Det.kt", kt("com.b", &[], &det_with_id("com.q.Constants.ID")))]).is_err());
    // Two classes of the same rank: unresolved, never one of them.
    let both = [("a/Consts.kt", consts("com.a", "A")), ("c/Consts.kt", consts("com.c", "C")), ("b/Det.kt", kt("com.b", &["com.a.*", "com.c.*"], &det_with_id("Constants.ID")))];
    assert!(id_of("names-10", &both).unwrap_err().contains("more than one package"));
}

#[test]
fn top_level_constants_follow_kotlins_precedence_explicit_import_then_package_then_star() {
    let prop = |pkg: &str, v: &str| kt(pkg, &[], &format!("const val EXPL = \"{v}\""));
    // The reported case: an explicit import of something that is not in the inputs beats the same-package value.
    let err = id_of("top-1", &[("x/Same.kt", prop("com.x", "SamePackage")), ("x/Det.kt", kt("com.x", &["com.c.EXPL"], &det_with_id("EXPL")))]).unwrap_err();
    assert!(err.contains("`com.c.EXPL`") || err.contains("not defined"), "{err}");
    // An explicit import that is in the inputs beats the same package.
    let explicit = [("x/Same.kt", prop("com.x", "SamePackage")), ("y/Other.kt", prop("com.y", "Imported")), ("x/Det.kt", kt("com.x", &["com.y.EXPL"], &det_with_id("EXPL")))];
    assert_eq!(id_of("top-2", &explicit), Ok("Imported".into()));
    // The same package beats a star import.
    let star = [("x/Same.kt", prop("com.x", "SamePackage")), ("y/Other.kt", prop("com.y", "Imported")), ("x/Det.kt", kt("com.x", &["com.y.*"], &det_with_id("EXPL")))];
    assert_eq!(id_of("top-3", &star), Ok("SamePackage".into()));
    // A star import reads it when nothing else has the name; another package without an import does not.
    assert_eq!(id_of("top-4", &[("y/Other.kt", prop("com.y", "Imported")), ("z/Det.kt", kt("com.z", &["com.y.*"], &det_with_id("EXPL")))]), Ok("Imported".into()));
    assert!(id_of("top-5", &[("y/Other.kt", prop("com.y", "Imported")), ("z/Det.kt", kt("com.z", &[], &det_with_id("EXPL")))]).is_err());
    // An alias: the alias reads the import, the original name falls back to the package.
    let alias = |expr: &str| [("x/Same.kt", prop("com.x", "SamePackage")), ("y/Other.kt", prop("com.y", "Imported")), ("x/Det.kt", kt("com.x", &["com.y.EXPL as Aliased"], &det_with_id(expr)))];
    assert_eq!(id_of("top-6", &alias("Aliased")), Ok("Imported".into()));
    assert_eq!(id_of("top-7", &alias("EXPL")), Ok("SamePackage".into()));
}

#[test]
fn the_detector_class_is_the_one_the_file_can_name_not_any_class_of_that_name() {
    let foo = kt("com.a", &[], "class FooDetector : Detector(), SourceCodeScanner {\n    override fun getApplicableMethodNames() = listOf(\"foo\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}\n}");
    let real = |imports: &[&str]| {
        kt(
            "com.b",
            imports,
            "class Real {\n    companion object {\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(FooDetector::class.java, Scope.JAVA_FILE_SCOPE))\n    }\n}",
        )
    };
    // Not imported, another package: the issue gets no detector, and the inventory says why.
    let g = scan("class-1", &[("a/Foo.kt", &foo), ("b/Real.kt", &real(&[]))]);
    assert_eq!(g.model.issues[0].detector, None, "bound to a class of another package");
    assert!(diags(&g, DiagKind::Unsupported).iter().any(|d| d.contains("detector class: `FooDetector`")), "{:?}", diags(&g, DiagKind::Unsupported));
    // Imported: bound.
    let g = scan("class-2", &[("a/Foo.kt", &foo), ("b/Real.kt", &real(&["com.a.FooDetector"]))]);
    assert!(g.model.issues[0].detector.is_some());
    assert!(g.files.contains_key("foo_detector.rs"));
}

#[test]
fn a_constant_that_a_supertype_may_provide_is_unresolved_not_the_top_level_one() {
    let base = "open class Base {\n    companion object { const val PRIO_ID = \"FromBaseCompanion\" }\n}\nconst val PRIO_ID = \"TopLevel\"\n";
    let holder = |supers: &str| {
        format!(
            "{base}class Det : Detector(), SourceCodeScanner {{\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {{}}\n}}\nobject Holder{supers} {{\n    val ISSUE = Issue.create(id = PRIO_ID, briefDescription = \"b\", explanation = \"e\", category = Category.CORRECTNESS, priority = 5, severity = Severity.WARNING, implementation = Implementation(Det::class.java, Scope.JAVA_FILE_SCOPE))\n}}\n"
        )
    };
    let err = id_of("inherit-1", &[("A.kt", kt("p", &[], &holder(" : Base()")))]).unwrap_err();
    assert!(err.contains("inherited scope not followed"), "{err}");
    // Without a supertype the top-level constant is what Kotlin reads; a lint base type brings no constants.
    assert_eq!(id_of("inherit-2", &[("A.kt", kt("p", &[], &holder("")))]), Ok("TopLevel".into()));
    assert_eq!(id_of("inherit-3", &[("A.kt", kt("p", &[], &holder(" : Detector()")))]), Ok("TopLevel".into()));
    // A constant of the class itself (or its companion) is found before the supertype is considered.
    let own = "open class Base\nclass Det : Detector(), SourceCodeScanner {\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}\n}\nobject Holder : Base() {\n    const val OWN = \"Own\"\n    val ISSUE = Issue.create(id = OWN, briefDescription = \"b\", explanation = \"e\", category = Category.CORRECTNESS, priority = 5, severity = Severity.WARNING, implementation = Implementation(Det::class.java, Scope.JAVA_FILE_SCOPE))\n}\n";
    assert_eq!(id_of("inherit-4", &[("A.kt", kt("p", &[], own))]), Ok("Own".into()));
}

#[test]
fn a_delegated_scanner_blocks_the_starter() {
    let src = kt(
        "p",
        &[],
        "class R : IssueRegistry() { override val issues = listOf(DelegDetector.A) }\nclass DelegDetector : Detector(), SourceCodeScanner by OtherScanner() {\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}\n    companion object {\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(DelegDetector::class.java, Scope.JAVA_FILE_SCOPE))\n    }\n}",
    );
    let g = scan("deleg", &[("A.kt", &src)]);
    assert!(g.files.keys().all(|k| !k.ends_with(".rs")), "{:?}", g.files.keys());
    let un = diags(&g, DiagKind::Unsupported);
    assert!(un.iter().any(|d| d.starts_with("A.kt:") && d.contains("delegated")), "{un:#?}");
    // Not delegated: the same class gets its starter.
    let g = scan("deleg-control", &[("A.kt", &src.replace(" by OtherScanner()", ""))]);
    assert!(g.files.contains_key("deleg_detector.rs"));
}

#[test]
fn a_callback_overridden_twice_is_an_unsupported_shape_whatever_the_order() {
    let three = "override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}";
    let two = "override fun visitMethodCall(context: JavaContext, node: UCallExpression) {}";
    for (name, members) in [("three then two", format!("{three}\n    {two}")), ("two then three", format!("{two}\n    {three}"))] {
        let src = format!(
            "{HEADER}class R : IssueRegistry() {{ override val issues = listOf(D.A) }}\nclass D : Detector(), SourceCodeScanner {{\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    {members}\n    companion object {{\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))\n    }}\n}}\n"
        );
        let g = scan("twice", &[("A.kt", &src)]);
        assert!(!g.files.contains_key("d.rs"), "{name}: a starter was written");
        assert!(diags(&g, DiagKind::Unsupported).iter().any(|d| d.contains("`visitMethodCall` is overridden more than once")), "{name}: {:?}", diags(&g, DiagKind::Unsupported));
    }
}

// --- Manifest scope and the attribute starter's `applies_to` -------------------------------------------

/// An XML attribute detector `X` with one issue, in the given scope, with `members` added.
fn xml_detector(base: &str, scope: &str, members: &str) -> String {
    format!(
        "{HEADER}class R : IssueRegistry() {{ override val issues = listOf(X.A) }}\nclass X : {base} {{\n    {members}\n    override fun getApplicableAttributes() = listOf(\"a\")\n    override fun visitAttribute(context: XmlContext, attribute: Attr) {{}}\n    companion object {{\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(X::class.java, {scope}))\n    }}\n}}\n"
    )
}

const VALUES_ONLY: &str = "override fun appliesTo(folderType: ResourceFolderType): Boolean = folderType == ResourceFolderType.VALUES";

fn applies_to_of(name: &str, src: &str) -> (Generated, String) {
    let g = scan(name, &[("A.kt", src)]);
    let rs = g.files.get("x.rs").cloned().unwrap_or_default();
    (g, rs)
}

#[test]
fn a_scope_that_includes_the_manifest_adds_it_to_applies_to() {
    // The reported case A: `appliesTo` filters resource folders only; lint visits the manifest for that scope too.
    let (_, rs) = applies_to_of("man-a", &xml_detector("Detector(), XmlScanner", "EnumSet.of(Scope.MANIFEST, Scope.RESOURCE_FILE)", VALUES_ONLY));
    assert!(rs.contains("&[XmlKind::Values, XmlKind::Manifest]"), "{rs}");
    // `Scope.ALL` includes the manifest, `MANIFEST_AND_RESOURCE_SCOPE` too; the others do not.
    for scope in ["Scope.ALL", "Scope.MANIFEST_AND_RESOURCE_SCOPE"] {
        let (_, rs) = applies_to_of("man-all", &xml_detector("Detector(), XmlScanner", scope, VALUES_ONLY));
        assert!(rs.contains("&[XmlKind::Values, XmlKind::Manifest]"), "{scope}: {rs}");
    }
    let (_, rs) = applies_to_of("man-none", &xml_detector("Detector(), XmlScanner", "Scope.RESOURCE_FILE_SCOPE", VALUES_ONLY));
    assert!(rs.contains("&[XmlKind::Values]\n") && !rs.contains("Manifest"), "{rs}");
}

#[test]
fn a_manifest_only_scope_lists_the_manifest_alone() {
    // The reported case B: no `appliesTo`, a manifest-only scope: not greenlight's default of every resource folder.
    let (g, rs) = applies_to_of("man-b", &xml_detector("Detector(), XmlScanner", "Scope.MANIFEST_SCOPE", ""));
    assert!(rs.contains("fn applies_to(&self) -> &'static [XmlKind] {\n        &[XmlKind::Manifest]\n    }"), "{rs}");
    assert!(!rs.contains("greenlight's default"), "{rs}");
    assert!(!diags(&g, DiagKind::Note).iter().any(|n| n.contains("appliesTo")), "{:?}", diags(&g, DiagKind::Note));
    // An `appliesTo` that filters folders does not change a manifest-only detector.
    let (_, rs) = applies_to_of("man-b2", &xml_detector("Detector(), XmlScanner", "Scope.MANIFEST_SCOPE", VALUES_ONLY));
    assert!(rs.contains("&[XmlKind::Manifest]") && !rs.contains("XmlKind::Values"), "{rs}");
}

#[test]
fn a_default_applies_to_that_is_a_guess_is_in_the_inventory_not_only_in_a_comment() {
    // `Detector` accepts every folder type; `ResourceXmlDetector` every one but `raw`; greenlight's default takes `raw`.
    let (g, rs) = applies_to_of("man-c1", &xml_detector("Detector(), XmlScanner", "Scope.RESOURCE_FILE_SCOPE", ""));
    assert!(rs.contains("`appliesTo` is not overridden"), "{rs}");
    let notes = diags(&g, DiagKind::Note);
    assert!(notes.iter().any(|n| n.starts_with("A.kt:") && n.contains("`appliesTo` is not overridden") && n.contains("`Detector.appliesTo`")), "{notes:#?}");
    let (g, _) = applies_to_of("man-c2", &xml_detector("ResourceXmlDetector()", "Scope.RESOURCE_FILE_SCOPE", ""));
    assert!(diags(&g, DiagKind::Note).iter().any(|n| n.contains("`ResourceXmlDetector.appliesTo`") && n.contains("`raw`")), "{:?}", diags(&g, DiagKind::Note));
    // A detector that overrides it, or `LayoutDetector` (layouts only, read from lint-api), has no such note.
    let (g, _) = applies_to_of("man-c3", &xml_detector("Detector(), XmlScanner", "Scope.RESOURCE_FILE_SCOPE", VALUES_ONLY));
    assert!(!diags(&g, DiagKind::Note).iter().any(|n| n.contains("`appliesTo` is not overridden")));
    let (g, _) = applies_to_of("man-c4", &xml_detector("LayoutDetector()", "Scope.RESOURCE_FILE_SCOPE", ""));
    assert!(!diags(&g, DiagKind::Note).iter().any(|n| n.contains("`appliesTo` is not overridden")));
    // With the manifest in scope and no `appliesTo`, the kinds are spelled out with it: `raw` only for a plain `Detector`.
    let (_, rs) = applies_to_of("man-d1", &xml_detector("Detector(), XmlScanner", "EnumSet.of(Scope.MANIFEST, Scope.RESOURCE_FILE)", ""));
    assert!(rs.contains("XmlKind::Raw") && rs.contains("XmlKind::Manifest]"), "{rs}");
    let (_, rs) = applies_to_of("man-d2", &xml_detector("ResourceXmlDetector()", "EnumSet.of(Scope.MANIFEST, Scope.RESOURCE_FILE)", ""));
    assert!(!rs.contains("XmlKind::Raw") && rs.contains("XmlKind::Manifest]"), "{rs}");
}

#[test]
fn issues_of_one_detector_that_disagree_about_the_manifest_are_flagged() {
    let src = format!(
        "{HEADER}class R : IssueRegistry() {{ override val issues = listOf(X.A, X.B) }}\nclass X : Detector(), XmlScanner {{\n    {VALUES_ONLY}\n    override fun getApplicableAttributes() = listOf(\"a\")\n    override fun visitAttribute(context: XmlContext, attribute: Attr) {{}}\n    companion object {{\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(X::class.java, Scope.MANIFEST_SCOPE))\n        val B = Issue.create(\"B\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(X::class.java, Scope.RESOURCE_FILE_SCOPE))\n    }}\n}}\n"
    );
    let (g, rs) = applies_to_of("man-e", &src);
    assert!(diags(&g, DiagKind::Unresolved).iter().any(|u| u.contains("disagree about the manifest scope")), "{:?}", diags(&g, DiagKind::Unresolved));
    assert!(rs.contains("compile_error!(\"lint_scaffold: manifest scope unresolved at A.kt:"), "{rs}");
    // A scope the scaffold does not know cannot be said to leave the manifest out.
    let (g, rs) = applies_to_of("man-f", &xml_detector("Detector(), XmlScanner", "Scope.SOMETHING_NEW", VALUES_ONLY));
    assert!(diags(&g, DiagKind::Unresolved).iter().any(|u| u.contains("`Scope.SOMETHING_NEW` is not a scope the scaffold knows")), "{:?}", diags(&g, DiagKind::Unresolved));
    assert!(rs.contains("compile_error!"), "{rs}");
}

// --- `Issue.create` overloads, quick fixes, docs -------------------------------------------------------

#[test]
fn the_overload_with_defaults_gets_lints_defaults_marked_as_defaulted() {
    // lint-api's `Issue.create(id, briefDescription, explanation, implementation, moreInfo = null,
    // category = CORRECTNESS, priority = 5, severity = WARNING, enabledByDefault = true, …)`.
    for (name, call) in [
        ("positional", "Issue.create(\"C\", \"b\", \"e\", Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))"),
        ("named", "Issue.create(id = \"C\", briefDescription = \"b\", explanation = \"e\", implementation = Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))"),
    ] {
        let g = scan("defaults", &[("A.kt", &one_detector("", &format!("        val A = {call}"), "D.A"))]);
        let i = &g.model.issues[0];
        assert_eq!((i.category.clone().unwrap().rust, i.priority.clone().unwrap(), i.severity.clone().unwrap().rust, i.enabled_by_default.clone().unwrap()), ("CORRECTNESS", 5, "Warning", true), "{name}");
        assert_eq!(i.defaulted.iter().map(|d| d.0).collect::<Vec<_>>(), ["category", "priority", "severity"], "{name}");
        let md = &g.files["INVENTORY.md"];
        assert_eq!(md.matches("**defaulted**").count(), 3, "{name}:\n{md}");
        assert_eq!(diags(&g, DiagKind::Note).iter().filter(|n| n.contains("lint's `Issue.create` overload defaults it")).count(), 3, "{name}");
        let rs = &g.files["d.rs"];
        assert!(!rs.contains("compile_error!") && rs.matches("// lint's default: not written in the Kotlin").count() == 3, "{name}: {rs}");
    }
    // Only what is left out is defaulted; what is written is read as written.
    let g = scan("defaults2", &[("A.kt", &one_detector("", "        val A = Issue.create(\"C\", \"b\", \"e\", Implementation(D::class.java, Scope.JAVA_FILE_SCOPE), severity = Severity.ERROR)", "D.A"))]);
    let i = &g.model.issues[0];
    assert_eq!((i.severity.clone().unwrap().rust, i.defaulted.iter().map(|d| d.0).collect::<Vec<_>>()), ("Error", vec!["category", "priority"]));
    // A call with an argument of no shape the scaffold knows is not guessed at: which overload it is, is not known.
    let g = scan("defaults3", &[("A.kt", &one_detector("", "        val A = Issue.create(\"C\", \"b\", \"e\", Implementation(D::class.java, Scope.JAVA_FILE_SCOPE), mystery.thing)", "D.A"))]);
    let i = &g.model.issues[0];
    assert!(i.category.is_err() && i.priority.is_err() && i.severity.is_err() && i.defaulted.is_empty());
    assert!(i.category.as_ref().unwrap_err().reason.contains("argument `category` not found"));
}

#[test]
fn a_quick_fix_is_listed_but_does_not_block_the_starter() {
    let src = kt(
        "p",
        &[],
        "class R : IssueRegistry() { override val issues = listOf(D.A) }\nclass D : Detector(), SourceCodeScanner {\n    override fun getApplicableMethodNames() = listOf(\"a\")\n    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {\n        context.report(D.A, node, context.getLocation(node), \"m\", LintFix.create().replace().text(\"a\").with(\"b\").build())\n    }\n    companion object {\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))\n    }\n}",
    );
    let g = scan("fix", &[("A.kt", &src)]);
    assert!(g.files.contains_key("d.rs"), "a quick fix held the starter back");
    assert!(diags(&g, DiagKind::Unsupported).iter().any(|u| u.contains("quick fix")), "{:?}", diags(&g, DiagKind::Unsupported));
    // The docs say so, and give the parity command with flags `greenlight parity` has.
    let docs = std::fs::read_to_string(manifest("docs/CUSTOM-RULES.md")).unwrap();
    assert!(docs.contains("does not hold the starter back"), "the docs must say a quick fix does not block the starter");
    assert!(!docs.contains("quick fixes, is listed under"), "the old sentence is still there");
    let cli = std::fs::read_to_string(manifest("src/cli.rs")).unwrap();
    let cmd = docs.lines().skip_while(|l| !l.contains("parity path/to/project --custom")).take(2).collect::<Vec<_>>().join(" ");
    for flag in ["--custom", "--lint-report", "--only"] {
        assert!(cmd.contains(flag), "the docs' parity example lacks {flag}: {cmd}");
        assert!(cli.contains(&format!("\"{flag}\"")), "greenlight parity has no {flag}");
    }
}

// --- Issue #222: UAST handlers, Gradle scanners, explicit enum imports ------------------------------

#[test]
fn uast_handler_generates_applicable_types_and_visitor_stubs() {
    let src = kt(
        "p",
        &["com.android.tools.lint.client.api.UElementHandler", "org.jetbrains.uast.*"],
        "class R : IssueRegistry() { override val issues = listOf(U.A) }
class U : Detector(), SourceCodeScanner {
    override fun getApplicableUastTypes(): List<Class<out UElement>> =
        listOf(UClass::class.java, UMethod::class.java, UAnnotation::class.java, org.jetbrains.uast.UCallExpression::class.java)

    override fun createUastHandler(context: JavaContext): UElementHandler {
        return object : UElementHandler() {
            override fun visitClass(node: UClass) {}
            override fun visitMethod(node: UMethod) {}
            override fun visitAnnotation(node: UAnnotation) {}
            override fun visitCallExpression(node: UCallExpression) {}
        }
    }

    companion object {
        val A = Issue.create(\"UastCheck\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(U::class.java, Scope.JAVA_FILE_SCOPE))
    }
}",
    );
    let g = scan("uast-ok", &[("U.kt", &src)]);
    let rs = &g.files["u.rs"];
    assert!(!rs.contains("compile_error!"), "{rs}");
    assert!(rs.contains("fn applicable_uast_types(&self) -> &'static [Uast] {\n        &[Uast::Class, Uast::Method, Uast::Annotation, Uast::CallExpression]\n    }"), "{rs}");
    for stub in [
        "fn visit_class(&self, cx: &mut JavaContext, class: u32)",
        "fn visit_method(&self, cx: &mut JavaContext, function: u32)",
        "fn visit_annotation(&self, cx: &mut JavaContext, entry: u32)",
        "fn visit_call_expression(&self, cx: &mut JavaContext, call: u32)",
    ] {
        assert!(rs.contains(stub), "missing {stub}:\n{rs}");
    }
    assert!(diags(&g, DiagKind::Unsupported).is_empty(), "{:?}", diags(&g, DiagKind::Unsupported));
}

#[test]
fn uast_handler_rejects_unsupported_types_collisions_and_non_inline_handlers() {
    let uast_det = |types: &str, handler: &str| {
        kt(
            "p",
            &["com.android.tools.lint.client.api.UElementHandler", "org.jetbrains.uast.*"],
            &format!(
                "class R : IssueRegistry() {{ override val issues = listOf(D.A) }}\nclass D : Detector(), SourceCodeScanner {{\n    {types}\n    {handler}\n    companion object {{\n        val A = Issue.create(\"A\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.WARNING, Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))\n    }}\n}}"
            ),
        )
    };
    let cases: &[(&str, &str, &str, &str)] = &[
        (
            "unsupported UAST type",
            "override fun getApplicableUastTypes() = listOf(ULambdaExpression::class.java)",
            "override fun createUastHandler(context: JavaContext) = object : UElementHandler() { override fun visitLambdaExpression(node: ULambdaExpression) {} }",
            "`ULambdaExpression` has no unambiguous counterpart",
        ),
        (
            "ambiguous UVariable",
            "override fun getApplicableUastTypes() = listOf(UVariable::class.java)",
            "override fun createUastHandler(context: JavaContext) = object : UElementHandler() { override fun visitVariable(node: UVariable) {} }",
            "`UVariable` has no unambiguous counterpart",
        ),
        (
            "colliding visitField and visitLocalVariable",
            "override fun getApplicableUastTypes() = listOf(UField::class.java, ULocalVariable::class.java)",
            "override fun createUastHandler(context: JavaContext) = object : UElementHandler() {\n        override fun visitField(node: UField) {}\n        override fun visitLocalVariable(node: ULocalVariable) {}\n    }",
            "collides with `visitField`",
        ),
        (
            "incomplete UAST pair",
            "override fun getApplicableUastTypes() = listOf(UClass::class.java)",
            "",
            "UAST handler is incomplete",
        ),
        (
            "non-inline handler",
            "override fun getApplicableUastTypes() = listOf(UClass::class.java)",
            "override fun createUastHandler(context: JavaContext): UElementHandler = HelperHandler(context)",
            "does not return an inline `object : UElementHandler()",
        ),
        (
            "mismatched visitor not in applicable types",
            "override fun getApplicableUastTypes() = listOf(UClass::class.java)",
            "override fun createUastHandler(context: JavaContext) = object : UElementHandler() { override fun visitMethod(node: UMethod) {} }",
            "not listed by `getApplicableUastTypes`",
        ),
    ];
    for (name, types, handler, expect) in cases {
        let src = uast_det(types, handler);
        let g = scan("uast-bad", &[("D.kt", &src)]);
        assert!(!g.files.contains_key("d.rs"), "{name}: starter should not be generated:\n{}", g.files.get("d.rs").cloned().unwrap_or_default());
        assert!(diags(&g, DiagKind::Unsupported).iter().any(|d| d.contains(expect)), "{name}: expected {expect:?} in {:?}", diags(&g, DiagKind::Unsupported));
    }

    // An unresolved external constant in `getApplicableUastTypes` produces a `compile_error!` placeholder.
    let ext = uast_det(
        "override fun getApplicableUastTypes() = EXTERNAL_TYPES",
        "override fun createUastHandler(context: JavaContext) = object : UElementHandler() { override fun visitClass(node: UClass) {} }",
    );
    let g = scan("uast-unres", &[("D.kt", &ext)]);
    let rs = &g.files["d.rs"];
    assert!(rs.contains("compile_error!(\"lint_scaffold: getApplicableUastTypes unresolved"), "{rs}");
    assert!(diags(&g, DiagKind::Unresolved).iter().any(|d| d.contains("getApplicableUastTypes:")), "{:?}", diags(&g, DiagKind::Unresolved));
}

#[test]
fn gradle_scanner_generates_starters_for_dependency_callbacks_and_blocks_unsupported_dsls() {
    let gradle_det = |body: &str| {
        kt(
            "p",
            &[],
            &format!(
                "class R : IssueRegistry() {{ override val issues = listOf(G.A) }}\nclass G : Detector(), GradleScanner {{\n{body}\n    companion object {{\n        private val DEP_BLOCKS = setOf(\"dependencies\", \"constraints\", \"declarativeDependencies\")\n        val A = Issue.create(\"GradleDep\", \"b\", \"e\", Category.CORRECTNESS, 5, Severity.ERROR, Implementation(G::class.java, Scope.GRADLE_SCOPE))\n    }}\n}}"
            ),
        )
    };

    // Supported: dependency property assignment + method call.
    let ok_src = gradle_det(
        "    override fun checkDslPropertyAssignment(
        context: GradleContext, property: String, value: String, parent: String,
        parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any,
    ) {
        if (parent !in DEP_BLOCKS) return
    }
    override fun checkMethodCall(
        context: GradleContext, statement: String, parent: String?, parentParent: String?,
        namedArguments: Map<String, String>, unnamedArguments: List<String>, cookie: Any,
    ) {
        if (parent != \"dependencies\" && parentParent != \"dependencies\") return
    }",
    );
    let g = scan("gradle-ok", &[("G.kt", &ok_src)]);
    let rs = &g.files["g.rs"];
    assert!(!rs.contains("compile_error!"), "{rs}");
    assert!(rs.contains("fn wants_gradle_dependencies(&self) -> bool {\n        true\n    }"), "{rs}");
    assert!(rs.contains("fn check_dsl_property_assignment(&self, cx: &mut GradleContext, dep: &GradleDependency)"), "{rs}");
    assert!(rs.contains("fn wants_gradle_method_calls(&self) -> bool {\n        true\n    }"), "{rs}");
    assert!(rs.contains("fn check_method_call(&self, cx: &mut GradleContext, call: &GradleMethodCall)"), "{rs}");
    assert!(diags(&g, DiagKind::Unsupported).is_empty(), "{:?}", diags(&g, DiagKind::Unsupported));
    assert!(diags(&g, DiagKind::Note).iter().any(|n| n.contains("build.gradle.kts")), "{:?}", diags(&g, DiagKind::Note));

    // Unsupported DSLs, dynamic expressions, and unsupported callbacks.
    let bad_cases: &[(&str, &str, &str)] = &[
        (
            "android DSL block",
            "    override fun checkDslPropertyAssignment(context: GradleContext, property: String, value: String, parent: String, parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any) { if (parent == \"android\") return }",
            "Gradle DSL block `android`",
        ),
        (
            "defaultConfig in set",
            "    override fun checkDslPropertyAssignment(context: GradleContext, property: String, value: String, parent: String, parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any) { if (parent in setOf(\"defaultConfig\", \"buildTypes\")) return }",
            "Gradle DSL block `defaultConfig`",
        ),
        (
            "when on parent for plugins",
            "    override fun checkMethodCall(context: GradleContext, statement: String, parent: String?, parentParent: String?, namedArguments: Map<String, String>, unnamedArguments: List<String>, cookie: Any) { when (parent) { \"plugins\" -> return } }",
            "Gradle DSL block `plugins`",
        ),
        (
            "android DSL property minSdk",
            "    override fun checkDslPropertyAssignment(context: GradleContext, property: String, value: String, parent: String, parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any) { if (property == \"minSdk\") return }",
            "Gradle DSL property `minSdk`",
        ),
        (
            "dynamic block call",
            "    override fun checkDslPropertyAssignment(context: GradleContext, property: String, value: String, parent: String, parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any) { if (parent == computeBlock()) return }",
            "dynamic or unresolved expression",
        ),
        (
            "dynamic predicate startsWith",
            "    override fun checkMethodCall(context: GradleContext, statement: String, parent: String?, parentParent: String?, namedArguments: Map<String, String>, unnamedArguments: List<String>, cookie: Any) { if (parent?.startsWith(\"dep\") == true) return }",
            "dynamic predicate `startsWith",
        ),
        (
            "visitBuildScript",
            "    override fun visitBuildScript(context: Context) {}",
            "Gradle `visitBuildScript` is not in greenlight::api::lint",
        ),
        (
            "wrong param count",
            "    override fun checkMethodCall(context: GradleContext, statement: String) {}",
            "does not take a recognised `GradleScanner` parameter list",
        ),
    ];
    for (name, body, expect) in bad_cases {
        let src = gradle_det(body);
        let g = scan("gradle-bad", &[("G.kt", &src)]);
        assert!(!g.files.contains_key("g.rs"), "{name}: starter should not be generated:\n{}", g.files.get("g.rs").cloned().unwrap_or_default());
        assert!(diags(&g, DiagKind::Unsupported).iter().any(|d| d.contains(expect)), "{name}: expected {expect:?} in {:?}", diags(&g, DiagKind::Unsupported));
    }
}

#[test]
fn explicit_imports_of_category_and_severity_resolve_as_bare_constants() {
    let src = kt(
        "p",
        &[
            "com.android.tools.lint.detector.api.Category.CORRECTNESS",
            "com.android.tools.lint.detector.api.Category.Companion.SECURITY",
            "com.android.tools.lint.detector.api.Severity.ERROR",
            "com.android.tools.lint.detector.api.Severity.FATAL as FAT",
            "com.android.tools.lint.detector.api.Scope.JAVA_FILE_SCOPE",
        ],
        "class R : IssueRegistry() { override val issues = listOf(D.A, D.B) }
class D : Detector(), SourceCodeScanner {
    override fun getApplicableMethodNames() = listOf(\"a\")
    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}
    companion object {
        val A = Issue.create(\"A\", \"b\", \"e\", CORRECTNESS, 6, ERROR, Implementation(D::class.java, JAVA_FILE_SCOPE))
        val B = Issue.create(id = \"B\", briefDescription = \"b\", explanation = \"e\", category = SECURITY, priority = 7, severity = FAT, implementation = Implementation(D::class.java, JAVA_FILE_SCOPE))
    }
}",
    );
    let g = scan("enum-imp-ok", &[("D.kt", &src)]);
    assert_eq!(g.model.issues.len(), 2);
    assert_eq!(g.model.issues[0].category.as_ref().unwrap().rust, "CORRECTNESS");
    assert_eq!(g.model.issues[0].severity.as_ref().unwrap().rust, "Error");
    assert_eq!(g.model.issues[1].category.as_ref().unwrap().rust, "SECURITY");
    assert_eq!(g.model.issues[1].severity.as_ref().unwrap().lint, "FATAL");
    assert_eq!(g.model.issues[1].severity.as_ref().unwrap().rust, "Error");
    let rs = &g.files["d.rs"];
    assert!(!rs.contains("compile_error!"), "{rs}");

    // Genuinely unknown, unimported, or wrong-package values stay unresolved placeholders.
    let bad = kt(
        "p",
        &[
            "com.example.Category.CORRECTNESS",
            "com.android.tools.lint.detector.api.Severity.IGNORE",
        ],
        "class R : IssueRegistry() { override val issues = listOf(D.A) }
class D : Detector(), SourceCodeScanner {
    override fun getApplicableMethodNames() = listOf(\"a\")
    override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {}
    companion object {
        val A = Issue.create(id = \"A\", briefDescription = \"b\", explanation = \"e\", category = CORRECTNESS, priority = 5, severity = IGNORE, implementation = Implementation(D::class.java, Scope.JAVA_FILE_SCOPE))
    }
}",
    );
    let g = scan("enum-imp-bad", &[("D.kt", &bad)]);
    assert!(g.model.issues[0].category.is_err(), "wrong package must stay unresolved");
    assert!(g.model.issues[0].severity.is_err(), "Severity.IGNORE has no greenlight equivalent");
    let rs = &g.files["d.rs"];
    assert_eq!(rs.matches("compile_error!").count(), 2, "{rs}");
}
