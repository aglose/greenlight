//! greenlight's own rules (`rules::own`), run as the `greenlight` binary over
//! `tests/fixtures/own/<Rule>/`: what each reports (`expected.txt`), what `fix --greenlight` makes
//! of it (`fixed/`), that each rule's `Remedy` example is right, and the family's configuration,
//! suppression, baseline, reports, `rules` and `explain`.
//!
//! A fixture holds `greenlight.toml` (detekt's and lint's rules off, the rule on), `src/*.kt`,
//! `expected.txt` (the text report's lines, the summary aside) and, for a rule with a safe fix,
//! `fixed/` (the files `fix --greenlight` changes, as it leaves them).
//!
//! The rules need types: the runs read `GREENLIGHT_TEST_CLASSPATH` (`tools/ci/classpath.sh`:
//! kotlin-stdlib, kotlinx-coroutines, java.base). Without it they are skipped, unless CI requires
//! it (`CI` or `GREENLIGHT_REQUIRE_CLASSPATH`). A fixture of a rule about Android or Compose has an
//! empty file `lint-classpath`: its runs read `GREENLIGHT_TEST_LINT_CLASSPATH`
//! (`tools/ci/lint-classpath.sh`) instead, and are skipped where that is not set.

use greenlight::rules::own::{self, Autofix};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", kept()).output().expect("run greenlight")
}

/// Where the runs keep what they read from the libraries for each other: reading them anew takes
/// most of a run. It starts empty for each run of these tests, so nothing of another build is read.
/// `fixtures_report_what_expected_says` reads the libraries themselves (`--no-cache`).
fn kept() -> &'static Path {
    static KEPT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    KEPT.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("own-rules-libraries");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    })
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/own")
}

/// Each own rule's fixture directory.
fn cases() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(fixtures()).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

/// The library list a fixture's runs read, or `None` (the fixture is skipped) where it is not given
/// and not required: `GREENLIGHT_TEST_CLASSPATH` (`tools/ci/classpath.sh`), or, for a fixture with a
/// file `lint-classpath` in it (a rule about Android or Compose), `GREENLIGHT_TEST_LINT_CLASSPATH`
/// (`tools/ci/lint-classpath.sh`: android.jar, AndroidX and Compose as well), which CI has only
/// where the Android SDK is.
fn classpath(test: &str, case: &Path) -> Option<PathBuf> {
    let lint = case.join("lint-classpath").is_file();
    let var = if lint { "GREENLIGHT_TEST_LINT_CLASSPATH" } else { "GREENLIGHT_TEST_CLASSPATH" };
    match std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_file()) {
        Some(p) => Some(p),
        None => {
            let required = !lint && ["CI", "GREENLIGHT_REQUIRE_CLASSPATH"].iter().any(|v| std::env::var(v).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false")));
            assert!(!required, "{test}: {var} is not set, and the libraries are required here (CI or GREENLIGHT_REQUIRE_CLASSPATH is set); run tools/ci/classpath.sh");
            eprintln!("{test}: {} skipped ({var} is not set)", case.file_name().unwrap_or_default().to_string_lossy());
            None
        }
    }
}

/// The fixture the tests of the family itself (configuration, reports, fixes) run on.
fn first_case() -> PathBuf {
    fixtures().join("MappedNullFiltering")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-own-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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

/// A copy of a fixture to change, without its `fixed/`.
fn copy_fixture(case: &Path, tag: &str) -> PathBuf {
    let dir = temp_dir(tag);
    copy_dir(case, &dir);
    let _ = std::fs::remove_dir_all(dir.join("fixed"));
    dir
}

fn check(dir: &Path, cp: Option<&Path>, extra: &[&str]) -> Output {
    let mut args = vec!["check", s(dir)];
    if let Some(cp) = cp {
        args.extend(["--classpath", s(cp)]);
    }
    args.extend_from_slice(extra);
    run(&args)
}

/// The text report's finding lines.
fn findings(o: &Output) -> Vec<String> {
    stdout(o).lines().filter(|l| !l.starts_with("greenlight:")).map(str::to_string).collect()
}

fn own_ids() -> Vec<&'static str> {
    own::rules().iter().map(|(m, _)| m.id).collect()
}

