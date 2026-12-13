//! Issue #192's acceptance suite for a rule handed the dependency declarations of Kotlin build
//! scripts: one body of checks, run through each entry point (a rule crate's own `greenlight`,
//! `tests/ported_gradle_lint.rs`, and the example plugin, `tests/plugin.rs`) by giving it a way to
//! run the rules. It uses the ports of `examples/ported/` (`SampleOnlyDependency`, and the
//! probe, `DependencyProbe*`) on `tests/fixtures/ported-gradle-lint`, whose `expected.xml` is the
//! report of the real Android lint's original Kotlin detectors (`tools/lint/gradle-deps/`).
#![allow(dead_code)]

use greenlight::oracle::read_lint;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// One finding: file (relative to the root), line, column, rule, message.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub rule: String,
    pub msg: String,
}

impl Found {
    pub fn new(file: &str, line: u32, col: u32, rule: &str, msg: &str) -> Found {
        Found { file: file.into(), line, col, rule: rule.into(), msg: msg.into() }
    }
    fn at(&self) -> String {
        format!("{}:{}:{}", self.file, self.line, self.col)
    }
}

/// Run the rules named (`--only`) on a project root.
pub type Runner<'a> = &'a dyn Fn(&Path, &[&str]) -> Vec<Found>;

/// The same with a project model (the text of a `.greenlight/model`).
pub type ModelRunner<'a> = &'a dyn Fn(&Path, &[&str], &str) -> Vec<Found>;

/// `greenlight ARGS` (argv without the program name), for what only the command line does
/// (`parity`, `baseline`): its exit status.
pub type Cli<'a> = &'a dyn Fn(&[String]) -> i32;

pub const SAMPLE_ONLY: &str = "SampleOnlyDependency";
pub const VALUE: &str = "DependencyProbeValue";
pub const PROPERTY: &str = "DependencyProbeProperty";
pub const STATEMENT: &str = "DependencyProbeStatement";
pub const NESTED: &str = "DependencyProbeNested";
pub const CALL: &str = "DependencyProbeCall";
pub const IDS: &[&str] = &[SAMPLE_ONLY, VALUE, PROPERTY, STATEMENT, NESTED, CALL];

/// The modules whose scripts lint visits and greenlight does not, or not all of: the Groovy one,
/// and the one of the forms the documentation's table says are not delivered.
pub const LEFT_TO_LINT: &[&str] = &["undelivered/", "legacy/"];

/// The module of the method-call forms (issue #211): its calls are compared exactly, its
/// declarations (most of them forms the table says are not delivered: a call, `(…)`, a template
/// as the value) are left to lint.
pub const CALLS: &str = "calls/";

/// The probes of the declarations (`checkDslPropertyAssignment`).
pub const DECLARATION_PROBES: &[&str] = &[VALUE, PROPERTY, STATEMENT, NESTED];

pub fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported-gradle-lint")
}

/// The convention-plugin layout (docs/CUSTOM-RULES.md, "Which scripts").
pub fn conventions() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported-gradle-lint-conventions")
}

/// What makes a test script's module one lint analyses, as far as greenlight can tell without a
/// model (a module that applies no Android plugin hands over nothing).
pub const ANDROID: &str = "plugins {\n    id(\"com.android.library\")\n}\n\n";

pub fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-gradle-ref-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// What the real lint reported (the committed `expected.xml`).
pub fn lint_reference() -> Vec<Found> {
    report_of(&fixture())
}

/// The real lint's report of a fixture.
pub fn report_of(root: &Path) -> Vec<Found> {
    let root = root.to_path_buf();
    let mut v: Vec<Found> =
        read_lint(&root.join("expected.xml"), &root, None).unwrap().into_iter().map(|e| Found { file: e.file, line: e.line, col: e.col, rule: e.rule, msg: e.msg }).collect();
    v.sort();
    v
}

fn left_to_lint(f: &Found) -> bool {
    LEFT_TO_LINT.iter().any(|p| f.file.starts_with(p)) || f.file.starts_with(CALLS) && DECLARATION_PROBES.contains(&f.rule.as_str())
}

fn sorted(mut v: Vec<Found>) -> Vec<Found> {
    v.sort();
    v
}

/// The findings of one rule in one file, as `line:column`.
fn places(found: &[Found], file: &str, rule: &str) -> Vec<String> {
    found.iter().filter(|f| f.file == file && f.rule == rule).map(|f| format!("{}:{}", f.line, f.col)).collect()
}

fn lines(found: &[Found], file: &str, rule: &str) -> Vec<u32> {
    found.iter().filter(|f| f.file == file && f.rule == rule).map(|f| f.line).collect()
}

fn show(v: &[Found]) -> String {
    v.iter().map(|f| format!("{} {} {}", f.at(), f.rule, f.msg.lines().next().unwrap_or(""))).collect::<Vec<_>>().join("\n")
}

