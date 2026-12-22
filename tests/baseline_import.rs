//! `greenlight baseline --import`: the baselines of detekt, lint and ktlint, taken over.
//!
//! `tests/fixtures/baseline-import` is a small project of two modules. Its `detekt-baseline.xml`
//! files are what detekt 2.0.0-alpha.7 wrote for each module (`--all-rules --create-baseline`); its
//! `ktlint-baseline.xml` is what ktlint 1.8.0's own baseline reporter wrote for `Greeter.kt`; its
//! `lib/lint-baseline.xml` is made of lint's report for the layouts in `lib/res` (the issues and
//! messages, one `<issue>` each, with no line numbers, as lint writes a baseline).

use greenlight::baseline::Baseline;
use greenlight::baseline_import::{self, Foreign};
use greenlight::config::Config;
use greenlight::engine::{Engine, Run};
use greenlight::rules::Origin;
use std::path::{Path, PathBuf};

#[path = "support/pool.rs"]
mod pool;

/// A copy of the fixture to change.
fn project(name: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/baseline-import");
    let root = std::env::temp_dir().join(format!("greenlight-import-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&from, &root);
    greenlight::paths::canonical(&root).unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// What a run of greenlight over a project is: the engine and its findings, with detekt's rules all
/// on (as the baselines were made) and lint's and ktlint's as asked.
fn analyse(root: &Path, lint: bool, ktlint: bool, only: &[&str]) -> (Engine, Run) {
    let mut cfg = Config::new(root.to_path_buf());
    cfg.detekt_all_rules = true;
    cfg.lint_enabled = lint;
    cfg.ktlint_enabled = ktlint;
    cfg.min_sdk = 21;
    cfg.min_sdk_known = true;
    cfg.only = only.iter().map(|s| s.to_string()).collect();
    let engine = Engine::new(cfg);
    let run = engine.run();
    (engine, run)
}

fn active<'a>(engine: &'a Engine) -> impl Fn(Origin, &str) -> bool + 'a {
    move |o, id| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.origin == o && m.id == id && st.active)
}

/// The findings the baseline at `path` does not hold, as `rule file:line`.
fn fresh(engine: &Engine, run: &Run, path: &Path) -> Vec<String> {
    let b = Baseline::load(path).unwrap();
    let (new, stale) = b.diff(run);
    let (new, _) = b.diff_pending(run, &engine.cfg.root, &active(engine), new, stale, None);
    new.iter()
        .map(|&i| {
            let f = &run.findings[i];
            format!("{} {}:{}", run.metas[f.rule as usize].id, run.files[f.file as usize].rel, f.line)
        })
        .collect()
}

fn count(path: &Path, needle: &str) -> usize {
    std::fs::read_to_string(path).unwrap().matches(needle).count()
}

fn import(root: &Path, engine: &Engine, run: &Run, globs: &[&str], out: &Path) -> baseline_import::Report {
    let globs: Vec<String> = globs.iter().map(|s| s.to_string()).collect();
    baseline_import::import(run, root, &globs, out, &active(engine)).unwrap()
}