/// Whether a text report line is an own rule's finding.
fn is_own(line: &str) -> bool {
    own_ids().iter().any(|id| line.ends_with(&format!("[{id}]")))
}

#[test]
fn every_own_rule_has_a_fixture() {
    let have: Vec<String> = cases().iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    for id in own_ids() {
        assert!(have.iter().any(|h| h == id), "{id}: no tests/fixtures/own/{id}");
    }
    for case in cases() {
        assert!(case.join("greenlight.toml").is_file() && case.join("expected.txt").is_file(), "{}", case.display());
        let id = case.file_name().unwrap().to_string_lossy().into_owned();
        let (_, remedy) = own::by_id(&id).unwrap_or_else(|| panic!("{id}: not an own rule"));
        assert_eq!(case.join("fixed").is_dir(), remedy.autofix == Autofix::Safe, "{id}: fixed/ is for a rule with a safe fix");
    }
}

#[test]
fn fixtures_report_what_expected_says() {
    for case in cases() {
        let Some(cp) = classpath("fixtures_report_what_expected_says", &case) else { continue };
        let o = check(&case, Some(&cp), &["--no-cache"]);
        assert!(code(&o) < 2, "{}: {}", case.display(), stderr(&o));
        let expected = std::fs::read_to_string(case.join("expected.txt")).unwrap();
        let expected: Vec<&str> = expected.lines().collect();
        assert_eq!(findings(&o), expected, "{}", case.display());
    }
}

#[test]
fn without_libraries_own_rules_are_silent() {
    for case in cases() {
        let o = check(&case, None, &[]);
        assert_eq!(code(&o), 0, "{}: {}", case.display(), stderr(&o));
        assert_eq!(findings(&o), Vec::<String>::new(), "{}", case.display());
        // --no-types too, with the libraries given.
        if let Some(cp) = classpath("without_libraries_own_rules_are_silent", &case) {
            let o = check(&case, Some(&cp), &["--no-types"]);
            assert_eq!(findings(&o), Vec::<String>::new(), "{}", case.display());
        }
    }
}