/// Zero missed, zero extra, identical lines, columns and messages against the real lint, on
/// every module whose declarations are delivered; and, in the two modules left to lint, nothing
/// lint does not report, and exactly the declarations the documentation lists as not delivered
/// among the ones it does.
pub fn matches_the_lint_reference(run: Runner) {
    let lint = lint_reference();
    assert!(lint.len() > 250, "the reference holds {} findings", lint.len());
    let ours = run(&fixture(), IDS);
    let (lint_kept, lint_left): (Vec<Found>, Vec<Found>) = lint.iter().cloned().partition(|f| !left_to_lint(f));
    let ours_kept: Vec<Found> = ours.iter().filter(|f| !left_to_lint(f)).cloned().collect();
    let (missed, extra): (Vec<&Found>, Vec<&Found>) = (lint_kept.iter().filter(|f| !ours_kept.contains(f)).collect(), ours_kept.iter().filter(|f| !lint_kept.contains(f)).collect());
    assert!(missed.is_empty() && extra.is_empty(), "missed (lint only): {missed:#?}\nextra (greenlight only): {extra:#?}");
    assert_eq!(sorted(ours_kept.clone()), lint_kept);

    // The Groovy script: lint visits it, greenlight never parses it.
    assert!(lint_left.iter().any(|f| f.file == "legacy/build.gradle"), "the reference has no finding in the Groovy script");
    assert!(!ours.iter().any(|f| f.file.starts_with("legacy/")), "{}", show(&ours));

    // The forms of the table: what lint hands over and greenlight does not, line by line
    // (docs/CUSTOM-RULES.md, "Which declarations"), and the one declaration both deliver.
    let ours_left: Vec<&Found> = ours.iter().filter(|f| f.file.starts_with("undelivered/")).collect();
    assert!(ours_left.iter().all(|f| lint.contains(f)), "greenlight reports where lint does not: {ours_left:#?}");
    let lint_only: BTreeSet<u32> = lint_left.iter().filter(|f| f.file.starts_with("undelivered/") && f.rule == VALUE && !ours_left.contains(f)).map(|f| f.line).collect();
    let expected: BTreeSet<u32> = [
        15, 16, 17, 18, // "$group:images", "${group}:images", """…""", an escape (1)
        19, 20, // libs.example.core.get(), kotlin("stdlib")
        21, 22, 23, // platform(…), enforcedPlatform(…), testFixtures(…)
        24, 25, 26, // project(":app"), files(…), fileTree(…)
        27, 28, // a variable, group + ":images:1.0.0"
        36, 37, // `api(…)` and another configuration than `implementation` in `constraints { }`
        40, // "mySet"(…), a string callee
    ]
    .into_iter()
    .collect();
    assert_eq!(lint_only, expected);
    assert_eq!(ours_left.iter().filter(|f| f.rule == VALUE).map(|f| f.line).collect::<Vec<_>>(), [41], "{ours_left:#?}");
    // And lint hands over none of: add("…", x), a named argument (single or not: lint routes
    // them to checkMethodCall), three strings, a trailing lambda, a qualified call (what it hands
    // over from inside the trailing lambda, `isTransitive = false`, is another statement).
    for line in 29..=35 {
        assert!(!lint.iter().any(|f| f.file == "undelivered/build.gradle.kts" && f.line == line && f.rule != NESTED && f.rule != CALL), "line {line}");
    }
    // Those go to `checkMethodCall`, and greenlight hands every one of them over too (#211): of
    // the calls of the module, it leaves to lint only the qualified one and the string callee.
    let undelivered_call = |line: u32| lint.iter().any(|f| f.file == "undelivered/build.gradle.kts" && f.line == line && f.rule == CALL);
    assert!((29..=35).all(undelivered_call));
    let calls_lint_only: BTreeSet<u32> = lint_left.iter().filter(|f| f.file.starts_with("undelivered/") && f.rule == CALL && !ours_left.contains(f)).map(|f| f.line).collect();
    assert_eq!(calls_lint_only.into_iter().collect::<Vec<_>>(), [39, 40], "project.dependencies.add(…), \"mySet\"(…)");
    let nested: Vec<String> = lint_left.iter().filter(|f| f.rule == NESTED && f.file.starts_with("undelivered/")).map(|f| format!("{} {}", f.line, f.msg)).collect();
    assert_eq!(nested, ["34 nested isTransitive false mySet/dependencies", "36 nested api libs.example.images constraints/dependencies", "37 nested mySet libs.example.images constraints/dependencies"]);
    assert!(!ours.iter().any(|f| f.file.starts_with("undelivered/") && f.rule == NESTED), "{}", show(&ours));

    // The method-call module: its calls are compared above (exactly); of its declarations,
    // nothing lint does not report, and the ones handed over are those of the forms the table
    // says yes to.
    let ours_calls: Vec<&Found> = ours.iter().filter(|f| f.file.starts_with(CALLS) && DECLARATION_PROBES.contains(&f.rule.as_str())).collect();
    assert!(ours_calls.iter().all(|f| lint.contains(f)), "greenlight reports where lint does not: {ours_calls:#?}");
    let values: Vec<String> = ours_calls.iter().filter(|f| f.rule == VALUE).map(|f| format!("{} {}", f.line, f.msg)).collect();
    assert_eq!(
        values,
        [
            "56 value mySet libs.example.images dependencies/-",
            "63 value mySet \"com.example:images:1.0.0\" dependencies/-",
            // `return@dependencies constraints { }`: lint's `parentParent` steps over the `return`.
            "137 value implementation \"com.example:images:1.0.0\" constraints/dependencies",
        ]
    );
    assert!(lint.iter().filter(|f| f.file.starts_with(CALLS) && f.rule == CALL).count() > 80);
}

