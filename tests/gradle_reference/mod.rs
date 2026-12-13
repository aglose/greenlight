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

/// `greenlight ARGS` (argv without the program name), for what only the command line does
/// (`parity`, `baseline`): its exit status.
pub type Cli<'a> = &'a dyn Fn(&[String]) -> i32;

pub const SAMPLE_ONLY: &str = "SampleOnlyDependency";
pub const VALUE: &str = "DependencyProbeValue";
pub const PROPERTY: &str = "DependencyProbeProperty";
pub const STATEMENT: &str = "DependencyProbeStatement";
pub const IDS: &[&str] = &[SAMPLE_ONLY, VALUE, PROPERTY, STATEMENT];

/// The modules whose scripts lint visits and greenlight does not, or not all of: the Groovy one,
/// and the one of the forms the documentation's table says are not delivered.
pub const LEFT_TO_LINT: &[&str] = &["undelivered/", "legacy/"];

pub fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ported-gradle-lint")
}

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
    let root = fixture();
    let mut v: Vec<Found> =
        read_lint(&root.join("expected.xml"), &root, None).unwrap().into_iter().map(|e| Found { file: e.file, line: e.line, col: e.col, rule: e.rule, msg: e.msg }).collect();
    v.sort();
    v
}

fn left_to_lint(f: &Found) -> bool {
    LEFT_TO_LINT.iter().any(|p| f.file.starts_with(p))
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
    // them to checkMethodCall), three strings, a trailing lambda, a qualified call.
    for line in 29..=35 {
        assert!(!lint.iter().any(|f| f.file == "undelivered/build.gradle.kts" && f.line == line), "line {line}");
    }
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
        "dependencies {\n    implementation(libs.a.b)\n    api  ( \"g:a:1\" )\n    implementation((libs.a.b))\n    debugImplementation(\n        libs.a.b,\n    )\n}\n",
    )
    .unwrap();
    let found = run(&dir, &[VALUE, PROPERTY, STATEMENT]);
    let at = |rule: &str| found.iter().filter(|f| f.rule == rule).map(|f| f.at()).collect::<Vec<_>>();
    assert_eq!(at(VALUE), ["build.gradle.kts:2:20", "build.gradle.kts:3:12", "build.gradle.kts:4:20", "build.gradle.kts:6:9"]);
    assert_eq!(at(PROPERTY), ["build.gradle.kts:2:5", "build.gradle.kts:3:5", "build.gradle.kts:4:5", "build.gradle.kts:5:5"]);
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
    assert_eq!(all, 30);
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