#[test]
fn detekt_baselines_hold_what_detekt_held_and_no_more() {
    let root = project("detekt");
    let (engine, run) = analyse(&root, false, false, &[]);
    let out = root.join("db.txt");
    let report = import(&root, &engine, &run, &["**/detekt-baseline.xml"], &out);
    // Every entry of both modules' baselines meets a finding: 36 + 11 entries, several findings
    // sharing an entry, so more findings than entries are held.
    assert_eq!((report.read, report.matched, report.pending, report.unmatched), (47, 47, 0, 0), "{}", report.text);
    assert!(report.held > 47, "{}", report.text);
    // The findings left are two that detekt does not make without a classpath (its baselines
    // were made without one).
    assert_eq!(fresh(&engine, &run, &out), ["UnusedVariable app/src/main/kotlin/demo/Greeter.kt:7", "UnusedPrivateProperty app/src/main/kotlin/demo/Shop.kt:5"]);
    // Without detekt's baseline it would have been all of them.
    assert_eq!(run.findings.len(), report.held + 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn what_the_baseline_did_not_cover_is_new_and_what_moved_is_still_held() {
    let root = project("moved");
    let (engine, run) = analyse(&root, false, false, &[]);
    let out = root.join("db.txt");
    import(&root, &engine, &run, &["**/detekt-baseline.xml"], &out);

    // Lines move: three blank lines above the package. A function nobody baselined is added.
    let shop = root.join("app/src/main/kotlin/demo/Shop.kt");
    let text = std::fs::read_to_string(&shop).unwrap();
    std::fs::write(&shop, format!("\n\n\n{text}")).unwrap();
    let util = root.join("app/src/main/kotlin/demo/Util.kt");
    let mut text = std::fs::read_to_string(&util).unwrap();
    text.push_str("\nfun Another_Bad(a: Int): Int = a + 2\n");
    std::fs::write(&util, text).unwrap();

    let (engine, run) = analyse(&root, false, false, &[]);
    let mut got = fresh(&engine, &run, &out);
    got.sort();
    assert_eq!(
        got,
        [
            "FunctionNaming app/src/main/kotlin/demo/Util.kt:11",
            "UndocumentedPublicFunction app/src/main/kotlin/demo/Util.kt:11",
            "UnusedPrivateProperty app/src/main/kotlin/demo/Shop.kt:8",
            "UnusedVariable app/src/main/kotlin/demo/Greeter.kt:7",
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_baseline_holds_only_the_files_of_its_module() {
    let root = project("scope");
    let (engine, run) = analyse(&root, false, false, &["EmptyCatchBlock"]);
    let out = root.join("db.txt");
    // `lib` and `app` each have a `Util.kt` with the same empty catch block, and detekt matches by
    // file name: the baseline of `lib` is not `app`'s.
    let report = import(&root, &engine, &run, &["lib/detekt-baseline.xml"], &out);
    assert_eq!((report.read, report.matched), (11, 1), "{}", report.text);
    assert_eq!(report.pending, 10, "{}", report.text);
    let mut got = fresh(&engine, &run, &out);
    got.sort();
    assert_eq!(got, ["EmptyCatchBlock app/src/main/kotlin/demo/Shop.kt:20", "EmptyCatchBlock app/src/main/kotlin/demo/Shop.kt:33", "EmptyCatchBlock app/src/main/kotlin/demo/Util.kt:6"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn entries_that_match_nothing_are_listed_and_not_taken_over() {
    let root = project("stale");
    let path = root.join("app/detekt-baseline.xml");
    let text = std::fs::read_to_string(&path).unwrap();
    // The code this entry named was changed since: its signature no longer exists.
    std::fs::write(&path, text.replace("<ID>ClassNaming:Shop.kt:bad_name</ID>", "<ID>ClassNaming:Shop.kt:old_name</ID>")).unwrap();
    let (engine, run) = analyse(&root, false, false, &[]);
    let out = root.join("db.txt");
    let report = import(&root, &engine, &run, &["app/detekt-baseline.xml"], &out);
    assert_eq!((report.read, report.matched, report.unmatched), (36, 35, 1), "{}", report.text);
    assert!(report.text.contains("ClassNaming:Shop.kt:old_name"), "{}", report.text);
    // What greenlight reports in that file, to see why.
    assert!(report.text.contains("\"bad_name\""), "{}", report.text);
    // The finding the entry no longer holds is new.
    assert!(fresh(&engine, &run, &out).contains(&"ClassNaming app/src/main/kotlin/demo/Shop.kt:44".to_string()));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn lint_entries_hold_one_finding_each_wherever_it_is() {
    let root = project("lint");
    let (engine, run) = analyse(&root, true, false, &["HardcodedText"]);
    let out = root.join("db.txt");
    let report = import(&root, &engine, &run, &["lib/lint-baseline.xml"], &out);
    assert_eq!((report.read, report.matched, report.pending, report.unmatched), (7, 7, 0, 0), "{}", report.text);
    assert_eq!(fresh(&engine, &run, &out), Vec::<String>::new());

    // Lines move: two comments are added under the XML declaration. Still held.
    let p = root.join("lib/res/layout/suppress.xml");
    let text = std::fs::read_to_string(&p).unwrap();
    let (declaration, rest) = text.split_once('\n').unwrap();
    std::fs::write(&p, format!("{declaration}\n<!-- moved -->\n<!-- moved -->\n{rest}")).unwrap();
    let (engine, run) = analyse(&root, true, false, &["HardcodedText"]);
    assert_eq!(run.findings.len(), 7);
    assert_eq!(run.findings.iter().filter(|f| f.line == 9).count(), 1);
    assert_eq!(fresh(&engine, &run, &out), Vec::<String>::new());

    // A second finding with the same message in the same file is new: an entry is used up by one.
    let p = root.join("lib/res/layout/suppress.xml");
    let text = std::fs::read_to_string(&p).unwrap();
    let line = text.lines().find(|l| l.contains("not suppressed")).unwrap().to_string();
    std::fs::write(&p, text.replacen(&line, &format!("{line}\n{line}"), 1)).unwrap();
    let (engine, run) = analyse(&root, true, false, &["HardcodedText"]);
    assert_eq!(fresh(&engine, &run, &out).len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ktlint_entries_hold_by_position_and_those_of_rules_not_run_are_kept() {
    let root = project("ktlint");
    let (engine, run) = analyse(&root, false, true, &[]);
    let out = root.join("db.txt");
    let report = import(&root, &engine, &run, &["ktlint-baseline.xml"], &out);
    // Every rule of this baseline runs now (the wrapping rules among them).
    assert_eq!((report.read, report.matched, report.pending, report.unmatched), (23, 23, 0, 0), "{}", report.text);
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.matches("\n#pending\tktlint\t").count(), 0);
    assert!(text.contains("standard:class-signature"));
    let ktlint_fresh: Vec<String> = fresh(&engine, &run, &out).into_iter().filter(|f| f.starts_with("standard:")).collect();
    assert_eq!(ktlint_fresh, Vec::<String>::new());

    // Rewriting the baseline from the findings keeps the entries of rules that still do not run,
    // and drops them for a rule that does.
    let b: Vec<Foreign> = Baseline::carried(&out, &active(&engine));
    assert_eq!(b.len(), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn entries_of_rules_that_do_not_run_hold_once_the_rules_run() {
    let root = project("pending");
    let out = root.join("db.txt");
    // Only one rule runs when the baselines are imported: the entries of the others are kept.
    let (engine, run) = analyse(&root, false, false, &["ClassNaming"]);
    let report = import(&root, &engine, &run, &["**/detekt-baseline.xml"], &out);
    assert_eq!((report.read, report.matched, report.pending), (47, 1, 46), "{}", report.text);
    assert_eq!(count(&out, "#pending\tdetekt\t"), 46);

    // The rules run now: the kept entries hold the findings of those rules as detekt's baselines did.
    let (engine, run) = analyse(&root, false, false, &[]);
    assert_eq!(fresh(&engine, &run, &out), ["UnusedVariable app/src/main/kotlin/demo/Greeter.kt:7", "UnusedPrivateProperty app/src/main/kotlin/demo/Shop.kt:5"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_command_reads_baselines_told_apart_by_what_is_in_them() {
    let root = project("cli");
    // Names that say nothing.
    std::fs::rename(root.join("lib/lint-baseline.xml"), root.join("lib/a.xml")).unwrap();
    std::fs::rename(root.join("ktlint-baseline.xml"), root.join("b.xml")).unwrap();
    std::fs::rename(root.join("app/detekt-baseline.xml"), root.join("app/c.xml")).unwrap();
    let report = root.join("report.txt");
    let db = root.join("db.txt");
    let args = |extra: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["greenlight", "baseline", root.to_str().unwrap(), "--all-rules", "--min-sdk", "21", "--baseline", db.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        v.extend(extra.iter().map(|s| s.to_string()));
        v
    };
    let code = greenlight::cli::run(args(&["--import", "**/*.xml", "--output", report.to_str().unwrap()]));
    assert_eq!(code, 0);
    let text = std::fs::read_to_string(&report).unwrap();
    // The manifest and the layouts are XML but no baseline: skipped, and said so.
    assert!(text.contains("(detekt)") && text.contains("(lint)") && text.contains("(ktlint)"), "{text}");
    assert!(text.contains("not a detekt, lint or ktlint baseline, skipped"), "{text}");
    assert!(text.contains("entries read 77, matched 77"), "{text}");
    // `greenlight baseline` without `--import` writes the baseline again (every rule of these
    // baselines runs now, so none is kept pending).
    assert_eq!(count(&db, "#pending\t"), 0);
    let code = greenlight::cli::run(args(&["--ktlint", "--quiet"]));
    assert_eq!(code, 0);
    assert_eq!(count(&db, "#pending\t"), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn detekt_alpha5_and_legacy_signatures_import_with_zero_unmatched() {
    let root = std::env::temp_dir().join(format!("greenlight-import-a5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src/demo")).unwrap();
    let root = greenlight::paths::canonical(&root).unwrap();

    let edge_kt = r#"@file:Suppress("UndocumentedPublicClass", "UndocumentedPublicFunction", "UndocumentedPublicProperty", "MagicNumber")
package demo

// TODO: top level line comment
/* FIXME: top level block comment */

/**
 * STOPSHIP: top level kdoc
 * @param x TODO: ignored in param
 * @property p FIXME: in property section
 */
class GenericSuper<T : Comparable<T>, out R>(val x: Int) : List<T> by emptyList(), Runnable {
    // TODO: line comment in class
    /* FIXME: block comment in class */
    /**
     * TODO: kdoc on method
     */
    fun <U> String.extMethod(a: Int, b: String = "x"): List<U>? {
        val obj = object : Runnable {
            override fun run() {
                // TODO: inside anonymous object
            }
        }
        fun localFun(k: Int): Int {
            // TODO: inside local fun
            return k + 1
        }
        return null
    }

    companion object {
        // TODO: inside companion
        fun `weird_name`(z: Int) {
            // TODO: inside backtick fun
        }
    }

    override fun run() {}
}

enum class Color(val code: Int) {
    RED(1),
    BLUE(2);
    // TODO: in enum
}

/**
 * TODO: kdoc bound to class
 */
class BoundKdocClass {
    fun f() {
        val fn = { `bad_param`: Int -> `bad_param` + 1 }
        if (fn(1) > 0) println()
    }
}

/** TODO: kdoc with tab	here */
fun tabsFun() {
	val	x = 1
}

fun longMethodCase(
    a: Int,
    b: Int,
): Int {
    var s = 0
    s += 1
    return s
}

class `Backtick Class` : Runnable {
    override fun run() {}
}
"#;
    std::fs::write(root.join("src/demo/EdgeCases.kt"), edge_kt).unwrap();
    std::fs::write(root.join("src/demo/EmptyOnlyPkg.kt"), "private @Suppress(\"unused\") package demo.empty\n").unwrap();
    std::fs::write(
        root.join("detekt.yml"),
        "complexity:\n  LargeClass:\n    allowedLines: 2\n  LongMethod:\n    allowedLines: 2\ncomments:\n  EndOfSentenceFormat:\n    active: true\nstyle:\n  ForbiddenComment:\n    active: true\n  NoTabs:\n    active: true\n  BracesOnIfStatements:\n    active: true\n    singleLine: always\n  UnnecessaryBackticks:\n    active: true\nnaming:\n  LambdaParameterNaming:\n    active: true\nempty-blocks:\n  EmptyKotlinFile:\n    active: true\n",
    )
    .unwrap();
    // Exact signatures generated by detekt 2.0.0-alpha.5 (plus legacy pre-#8886 LongMethod format & detekt 1.x `$` format).
    let baseline_xml = r#"<?xml version="1.0" ?>
<SmellBaseline>
  <CurrentIssues>
    <ID>ForbiddenComment:EdgeCases.kt:// TODO: top level line comment</ID>
    <ID>ForbiddenComment:EdgeCases.kt:/* FIXME: top level block comment */</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper$* STOPSHIP: top level kdoc * @param x TODO: ignored in param * </ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper$@property p FIXME: in property section</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper$// TODO: line comment in class</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper$/* FIXME: block comment in class */</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper$* TODO: kdoc on method</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper.&lt;no name provided&gt;$// TODO: inside anonymous object</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper$// TODO: inside local fun</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper.Companion$// TODO: inside companion</ID>
    <ID>ForbiddenComment:EdgeCases.kt:GenericSuper.Companion$// TODO: inside backtick fun</ID>
    <ID>ForbiddenComment:EdgeCases.kt:Color$// TODO: in enum</ID>
    <ID>ForbiddenComment:EdgeCases.kt:BoundKdocClass$* TODO: kdoc bound to class</ID>
    <ID>ForbiddenComment:EdgeCases.kt: TODO: kdoc with tab	here </ID>
    <ID>EndOfSentenceFormat:EdgeCases.kt:GenericSuper$* STOPSHIP: top level kdoc * @param x TODO: ignored in param * </ID>
    <ID>EndOfSentenceFormat:EdgeCases.kt:BoundKdocClass$* TODO: kdoc bound to class</ID>
    <ID>EndOfSentenceFormat:EdgeCases.kt: TODO: kdoc with tab	here </ID>
    <ID>NoTabs:EdgeCases.kt:	</ID>
    <ID>NoTabs:EdgeCases.kt: </ID>
    <ID>EmptyKotlinFile:EmptyOnlyPkg.kt:demo.empty.EmptyOnlyPkg.kt</ID>
    <ID>UnnecessaryBackticks:EdgeCases.kt:GenericSuper.Companion$`weird_name`</ID>
    <ID>UnnecessaryBackticks:EdgeCases.kt:BoundKdocClass$`bad_param`</ID>
    <ID>LambdaParameterNaming:EdgeCases.kt:BoundKdocClass$`bad_param`</ID>
    <ID>BracesOnIfStatements:EdgeCases.kt:BoundKdocClass$if</ID>
    <ID>LargeClass:EdgeCases.kt:BoundKdocClass</ID>
    <ID>LongMethod:EdgeCases.kt:fun longMethodCase( a: Int, b: Int, ): Int</ID>
  </CurrentIssues>
</SmellBaseline>
"#;
    std::fs::write(root.join("detekt-baseline.xml"), baseline_xml).unwrap();

    let mut cfg = Config::new(root.clone());
    cfg.detekt_version = greenlight::rules::detekt_versions::DetektVersion::Alpha5;
    cfg.detekt = greenlight::yaml::parse(&std::fs::read_to_string(root.join("detekt.yml")).unwrap());
    cfg.lint_enabled = false;
    cfg.only = [
        "ForbiddenComment",
        "EndOfSentenceFormat",
        "NoTabs",
        "EmptyKotlinFile",
        "UnnecessaryBackticks",
        "LambdaParameterNaming",
        "BracesOnIfStatements",
        "LargeClass",
        "LongMethod",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let engine = Engine::new(cfg);
    let run = engine.run();
    let out = root.join("db.txt");
    let report = import(&root, &engine, &run, &["detekt-baseline.xml"], &out);
    assert_eq!((report.read, report.matched, report.pending, report.unmatched), (26, 26, 0, 0), "{}", report.text);

    // Detekt 1.x format using `$` between filename and signature also parses cleanly.
    std::fs::write(
        root.join("detekt1-baseline.xml"),
        "<?xml version=\"1.0\" ?>\n<SmellBaseline><CurrentIssues>\n<ID>LongMethod:EdgeCases.kt$fun longMethodCase( a: Int, b: Int, ): Int</ID>\n<ID>EmptyKotlinFile:EmptyOnlyPkg.kt$demo.empty.EmptyOnlyPkg.kt</ID>\n</CurrentIssues></SmellBaseline>\n",
    )
    .unwrap();
    let out1 = root.join("db1.txt");
    let report1 = import(&root, &engine, &run, &["detekt1-baseline.xml"], &out1);
    assert_eq!((report1.read, report1.matched, report1.pending, report1.unmatched), (2, 2, 0, 0), "{}", report1.text);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn lint_import_dedups_variants_normalizes_quotes_and_lintopts_baseline_matches() {
    let root = std::env::temp_dir().join(format!("greenlight-lint-b14-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app/src/main/res/layout")).unwrap();
    let root = greenlight::paths::canonical(&root).unwrap();

    std::fs::write(root.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    std::fs::write(
        root.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid {\n  lint {\n    baseline = file(\"lint-baseline-debug.xml\")\n  }\n}\n",
    )
    .unwrap();
    std::fs::write(root.join("app/src/main/AndroidManifest.xml"), "<manifest package=\"com.example\"><application/></manifest>\n").unwrap();
    std::fs::write(
        root.join("app/src/main/res/layout/one.xml"),
        "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Hello\"/>\n",
    )
    .unwrap();
    std::fs::write(
        root.join("app/src/main/res/layout/two.xml"),
        "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"World\"/>\n",
    )
    .unwrap();

    // First discover the exact HardcodedText messages emitted natively.
    let mut probe_cfg = Config::new(root.clone());
    probe_cfg.detekt_enabled = false;
    probe_cfg.ktlint_enabled = false;
    probe_cfg.lint_gradle = false;
    probe_cfg.only = vec!["HardcodedText".into()];
    let probe_run = Engine::new(probe_cfg).run();
    assert_eq!(probe_run.findings.len(), 2, "expected 2 HardcodedText findings");
    let msg_one = probe_run.findings.iter().find(|f| probe_run.files[f.file as usize].rel.ends_with("one.xml")).unwrap().msg.clone();
    let msg_two = probe_run.findings.iter().find(|f| probe_run.files[f.file as usize].rel.ends_with("two.xml")).unwrap().msg.clone();

    let norm_variant_one = msg_one.replace('"', "`") + ".";
    let xml_escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");

    std::fs::write(
        root.join("app/lint-baseline-debug.xml"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<issues format=\"6\">\n  <issue id=\"HardcodedText\" message=\"{}\">\n    <location file=\"src/main/res/layout/one.xml\"/>\n  </issue>\n  <issue id=\"HardcodedText\" message=\"{}\">\n    <location file=\"src/main/res/layout/two.xml\"/>\n  </issue>\n</issues>\n",
            xml_escape(&norm_variant_one),
            xml_escape(&msg_two),
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("app/lint-baseline-release.xml"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<issues format=\"6\">\n  <issue id=\"HardcodedText\" message=\"{}\">\n    <location file=\"src/main/res/layout/one.xml\"/>\n  </issue>\n</issues>\n",
            xml_escape(&msg_one),
        ),
    )
    .unwrap();

    // Variant union during `baseline --import` keeps 2 distinct entries, not 3, and matches both.
    let out = root.join("db.txt");
    let report = import(&root, &Engine::new(Config::new(root.clone())), &probe_run, &["app/lint-baseline-*.xml"], &out);
    assert_eq!((report.read, report.matched, report.unmatched), (2, 2, 0), "{}", report.text);

    // Module `android.lint.baseline` also matches quote-normalized messages when running native checks.
    let mut cfg = Config::new(root.clone());
    cfg.detekt_enabled = false;
    cfg.ktlint_enabled = false;
    let engine = Engine::new(cfg);
    let run = engine.run();
    let remaining: Vec<_> = run.findings.iter().filter(|f| run.metas[f.rule as usize].id == "HardcodedText").collect();
    assert!(remaining.is_empty(), "expected module baseline to hold normalized messages, remaining: {:?}", remaining);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn imported_findings_hold_pending_entries_across_detekt_lint_and_ktlint() {
    use greenlight::oracle::Expected;

    let root = std::env::temp_dir().join(format!("greenlight-b3-pending-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src/demo")).unwrap();
    let root = greenlight::paths::canonical(&root).unwrap();

    std::fs::write(root.join("src/demo/Sample.kt"), "package demo\nfun badFunc() {\n    println(1)\n}\n").unwrap();
    let out = root.join("db.txt");
    let mut baseline = Baseline::default();
    baseline.add_pending(Foreign::Detekt { scope: String::new(), rule: "DeepDetektRule".into(), file: "Sample.kt".into(), sig: "fun badFunc()".into() });
    baseline.add_pending(Foreign::Lint { scope: String::new(), id: "DeepLintRule".into(), path: "src/demo/Sample.kt".into(), message: "Deep lint issue".into(), text: String::new(), deps: false });
    baseline.add_pending(Foreign::Ktlint { scope: String::new(), rule: "custom:deep-ktlint".into(), path: "src/demo/Sample.kt".into(), line: 3, col: 5 });
    // An extra unmatched entry on a non-native rule that has imported findings stays pending (not stale).
    baseline.add_pending(Foreign::Lint { scope: String::new(), id: "DeepLintRule".into(), path: "src/demo/Sample.kt".into(), message: "Other variant deep lint issue".into(), text: String::new(), deps: false });
    baseline.save(&out).unwrap();

    let mut cfg = Config::new(root.clone());
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.only = vec!["EmptyKotlinFile".into()];
    let engine = Engine::new(cfg);
    let mut run = engine.run();

    greenlight::import::merge(
        &mut run,
        &root,
        vec![Expected { rule: "DeepDetektRule".into(), file: "src/demo/Sample.kt".into(), line: 2, col: 5, msg: "detekt deep".into(), severity: "warning".into(), text: None }],
        Origin::Detekt,
        &|_| false,
    );
    greenlight::import::merge(
        &mut run,
        &root,
        vec![Expected { rule: "DeepLintRule".into(), file: "src/demo/Sample.kt".into(), line: 2, col: 1, msg: "Deep lint issue".into(), severity: "warning".into(), text: None }],
        Origin::Lint,
        &|_| false,
    );
    greenlight::import::merge(
        &mut run,
        &root,
        vec![Expected { rule: "custom:deep-ktlint".into(), file: "src/demo/Sample.kt".into(), line: 3, col: 5, msg: "ktlint deep".into(), severity: "error".into(), text: None }],
        Origin::Ktlint,
        &|_| false,
    );

    let loaded = Baseline::load(&out).unwrap();
    let (new, stale) = loaded.diff(&run);
    let (new, stale) = loaded.diff_pending(&run, &root, &active(&engine), new, stale, None);
    assert!(new.is_empty(), "expected all imported findings to be held by #pending, new: {new:?}");
    assert_eq!(stale, 0, "expected unmatched #pending entry on non-native imported rule not to be stale");

    let _ = std::fs::remove_dir_all(&root);
}

/// `tests/fixtures/types/<RuleId>/baseline.xml` is the baseline detekt 2.0.0-alpha.7 wrote for the
/// fixture, run as its `expected.xml` was (`--analysis-mode full --create-baseline`). greenlight
/// reports nothing there that detekt does not (`type_fixtures_never_over_report`), so detekt's own
/// baseline must hold every one of its findings: one it does not hold is named by another
/// signature than detekt's entity has (`Entity.from(nameIdentifier)` is not
/// `Entity.atName(declaration)`, `Entity.from(keyword, property)` is not `Entity.from(keyword)`).
///
/// Needs the libraries, as the type fixtures do: skipped without `GREENLIGHT_TEST_CLASSPATH`
/// unless they are required (`CI` or `GREENLIGHT_REQUIRE_CLASSPATH` is set).
#[test]
fn type_fixture_findings_are_named_as_detekt_names_them() {
    let required = ["CI", "GREENLIGHT_REQUIRE_CLASSPATH"].iter().any(|v| std::env::var(v).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false")));
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_CLASSPATH") else {
        assert!(!required, "type fixture baselines: GREENLIGHT_TEST_CLASSPATH is not set, and the libraries are required here; run tools/ci/classpath.sh");
        println!("type fixture baselines: skipped (GREENLIGHT_TEST_CLASSPATH is not set)");
        return;
    };
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/types");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&base).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("baseline.xml").is_file()).collect();
    dirs.sort();
    assert!(dirs.len() >= 90, "type fixture baselines: only {} fixtures have a baseline.xml", dirs.len());
    let results = pool::each(&dirs, |_, dir| {
        let rule = dir.file_name().unwrap().to_string_lossy().to_string();
        let requires = std::fs::read_to_string(dir.join("requires.txt")).unwrap_or_default();
        if requires.lines().map(str::trim).any(|r| !r.is_empty() && !cp_text.lines().any(|l| Path::new(l.trim()).file_name().is_some_and(|n| n.to_string_lossy().contains(r)))) {
            assert!(!required, "type fixture baselines: {rule} needs a library the classpath does not have");
            return (0, None);
        }
        let out = std::env::temp_dir().join(format!("greenlight-import-types-{}-{rule}.txt", std::process::id()));
        let mut cfg = Config::new(dir.clone());
        cfg.only = vec![rule.clone()];
        cfg.lint_enabled = false;
        cfg.detekt_all_rules = true;
        cfg.exclude.push("expected.xml".into());
        cfg.exclude.push("baseline.xml".into());
        cfg.read_classpath_file(Path::new(&cp));
        cfg.lib_cache = None;
        let engine = Engine::new(cfg);
        let run = engine.run();
        let report = import(dir, &engine, &run, &["baseline.xml"], &out);
        let new = fresh(&engine, &run, &out);
        let _ = std::fs::remove_file(&out);
        (report.held, (!new.is_empty()).then(|| format!("{rule}: {} of {} findings are not held by detekt's baseline, e.g. {}", new.len(), run.findings.len(), new[0])))
    });
    let held = results.iter().map(|r| r.0).sum::<usize>();
    let failures: Vec<String> = results.into_iter().filter_map(|r| r.1).collect();
    println!("type fixture baselines: {held} findings held");
    assert!(failures.is_empty(), "findings named otherwise than detekt names them:\n{}", failures.join("\n"));
}

/// `LongParameterList` is reported at the parameter list and named by its function or constructor
/// (`Entity.from(parameterList, function)`); detekt 1.x named it by the list itself
/// (`Entity.from(parameterList)`), and a baseline it wrote still holds the finding.
#[test]
fn long_parameter_list_is_named_by_its_function_and_by_its_list_in_detekt_1() {
    let root = std::env::temp_dir().join(format!("greenlight-import-lpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src/demo")).unwrap();
    let root = greenlight::paths::canonical(&root).unwrap();
    std::fs::write(
        root.join("src/demo/Long.kt"),
        "package demo\n\nclass Holder {\n    private fun many(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int): Int = a\n}\n\nclass Wide(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int, h: Int)\n\nfun top(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int) {}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("detekt-baseline.xml"),
        "<?xml version=\"1.0\" ?>\n<SmellBaseline><CurrentIssues>\n<ID>LongParameterList:Long.kt:Holder$private fun many: Int</ID>\n<ID>LongParameterList:Long.kt:Wide</ID>\n<ID>LongParameterList:Long.kt:fun top</ID>\n</CurrentIssues></SmellBaseline>\n",
    )
    .unwrap();
    std::fs::write(
        root.join("detekt1-baseline.xml"),
        "<?xml version=\"1.0\" ?>\n<SmellBaseline><CurrentIssues>\n<ID>LongParameterList:Long.kt$Holder$(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int)</ID>\n<ID>LongParameterList:Long.kt$Wide$(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int, h: Int)</ID>\n<ID>LongParameterList:Long.kt$(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int)</ID>\n</CurrentIssues></SmellBaseline>\n",
    )
    .unwrap();
    let (engine, run) = analyse(&root, false, false, &["LongParameterList"]);
    assert_eq!(run.findings.len(), 3);
    for name in ["detekt-baseline.xml", "detekt1-baseline.xml"] {
        let out = root.join(format!("{name}.txt"));
        let report = import(&root, &engine, &run, &[name], &out);
        assert_eq!((report.read, report.matched, report.unmatched), (3, 3, 0), "{name}: {}", report.text);
        assert!(fresh(&engine, &run, &out).is_empty(), "{name}: {}", report.text);
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// `tests/fixtures/baseline-wrapper-alpha5`: files, and the baseline detekt 2.0.0-alpha.5 wrote for
/// them with its ktlint wrapper plugin (`--all-rules --build-upon-default-config --config detekt.yml
/// --plugins detekt-rules-ktlint-wrapper-2.0.0-alpha.5.jar --create-baseline`). That release (and
/// alpha.6) names a wrapper finding by the node the ktlint rule was visiting when it emitted
/// (`Entity.from(node.psi)`): a value argument list, the last leaf of a line too long, the first
/// operator of a chain, the file, a KDoc, a class body, a keyword, a lambda's body with the
/// comments at its edges. Every entry must meet a finding, and every finding of detekt's an entry.
#[test]
fn ktlint_wrapper_findings_are_named_by_the_visited_node_in_detekt_alpha5() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/baseline-wrapper-alpha5");
    let root = std::env::temp_dir().join(format!("greenlight-import-wrapper-a5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&from, &root);
    let root = greenlight::paths::canonical(&root).unwrap();
    let mut cfg = Config::new(root.clone());
    cfg.detekt_all_rules = true;
    cfg.detekt_version = greenlight::rules::detekt_versions::DetektVersion::Alpha5;
    cfg.detekt = greenlight::yaml::parse(&std::fs::read_to_string(root.join("detekt.yml")).unwrap());
    cfg.lint_enabled = false;
    cfg.types_enabled = false;
    let engine = Engine::new(cfg);
    let run = engine.run();
    let out = root.join("db.txt");
    let report = import(&root, &engine, &run, &["detekt-baseline.xml"], &out);
    assert_eq!((report.read, report.matched, report.pending, report.unmatched), (130, 130, 0, 0), "{}", report.text);
    let written = std::fs::read_to_string(root.join("detekt-baseline.xml")).unwrap();
    for id in [
        "ArgumentListWrapping:chains.kt:Chains$(1111111111, 2222222222, 3333333333, 4444444444, 5555555555, 6666666666, 77777777)",
        "MaximumLineLength:chains.kt:Chains$// trailing comment",
        "ChainMethodContinuation:chains.kt:Chains$?.",
        "Filename:chains.kt:demo.more.chains.kt",
        "NoUnusedImports:chains.kt:import kotlin.math.max",
        "FinalNewline:NoNewline.kt:demo.more.NoNewline.kt",
        "Kdoc:chains.kt:Chains$/** Not allowed here. */",
        "StatementWrapping:Visits.kt:Visits$/* c */ foo(x)",
    ] {
        assert!(written.contains(&format!("<ID>{id}</ID>")), "{id}");
    }
    // What is left is what detekt runs only with type resolution, which its baseline was made without.
    let left: Vec<String> = fresh(&engine, &run, &out).into_iter().filter(|f| !f.starts_with("LongParameterList ")).collect();
    assert!(left.is_empty(), "not held by detekt's baseline: {left:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// `tests/fixtures/baseline-wrapper`: one file, and the baseline detekt 2.0.0-alpha.7 wrote for it
/// with its ktlint wrapper plugin (`--all-rules --plugins detekt-rules-ktlint-wrapper --create-baseline`).
/// A wrapper finding is named by the leaf at ktlint's offset (`root.findElementAt(offset)`): the
/// white space there (one space, once collapsed), or a doc comment's own leaf (`/**`) inside the
/// declaration the comment is bound to. Every entry must meet a finding, and every finding of
/// detekt's an entry.
#[test]
fn ktlint_wrapper_findings_are_named_by_the_leaf_at_their_offset() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/baseline-wrapper");
    let root = std::env::temp_dir().join(format!("greenlight-import-wrapper-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&from, &root);
    let root = greenlight::paths::canonical(&root).unwrap();
    let mut cfg = Config::new(root.clone());
    cfg.detekt_all_rules = true;
    cfg.detekt = greenlight::yaml::parse(&std::fs::read_to_string(root.join("detekt.yml")).unwrap());
    cfg.lint_enabled = false;
    cfg.types_enabled = false;
    let engine = Engine::new(cfg);
    let run = engine.run();
    let out = root.join("db.txt");
    let report = import(&root, &engine, &run, &["detekt-baseline.xml"], &out);
    assert_eq!((report.read, report.matched, report.pending, report.unmatched), (40, 40, 0, 0), "{}", report.text);
    // Named by white space, in and out of a class, and by a doc comment's opening.
    for id in ["NoEmptyFirstLineInClassBody:Wrapped.kt:Wrapped.Inner$ ", "Wrapping:Wrapped.kt: ", "Kdoc:Wrapped.kt:/**", "NoConsecutiveComments:Wrapped.kt:Wrapped$/**"] {
        assert!(std::fs::read_to_string(root.join("detekt-baseline.xml")).unwrap().contains(&format!("<ID>{id}</ID>")), "{id}");
    }
    // What is left is what detekt runs only with type resolution, which its baseline was made without.
    let left: Vec<String> = fresh(&engine, &run, &out).into_iter().filter(|f| !f.starts_with("LongParameterList ")).collect();
    assert!(left.is_empty(), "not held by detekt's baseline: {left:?}");
    let _ = std::fs::remove_dir_all(&root);
}