/// Allowed and forbidden paths: the rule's directory condition, a module at the root, nested
/// modules, a directory named `samples` that is not at the start of the path.
pub fn allowed_and_forbidden_paths(run: Runner) {
    let found = run(&fixture(), &[SAMPLE_ONLY]);
    let at = |file: &str| places(&found, file, SAMPLE_ONLY);
    assert_eq!(at("build.gradle.kts"), ["11:20"], "a module at the root is forbidden");
    assert_eq!(at("app/build.gradle.kts"), ["11:20"]);
    assert_eq!(at("features/samples/other/build.gradle.kts"), ["11:20"], "`samples/` must start the path");
    assert!(at("samples/demo/build.gradle.kts").is_empty(), "under samples/");
    assert!(at("samples/nested/deep/build.gradle.kts").is_empty(), "nested under samples/");
    assert_eq!(found.iter().filter(|f| f.rule == SAMPLE_ONLY).map(|f| f.msg.as_str()).collect::<BTreeSet<_>>().len(), 1);
    assert_eq!(found[0].msg, "`libs.example.images` is for the samples only: declare it in a module under `samples/`");
    // Nothing else of the module's scripts: no other catalog entry, no coordinate.
    assert!(!found.iter().any(|f| f.file == "app/build.gradle.kts" && f.line != 11), "{}", show(&found));
    // The directory is the one of the script (a module's), whatever the root it is checked from.
    let dir = temp_dir("moved");
    copy_dir(&fixture().join("samples/demo"), &dir.join("samples/demo"));
    copy_dir(&fixture().join("app"), &dir.join("modules/app"));
    std::fs::copy(fixture().join("gradle/libs.versions.toml"), {
        std::fs::create_dir_all(dir.join("gradle")).unwrap();
        dir.join("gradle/libs.versions.toml")
    })
    .unwrap();
    let found = run(&dir, &[SAMPLE_ONLY]);
    assert_eq!(found.iter().map(|f| f.at()).collect::<Vec<_>>(), ["modules/app/build.gradle.kts:11:20"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Variant configurations: the configuration is whatever name is called, and the three
/// locations are where lint puts them for each.
pub fn variant_configurations(run: Runner) {
    let found = run(&fixture(), IDS);
    let file = "variants/build.gradle.kts";
    // (line, configuration, a coordinate rather than the accessor)
    let configs = [
        (23, "implementation"),
        (24, "api"),
        (25, "compileOnly"),
        (26, "runtimeOnly"),
        (27, "debugImplementation"),
        (28, "releaseImplementation"),
        (29, "freeDebugImplementation"),
        (30, "testImplementation"),
        (31, "androidTestImplementation"),
        (32, "ksp"),
        (33, "kapt"),
        (34, "annotationProcessor"),
        (35, "customConfig"),
    ];
    for (line, name) in configs {
        let value = "libs.example.images";
        let col = 5 + name.len() as u32 + 1;
        let msg = |at: &str| format!("{at} {name} {value} dependencies/-");
        for (rule, at, c) in [(VALUE, "value", col), (PROPERTY, "property", 5), (STATEMENT, "statement", 5)] {
            assert!(found.contains(&Found::new(file, line, c, rule, &msg(at))), "{name}: {at} at {line}:{c}\n{}", show(&found));
        }
        // Every one of them is the sample-only dependency, in a module that is not under samples/.
        assert_eq!(places(&found, file, SAMPLE_ONLY).iter().filter(|p| p.starts_with(&format!("{line}:"))).count(), 1, "{name}");
    }
    // Coordinates: `implementation` and `ksp`, the value with its quotes.
    assert!(found.contains(&Found::new(file, 36, 20, VALUE, "value implementation \"com.example:images:1.0.0\" dependencies/-")));
    assert!(found.contains(&Found::new(file, 37, 9, VALUE, "value ksp \"com.example:images:1.0.0\" dependencies/-")));
    assert_eq!(lines(&found, file, SAMPLE_ONLY).len(), configs.len(), "a coordinate is not `libs.example.images` (lint's value is the string)");
}

/// Aliases: catalog accessors of several depths, a bundle, a second catalog, coordinates with and
/// without a version, `@aar`, a classifier, a template; and the value as written.
pub fn aliases(run: Runner) {
    let found = run(&fixture(), &[VALUE]);
    let file = "aliases/build.gradle.kts";
    let want = [
        (16, 20, "implementation libs.example.images"),
        (17, 20, "implementation libs.example.images.extra"),
        (18, 20, "implementation libs.example.ui.compose.material"),
        (19, 20, "implementation libs.bundles.ui"),
        (20, 20, "implementation deps.extra"),
        (21, 20, "implementation deps.images"),
        (22, 12, "extras \"com.example:images\""),
        (23, 20, "implementation \"com.example:images:1.0.0\""),
        (24, 12, "extras \"com.example:images:1.0.0@aar\""),
        (25, 12, "extras \"com.example:images:1.0.0:sources@jar\""),
        (26, 20, "implementation \"com.example:images:$version\""),
        (27, 20, "implementation \"com.example:images:${version}\""),
        (28, 20, "implementation (libs.example.images)"),
        (29, 20, "implementation libs.example.images"),
        (32, 9, "implementation libs.example.images"),
        (35, 9, "implementation \"com.example:images:1.0.0\""),
    ];
    let got: Vec<(u32, u32, String)> = found.iter().filter(|f| f.file == file).map(|f| (f.line, f.col, f.msg.strip_prefix("value ").unwrap().strip_suffix(" dependencies/-").unwrap().to_string())).collect();
    let expected: Vec<(u32, u32, String)> = want.iter().map(|&(l, c, m)| (l, c, m.to_string())).collect();
    assert_eq!(got, expected);
    // A second catalog's `deps.images` is not `libs.example.images`; a longer accessor neither.
    assert_eq!(places(&run(&fixture(), &[SAMPLE_ONLY]), file, SAMPLE_ONLY), ["16:20", "29:20", "32:9"]);
}

/// Comments in every position leave the locations where lint has them: before the call, between
/// the name and the parenthesis, inside the argument and the accessor, after it, trailing, block
/// comments over several lines, a line comment inside an accessor. And declarations in comments
/// are none.
pub fn comments(run: Runner) {
    let mut found = run(&fixture(), &[VALUE, PROPERTY, STATEMENT, SAMPLE_ONLY]);
    let file = "comments/build.gradle.kts";
    found.retain(|f| f.file == file);
    // (line of the call, its name's column, line and column of the value): lint's, measured.
    let calls: [(u32, u32, u32, u32); 14] = [
        (11, 27, 11, 42), // /* before the call */ implementation(libs…)
        (12, 5, 12, 56),  // implementation /* between name and parenthesis */ (libs…)
        (13, 5, 13, 54),  // implementation(/* inside, before the argument */ libs…)
        (14, 5, 14, 20),  // implementation(libs… /* inside, after the argument */)
        (15, 5, 15, 20),  // libs./* in the accessor */example.images
        (16, 5, 16, 20),  // libs.example/* glued */.images
        (17, 5, 17, 20),  // libs.example. // line comment after a dot ⏎ images
        (19, 5, 19, 20),  // trailing // comment
        (20, 5, 20, 20),  // trailing /* comment */
        (21, 5, 21, 35),  // implementation(/* a string */ "…")
        (22, 5, 22, 43),  // implementation /* name */ ( /* arg */ "…" /* end */ )
        (27, 5, 27, 20),  // after a block comment over three lines
        (28, 5, 30, 9),   // the argument two lines below, a comment line in between
        (32, 5, 33, 17),  // implementation(/* multi ⏎ line */ libs…)
    ];
    for (line, name, value_line, value) in calls {
        for rule in [PROPERTY, STATEMENT] {
            assert!(found.iter().any(|f| f.rule == rule && f.file == file && f.line == line && f.col == name), "{rule} of line {line} at {name}\n{}", show(&found));
        }
        assert!(found.iter().any(|f| f.rule == VALUE && f.file == file && f.line == value_line && f.col == value), "value of line {line} at {value_line}:{value}\n{}", show(&found));
    }
    assert_eq!(found.iter().filter(|f| f.rule == VALUE).count(), calls.len());
    // A comment inside the accessor stays in the value, as lint's; the trailing one after the
    // argument does not, and what is sample-only is only the plain accessor.
    let value = |line: u32| found.iter().find(|f| f.rule == VALUE && f.line == line).map(|f| f.msg.clone()).unwrap();
    assert_eq!(value(15), "value implementation libs./* in the accessor */example.images dependencies/-");
    assert_eq!(value(14), "value implementation libs.example.images dependencies/-");
    assert_eq!(places(&found, file, SAMPLE_ONLY), ["11:42", "12:56", "13:54", "14:20", "19:20", "20:20", "27:20", "30:9", "33:17"]);
    // The commented-out declarations (lines 34 and 35) are no declarations.
    assert!(found.iter().all(|f| f.line < 34));
}

/// Each of the three report locations, on a script of one declaration of each shape: the value
/// (the argument's start), the property (the configuration's name), the statement (the call's
/// start). The reference holds each of these shapes (`aliases/`, `comments/`).
pub fn report_locations(run: Runner) {
    let dir = temp_dir("locations");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("build.gradle.kts"),
        format!("{ANDROID}dependencies {{\n    implementation(libs.a.b)\n    api  ( \"g:a:1\" )\n    implementation((libs.a.b))\n    debugImplementation(\n        libs.a.b,\n    )\n}}\n"),
    )
    .unwrap();
    let found = run(&dir, &[VALUE, PROPERTY, STATEMENT]);
    let at = |rule: &str| found.iter().filter(|f| f.rule == rule).map(|f| f.at()).collect::<Vec<_>>();
    assert_eq!(at(VALUE), ["build.gradle.kts:6:20", "build.gradle.kts:7:12", "build.gradle.kts:8:20", "build.gradle.kts:10:9"]);
    assert_eq!(at(PROPERTY), ["build.gradle.kts:6:5", "build.gradle.kts:7:5", "build.gradle.kts:8:5", "build.gradle.kts:9:5"]);
    assert_eq!(at(STATEMENT), at(PROPERTY), "the call of an unqualified call starts at its name");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Suppression in a build script, as lint's: `//noinspection`, `@Suppress`, `@SuppressLint`
/// (against the real lint, `suppress/` of the reference), `lint.xml` (by path and by id), and a
/// baseline round trip.
pub fn suppression(run: Runner, cli: Cli) {
    let found = run(&fixture(), IDS);
    let file = "suppress/build.gradle.kts";
    // lint: the issue named, `all`, in a comment before the statement, or an annotation on it or
    // around it; another issue's does not suppress.
    assert_eq!(places(&found, file, SAMPLE_ONLY), ["43:17"]);
    assert_eq!(places(&found, file, VALUE), ["16:20", "22:17", "27:20", "32:20", "37:20", "39:9", "43:17"]);
    assert_eq!(lines(&found, file, PROPERTY), [16, 18, 22, 27, 32, 37, 39, 43]);

    // lint.xml, by path and by id: the module's own, and one at the root.
    let ignored = places(&found, "ignored/build.gradle.kts", SAMPLE_ONLY);
    assert!(ignored.is_empty(), "`ignored/lint.xml` ignores the path: {ignored:?}");
    let dir = temp_dir("lintxml");
    copy_dir(&fixture(), &dir);
    let all = run(&dir, &[SAMPLE_ONLY]).len();
    assert_eq!(all, 38);
    std::fs::write(dir.join("lint.xml"), "<lint>\n    <issue id=\"SampleOnlyDependency\">\n        <ignore path=\"app/**\" />\n        <ignore path=\"variants/build.gradle.kts\" />\n    </issue>\n    </lint>\n").unwrap();
    let found = run(&dir, &[SAMPLE_ONLY]);
    assert!(found.iter().all(|f| !f.file.starts_with("app/") && !f.file.starts_with("variants/")), "{}", show(&found));
    assert_eq!(found.len(), all - 14);
    // by id: `severity="ignore"` turns the issue off (a run that is not `--only` it, which would
    // turn it back on, as for lint's own `--check`); on by default, it reports without that.
    let on_by_default = |dir: &Path| run(dir, &[]).into_iter().filter(|f| f.rule == SAMPLE_ONLY).count();
    std::fs::remove_file(dir.join("lint.xml")).unwrap();
    assert_eq!(on_by_default(&dir), all);
    std::fs::write(dir.join("lint.xml"), "<lint>\n    <issue id=\"SampleOnlyDependency\" severity=\"ignore\" />\n</lint>\n").unwrap();
    assert_eq!(on_by_default(&dir), 0);

    // A baseline round trip: `greenlight baseline`, then a clean run, and one more finding is new.
    std::fs::remove_file(dir.join("lint.xml")).unwrap();
    let args = |cmd: &str| -> Vec<String> { [cmd, dir.to_str().unwrap(), "--only", SAMPLE_ONLY, "--baseline", dir.join("baseline.txt").to_str().unwrap(), "--quiet"].iter().map(|s| s.to_string()).collect() };
    assert_eq!(cli(&args("check")), 1, "errors before the baseline");
    assert_eq!(cli(&args("baseline")), 0);
    assert!(std::fs::read_to_string(dir.join("baseline.txt")).unwrap().contains("SampleOnlyDependency"));
    assert_eq!(cli(&args("check")), 0, "clean with the baseline");
    let mut app = std::fs::read_to_string(dir.join("app/build.gradle.kts")).unwrap();
    app.push_str("\ndependencies {\n    api(libs.example.images)\n}\n");
    std::fs::write(dir.join("app/build.gradle.kts"), app).unwrap();
    assert_eq!(cli(&args("check")), 1, "a new declaration is not in the baseline");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `greenlight baseline --import` of lint's own baseline: an entry for a finding of the port holds
/// it as one for a lint issue does (by issue, file and message, wherever the line), and a second
/// finding of the same kind is new. The entry is the reference report's, written as lint writes a
/// module's `lint-baseline.xml` (its file relative to the module).
pub fn lint_baseline_import(cli: Cli) {
    let dir = temp_dir("import");
    for f in ["settings.gradle.kts", "gradle/libs.versions.toml", "app/build.gradle.kts"] {
        std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
        std::fs::copy(fixture().join(f), dir.join(f)).unwrap();
    }
    let entry = lint_reference().into_iter().find(|f| f.file == "app/build.gradle.kts" && f.rule == SAMPLE_ONLY).unwrap();
    assert_eq!((entry.line, entry.col), (11, 20));
    let baseline = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<issues format=\"6\" by=\"lint 9.6.0-alpha02\" type=\"baseline\" client=\"gradle\" dependencies=\"false\" name=\"AGP (9.6.0-alpha02)\" variant=\"all\" version=\"9.6.0-alpha02\">\n\n    <issue\n        id=\"{}\"\n        message=\"{}\"\n        errorLine1=\"    implementation(libs.example.images)\"\n        errorLine2=\"                   ~~~~~~~~~~~~~~~~~~~\">\n        <location\n            file=\"build.gradle.kts\"\n            line=\"11\"\n            column=\"20\"/>\n    </issue>\n\n</issues>\n",
        entry.rule, entry.msg
    );
    std::fs::write(dir.join("app/lint-baseline.xml"), baseline).unwrap();
    let db = dir.join("baseline.txt");
    let args = |cmd: &str, extra: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = [cmd, dir.to_str().unwrap(), "--only", SAMPLE_ONLY, "--baseline", db.to_str().unwrap(), "--quiet"].iter().map(|s| s.to_string()).collect();
        v.extend(extra.iter().map(|s| s.to_string()));
        v
    };
    assert_eq!(cli(&args("check", &[])), 1, "the finding, before the baseline");
    assert_eq!(cli(&args("baseline", &["--import", "app/lint-baseline.xml"])), 0);
    assert!(std::fs::read_to_string(&db).unwrap().contains(SAMPLE_ONLY));
    assert_eq!(cli(&args("check", &[])), 0, "held by lint's entry");
    // The line moves: still held.
    let path = dir.join("app/build.gradle.kts");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("// moved\n{text}")).unwrap();
    assert_eq!(cli(&args("check", &[])), 0, "held wherever the line");
    // A second one is new: an entry holds one finding.
    std::fs::write(&path, format!("// moved\n{text}\ndependencies {{\n    api(libs.example.images)\n}}\n")).unwrap();
    assert_eq!(cli(&args("check", &[])), 1, "a second finding is new");
    let _ = std::fs::remove_dir_all(&dir);
}

/// One row of the documentation's table of forms (docs/CUSTOM-RULES.md, "Which declarations"):
/// its examples (the code spans of the first column before any note in parentheses) and whether
/// it says they are delivered.
#[derive(Debug)]
pub struct TableRow {
    pub examples: Vec<String>,
    pub delivered: bool,
}

/// The table's rows, read from the documentation itself.
pub fn table_rows() -> Vec<TableRow> {
    let docs = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/CUSTOM-RULES.md")).unwrap();
    let section = &docs[docs.find("### Gradle dependency declarations").expect("the section")..];
    let table = &section[section.find("| Form | Delivered |").expect("the table")..];
    let mut rows = Vec::new();
    for line in table.lines().skip(2) {
        let Some(line) = line.strip_prefix("| ") else { break };
        // The cells, split at `|` outside code spans; the code spans of the first one before a
        // parenthesis outside them.
        let (mut cells, mut cell, mut code, mut examples, mut span, mut noted) = (Vec::new(), String::new(), false, Vec::new(), String::new(), false);
        for c in line.chars() {
            match c {
                '`' => {
                    if code && cells.is_empty() && !noted {
                        examples.push(std::mem::take(&mut span));
                    }
                    span.clear();
                    code = !code;
                }
                '|' if !code => cells.push(std::mem::take(&mut cell).trim().to_string()),
                '(' if !code && cells.is_empty() => noted = true,
                _ if code => span.push(c),
                _ => {}
            }
            if c != '|' || code {
                cell.push(c);
            }
        }
        let delivered = match cells.get(1).map(String::as_str) {
            Some("yes") => true,
            Some(d) if d.starts_with("no") => false,
            other => panic!("a row of the table says neither yes nor no ({other:?}): {line}"),
        };
        assert!(!examples.is_empty(), "a row of the table has no example: {line}");
        rows.push(TableRow { examples, delivered });
    }
    rows
}

/// The script of one example: a file name holds a module's script with one declaration that is
/// delivered (`implementation(libs.example.images)`); a block (`{` before any `(`) stands at the
/// top level of a module's `build.gradle.kts`; a statement stands in `dependencies { }`. Each
/// applies an Android plugin, so that only the form decides.
fn example_script(example: &str) -> (String, String) {
    let is_file = !example.contains([' ', '(', '{']) && (example.ends_with(".gradle.kts") || example.ends_with(".gradle"));
    if is_file {
        return (example.to_string(), format!("{ANDROID}dependencies {{\n    implementation(libs.example.images)\n}}\n"));
    }
    let block = example.find('{').is_some_and(|b| example.find('(').is_none_or(|p| b < p));
    let body = if block { format!("{example}\n") } else { format!("dependencies {{\n    {example}\n}}\n") };
    ("build.gradle.kts".to_string(), format!("{ANDROID}{body}"))
}

/// Every example of every row of the documentation's table, each the only declaration of a module
/// of its own, is delivered (seen by the probe, at its value or in a block inside
/// `dependencies { }`) exactly when its row says so. The table is read from the documentation:
/// a row whose yes or no changes, or a row added, is checked as it then says.
pub fn the_forms_of_the_table(run: Runner) {
    let rows = table_rows();
    assert!(rows.len() >= 20 && rows.iter().any(|r| r.delivered) && rows.iter().any(|r| !r.delivered), "{rows:#?}");
    let dir = temp_dir("forms");
    let mut cases = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        for (j, example) in row.examples.iter().enumerate() {
            let (name, script) = example_script(example);
            let module = format!("form{i}x{j}");
            std::fs::create_dir_all(dir.join(&module)).unwrap();
            std::fs::write(dir.join(&module).join(&name), &script).unwrap();
            cases.push((format!("{module}/{name}"), example.clone(), row.delivered, script));
        }
    }
    let found = run(&dir, &[VALUE, NESTED]);
    for (file, example, delivered, script) in &cases {
        let seen = found.iter().filter(|f| &f.file == file).count();
        assert_eq!(seen > 0, *delivered, "the table says `{example}` is{} delivered; greenlight {}:\n{script}", if *delivered { "" } else { " not" }, if seen > 0 { "delivers it" } else { "does not" });
    }
    assert!(found.iter().all(|f| cases.iter().any(|c| c.0 == f.file && c.2)), "{}", show(&found));
    let _ = std::fs::remove_dir_all(&dir);
}