/// Every form the documentation's table lists, one per line of one script: delivered or not.
/// `doc` is the form as the table writes it (or part of its row), and must be there.
pub fn the_forms_of_the_table(run: Runner) {
    // (the script's line, delivered, the table's row: a substring of docs/CUSTOM-RULES.md)
    let cases: &[(&str, bool, &str)] = &[
        ("implementation(libs.example.images)", true, "`implementation(libs.example.images)`"),
        ("implementation(libs.bundles.ui)", true, "`implementation(libs.bundles.ui)`"),
        ("api(libs./* c */example.core)", true, "`api(libs./* c */example.core)`"),
        ("implementation((libs.example.images))", true, "`implementation((libs.example.images))`"),
        ("implementation(\"com.example:images:1.0\")", true, "`implementation(\"com.example:images:1.0\")`"),
        ("implementation(\"com.example:images:1.0@aar\")", true, "`…:1.0@aar`"),
        ("implementation(\"com.example:images:$version\")", true, "`implementation(\"com.example:images:$version\")`"),
        ("\"$group:images:1.0\"", false, "`\"$group:images:1.0\"`"),
        ("implementation(\"$group:images:1.0\")", false, "`\"$group:images:1.0\"`"),
        ("implementation(\"${g}:a\")", false, "`\"${g}:a\"`"),
        ("implementation(\"\"\"com.example:images:1.0\"\"\")", false, "`\"\"\"…\"\"\"`"),
        ("implementation(\"com.example:images:\\u0031\")", false, "an escape other than"),
        ("implementation(libs.example.images.get())", false, "`libs.example.images.get()`"),
        ("implementation(kotlin(\"stdlib\"))", false, "`kotlin(\"stdlib\")`"),
        ("implementation(platform(libs.example.images))", false, "`platform(…)`"),
        ("implementation(enforcedPlatform(libs.example.images))", false, "`enforcedPlatform(…)`"),
        ("implementation(testFixtures(libs.example.images))", false, "`testFixtures(…)`"),
        ("implementation(project(\":core\"))", false, "`project(\":core\")`"),
        ("implementation(files(\"a.jar\"))", false, "`files(…)`"),
        ("implementation(fileTree(\"libs\"))", false, "`fileTree(…)`"),
        ("implementation(myDep)", false, "`implementation(myDep)`"),
        ("implementation(group + \":a:1.0\")", false, "`group + \":a:1.0\"`"),
        ("add(\"implementation\", libs.example.images)", false, "`add(\"implementation\", …)`"),
        ("implementation(dependencyNotation = libs.example.images)", false, "named arguments (`dependencyNotation = …`)"),
        ("implementation(group = \"g\", name = \"a\", version = \"1\")", false, "`(group = …, name = …, version = …)`"),
        ("implementation(\"g\", \"a\", \"1\")", false, "three strings"),
        ("implementation(libs.example.images) { isTransitive = false }", false, "`implementation(libs.x) { isTransitive = false }`"),
        ("project.dependencies.add(\"implementation\", libs.example.images)", false, "`project.dependencies.add(…)`"),
        ("project.dependencies.implementation(libs.example.images)", false, "a qualified call"),
        ("\"implementation\"(libs.example.images)", false, "a string callee (`\"implementation\"(…)`)"),
    ];
    let docs = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/CUSTOM-RULES.md")).unwrap();
    let mut script = String::from("dependencies {\n");
    for (code, _, _) in cases {
        script.push_str(&format!("    {code}\n"));
    }
    script.push_str("    constraints {\n        implementation(libs.example.images)\n        api(libs.example.images)\n    }\n}\n");
    let dir = temp_dir("forms");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("build.gradle.kts"), &script).unwrap();
    let found = run(&dir, &[VALUE]);
    let got: BTreeSet<u32> = found.iter().map(|f| f.line).collect();
    let mut want: BTreeSet<u32> = cases.iter().enumerate().filter(|(_, c)| c.1).map(|(i, _)| i as u32 + 2).collect();
    // `implementation` in `constraints { }` is delivered, another configuration is not.
    want.insert(cases.len() as u32 + 3);
    assert_eq!(got, want, "script:\n{script}");
    for (code, delivered, row) in cases {
        assert!(docs.contains(row), "docs/CUSTOM-RULES.md no longer has the table's row for `{code}`: {row}");
        let _ = delivered;
    }
    assert!(docs.contains("`api(…)` or another configuration than `implementation` in `constraints { }` | no"));
    // Another script than a module's: nothing, whatever it holds.
    for name in ["settings.gradle.kts", "other.gradle.kts", "build.gradle"] {
        let d = temp_dir("script");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), &script).unwrap();
        assert!(run(&d, &[VALUE]).is_empty(), "{name}");
        let _ = std::fs::remove_dir_all(&d);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Groovy: lint visits `build.gradle`; greenlight never parses it. A rule sees no event, reports
/// nothing, and the documentation says so.
pub fn groovy_scripts_have_no_events(run: Runner) {
    let found = run(&fixture(), IDS);
    assert!(!found.iter().any(|f| f.file.ends_with("build.gradle")), "{}", show(&found));
    assert!(lint_reference().iter().any(|f| f.file == "legacy/build.gradle"), "lint reports in the Groovy script");
    let docs = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/CUSTOM-RULES.md")).unwrap();
    assert!(docs.contains("a Groovy `build.gradle` | no: never parsed"));
    assert!(docs.contains("Kotlin DSL only"), "the documentation does not say that Groovy is not delivered");
}

/// `parity --custom` on the committed report: every rule of the modules whose declarations are
/// delivered matches lint's findings exactly (the report's other modules are left out, and their
/// comparison is `matches_the_lint_reference`'s).
pub fn parity_with_the_report_is_exact(cli: Cli) {
    let dir = temp_dir("parity");
    copy_dir(&fixture(), &dir);
    for left in LEFT_TO_LINT {
        std::fs::remove_dir_all(dir.join(left.trim_end_matches('/'))).unwrap();
    }
    let report = std::fs::read_to_string(fixture().join("expected.xml")).unwrap();
    let mut kept = String::new();
    for (i, part) in report.split("\n    <issue\n").enumerate() {
        if i == 0 {
            kept.push_str(part);
        } else if !LEFT_TO_LINT.iter().any(|p| part.contains(&format!("file=\"{p}"))) {
            kept.push_str("\n    <issue\n");
            kept.push_str(part);
        }
    }
    std::fs::write(dir.join("expected.xml"), kept).unwrap();
    let table = dir.join("parity.txt");
    let args: Vec<String> =
        ["parity", dir.to_str().unwrap(), "--custom", "--lint-report", dir.join("expected.xml").to_str().unwrap(), "--only", &IDS.join(","), "--output", table.to_str().unwrap(), "--quiet"].iter().map(|s| s.to_string()).collect();
    let status = cli(&args);
    let text = std::fs::read_to_string(&table).unwrap_or_default();
    assert_eq!(status, 0, "{text}");
    for id in IDS {
        assert!(text.lines().any(|l| l.starts_with(id) && l.ends_with("exact")), "{id}\n{text}");
    }
    assert!(text.contains(" 0 extra") || text.contains("0 extra"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
