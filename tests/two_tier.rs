//! Two CI jobs, one baseline: a fast job runs greenlight alone, a deep job adds the real tools'
//! reports (`--import-lint`, `[import]`). The baseline marks the entries a report brought in
//! (`GuardedBy @lint 1033cc4f`); a run that read no report of that tool holds them (neither matched
//! nor gone) and every rewrite carries them, so the fast job leaves the deep job's entries alone.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "support/jar.rs"]
mod jar_support;

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "").output().expect("run greenlight")
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// One Kotlin file: an empty function (detekt's `EmptyFunctionBlock`, which greenlight runs), a
/// line where lint's `DefaultLocale` (ported, on) reports nothing natively, and a line lint's
/// `GuardedBy` (off by default) reports on. `lint.xml` is a lint report of the last two.
fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-two-tier-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/main/java/a")).unwrap();
    std::fs::write(
        dir.join("src/main/java/a/Foo.kt"),
        "package a\n\nclass Foo {\n    fun f() {\n    }\n\n    fun g(x: Int): String = x.toString()\n\n    fun h(): Int = synchronized(this) { 1 }\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("greenlight.toml"), "baseline = \"greenlight-baseline.txt\"\n").unwrap();
    std::fs::write(dir.join("lint.xml"), lint_report(&[GUARDED_BY, DEFAULT_LOCALE])).unwrap();
    dir
}

const GUARDED_BY: &str = r#"<issue id="GuardedBy" severity="Error" message="Access guarded by lock" category="Correctness" priority="5"><location file="src/main/java/a/Foo.kt" line="9" column="20"/></issue>"#;
const DEFAULT_LOCALE: &str = r#"<issue id="DefaultLocale" severity="Warning" message="Implicitly using the default locale" category="Correctness" priority="6"><location file="src/main/java/a/Foo.kt" line="7" column="31"/></issue>"#;

fn lint_report(issues: &[&str]) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<issues format=\"6\" by=\"lint 8.7.0\">\n{}\n</issues>\n", issues.join("\n"))
}

/// The baseline the deep job writes: lint's two findings marked, greenlight's own not.
const MARKED: &str = "# greenlight baseline v1\nsrc/main/java/a/Foo.kt\n  DefaultLocale @lint a88e0454\n  EmptyFunctionBlock 0a22f9d0\n  GuardedBy @lint 1033cc4f\n";

/// The same entries as v0.3.0 wrote them, with no markers.
const UNMARKED: &str = "# greenlight baseline v1\nsrc/main/java/a/Foo.kt\n  DefaultLocale a88e0454\n  EmptyFunctionBlock 0a22f9d0\n  GuardedBy 1033cc4f\n";

const NATIVE_ONLY: &str = "# greenlight baseline v1\nsrc/main/java/a/Foo.kt\n  EmptyFunctionBlock 0a22f9d0\n";

fn baseline_of(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("greenlight-baseline.txt")).unwrap()
}