/// One row of the documentation's table of calls (docs/CUSTOM-RULES.md, "Method calls of the
/// dependency blocks"): its examples, and the names of the calls it says are handed over for each.
#[derive(Debug)]
pub struct CallRow {
    pub examples: Vec<String>,
    pub handed_over: Vec<String>,
}

/// The table's rows, read from the documentation itself: the code spans of the first cell before
/// a note in parentheses, and those of the second (none for `none`).
pub fn calls_table_rows() -> Vec<CallRow> {
    let docs = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/CUSTOM-RULES.md")).unwrap();
    let section = &docs[docs.find("### Method calls of the dependency blocks").expect("the section")..];
    let table = &section[section.find("| Call | Handed over |").expect("the table")..];
    let mut rows = Vec::new();
    for line in table.lines().skip(2) {
        let Some(line) = line.strip_prefix("| ") else { break };
        // Per cell, its code spans (in the first, those before a parenthesis outside them) and its
        // text outside them.
        let (mut cells, mut spans, mut text, mut span, mut code, mut noted) = (Vec::new(), Vec::new(), String::new(), String::new(), false, false);
        for c in line.chars() {
            match c {
                '`' => {
                    if code && !(cells.is_empty() && noted) {
                        spans.push(std::mem::take(&mut span));
                    }
                    span.clear();
                    code = !code;
                }
                '|' if !code => {
                    cells.push((std::mem::take(&mut spans), std::mem::take(&mut text).trim().to_string()));
                }
                '(' if !code && cells.is_empty() => noted = true,
                _ if code => span.push(c),
                _ => text.push(c),
            }
        }
        let [(examples, _), (handed_over, said), ..] = &cells[..] else { panic!("a row of the calls table without two cells: {line}") };
        assert!(!examples.is_empty(), "a row of the calls table has no example: {line}");
        assert!(!handed_over.is_empty() || said == "none", "a row of the calls table names no call and does not say none: {line}");
        rows.push(CallRow { examples: examples.clone(), handed_over: handed_over.clone() });
    }
    rows
}