/// With no `[greenlight…]` table, or with `[greenlight] enabled = false`, no own rule runs.
#[test]
fn the_family_is_off_unless_a_table_turns_it_on() {
    for case in cases() {
        let Some(cp) = classpath("the_family_is_off_unless_a_table_turns_it_on", &case) else { continue };
        let dir = copy_fixture(&case, "off");
        let toml = std::fs::read_to_string(dir.join("greenlight.toml")).unwrap();
        let without: String = toml.split("\n[greenlight").next().unwrap().to_string();
        assert!(!without.contains("[greenlight"), "{without}");
        for (tag, text) in [("no table", without.clone()), ("kill switch", format!("[greenlight]\nenabled = false\n\n{toml}"))] {
            std::fs::write(dir.join("greenlight.toml"), &text).unwrap();
            let o = check(&dir, Some(&cp), &[]);
            assert_eq!(code(&o), 0, "{}: {tag}: {}", case.display(), stderr(&o));
            assert!(findings(&o).iter().all(|l| !is_own(l)), "{}: {tag}: {:?}", case.display(), findings(&o));
        }
        // `--only` names a rule whatever the tables say.
        let id = case.file_name().unwrap().to_string_lossy().into_owned();
        std::fs::write(dir.join("greenlight.toml"), &without).unwrap();
        let o = check(&dir, Some(&cp), &["--only", &id]);
        assert!(findings(&o).iter().any(|l| is_own(l)), "{}: --only", case.display());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A heuristic rule stays off with its set on; a rule's table turns it off with its set on; a
/// rule's severity and paths come from its tables.
#[test]
fn tables_turn_rules_on_and_off_and_set_their_severity_and_paths() {
    let Some(cp) = classpath("tables_turn_rules_on_and_off_and_set_their_severity_and_paths", &first_case()) else { return };
    let dir = temp_dir("tables");
    std::fs::create_dir_all(dir.join("src/a")).unwrap();
    std::fs::create_dir_all(dir.join("src/b")).unwrap();
    let code_ = "fun f(xs: List<String>) = xs.map { it.toIntOrNull() }.filterNotNull()\nfun g(xs: List<String>) = xs.filter { Regex(\"a\").matches(it) }\n";
    std::fs::write(dir.join("src/a/A.kt"), code_).unwrap();
    std::fs::write(dir.join("src/b/B.kt"), code_).unwrap();
    let base = "[detekt]\nenabled = false\n[lint]\nenabled = false\n";
    let ids = |toml: &str| -> Vec<String> {
        std::fs::write(dir.join("greenlight.toml"), format!("{base}{toml}")).unwrap();
        let o = check(&dir, Some(&cp), &[]);
        assert!(code(&o) < 2, "{toml}: {}", stderr(&o));
        findings(&o)
    };
    let set = "[greenlight.algorithms]\nenabled = true\n";
    let lines = ids(set);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().all(|l| l.ends_with("[MappedNullFiltering]") && l.contains(": warning: ")), "{lines:?}");
    let lines = ids(&format!("{set}[greenlight.algorithms.RegexInLoop]\nenabled = true\n"));
    assert_eq!(lines.iter().filter(|l| l.ends_with("[RegexInLoop]") && l.contains(": note: ")).count(), 2, "{lines:?}");
    let lines = ids(&format!("{set}[greenlight.algorithms.MappedNullFiltering]\nenabled = false\n"));
    assert!(lines.is_empty(), "{lines:?}");
    let lines = ids("[greenlight.algorithms]\nenabled = true\nseverity = \"error\"\nexclude = [\"**/b/**\"]\n");
    assert_eq!(lines, ["src/a/A.kt:1:30: error: `map { … }.filterNotNull()` can be one `mapNotNull { … }` call [MappedNullFiltering]"]);
    let lines = ids("[greenlight]\nexclude = [\"**/a/**\"]\n[greenlight.algorithms]\nenabled = true\n[greenlight.algorithms.MappedNullFiltering]\nseverity = \"info\"\n");
    assert_eq!(lines, ["src/b/B.kt:1:30: note: `map { … }.filterNotNull()` can be one `mapNotNull { … }` call [MappedNullFiltering]"]);
    let lines = ids("[greenlight.algorithms]\nenabled = true\ninclude = [\"**/b/**\"]\n");
    assert_eq!(lines.len(), 1, "{lines:?}");
    // A key, set or rule greenlight does not have: the run fails, naming the file and line.
    for (toml, says) in [
        ("[greenlight.nope]\nenabled = true\n", "greenlight has no rule set `nope`"),
        ("[greenlight.algorithms.Nope]\nenabled = true\n", "set `algorithms` has no rule `Nope`"),
        ("[greenlight.algorithms]\nactive = true\n", "unknown key `active`"),
        ("[greenlight.algorithms.RegexInLoop]\nmax = 1\n", "unknown key `max`"),
    ] {
        std::fs::write(dir.join("greenlight.toml"), format!("{base}{toml}")).unwrap();
        let o = check(&dir, Some(&cp), &[]);
        assert_eq!(code(&o), 2, "{toml}");
        assert!(stderr(&o).contains(says) && stderr(&o).contains("greenlight.toml:6"), "{toml}: {}", stderr(&o));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_baseline_holds_own_findings() {
    for case in cases() {
        let Some(cp) = classpath("a_baseline_holds_own_findings", &case) else { continue };
        let dir = copy_fixture(&case, "baseline");
        let baseline = dir.join("baseline.xml");
        let o = run(&["baseline", s(&dir), "--classpath", s(&cp), "--baseline", s(&baseline)]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        let id = case.file_name().unwrap().to_string_lossy().into_owned();
        assert!(std::fs::read_to_string(&baseline).unwrap().contains(&id));
        let o = check(&dir, Some(&cp), &["--baseline", s(&baseline)]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(findings(&o).is_empty(), "{:?}", findings(&o));
        // `fix --greenlight` leaves what the baseline holds.
        let o = run(&["fix", "--greenlight", s(&dir), "--classpath", s(&cp), "--baseline", s(&baseline)]);
        assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn fix_greenlight_applies_safe_fixes_once() {
    for case in cases().into_iter().filter(|c| c.join("fixed").is_dir()) {
        let Some(cp) = classpath("fix_greenlight_applies_safe_fixes_once", &case) else { continue };
        let dir = copy_fixture(&case, "fix");
        let fix = |extra: &[&str]| {
            let mut args = vec!["fix", "--greenlight", s(&dir), "--classpath", s(&cp)];
            args.extend_from_slice(extra);
            run(&args)
        };
        let o = fix(&["--dry-run"]);
        assert_eq!(code(&o), 1, "{}", stderr(&o));
        assert!(stdout(&o).lines().all(|l| l.starts_with("would fix: ")), "{}", stdout(&o));
        let o = fix(&[]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        // Every file is as fixed/ has it, or as it was.
        for e in std::fs::read_dir(case.join("src")).unwrap().flatten() {
            let name = e.file_name();
            let want = case.join("fixed/src").join(&name);
            let want = if want.is_file() { want } else { e.path() };
            assert_eq!(std::fs::read_to_string(dir.join("src").join(&name)).unwrap(), std::fs::read_to_string(&want).unwrap(), "{}: {}", case.display(), name.to_string_lossy());
        }
        // A second run changes nothing.
        let o = fix(&[]);
        assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
        assert_eq!(code(&fix(&["--dry-run"])), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn fix_greenlight_leaves_crlf_files_and_plain_fix_leaves_own_findings() {
    let Some(cp) = classpath("fix_greenlight_leaves_crlf_files_and_plain_fix_leaves_own_findings", &first_case()) else { return };
    let case = fixtures().join("MappedNullFiltering");
    let dir = copy_fixture(&case, "crlf");
    let file = dir.join("src/Positive.kt");
    let crlf = std::fs::read_to_string(&file).unwrap().replace('\n', "\r\n");
    std::fs::write(&file, &crlf).unwrap();
    let o = run(&["fix", "--greenlight", s(&dir), "--classpath", s(&cp)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), crlf);
    assert!(stderr(&o).contains("Positive.kt left alone: it has \\r line ends"), "{}", stderr(&o));
    // ktlint's `fix` has nothing to do with own findings.
    let dir2 = copy_fixture(&case, "plain-fix");
    let o = run(&["fix", s(&dir2)]);
    assert!(code(&o) < 2, "{}", stderr(&o));
    let count = |d: &Path| findings(&check(d, Some(&cp), &[])).iter().filter(|l| is_own(l)).count();
    assert_eq!(count(&dir2), count(&case));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn fix_greenlight_usage() {
    let dir = temp_dir("fix-usage");
    std::fs::write(dir.join("A.kt"), "fun f(xs: List<String>) = xs.map { it.toIntOrNull() }.filterNotNull()\n").unwrap();
    // `--greenlight --lint` and `--all` now compose cleanly in one command.
    let o = run(&["fix", "--greenlight", "--lint", s(&dir)]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let o = run(&["fix", "--all", "--dry-run", s(&dir)]);
    assert!(code(&o) <= 1, "{}", stderr(&o));
    let o = run(&["fix", "--all", "--only", "MappedNullFiltering", s(&dir)]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--only cannot be combined"), "{}", stderr(&o));
    assert_eq!(code(&run(&["check", "--greenlight", s(&dir)])), 2);
    let o = run(&["fix", "--greenlight", "--only", "RegexInLoop", s(&dir)]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("`RegexInLoop` has no fix greenlight applies; --greenlight fixes ") && stderr(&o).contains("MappedNullFiltering"), "{}", stderr(&o));
    // No table turns a rule on: a note, nothing changed.
    let o = run(&["fix", "--greenlight", s(&dir)]);
    assert_eq!((code(&o), stdout(&o)), (0, String::new()));
    assert!(stderr(&o).contains("no greenlight rule with a safe fix is on"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each rule's `Remedy`: `before` is reported, `after` is not, and for a safe fix, fixing
/// `before` gives `after`.
#[test]
fn remedy_examples_are_right() {
    for (m, r) in own::rules() {
        let Some(cp) = classpath("remedy_examples_are_right", &fixtures().join(m.id)) else { continue };
        let dir = temp_dir(&format!("remedy-{}", m.id));
        std::fs::write(dir.join("greenlight.toml"), format!("[detekt]\nenabled = false\n[lint]\nenabled = false\n[greenlight.{}.{}]\nenabled = true\n", m.set, m.id)).unwrap();
        let file = dir.join("Example.kt");
        let report = |text: &str| {
            std::fs::write(&file, text).unwrap();
            let o = check(&dir, Some(&cp), &[]);
            assert!(code(&o) < 2, "{}", stderr(&o));
            findings(&o).into_iter().filter(|l| l.ends_with(&format!("[{}]", m.id))).count()
        };
        assert!(report(r.before) > 0, "{}: Remedy::before is not reported", m.id);
        assert_eq!(report(r.after), 0, "{}: Remedy::after is reported", m.id);
        if r.autofix == Autofix::Safe {
            std::fs::write(&file, r.before).unwrap();
            let o = run(&["fix", "--greenlight", s(&dir), "--classpath", s(&cp)]);
            assert_eq!(code(&o), 0, "{}", stderr(&o));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), r.after, "{}: fixing Remedy::before", m.id);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn json_and_sarif_carry_the_fix_and_the_remediation() {
    let Some(cp) = classpath("json_and_sarif_carry_the_fix_and_the_remediation", &first_case()) else { return };
    let case = fixtures().join("MappedNullFiltering");
    let o = check(&case, Some(&cp), &["--format", "json"]);
    let json = stdout(&o);
    let line = |file: &str, at: &str| json.lines().find(|l| l.contains(&format!("\"file\":\"src/{file}\",\"line\":{at},"))).unwrap_or_else(|| panic!("{file}:{at} in {json}")).to_string();
    let fixed = line("Positive.kt", "3");
    assert_eq!(
        fixed.trim_end_matches(','),
        "{\"rule\":\"MappedNullFiltering\",\"origin\":\"greenlight\",\"file\":\"src/Positive.kt\",\"line\":3,\"col\":45,\"severity\":\"warning\",\"message\":\"`map { … }.filterNotNull()` can be one `mapNotNull { … }` call\",\"fix\":{\"autofix\":\"safe\",\"edits\":[{\"start\":{\"line\":3,\"col\":45},\"end\":{\"line\":3,\"col\":48},\"old\":\"map\",\"new\":\"mapNotNull\"},{\"start\":{\"line\":3,\"col\":69},\"end\":{\"line\":3,\"col\":85},\"old\":\".filterNotNull()\",\"new\":\"\"}]},\"remediation\":{\"how_to_fix\":\"Rename `map` to `mapNotNull` and delete the `.filterNotNull()` after it.\",\"explain\":\"greenlight explain MappedNullFiltering --json\",\"suppress\":\"@Suppress(\\\"MappedNullFiltering\\\")\"}}"
    );
    // A finding whose edit would lose a comment: no fix, the remediation still.
    let unfixed = line("Unfixable.kt", "7");
    assert!(unfixed.contains("\"fix\":null,\"remediation\":{\"how_to_fix\":"), "{unfixed}");
    let o = check(&case, Some(&cp), &["--format", "sarif"]);
    let sarif = stdout(&o);
    assert!(sarif.contains("{\"id\":\"MappedNullFiltering\",\"shortDescription\":{\"text\":"), "{sarif}");
    assert!(sarif.contains("\"properties\":{\"tags\":[\"greenlight\",\"algorithms\"],\"heuristic\":false}"), "{sarif}");
    assert!(sarif.contains("\"replacements\":[{\"deletedRegion\":{\"startLine\":3,\"startColumn\":45,\"endLine\":3,\"endColumn\":48},\"insertedContent\":{\"text\":\"mapNotNull\"}}"), "{sarif}");
    assert_eq!(sarif.matches("\"fixes\":").count(), 13, "a fix for each finding but those in Unfixable.kt");
    // The text and GitHub reports are as for any rule.
    let o = check(&case, Some(&cp), &["--format", "github"]);
    assert!(stdout(&o).contains("::warning file=src/Positive.kt,line=3,col=45,title=MappedNullFiltering::"), "{}", stdout(&o));
}

#[test]
fn rules_and_explain_describe_own_rules() {
    let o = run(&["rules"]);
    let text = stdout(&o);
    assert!(text.lines().any(|l| l.starts_with("greenlight algorithms") && l.contains("MappedNullFiltering") && l.ends_with("implemented on with its set")), "{text}");
    assert!(text.lines().any(|l| l.contains("RegexInLoop") && l.ends_with("implemented heuristic")), "{text}");
    let json = stdout(&run(&["rules", "--json"]));
    let row = json.lines().find(|l| l.starts_with("{\"id\":\"MappedNullFiltering\",")).unwrap();
    assert!(row.contains("\"origin\":\"greenlight\",\"set\":\"algorithms\",\"implemented\":true,\"default_active\":false,\"severity\":\"warning\",\"requires_types\":true"), "{row}");
    assert!(row.contains("\"active_with_set\":true,\"heuristic\":false,\"remediation\":{\"summary\":"), "{row}");
    assert!(row.contains("\"autofix\":\"safe\",\"options\":[]}}"), "{row}");
    let row = json.lines().find(|l| l.starts_with("{\"id\":\"RegexInLoop\",")).unwrap();
    assert!(row.contains("\"default_active\":false,\"severity\":\"note\"") && row.contains("\"active_with_set\":false,\"heuristic\":true"), "{row}");

    let o = run(&["explain", "MappedNullFiltering"]);
    assert_eq!(code(&o), 0);
    let t = stdout(&o);
    for line in [
        "  origin:            greenlight\n",
        "  on by default:     no (on with its set: [greenlight.algorithms] enabled = true)\n",
        "  autofix:           safe (greenlight fix --greenlight applies it)\n",
        "  suppress:          @Suppress(\"MappedNullFiltering\")\n",
        "  before:\n      fun f(xs: List<String>): List<Int> = xs.map { it.toIntOrNull() }.filterNotNull()\n",
    ] {
        assert!(t.contains(line), "{line} not in {t}");
    }
    let t = stdout(&run(&["explain", "RegexInLoop"]));
    assert!(t.contains("on by default:     no (heuristic: on only when named, [greenlight.algorithms.RegexInLoop] or --only)") && t.contains("autofix:           none"), "{t}");
    let j = stdout(&run(&["explain", "RegexInLoop", "--json"]));
    assert!(j.starts_with("[\n{\"id\":\"RegexInLoop\",\"origin\":\"greenlight\"") && j.contains("\"how_to_fix\":\"Hoist"), "{j}");
}