#[test]
fn the_deep_job_marks_the_entries_its_report_brought_in() {
    let dir = project("marks");
    let o = run(&["baseline", s(&dir), "--import-lint", s(&dir.join("lint.xml"))]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED);
    // With the report, every entry is matched.
    let o = run(&["check", s(&dir), "--import-lint", s(&dir.join("lint.xml")), "--strict"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("0 new findings (0 errors), 3 in the baseline\n"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_fast_job_leaves_imported_entries_alone() {
    let dir = project("fast");
    let bl = dir.join("greenlight-baseline.txt");
    let foo = dir.join("src/main/java/a/Foo.kt");
    // No report at all, and one `[import]` names that is not there.
    let missing = dir.join("absent.toml");
    std::fs::write(&missing, "baseline = \"greenlight-baseline.txt\"\n\n[import]\nlint = [\"build/lint-results.xml\"]\n").unwrap();
    for config in [&[][..], &["--config", s(&missing)][..]] {
        std::fs::write(&bl, MARKED).unwrap();
        let o = run(&[&["check", s(&dir)][..], config].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        // Held: neither matched nor reported gone.
        assert!(stderr(&o).contains("0 new findings (0 errors), 1 in the baseline\n"), "{}", stderr(&o));
        let o = run(&[&["check", s(&dir), "--strict"][..], config].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        let o = run(&[&["check", s(&foo), "--root", s(&dir), "--strict"][..], config].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));

        let o = run(&[&["baseline", s(&dir)][..], config].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(stderr(&o).contains("keeping 2 entries of reports this run did not read"), "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), MARKED);
        let o = run(&[&["baseline", s(&dir), "--prune"][..], config].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(stderr(&o).contains("pruned 0 stale baseline entries (3 remaining)"), "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), MARKED);
        let o = run(&[&["baseline", "--update", s(&foo), "--root", s(&dir)][..], config].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), MARKED);
        let o = run(&[&["baseline", "--prune", s(&foo), "--root", s(&dir)][..], config].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), MARKED);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_the_report_a_fixed_imported_finding_is_gone_and_pruned() {
    let dir = project("fixed");
    let bl = dir.join("greenlight-baseline.txt");
    let report = dir.join("lint-now.xml");
    // GuardedBy (off by default) fixed; then DefaultLocale (ported, silent natively there) fixed.
    for (left, kept) in [(DEFAULT_LOCALE, "  DefaultLocale @lint a88e0454\n"), (GUARDED_BY, "  GuardedBy @lint 1033cc4f\n")] {
        std::fs::write(&report, lint_report(&[left])).unwrap();
        let after = NATIVE_ONLY.to_string() + kept;
        let after = {
            // Rule lines sorted by rule.
            let mut lines: Vec<&str> = after.lines().collect();
            lines[2..].sort();
            lines.join("\n") + "\n"
        };
        std::fs::write(&bl, MARKED).unwrap();
        let o = run(&["check", s(&dir), "--import-lint", s(&report)]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(stderr(&o).contains("0 new findings (0 errors), 2 in the baseline, 1 baseline entries no longer found"), "{}", stderr(&o));
        let o = run(&["check", s(&dir), "--import-lint", s(&report), "--strict"]);
        assert_eq!(code(&o), 1, "{}", stderr(&o));
        let o = run(&["baseline", s(&dir), "--prune", "--import-lint", s(&report)]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(stderr(&o).contains("pruned 1 stale baseline entries (2 remaining)"), "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), after);
        std::fs::write(&bl, MARKED).unwrap();
        let o = run(&["baseline", s(&dir), "--import-lint", s(&report)]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), after);
        // And the fast job keeps what is left.
        let o = run(&["check", s(&dir), "--strict"]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rule_ported_later_matches_its_marked_entry_and_the_rewrite_unmarks_it() {
    let dir = project("ported");
    let report = dir.join("detekt.xml");
    std::fs::write(
        &report,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<checkstyle version=\"4.3\">\n<file name=\"src/main/java/a/Foo.kt\">\n\t<error line=\"4\" column=\"13\" severity=\"error\" message=\"This empty block of code can be removed.\" source=\"detekt.EmptyFunctionBlock\" />\n</file>\n</checkstyle>\n",
    )
    .unwrap();
    // While greenlight did not run the rule, its finding came from detekt's report.
    let o = run(&["baseline", s(&dir), "--only", "DefaultLocale", "--import-detekt", s(&report)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let marked = "# greenlight baseline v1\nsrc/main/java/a/Foo.kt\n  EmptyFunctionBlock @detekt 0a22f9d0\n";
    assert_eq!(baseline_of(&dir), marked);
    // Now it runs: its own finding matches the marked entry, with no report read.
    let o = run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--strict"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("0 new findings (0 errors), 1 in the baseline\n"), "{}", stderr(&o));
    let o = run(&["baseline", s(&dir), "--only", "EmptyFunctionBlock"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), NATIVE_ONLY);
    // `--prune` marks a matched entry by what found it, too.
    std::fs::write(dir.join("greenlight-baseline.txt"), marked).unwrap();
    let o = run(&["baseline", s(&dir), "--only", "EmptyFunctionBlock", "--prune"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), NATIVE_ONLY);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unmarked_baseline_behaves_as_before() {
    let dir = project("unmarked");
    let bl = dir.join("greenlight-baseline.txt");
    std::fs::write(&bl, UNMARKED).unwrap();
    // With the report, it holds what it held.
    let o = run(&["check", s(&dir), "--import-lint", s(&dir.join("lint.xml")), "--strict"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // Without, its entries of the report's findings are gone, as before markers.
    let o = run(&["check", s(&dir)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("1 in the baseline, 2 baseline entries no longer found (run `greenlight baseline` to drop them)"), "{}", stderr(&o));
    let o = run(&["check", s(&dir), "--strict"]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    let o = run(&["baseline", s(&dir), "--prune"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), NATIVE_ONLY);
    std::fs::write(&bl, UNMARKED).unwrap();
    let o = run(&["baseline", s(&dir)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(!stderr(&o).contains("keeping"), "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), NATIVE_ONLY);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn baseline_import_keeps_the_markers_of_the_baseline_it_adds_to() {
    let dir = project("import");
    std::fs::write(dir.join("greenlight-baseline.txt"), MARKED).unwrap();
    std::fs::write(
        dir.join("detekt-baseline.xml"),
        "<?xml version=\"1.0\" ?>\n<SmellBaseline>\n  <ManuallySuppressedIssues/>\n  <CurrentIssues>\n    <ID>MagicNumber:Foo.kt$Foo$42</ID>\n  </CurrentIssues>\n</SmellBaseline>\n",
    )
    .unwrap();
    let o = run(&["baseline", s(&dir), "--import", "detekt-baseline.xml"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_entries_of_rules_that_need_types_do_not_stop_a_rewrite_without_types() {
    // `UnusedVariable` needs types; its entry came from detekt's report, which this run did not
    // read: carried, so `--no-types` has nothing to refuse.
    let dir = project("types");
    let marked = MARKED.replace("  GuardedBy", "  UnusedVariable @detekt 0000002a\n  GuardedBy");
    std::fs::write(dir.join("greenlight-baseline.txt"), &marked).unwrap();
    let o = run(&["baseline", s(&dir), "--no-types"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let mut want: Vec<&str> = marked.lines().collect();
    want[2..].sort();
    assert_eq!(baseline_of(&dir), want.join("\n") + "\n");
    // Unmarked, it is greenlight's own entry: refused, as before.
    std::fs::write(dir.join("greenlight-baseline.txt"), marked.replace("@detekt ", "")).unwrap();
    let o = run(&["baseline", s(&dir), "--no-types"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("write the baseline with types on"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

// `--imported-only`: the deep job reports and gates the reports' findings alone.

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn imported_only_needs_a_report() {
    let dir = project("needs");
    for cmd in ["check", "baseline"] {
        let o = run(&[cmd, s(&dir), "--imported-only"]);
        assert_eq!(code(&o), 2, "{}", stderr(&o));
        assert!(stderr(&o).contains("--imported-only needs a report"), "{}", stderr(&o));
    }
    // A report `[import]` names is enough, there or not (the run then has nothing to report).
    std::fs::write(dir.join("greenlight.toml"), "baseline = \"greenlight-baseline.txt\"\n\n[import]\nlint = [\"build/lint-results.xml\"]\n").unwrap();
    let o = run(&["check", s(&dir), "--imported-only"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("0 new findings (0 errors), 0 in the baseline\n"), "{}", stderr(&o));
    for extra in ["--prune", "--update"] {
        let o = run(&["baseline", s(&dir), "--imported-only", extra]);
        assert_eq!(code(&o), 2, "{}", stderr(&o));
        assert!(stderr(&o).contains("--imported-only cannot be combined"), "{}", stderr(&o));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_only_gates_the_reports_findings_alone() {
    let dir = project("gate");
    let bl = dir.join("greenlight-baseline.txt");
    let lint = dir.join("lint.xml");
    // greenlight's own error (`EmptyFunctionBlock`), not in the baseline, does not fail the deep job,
    // nor is it reported; an entry of greenlight's own that is gone is held.
    std::fs::write(&bl, MARKED.replace("  EmptyFunctionBlock 0a22f9d0\n", "  EmptyFunctionBlock 12345678\n")).unwrap();
    let o = run(&["check", s(&dir), "--imported-only", "--strict", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(stdout(&o), "");
    assert!(stderr(&o).contains("0 new findings (0 errors), 2 in the baseline\n"), "{}", stderr(&o));
    // Without the flag, the same run fails on it.
    let o = run(&["check", s(&dir), "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));

    // A new imported error fails it, and only that is reported.
    std::fs::write(&bl, NATIVE_ONLY).unwrap();
    let o = run(&["check", s(&dir), "--imported-only", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert!(stderr(&o).contains("2 new findings (1 error), 0 in the baseline\n"), "{}", stderr(&o));
    assert!(stdout(&o).contains("[GuardedBy]") && stdout(&o).contains("[DefaultLocale]"), "{}", stdout(&o));
    assert!(!stdout(&o).contains("EmptyFunctionBlock"), "{}", stdout(&o));
    // With no baseline, likewise.
    let o = run(&["check", s(&dir), "--imported-only", "--no-baseline", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert!(!stdout(&o).contains("EmptyFunctionBlock"), "{}", stdout(&o));

    // A fixed imported finding is no longer found; `--strict` fails on it.
    std::fs::write(&bl, MARKED).unwrap();
    let report = dir.join("lint-now.xml");
    std::fs::write(&report, lint_report(&[GUARDED_BY])).unwrap();
    let o = run(&["check", s(&dir), "--imported-only", "--import-lint", s(&report)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("0 new findings (0 errors), 1 in the baseline, 1 baseline entries no longer found"), "{}", stderr(&o));
    let o = run(&["check", s(&dir), "--imported-only", "--strict", "--import-lint", s(&report)]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_only_holds_what_a_full_run_wrote_on_identical_lines() {
    let dir = project("ordinals");
    std::fs::write(
        dir.join("src/main/java/a/Bar.kt"),
        "package a\n\nclass Bar {\n    private val lock = Any()\n    private var n = 0\n\n    fun f() {\n        synchronized(lock) { n++ }\n        synchronized(lock) { n++ }\n    }\n\n    fun g() {\n    }\n}\n",
    )
    .unwrap();
    let at = |line: u32| format!(r#"<issue id="GuardedBy" severity="Error" message="Access guarded by lock" category="Correctness" priority="5"><location file="src/main/java/a/Bar.kt" line="{line}" column="9"/></issue>"#);
    let report = dir.join("lint-bar.xml");
    std::fs::write(&report, lint_report(&[&at(8), &at(9), GUARDED_BY])).unwrap();
    let o = run(&["baseline", s(&dir), "--import-lint", s(&report)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let written = baseline_of(&dir);
    assert!(written.contains("src/main/java/a/Bar.kt\n  EmptyFunctionBlock "), "{written}");
    assert_eq!(written.matches(" @lint ").count(), 2, "{written}");
    let o = run(&["check", s(&dir), "--imported-only", "--strict", "--import-lint", s(&report)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("0 new findings (0 errors), 3 in the baseline\n"), "{}", stderr(&o));
    // And `baseline --imported-only` writes back what the full run wrote.
    let o = run(&["baseline", s(&dir), "--imported-only", "--import-lint", s(&report)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), written);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn baseline_imported_only_rewrites_the_reports_entries_alone() {
    let dir = project("rewrite");
    let bl = dir.join("greenlight-baseline.txt");
    let report = dir.join("lint-now.xml");
    // DefaultLocale fixed; GuardedBy still there. greenlight's own entries, one of them stale and one
    // of a rule that needs types, and a detekt report's entry stay as they are.
    std::fs::write(&report, lint_report(&[GUARDED_BY])).unwrap();
    let before = "# greenlight baseline v1\nsrc/main/java/a/Foo.kt\n  DefaultLocale @lint a88e0454\n  EmptyFunctionBlock 0a22f9d0 00000001\n  GuardedBy @lint 1033cc4f\n  UnusedVariable 0000002a\n  UnsafeCallOnNullableType @detekt 00000003\nsrc/main/java/z/Gone.kt\n  MagicNumber 00000004\n";
    let after = "# greenlight baseline v1\nsrc/main/java/a/Foo.kt\n  EmptyFunctionBlock 0a22f9d0 00000001\n  GuardedBy @lint 1033cc4f\n  UnsafeCallOnNullableType @detekt 00000003\n  UnusedVariable 0000002a\nsrc/main/java/z/Gone.kt\n  MagicNumber 00000004\n";
    for extra in [&[][..], &["--no-types"][..]] {
        std::fs::write(&bl, before).unwrap();
        let o = run(&[&["baseline", s(&dir), "--imported-only", "--import-lint", s(&report)][..], extra].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(stderr(&o).contains("wrote 1 imported findings to"), "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), after);
    }
    // A new imported finding joins, marked.
    std::fs::write(&bl, NATIVE_ONLY).unwrap();
    let o = run(&["baseline", s(&dir), "--imported-only", "--import-lint", s(&dir.join("lint.xml"))]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED);
    // From no baseline at all, only the imported entries.
    std::fs::remove_file(&bl).unwrap();
    let o = run(&["baseline", s(&dir), "--imported-only", "--import-lint", s(&dir.join("lint.xml"))]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED.replace("  EmptyFunctionBlock 0a22f9d0\n", ""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_only_keeps_a_marked_entry_greenlights_own_finding_matches() {
    // The rule was ported since the deep job wrote the entry: greenlight's own finding holds it.
    let dir = project("ported-deep");
    let bl = dir.join("greenlight-baseline.txt");
    let lint = dir.join("lint.xml");
    let marked = MARKED.replace("  EmptyFunctionBlock 0a22f9d0\n", "  EmptyFunctionBlock @lint 0a22f9d0\n");
    std::fs::write(&bl, &marked).unwrap();
    let o = run(&["check", s(&dir), "--imported-only", "--strict", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("0 new findings (0 errors), 2 in the baseline\n"), "{}", stderr(&o));
    let o = run(&["baseline", s(&dir), "--imported-only", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), marked);
    // A full rewrite unmarks it.
    let o = run(&["baseline", s(&dir), "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED);
    let _ = std::fs::remove_dir_all(&dir);
}

fn run_in(cwd: &Path, args: &[&str]) -> Output {
    Command::new(BIN).current_dir(cwd).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "").output().expect("run greenlight")
}

#[test]
fn a_missing_report_is_skipped_unless_imports_are_required() {
    let dir = project("required");
    let missing = dir.join("build/none.xml");
    let o = run(&["check", s(&dir), "--import-lint", s(&missing)]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    for extra in [&["--require-imports"][..], &[][..]] {
        let toml = dir.join("req.toml");
        std::fs::write(&toml, "baseline = \"greenlight-baseline.txt\"\n\n[import]\nlint = [\"build/none.xml\"]\nrequired = true\n").unwrap();
        let args = if extra.is_empty() { vec!["check", s(&dir), "--config", s(&toml)] } else { vec!["check", s(&dir), "--import-lint", s(&missing), "--require-imports"] };
        let o = run(&args);
        assert_eq!(code(&o), 2, "{}", stderr(&o));
        assert!(stderr(&o).contains("the report does not exist (--require-imports)"), "{}", stderr(&o));
    }
    // A report that is there is fine.
    let o = run(&["check", s(&dir), "--import-lint", s(&dir.join("lint.xml")), "--require-imports"]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_flag_glob_expands_sorted_from_the_current_directory() {
    let dir = project("glob");
    std::fs::create_dir_all(dir.join("build/reports")).unwrap();
    std::fs::write(dir.join("build/reports/b.xml"), lint_report(&[DEFAULT_LOCALE])).unwrap();
    std::fs::write(dir.join("build/reports/a.xml"), lint_report(&[GUARDED_BY])).unwrap();
    let o = run_in(&dir, &["check", ".", "--import-lint", "build/reports/*.xml"]);
    let err = stderr(&o);
    assert_eq!(code(&o), 1, "{err}");
    let a = err.find("taken from build/reports/a.xml").expect(&err);
    let b = err.find("taken from build/reports/b.xml").expect(&err);
    assert!(err.contains("1 findings taken from build/reports/a.xml") && a < b, "{err}");
    // `**` and no match: skipped, or an error when imports are required.
    let o = run_in(&dir, &["check", ".", "--import-lint", "**/reports/*.xml"]);
    assert!(stderr(&o).contains("taken from build/reports/a.xml"), "{}", stderr(&o));
    let o = run_in(&dir, &["check", ".", "--import-lint", "nothing/*.xml"]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    let o = run_in(&dir, &["check", ".", "--import-lint", "nothing/*.xml", "--require-imports"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("matches no report"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn identical_findings_of_several_reports_count_once() {
    let dir = project("dedupe");
    std::fs::write(dir.join("copy.xml"), lint_report(&[GUARDED_BY, DEFAULT_LOCALE])).unwrap();
    // Same place, other message: a different finding.
    let other = GUARDED_BY.replace("Access guarded by lock", "Another message");
    std::fs::write(dir.join("other.xml"), lint_report(&[&other])).unwrap();
    let o = run(&["check", s(&dir), "--import-lint", s(&dir.join("lint.xml")), "--import-lint", s(&dir.join("copy.xml")), "--import-lint", s(&dir.join("other.xml"))]);
    let err = stderr(&o);
    assert!(err.contains("2 findings taken from") && err.contains("0 findings taken from") && err.contains("1 findings taken from"), "{err}");
    let o = run(&["baseline", s(&dir), "--import-lint", s(&dir.join("lint.xml")), "--import-lint", s(&dir.join("copy.xml"))]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- `rules --lint-handoff` ---------------------------------------------------------------------

/// A project for the hand-off: no sources, a greenlight.toml with the given `[lint]` lines and
/// minSdk known, and a classpath file naming one library (so the checks that need types run).
fn handoff_project(tag: &str, lint: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-two-tier-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("greenlight.toml"), format!("[lint]\nmin-sdk = 21\n{lint}")).unwrap();
    std::fs::write(dir.join("classpath.txt"), dir.join("lib.jar").to_str().unwrap()).unwrap();
    dir
}

/// One lint rule as `rules --json` describes it.
struct LintRule {
    id: String,
    default_active: bool,
    typed: bool,
}

fn lint_rules() -> Vec<LintRule> {
    let o = run(&["rules", "--json"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    stdout(&o)
        .lines()
        .filter(|l| l.contains("\"origin\":\"lint\"") && l.contains("\"implemented\":true"))
        .map(|l| {
            let id = l.split("\"id\":\"").nth(1).unwrap().split('"').next().unwrap().to_string();
            LintRule { id, default_active: l.contains("\"default_active\":true"), typed: l.contains("\"requires_types\":true") }
        })
        .collect()
}

fn handoff_ids(dir: &Path, extra: &[&str]) -> Vec<String> {
    let cp = dir.join("classpath.txt");
    let mut args = vec!["rules", "--lint-handoff", s(dir), "--format", "ids", "--classpath", s(&cp)];
    args.extend_from_slice(extra);
    let o = run(&args);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.is_empty() || out.ends_with('\n'));
    out.lines().map(str::to_string).collect()
}

#[test]
fn lint_handoff_lists_the_lint_issues_greenlight_runs() {
    let rules = lint_rules();
    let library = greenlight::lintjars::library_issue_ids();
    let model = greenlight::lint_handoff::model_issue_ids();
    // An issue off by default that the configuration turns on, and one on that it turns off.
    let enabled = rules.iter().find(|r| !r.default_active && !r.typed && !greenlight::lint_handoff::PARTIAL_INPUTS.contains(&r.id.as_str()) && !library.contains(r.id.as_str()) && !model.contains(r.id.as_str())).expect("an issue off by default").id.clone();
    let dir = handoff_project("handoff-list", &format!("disable = [\"DefaultLocale\"]\nenable = [\"{enabled}\"]\n"));
    // Library checks stay with lint: no model says which modules have their lint.jars. So do the
    // checks that read the model, and those of the classes XML names (#186: only a model says all
    // that lint's class lookup sees).
    let expected = |typed: bool, keep: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = rules
            .iter()
            .filter(|r| (r.default_active || r.id == enabled) && r.id != "DefaultLocale")
            .filter(|r| !library.contains(r.id.as_str()) && !model.contains(r.id.as_str()) && (typed || !r.typed) && !keep.contains(&r.id.as_str()))
            .filter(|r| !greenlight::lint_handoff::PARTIAL_INPUTS.contains(&r.id.as_str()))
            .filter(|r| !greenlight::lint_handoff::CLASS_LOOKUP.contains(&r.id.as_str()))
            .map(|r| r.id.clone())
            .collect();
        v.sort();
        v.dedup();
        v
    };
    // Default is safe (`--keep-typed`): typed checks stay with lint unless `--include-typed` is given.
    assert_eq!(handoff_ids(&dir, &[]), expected(false, &[]));
    assert_eq!(handoff_ids(&dir, &["--keep-typed"]), expected(false, &[]));
    let all = handoff_ids(&dir, &["--include-typed"]);
    assert_eq!(all, expected(true, &[]));
    for id in ["TrulyRandom", "GradleDependency", "InvalidPackage", "NotificationTrampoline"] {
        assert!(handoff_ids(&dir, &["--include-typed", "--only", id]).is_empty(), "{id}");
    }
    assert!(all.contains(&enabled) && !all.iter().any(|i| i == "DefaultLocale"));
    assert!(all.iter().any(|i| i == "CommitPrefEdits"), "a check that needs types is handed off with --include-typed and the libraries");
    assert_eq!(handoff_ids(&dir, &["--no-types"]), expected(false, &[]));
    assert_eq!(handoff_ids(&dir, &["--include-typed", "--no-types"]), expected(false, &[]));
    assert_eq!(handoff_ids(&dir, &["--include-typed", "--keep", "HardcodedText, ContentDescription", "--keep", "NotAnIssue"]), expected(true, &["HardcodedText", "ContentDescription"]));
    assert_eq!(handoff_ids(&dir, &["--no-types", "--keep", "HardcodedText"]), expected(false, &["HardcodedText"]));
    // `[types] enabled = false` is --no-types.
    let toml = std::fs::read_to_string(dir.join("greenlight.toml")).unwrap();
    std::fs::write(dir.join("greenlight.toml"), format!("{toml}[types]\nenabled = false\n")).unwrap();
    assert_eq!(handoff_ids(&dir, &["--include-typed"]), expected(false, &[]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_handoff_leaves_with_lint_what_greenlight_would_not_report_everywhere() {
    let dir = std::env::temp_dir().join(format!("greenlight-two-tier-handoff-bare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // No libraries and no minSdk: the checks that need types and the minSdk checks stay.
    let o = run(&["rules", "--lint-handoff", s(&dir), "--format", "ids"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    let ids: Vec<&str> = out.lines().collect();
    let rules = lint_rules();
    assert!(!ids.is_empty() && ids.iter().all(|id| rules.iter().any(|r| r.id == *id && !r.typed)), "{ids:?}");
    assert!(!ids.contains(&"RtlCompat") && !ids.contains(&"CommitPrefEdits"), "{ids:?}");
    let err = stderr(&o);
    assert!(err.contains("No .greenlight/model and no --classpath") && err.contains("RtlCompat stay with lint"), "{err}");
    // The init script carries the same as comments.
    let o = run(&["rules", "--lint-handoff", s(&dir)]);
    assert!(stdout(&o).contains("// Note: No .greenlight/model and no --classpath"), "{}", stdout(&o));
    assert!(stderr(&o).is_empty(), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The output with the version in it made `VERSION`.
fn versionless(o: &Output) -> String {
    stdout(o).replace(&format!("greenlight {} lint hand-off", env!("CARGO_PKG_VERSION")), "greenlight VERSION lint hand-off")
}

#[test]
fn lint_handoff_formats_match_their_golden_files() {
    let dir = handoff_project("handoff-golden", "");
    let cp = dir.join("classpath.txt");
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-handoff");
    for (format, file) in [("init-script", "greenlight-lint.init.gradle"), ("gradle-kts", "lint.gradle.kts"), ("ids", "ids.txt")] {
        let o = run(&["rules", "--lint-handoff", "--include-typed", s(&dir), "--format", format, "--classpath", s(&cp), "--only", "HardcodedText,CommitPrefEdits,DefaultLocale,TrulyRandom", "--keep", "DefaultLocale"]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        let got = versionless(&o);
        if std::env::var_os("GREENLIGHT_BLESS").is_some() {
            std::fs::write(golden.join(file), &got).unwrap();
        }
        assert_eq!(got, std::fs::read_to_string(golden.join(file)).unwrap(), "{format} (GREENLIGHT_BLESS=1 rewrites {file})");
    }
    // The default is the init script; --output writes it to a file.
    let out = dir.join("out.gradle");
    let o = run(&["rules", "--lint-handoff", "--include-typed", s(&dir), "--classpath", s(&cp), "--only", "HardcodedText,CommitPrefEdits,DefaultLocale,TrulyRandom", "--keep", "DefaultLocale", "--output", s(&out)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let written = std::fs::read_to_string(&out).unwrap().replace(&format!("greenlight {} lint hand-off", env!("CARGO_PKG_VERSION")), "greenlight VERSION lint hand-off");
    assert_eq!(written, std::fs::read_to_string(golden.join("greenlight-lint.init.gradle")).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #189: `--lint-version 9.3.2` leaves out the ids AGP 9.3's lint does not know, in every format,
/// and disables `SquareAndRoundTilePreviews` in place of `TilePreviews`; without it, the static
/// formats say which ids not every lint knows.
#[test]
fn lint_handoff_lint_version_leaves_out_the_ids_that_lint_does_not_know() {
    let dir = handoff_project("handoff-lint-version", "");
    let cp = dir.join("classpath.txt");
    let six = "CompileTimeConstant,MissingExplicitUriGrant,StaticInitializerThreadConstraint,SynchronizeOnValueBasedClass,ThreadPriorityConfusion,TilePreviews";
    let only = format!("{six},DefaultLocale,TextConcatSpace");
    let base = ["rules", "--lint-handoff", "--include-typed", s(&dir), "--classpath", s(&cp), "--only", &only];
    let o = run(&[&base[..], &["--format", "ids"]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let mut want: Vec<&str> = six.split(',').chain(["DefaultLocale", "TextConcatSpace"]).collect();
    want.sort_unstable();
    assert_eq!(stdout(&o).lines().collect::<Vec<_>>(), want, "{}", stderr(&o));
    assert!(stderr(&o).contains("TilePreviews (9.5)") && stderr(&o).contains("--lint-version"), "{}", stderr(&o));
    for version in ["9.3.2", "32.3.2", "9.3"] {
        let o = run(&[&base[..], &["--format", "ids", "--lint-version", version]].concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert_eq!(stdout(&o), "DefaultLocale\nSquareAndRoundTilePreviews\nTextConcatSpace\n", "{version}");
        assert!(stderr(&o).contains("greenlight: note: AGP 9.3's lint does not know CompileTimeConstant, MissingExplicitUriGrant, StaticInitializerThreadConstraint, SynchronizeOnValueBasedClass, ThreadPriorityConfusion, TilePreviews: left out"), "{}", stderr(&o));
    }
    let o = run(&[&base[..], &["--format", "gradle-kts", "--lint-version", "9.3.2"]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let kts = stdout(&o);
    assert!(kts.ends_with("        disable += listOf(\n            \"DefaultLocale\",\n            \"SquareAndRoundTilePreviews\",\n            \"TextConcatSpace\",\n        )\n        abortOnError = false\n    }\n}\n"), "{kts}");
    assert!(kts.contains("// Note: Made for AGP 9.3's lint: --lint-version.\n"), "{kts}");
    // The init script lists the same, and swaps the name back where the AGP applied is 9.5 or later.
    let o = run(&[&base[..], &["--lint-version", "9.3.2"]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let script = stdout(&o);
    assert!(script.contains("def greenlightSkip = [\n    'DefaultLocale',\n    'SquareAndRoundTilePreviews',\n    'TextConcatSpace',\n]\n"), "{script}");
    assert!(script.contains("def greenlightSince = [\n    'TextConcatSpace': ['9.0'],\n]\n"), "{script}");
    assert!(script.contains("def greenlightUntil = [\n    'SquareAndRoundTilePreviews': ['9.5', 'TilePreviews'],\n]\n"), "{script}");
    assert!(script.contains("def greenlightVersion = '9.3'\n"), "{script}");
    assert!(!script.contains("'UnknownIssueId'"), "{script}");
    // Below the floor: as for 8.13, said so.
    let o = run(&[&base[..], &["--format", "ids", "--lint-version", "8.10.1"]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(stdout(&o), "DefaultLocale\nSquareAndRoundTilePreviews\n");
    assert!(stderr(&o).contains("only from AGP 8.13 on"), "{}", stderr(&o));
    // Nonsense is refused, and the flag goes with --lint-handoff only.
    let o = run(&[&base[..], &["--lint-version", "nine"]].concat());
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--lint-version takes the version of the Android Gradle plugin"), "{}", stderr(&o));
    let o = run(&["rules", "--lint-version", "9.3.2"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--lint-handoff"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_handoff_refuses_lint_xml_and_stray_flags() {
    let o = run(&["rules", "--lint-handoff", "--format", "lint-xml"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("lintConfig"), "{}", stderr(&o));
    let o = run(&["rules", "--keep-typed"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--lint-handoff"), "{}", stderr(&o));
    let o = run(&["rules", "--include-typed"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--lint-handoff"), "{}", stderr(&o));
    let o = run(&["rules", "--lint-handoff", "--keep-typed", "--include-typed"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("contradict each other"), "{}", stderr(&o));
    let o = run(&["rules", "--format", "ids"]);
    assert_eq!(code(&o), 2);
    let o = run(&["rules", "--help"]);
    assert!(stdout(&o).contains("--lint-handoff") && stdout(&o).contains("--keep-typed") && stdout(&o).contains("--include-typed"), "{}", stdout(&o));
}

// ---- Review fixes -------------------------------------------------------------------------------

#[test]
fn the_fast_job_carries_an_imported_entry_beside_its_own_of_the_same_fingerprint() {
    // greenlight reports `DefaultLocale` on line 7 at `String.format`, lint at `"%d".format`: one
    // native and one imported finding of one rule on one line, so the same fingerprint.
    let dir = project("same-print");
    let foo = dir.join("src/main/java/a/Foo.kt");
    let text = std::fs::read_to_string(&foo).unwrap().replace("x.toString()", "String.format(\"%d\", x) + \"%d\".format(x)");
    std::fs::write(&foo, text).unwrap();
    let lint = dir.join("lint.xml");
    std::fs::write(&lint, lint_report(&[GUARDED_BY, &DEFAULT_LOCALE.replace("column=\"31\"", "column=\"54\"")])).unwrap();
    let o = run(&["baseline", s(&dir), "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let written = baseline_of(&dir);
    let line = written.lines().find(|l| l.starts_with("  DefaultLocale ")).expect(&written).to_string();
    let print = line.split(' ').nth(3).unwrap();
    assert_eq!(line, format!("  DefaultLocale {print} @lint {print}"), "{written}");
    // The fast job, by every rewrite, keeps the imported entry.
    for args in [&["baseline", s(&dir)][..], &["baseline", "--update", s(&foo), "--root", s(&dir)][..], &["baseline", s(&dir), "--prune"][..]] {
        let o = run(args);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert_eq!(baseline_of(&dir), written, "{args:?}");
    }
    let o = run(&["check", s(&dir), "--strict"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // And the deep job still holds both.
    let o = run(&["check", s(&dir), "--imported-only", "--strict", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("0 new findings (0 errors), 2 in the baseline\n"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn baseline_imported_only_marks_the_entries_of_an_unmarked_baseline() {
    let dir = project("unmarked-deep");
    let lint = dir.join("lint.xml");
    std::fs::write(dir.join("greenlight-baseline.txt"), UNMARKED).unwrap();
    let o = run(&["baseline", s(&dir), "--imported-only", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("wrote 2 imported findings to") && stderr(&o).contains("(3 entries in all)"), "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED);
    let o = run(&["check", s(&dir), "--imported-only", "--strict", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let o = run(&["check", s(&dir), "--strict", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let o = run(&["check", s(&dir), "--strict"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // An unmarked entry greenlight's own finding matches stays greenlight's.
    std::fs::write(dir.join("greenlight-baseline.txt"), UNMARKED.replace("  EmptyFunctionBlock 0a22f9d0\n", "  EmptyFunctionBlock 0a22f9d0 0a22f9d0\n")).unwrap();
    let o = run(&["baseline", s(&dir), "--imported-only", "--import-lint", s(&lint)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(baseline_of(&dir), MARKED.replace("  EmptyFunctionBlock 0a22f9d0\n", "  EmptyFunctionBlock 0a22f9d0 0a22f9d0\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_no_longer_found_hint_names_the_report_flags() {
    let dir = project("hint");
    std::fs::write(dir.join("greenlight-baseline.txt"), MARKED).unwrap();
    let report = dir.join("lint-now.xml");
    std::fs::write(&report, lint_report(&[DEFAULT_LOCALE])).unwrap();
    let o = run(&["check", s(&dir), "--imported-only", "--import-lint", s(&report)]);
    assert!(stderr(&o).contains("1 baseline entries no longer found (run `greenlight baseline --imported-only` with the same --import-* flags to drop them)"), "{}", stderr(&o));
    let o = run(&["check", s(&dir), "--import-lint", s(&report)]);
    assert!(stderr(&o).contains("1 baseline entries no longer found (run `greenlight baseline` with the same --import-* flags to drop them)"), "{}", stderr(&o));
    // Following it drops the entry.
    let o = run(&["baseline", s(&dir), "--imported-only", "--import-lint", s(&report)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let o = run(&["check", s(&dir), "--imported-only", "--strict", "--import-lint", s(&report)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_only_takes_a_glob_that_matches_nothing_as_a_missing_report() {
    let dir = project("glob-none");
    for cmd in ["check", "baseline"] {
        let o = run_in(&dir, &[cmd, ".", "--imported-only", "--import-lint", "nope/*.xml"]);
        assert_eq!(code(&o), 0, "{cmd}: {}", stderr(&o));
        let o = run_in(&dir, &[cmd, ".", "--imported-only", "--import-lint", "nope.xml"]);
        assert_eq!(code(&o), 0, "{cmd}: {}", stderr(&o));
    }
    let o = run_in(&dir, &["check", ".", "--imported-only", "--import-lint", "nope/*.xml", "--require-imports"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("matches no report"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

fn bare_handoff(dir: &Path, extra: &[&str]) -> (Vec<String>, String) {
    let o = run(&[&["rules", "--lint-handoff", s(dir), "--format", "ids"][..], extra].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    (stdout(&o).lines().map(str::to_string).collect(), stderr(&o))
}

#[test]
fn lint_handoff_keeps_the_checks_that_read_the_model_when_there_is_none() {
    let dir = handoff_project("handoff-model", "");
    let cp = dir.join("classpath.txt");
    let model = greenlight::lint_handoff::model_issue_ids();
    assert!(model.contains("MockLocation") && model.contains("WearableBindListener"), "{model:?}");
    for extra in [&[][..], &["--classpath", s(&cp), "--include-typed"][..]] {
        let (ids, err) = bare_handoff(&dir, extra);
        assert!(!ids.is_empty() && !ids.iter().any(|id| model.contains(id.as_str())), "{ids:?}");
        assert!(err.contains("No .greenlight/model: the ") && err.contains("find less or nothing without it"), "{err}");
        // #186: lint reports a class it does not find whatever its package; greenlight knows what
        // it finds only from a model.
        assert!(!ids.iter().any(|id| greenlight::lint_handoff::CLASS_LOOKUP.contains(&id.as_str())), "{ids:?}");
        // Without libraries they stay as checks that need types; with them, for want of the model.
        assert!(extra.is_empty() || err.contains("MissingClass, Instantiatable, InnerclassSeparator stay with lint") && err.contains("there is no .greenlight/model"), "{err}");
    }
    // By default with --classpath, typed checks still stay safely with lint; --include-typed hands them off.
    let (safe_ids, safe_err) = bare_handoff(&dir, &["--classpath", s(&cp)]);
    assert!(!safe_ids.iter().any(|i| i == "CommitPrefEdits"), "{safe_ids:?}");
    assert!(safe_err.contains("pass --include-typed to hand them off too"), "{safe_err}");
    let (ids, err) = bare_handoff(&dir, &["--classpath", s(&cp), "--include-typed"]);
    assert!(ids.iter().any(|i| i == "CommitPrefEdits"), "{ids:?}");
    assert!(err.contains("Made with --classpath: the ") && err.contains("The job that runs `greenlight check` needs it too"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_handoff_keeps_what_lint_checks_in_files_greenlight_does_not_read() {
    let dir = handoff_project("handoff-java", "");
    let (ids, err) = bare_handoff(&dir, &[]);
    assert!(ids.iter().any(|i| i == "DefaultLocale") && ids.iter().any(|i| i == "WrongGradleMethod") && ids.iter().any(|i| i == "HardcodedText"), "{ids:?}");
    assert!(!err.contains(".java") && !err.contains("Groovy"), "{err}");
    // A Java source: the checks of Kotlin sources stay; resource checks do not.
    std::fs::create_dir_all(dir.join("app/src/main/java/a")).unwrap();
    std::fs::write(dir.join("app/src/main/java/a/J.java"), "package a;\nclass J { String f(String s) { return s.toLowerCase(); } }\n").unwrap();
    let (ids, err) = bare_handoff(&dir, &[]);
    assert!(!ids.iter().any(|i| i == "DefaultLocale") && ids.iter().any(|i| i == "WrongGradleMethod") && ids.iter().any(|i| i == "HardcodedText"), "{ids:?}");
    assert!(err.contains("The project has .java sources lint checks (app/src/main/java/a/J.java, and maybe more), which greenlight does not read"), "{err}");
    // A Groovy build script: the checks of build scripts stay too.
    std::fs::write(dir.join("app/build.gradle"), "apply plugin: 'com.android.library'\n").unwrap();
    let (ids, err) = bare_handoff(&dir, &[]);
    assert!(!ids.iter().any(|i| i == "WrongGradleMethod") && ids.iter().any(|i| i == "HardcodedText"), "{ids:?}");
    assert!(err.contains("Groovy build scripts (build.gradle)"), "{err}");
    // Not under build/.
    std::fs::remove_dir_all(dir.join("app")).unwrap();
    std::fs::create_dir_all(dir.join("build/gen")).unwrap();
    std::fs::write(dir.join("build/gen/J.java"), "class J {}\n").unwrap();
    let (ids, _) = bare_handoff(&dir, &[]);
    assert!(ids.iter().any(|i| i == "DefaultLocale"), "{ids:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `baseline --imported-only` with a rule turned off (`--no-types`): greenlight's own unmarked
/// entry of that rule is not handed to the report's finding at the same place, so a later report
/// without it cannot drop it.
#[test]
fn baseline_imported_only_leaves_own_entries_of_rules_that_did_not_run() {
    let dir = std::env::temp_dir().join(format!("greenlight-two-tier-own-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/A.kt"), "package a\n\nfun f(): Int {\n    val a = 1\n    return a!!\n}\n").unwrap();
    std::fs::write(dir.join("greenlight.toml"), "baseline = \"greenlight-baseline.txt\"\n").unwrap();
    let report = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<checkstyle version=\"4.3\">\n<file name=\"src/A.kt\">\n\t<error line=\"5\" column=\"12\" severity=\"error\" message=\"a!! contains an unnecessary not-null (!!) operators\" source=\"detekt.UnnecessaryNotNullOperator\" />\n</file>\n</checkstyle>\n";
    std::fs::write(dir.join("detekt.xml"), report).unwrap();
    std::fs::write(dir.join("empty.xml"), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<checkstyle version=\"4.3\">\n</checkstyle>\n").unwrap();
    let o = run(&["baseline", s(&dir)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let own = baseline_of(&dir);
    assert!(own.contains("  UnnecessaryNotNullOperator ") && !own.contains('@'), "{own}");
    for report in ["detekt.xml", "empty.xml"] {
        let o = run(&["baseline", s(&dir), "--imported-only", "--no-types", "--import-detekt", s(&dir.join(report))]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(baseline_of(&dir).contains("  UnnecessaryNotNullOperator "), "{report}: {}", baseline_of(&dir));
    }
    let o = run(&["check", s(&dir), "--strict"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- Mixed Kotlin + Java lint hand-off and report import (#221) ---------------------------------

fn copy_dir_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            copy_dir_all(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// Minimal JVM class file with `access`, `sup`, `interfaces`, `fields` and `methods` (no bodies).
fn stub_class(
    access: u16,
    name: &str,
    sup: Option<&str>,
    interfaces: &[&str],
    fields: &[(u16, &str, &str)],
    methods: &[(u16, &str, &str)],
) -> Vec<u8> {
    let mut pool: Vec<Vec<u8>> = Vec::new();
    let utf8 = |pool: &mut Vec<Vec<u8>>, s: &str| -> u16 {
        let mut v = vec![1u8];
        v.extend((s.len() as u16).to_be_bytes());
        v.extend(s.as_bytes());
        pool.push(v);
        pool.len() as u16
    };
    let class = |pool: &mut Vec<Vec<u8>>, s: &str| -> u16 {
        let idx = utf8(pool, s);
        let mut v = vec![7u8];
        v.extend(idx.to_be_bytes());
        pool.push(v);
        pool.len() as u16
    };
    let this = class(&mut pool, name);
    let sup = sup.map(|s| class(&mut pool, s)).unwrap_or(0);
    let ifaces: Vec<u16> = interfaces.iter().map(|i| class(&mut pool, i)).collect();
    let field_entries: Vec<(u16, u16, u16)> = fields.iter().map(|&(f, n, d)| (f, utf8(&mut pool, n), utf8(&mut pool, d))).collect();
    let method_entries: Vec<(u16, u16, u16)> = methods.iter().map(|&(f, n, d)| (f, utf8(&mut pool, n), utf8(&mut pool, d))).collect();

    let mut c = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 52];
    c.extend(((pool.len() + 1) as u16).to_be_bytes());
    for e in &pool {
        c.extend(e);
    }
    c.extend(access.to_be_bytes());
    c.extend(this.to_be_bytes());
    c.extend(sup.to_be_bytes());
    c.extend((ifaces.len() as u16).to_be_bytes());
    for i in ifaces {
        c.extend(i.to_be_bytes());
    }
    c.extend((field_entries.len() as u16).to_be_bytes());
    for (f, n, d) in field_entries {
        c.extend(f.to_be_bytes());
        c.extend(n.to_be_bytes());
        c.extend(d.to_be_bytes());
        c.extend(0u16.to_be_bytes());
    }
    c.extend((method_entries.len() as u16).to_be_bytes());
    for (f, n, d) in method_entries {
        c.extend(f.to_be_bytes());
        c.extend(n.to_be_bytes());
        c.extend(d.to_be_bytes());
        c.extend(0u16.to_be_bytes());
    }
    c.extend(0u16.to_be_bytes()); // class attributes
    c
}

/// Synthetic `platforms/android-36/android.jar` and `data/api-versions.xml` covering
/// `TextView.setText`, `VibrationEffect.createOneShot` (API 26), `Build.VERSION.SDK_INT`,
/// `Build.VERSION_CODES.O`, `@RequiresApi`, and `sample.R.string.sample_label`.
fn write_synthetic_android_sdk(sdk_root: &Path) -> PathBuf {
    let platform = sdk_root.join("platforms/android-36");
    std::fs::create_dir_all(platform.join("data")).unwrap();
    let android_jar = platform.join("android.jar");
    let entries = vec![
        ("java/lang/Object.class", stub_class(0x0021, "java/lang/Object", None, &[], &[], &[])),
        ("java/lang/CharSequence.class", stub_class(0x0601, "java/lang/CharSequence", Some("java/lang/Object"), &[], &[], &[])),
        ("java/lang/String.class", stub_class(0x0031, "java/lang/String", Some("java/lang/Object"), &["java/lang/CharSequence"], &[], &[])),
        ("kotlin/Any.class", stub_class(0x0021, "kotlin/Any", None, &[], &[], &[])),
        ("kotlin/Unit.class", stub_class(0x0031, "kotlin/Unit", Some("kotlin/Any"), &[], &[], &[])),
        ("kotlin/Int.class", stub_class(0x0031, "kotlin/Int", Some("kotlin/Any"), &[], &[], &[])),
        ("kotlin/Long.class", stub_class(0x0031, "kotlin/Long", Some("kotlin/Any"), &[], &[], &[])),
        ("kotlin/CharSequence.class", stub_class(0x0601, "kotlin/CharSequence", Some("kotlin/Any"), &[], &[], &[])),
        ("kotlin/String.class", stub_class(0x0031, "kotlin/String", Some("kotlin/Any"), &["kotlin/CharSequence"], &[], &[])),
        (
            "android/widget/TextView.class",
            stub_class(
                0x0021,
                "android/widget/TextView",
                Some("java/lang/Object"),
                &[],
                &[],
                &[(0x0001, "setText", "(Ljava/lang/CharSequence;)V"), (0x0001, "setText", "(I)V")],
            ),
        ),
        (
            "android/os/VibrationEffect.class",
            stub_class(
                0x0421,
                "android/os/VibrationEffect",
                Some("java/lang/Object"),
                &[],
                &[],
                &[(0x0009, "createOneShot", "(JI)Landroid/os/VibrationEffect;")],
            ),
        ),
        ("android/os/Build.class", stub_class(0x0021, "android/os/Build", Some("java/lang/Object"), &[], &[], &[])),
        ("android/os/Build$VERSION.class", stub_class(0x0021, "android/os/Build$VERSION", Some("java/lang/Object"), &[], &[(0x0019, "SDK_INT", "I")], &[])),
        ("android/os/Build$VERSION_CODES.class", stub_class(0x0021, "android/os/Build$VERSION_CODES", Some("java/lang/Object"), &[], &[(0x0019, "O", "I")], &[])),
        ("androidx/annotation/RequiresApi.class", stub_class(0x2601, "androidx/annotation/RequiresApi", Some("java/lang/Object"), &[], &[], &[(0x0401, "value", "()I")])),
        ("sample/R.class", stub_class(0x0031, "sample/R", Some("java/lang/Object"), &[], &[], &[])),
        ("sample/R$string.class", stub_class(0x0031, "sample/R$string", Some("java/lang/Object"), &[], &[(0x0019, "sample_label", "I")], &[])),
    ];
    std::fs::write(&android_jar, jar_support::jar(&entries)).unwrap();
    std::fs::write(
        platform.join("data/api-versions.xml"),
        r#"<?xml version="1.0" encoding="utf-8"?>
<api version="3">
    <class name="java/lang/Object" since="1"/>
    <class name="java/lang/CharSequence" since="1"/>
    <class name="java/lang/String" since="1"/>
    <class name="android/os/Build" since="1"/>
    <class name="android/os/Build$VERSION" since="1">
        <field name="SDK_INT" since="4"/>
    </class>
    <class name="android/os/Build$VERSION_CODES" since="1">
        <field name="O" since="26"/>
    </class>
    <class name="android/widget/TextView" since="1">
        <method name="setText(Ljava/lang/CharSequence;)V" since="1"/>
        <method name="setText(I)V" since="1"/>
    </class>
    <class name="android/os/VibrationEffect" since="26">
        <method name="createOneShot(JI)Landroid/os/VibrationEffect;" since="26"/>
    </class>
</api>
"#,
    )
    .unwrap();
    android_jar
}

fn json_findings(o: &Output) -> Vec<String> {
    stdout(o).lines().filter(|l| l.contains("\"rule\":\"")).map(|l| l.trim().trim_end_matches(',').to_string()).collect()
}

/// #221: Mixed-source (Kotlin + Java) Android app regression for `NewApi` and `SetTextI18n`
/// (AGP/Lint 9.3.2, compileSdk 36, minSdk 25, fresh debug model).
///
/// - Default hand-off keeps `NewApi` and `SetTextI18n` with Android Lint while `.java` sources
///   exist (while XML-only checks like `HardcodedText` still hand off).
/// - Native `check --require-model` reports Kotlin `NewApi` and `SetTextI18n`, stays silent on
///   clean controls (`R.string.*`, `SDK_INT >= VERSION_CODES.O`, `@RequiresApi`), and misses the
///   Java equivalents (Java analysis stays off the native path).
/// - Importing Android Lint's report retains both Java findings and deduplicates the Kotlin ones
///   with zero duplicates; `--imported-only` and two-tier baselines keep the two jobs aligned.
/// - On the Kotlin-only path (without `JavaProbe.java`), `NewApi` and `SetTextI18n` hand off to
///   greenlight cleanly with no `.java` note.
#[test]
fn mixed_java_and_kotlin_new_api_and_set_text_i18n_handoff_and_import() {
    use greenlight::model::{key, Model, Module, SourceDir, MODEL_FILE};

    let dir = std::env::temp_dir().join(format!("greenlight-two-tier-java-mixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-handoff/java-mixed-newapi-settext");
    copy_dir_all(&fixture, &dir);

    let sdk_root = std::env::temp_dir().join(format!("greenlight-two-tier-sdk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sdk_root);
    let android_jar = write_synthetic_android_sdk(&sdk_root);

    let snapshot = key::Snapshot::of(&dir);
    let model = Model {
        key: snapshot.key(),
        key_files: snapshot.hashes,
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            agp: Some("9.3.2".into()),
            min_sdk: Some(25),
            target_sdk: Some(36),
            compile_sdk: Some(36),
            namespace: Some("sample".into()),
            boot: vec![android_jar],
            source_dirs: vec![
                SourceDir { set: "main".into(), kind: "java".into(), path: "app/src/main/java".into() },
                SourceDir { set: "main".into(), kind: "res".into(), path: "app/src/main/res".into() },
                SourceDir { set: "main".into(), kind: "manifest".into(), path: "app/src/main/AndroidManifest.xml".into() },
            ],
            ..Module::default()
        }],
        ..Model::default()
    };
    std::fs::create_dir_all(dir.join(".greenlight")).unwrap();
    std::fs::write(dir.join(MODEL_FILE), model.write()).unwrap();

    // 1. Default hand-off keeps NewApi and SetTextI18n with Android Lint while .java exists.
    let (ids, err) = bare_handoff(&dir, &["--only", "NewApi,SetTextI18n,HardcodedText"]);
    assert_eq!(ids, vec!["HardcodedText"], "Java sources must keep NewApi and SetTextI18n with Android Lint: {err}");
    assert!(err.contains("The project has .java sources lint checks (app/src/main/java/sample/JavaProbe.java, and maybe more)"), "{err}");

    let init = run(&["rules", "--lint-handoff", s(&dir), "--only", "NewApi,SetTextI18n,HardcodedText"]);
    assert_eq!(code(&init), 0, "{}", stderr(&init));
    let init_out = stdout(&init);
    assert!(init_out.contains("'HardcodedText'") && !init_out.contains("'NewApi'") && !init_out.contains("'SetTextI18n'"), "{init_out}");
    assert!(init_out.contains("app/src/main/java/sample/JavaProbe.java"), "{init_out}");

    // 2. Native greenlight check: finds both Kotlin violations, 0 on clean controls, 0 in Java.
    let native = run(&["check", s(&dir), "--require-model", "--no-baseline", "--only", "NewApi,SetTextI18n", "--format", "json"]);
    assert_eq!(code(&native), 1, "{}", stderr(&native));
    let native_rows = json_findings(&native);
    assert_eq!(native_rows.len(), 2, "expected 2 Kotlin findings only:\n{}", stdout(&native));
    assert!(native_rows.iter().any(|l| l.contains("\"rule\":\"SetTextI18n\"") && l.contains("\"file\":\"app/src/main/java/sample/KotlinProbe.kt\"") && l.contains("\"line\":10,\"col\":23") && l.contains("\"severity\":\"warning\"")), "{native_rows:?}");
    assert!(native_rows.iter().any(|l| l.contains("\"rule\":\"NewApi\"") && l.contains("\"file\":\"app/src/main/java/sample/KotlinProbe.kt\"") && l.contains("\"line\":11,\"col\":25") && l.contains("\"severity\":\"error\"") && l.contains("API level 26 (current min is 25)")), "{native_rows:?}");
    assert!(!native_rows.iter().any(|l| l.contains("JavaProbe.java")), "native path must not report Java findings: {native_rows:?}");

    // 3. Combined run with Android Lint report import: retains both Java findings and deduplicates
    //    both Kotlin findings (4 total, 0 duplicates, 0 on clean controls).
    let report = dir.join("lint-results-debug.xml");
    let merged = run(&[
        "check",
        s(&dir),
        "--require-model",
        "--no-baseline",
        "--only",
        "NewApi,SetTextI18n",
        "--import-lint",
        s(&report),
        "--require-imports",
        "--format",
        "json",
    ]);
    assert_eq!(code(&merged), 1, "{}", stderr(&merged));
    let merged_rows = json_findings(&merged);
    assert_eq!(merged_rows.len(), 4, "expected 2 Java + 2 Kotlin findings with no duplicates:\n{}", stdout(&merged));
    assert!(merged_rows.iter().any(|l| l.contains("\"rule\":\"SetTextI18n\"") && l.contains("\"file\":\"app/src/main/java/sample/JavaProbe.java\"") && l.contains("\"line\":10,\"col\":22") && l.contains("\"severity\":\"warning\"")), "{merged_rows:?}");
    assert!(merged_rows.iter().any(|l| l.contains("\"rule\":\"NewApi\"") && l.contains("\"file\":\"app/src/main/java/sample/JavaProbe.java\"") && l.contains("\"line\":11,\"col\":25") && l.contains("\"severity\":\"error\"") && l.contains("API level 26 (current min is 25)")), "{merged_rows:?}");
    assert_eq!(merged_rows.iter().filter(|l| l.contains("KotlinProbe.kt")).count(), 2, "Kotlin findings must not duplicate: {merged_rows:?}");
    assert_eq!(merged_rows.iter().filter(|l| l.contains("JavaProbe.java")).count(), 2, "Java findings must both be retained: {merged_rows:?}");

    // 4. Deep-tier `--imported-only`: reports only the 2 Java findings (Kotlin ones are native).
    let imported = run(&[
        "check",
        s(&dir),
        "--require-model",
        "--no-baseline",
        "--only",
        "NewApi,SetTextI18n",
        "--imported-only",
        "--require-imports",
        "--import-lint",
        s(&report),
        "--format",
        "json",
    ]);
    assert_eq!(code(&imported), 1, "{}", stderr(&imported));
    let imported_rows = json_findings(&imported);
    assert_eq!(imported_rows.len(), 2, "expected only the 2 Java findings in --imported-only:\n{}", stdout(&imported));
    assert!(imported_rows.iter().all(|l| l.contains("JavaProbe.java")), "{imported_rows:?}");

    // 5. Two-tier baseline round-trip: Java findings marked `@lint`, Kotlin findings unmarked.
    let bl = dir.join("greenlight-baseline.txt");
    let mk_bl = run(&["baseline", s(&dir), "--require-model", "--only", "NewApi,SetTextI18n", "--import-lint", s(&report), "--baseline", s(&bl)]);
    assert_eq!(code(&mk_bl), 0, "{}", stderr(&mk_bl));
    let bl_text = std::fs::read_to_string(&bl).unwrap();
    assert!(bl_text.contains("app/src/main/java/sample/JavaProbe.java\n  NewApi @lint ") && bl_text.contains("\n  SetTextI18n @lint "), "{bl_text}");
    assert!(bl_text.contains("app/src/main/java/sample/KotlinProbe.kt\n  NewApi ") && !bl_text.split("KotlinProbe.kt").nth(1).unwrap().contains("@lint"), "{bl_text}");
    let fast_strict = run(&["check", s(&dir), "--require-model", "--only", "NewApi,SetTextI18n", "--baseline", s(&bl), "--strict"]);
    assert_eq!(code(&fast_strict), 0, "{}", stderr(&fast_strict));
    let deep_strict = run(&["check", s(&dir), "--require-model", "--only", "NewApi,SetTextI18n", "--imported-only", "--require-imports", "--import-lint", s(&report), "--baseline", s(&bl), "--strict"]);
    assert_eq!(code(&deep_strict), 0, "{}", stderr(&deep_strict));

    // 6. Kotlin-only path: removing JavaProbe.java keeps typed checks safely with lint by default,
    //    and hands NewApi and SetTextI18n off to greenlight when --include-typed is passed.
    std::fs::remove_file(dir.join("app/src/main/java/sample/JavaProbe.java")).unwrap();
    let (kt_safe_ids, kt_safe_err) = bare_handoff(&dir, &["--only", "NewApi,SetTextI18n,HardcodedText"]);
    assert_eq!(kt_safe_ids, vec!["HardcodedText"], "{kt_safe_err}");
    assert!(!kt_safe_err.contains(".java") && kt_safe_err.contains("pass --include-typed"), "{kt_safe_err}");
    let (kt_only_ids, kt_only_err) = bare_handoff(&dir, &["--include-typed", "--only", "NewApi,SetTextI18n,HardcodedText"]);
    assert_eq!(kt_only_ids, vec!["HardcodedText", "NewApi", "SetTextI18n"], "{kt_only_err}");
    assert!(!kt_only_err.contains(".java"), "{kt_only_err}");
    let kt_only_check = run(&["check", s(&dir), "--require-model", "--no-baseline", "--only", "NewApi,SetTextI18n", "--format", "json"]);
    assert_eq!(code(&kt_only_check), 1, "{}", stderr(&kt_only_check));
    assert_eq!(json_findings(&kt_only_check), native_rows);

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&sdk_root);
}