/// Every example of the documentation's table of calls, each the only one of a module of its own,
/// has exactly the calls its row names handed over (seen by the probe), and nothing else is.
pub fn the_calls_of_the_table(run: Runner) {
    let rows = calls_table_rows();
    assert!(rows.len() >= 20 && rows.iter().any(|r| r.handed_over.is_empty()), "{rows:#?}");
    let dir = temp_dir("calls-table");
    let mut cases = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        for (j, example) in row.examples.iter().enumerate() {
            let (name, script) = example_script(example);
            let module = format!("call{i}x{j}");
            std::fs::create_dir_all(dir.join(&module)).unwrap();
            std::fs::write(dir.join(&module).join(&name), &script).unwrap();
            cases.push((format!("{module}/{name}"), example.clone(), row.handed_over.clone(), script));
        }
    }
    let found = run(&dir, &[CALL]);
    for (file, example, names, script) in &cases {
        let mut seen: Vec<String> = found.iter().filter(|f| &f.file == file).map(|f| f.msg.split(' ').nth(1).unwrap_or("").to_string()).collect();
        seen.sort();
        seen.dedup();
        let mut want = names.clone();
        want.sort();
        assert_eq!(seen, want, "the table says the calls of `{example}` handed over are {names:?}:\n{script}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The convention-plugin layout against the real lint: nothing lint does not report (not in the
/// root project, a JVM module, `buildSrc`, a build of build logic or an included build), exactly
/// lint's findings in the modules greenlight can tell lint analyses (the plugin applied by its id;
/// `com.android.lint` on a JVM module), and nothing in a module that is an Android one only through
/// its convention plugin. `styled/` (a convention plugin and `android { }`) is delivered, but the
/// engine's module filter leaves out every lint finding of a module that names no Android plugin
/// while another module names one (`direct/`).
pub fn the_convention_plugin_layout(run: Runner) {
    let lint = report_of(&conventions());
    let ours = run(&conventions(), IDS);
    let extra: Vec<&Found> = ours.iter().filter(|f| !lint.contains(f)).collect();
    assert!(extra.is_empty(), "extra (greenlight only): {extra:#?}");
    for module in ["direct/", "lintjvm/"] {
        let theirs: Vec<&Found> = lint.iter().filter(|f| f.file.starts_with(module)).collect();
        let mine: Vec<&Found> = ours.iter().filter(|f| f.file.starts_with(module)).collect();
        assert!(!theirs.is_empty(), "{module}");
        assert_eq!(mine, theirs, "{module}");
    }
    let files: BTreeSet<&str> = lint.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(files.into_iter().collect::<Vec<_>>(), ["app/build.gradle.kts", "direct/build.gradle.kts", "lintjvm/build.gradle.kts", "styled/build.gradle.kts"], "where lint ran a GradleScanner");
    assert!(ours.iter().all(|f| f.file.starts_with("direct/") || f.file.starts_with("lintjvm/")), "{}", show(&ours));

    // Each script by itself, as the only module of a project: the root and `buildSrc` are not
    // delivered, nor is an included build, a JVM module or a convention-plugin-only one; `styled/`
    // (no other module naming an Android plugin) is.
    let alone = |files: &[&str]| -> Vec<Found> {
        let dir = temp_dir("alone");
        for f in files {
            let to = dir.join(f);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(conventions().join(f), to).unwrap();
        }
        let found = run(&dir, IDS);
        let _ = std::fs::remove_dir_all(&dir);
        found
    };
    for f in ["build.gradle.kts", "app/build.gradle.kts", "jvm/build.gradle.kts", "buildSrc/build.gradle.kts", "build-logic/build.gradle.kts"] {
        assert!(alone(&["settings.gradle.kts", "gradle/libs.versions.toml", f]).is_empty(), "{f}");
    }
    assert!(alone(&["settings.gradle.kts", "included/settings.gradle.kts", "included/lib/build.gradle.kts"]).is_empty(), "an included build");
    let styled = alone(&["settings.gradle.kts", "gradle/libs.versions.toml", "styled/build.gradle.kts"]);
    assert_eq!(styled, lint.iter().filter(|f| f.file.starts_with("styled/")).cloned().collect::<Vec<_>>());
    // The same scripts in `buildSrc` or in a directory with a settings script are not the build's.
    let dir = temp_dir("other-builds");
    for at in ["buildSrc/build.gradle.kts", "other/build.gradle.kts", "other/lib/build.gradle.kts"] {
        std::fs::create_dir_all(dir.join(at).parent().unwrap()).unwrap();
        std::fs::copy(conventions().join("direct/build.gradle.kts"), dir.join(at)).unwrap();
    }
    std::fs::write(dir.join("other/settings.gradle.kts"), "include(\":lib\")\n").unwrap();
    std::fs::create_dir_all(dir.join("gradle")).unwrap();
    std::fs::copy(conventions().join("gradle/libs.versions.toml"), dir.join("gradle/libs.versions.toml")).unwrap();
    assert!(run(&dir, IDS).is_empty(), "{}", show(&run(&dir, IDS)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The model of the convention-plugin layout `greenlight model` writes (its records of modules).
pub const CONVENTIONS_MODEL: &str = "greenlight-model\t2\nkey\t00000000000000000000000000000000\nmodule\t:\t.\nmodule\t:app\tapp\nkind\tlib\nmodule\t:styled\tstyled\nkind\tlib\nmodule\t:direct\tdirect\nkind\tlib\nmodule\t:jvm\tjvm\nmodule\t:lintjvm\tlintjvm\n";

/// With a model its kind of the module decides: the convention-plugin-only module and `styled/`
/// match lint exactly; the JVM module applying `com.android.lint` (no kind) is missed; nothing lint
/// does not report.
pub fn the_convention_plugin_layout_with_a_model(run: ModelRunner) {
    let lint = report_of(&conventions());
    let ours = run(&conventions(), IDS, CONVENTIONS_MODEL);
    let extra: Vec<&Found> = ours.iter().filter(|f| !lint.contains(f)).collect();
    assert!(extra.is_empty(), "extra (greenlight only): {extra:#?}");
    for module in ["app/", "styled/", "direct/"] {
        let theirs: Vec<&Found> = lint.iter().filter(|f| f.file.starts_with(module)).collect();
        let mine: Vec<&Found> = ours.iter().filter(|f| f.file.starts_with(module)).collect();
        assert!(!theirs.is_empty(), "{module}");
        assert_eq!(mine, theirs, "{module}");
    }
    assert!(!ours.iter().any(|f| f.file.starts_with("lintjvm/")), "{}", show(&ours));
}

/// Groovy: lint visits `build.gradle`; greenlight never parses it. A rule sees no event, reports
/// nothing, and the documentation says so.
pub fn groovy_scripts_have_no_events(run: Runner) {
    let found = run(&fixture(), IDS);
    assert!(!found.iter().any(|f| f.file.ends_with("build.gradle")), "{}", show(&found));
    assert!(lint_reference().iter().any(|f| f.file == "legacy/build.gradle"), "lint reports in the Groovy script");
    let docs = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/CUSTOM-RULES.md")).unwrap();
    assert!(table_rows().iter().any(|r| r.examples == ["build.gradle"] && !r.delivered), "the table has no row for a Groovy script");
    assert!(docs.contains("`build.gradle` (a Groovy script) | no: never parsed"));
    assert!(docs.contains("Kotlin DSL only"), "the documentation does not say that Groovy is not delivered");
}

/// `parity --custom` on the committed report: every rule of the modules whose declarations are
/// delivered matches lint's findings exactly (the report's other modules are left out, and their
/// comparison is `matches_the_lint_reference`'s).
pub fn parity_with_the_report_is_exact(cli: Cli) {
    // Every rule, on the modules whose declarations are delivered; then the calls and the
    // sample-only rule with the method-call module in too (its declarations are left to lint).
    let mut removed: Vec<&str> = LEFT_TO_LINT.to_vec();
    removed.push(CALLS);
    parity_on(cli, "parity", &removed, IDS);
    parity_on(cli, "parity-calls", LEFT_TO_LINT, &[CALL, SAMPLE_ONLY]);
}

/// `parity --custom --only IDS` on a copy of the fixture without the modules `removed`, against the
/// committed report of the others for those ids: every one exact, nothing extra.
fn parity_on(cli: Cli, tag: &str, removed: &[&str], ids: &[&str]) {
    let dir = temp_dir(tag);
    copy_dir(&fixture(), &dir);
    for left in removed {
        std::fs::remove_dir_all(dir.join(left.trim_end_matches('/'))).unwrap();
    }
    let report = std::fs::read_to_string(fixture().join("expected.xml")).unwrap();
    let mut kept = String::new();
    for (i, part) in report.split("\n    <issue\n").enumerate() {
        if i == 0 {
            kept.push_str(part);
        } else if !removed.iter().any(|p| part.contains(&format!("file=\"{p}"))) && ids.iter().any(|id| part.contains(&format!("id=\"{id}\""))) {
            kept.push_str("\n    <issue\n");
            kept.push_str(part);
        }
    }
    std::fs::write(dir.join("expected.xml"), kept).unwrap();
    let table = dir.join("parity.txt");
    let args: Vec<String> =
        ["parity", dir.to_str().unwrap(), "--custom", "--lint-report", dir.join("expected.xml").to_str().unwrap(), "--only", &ids.join(","), "--output", table.to_str().unwrap(), "--quiet"].iter().map(|s| s.to_string()).collect();
    let status = cli(&args);
    let text = std::fs::read_to_string(&table).unwrap_or_default();
    assert_eq!(status, 0, "{text}");
    for id in ids {
        assert!(text.lines().any(|l| l.starts_with(id) && l.ends_with("exact")), "{id}\n{text}");
    }
    assert!(text.contains(" 0 extra") || text.contains("0 extra"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `rules --lint-handoff`: a port of a `GradleScanner` (either callback) stays with lint, since
/// greenlight hands it only a part of what lint hands the original (`android { }` calls, other
/// properties, qualified calls, ...): skipping it in lint's run would be a false pass. A built-in
/// check on beside them is handed off as before.
pub fn the_ports_stay_with_lint_in_the_handoff(cli: Cli) {
    let dir = temp_dir("handoff");
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(dir.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    std::fs::write(dir.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\nandroid { implementation(group = \"g\", name = \"a\") }\n").unwrap();
    let out = dir.join("handoff.txt");
    let only = std::iter::once("HardcodedText").chain(IDS.iter().copied()).collect::<Vec<_>>().join(",");
    let args: Vec<String> = ["rules", "--lint-handoff", dir.to_str().unwrap(), "--format", "ids", "--only", &only, "--output", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
    assert_eq!(cli(&args), 0);
    let ids = std::fs::read_to_string(&out).unwrap();
    assert_eq!(ids.lines().collect::<Vec<_>>(), ["HardcodedText"], "{ids}");
    let _ = std::fs::remove_dir_all(&dir);
}
