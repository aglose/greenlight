//! The command line's conventions, run as the `greenlight` binary: `--version`, each command's
//! `--help`, the exit-code contract (0 clean, 1 findings, 2 errors) and `--exit-zero`,
//! `--no-types` / `--require-model` (and their `[types]` keys), parallel `fix`, and `rules --json`
//! / `explain`.

use greenlight::model::{key, Model, MODEL_FILE};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

#[path = "support/jar.rs"]
mod jar_support;
#[path = "support/no_types.rs"]
mod no_types;

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "").output().expect("run greenlight")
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

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// A fixture whose findings come only from a rule that needs types.
fn typed_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/types/AbstractClassCanBeConcreteClass")
}

const TYPED_RULE: &str = "AbstractClassCanBeConcreteClass";

#[test]
fn version_prints_version_commit_and_target() {
    let outs: Vec<String> = ["--version", "-V", "version"]
        .iter()
        .map(|a| {
            let o = run(&[a]);
            assert_eq!(code(&o), 0, "{a}");
            stdout(&o)
        })
        .collect();
    assert_eq!(outs[0], outs[1]);
    assert_eq!(outs[0], outs[2]);
    let line = outs[0].trim_end();
    let prefix = format!("greenlight {} (", env!("CARGO_PKG_VERSION"));
    assert!(line.starts_with(&prefix) && line.ends_with(')'), "{line}");
    // `(<commit> <target>)`: two words, the commit `unknown` without git.
    let inner = &line[prefix.len()..line.len() - 1];
    let words: Vec<&str> = inner.split(' ').collect();
    assert_eq!(words.len(), 2, "{line}");
    assert!(!words[0].is_empty() && !words[1].is_empty(), "{line}");
}

#[test]
fn every_command_has_its_own_help() {
    for cmd in ["init", "check", "fix", "baseline", "rules", "explain", "parity", "dump", "parse-check", "test-rules", "mcp", "lsp", "version"] {
        for flag in ["--help", "-h"] {
            let o = run(&[cmd, flag]);
            assert_eq!(code(&o), 0, "{cmd} {flag}: {}", stderr(&o));
            assert!(stdout(&o).starts_with(&format!("Usage: greenlight {cmd}")), "{cmd} {flag}: {}", stdout(&o));
        }
        // After other options too, and as `help COMMAND`.
        let o = run(&[cmd, "--quiet", "--help"]);
        assert_eq!(code(&o), 0, "{cmd}");
        let o2 = run(&["help", cmd]);
        assert_eq!(code(&o2), 0, "help {cmd}");
        assert_eq!(stdout(&o), stdout(&o2), "{cmd}");
    }
    let check = stdout(&run(&["check", "--help"]));
    for opt in ["--no-types", "--require-model", "--exit-zero", "Exit status:"] {
        assert!(check.contains(opt), "check --help lacks {opt}");
    }
    // `model` keeps its own.
    let o = run(&["model", "--help"]);
    assert_eq!(code(&o), 0);
    let o = run(&["help", "model"]);
    assert_eq!(code(&o), 0);
    // The whole usage.
    for args in [&["help"][..], &["--help"], &["-h"], &["help", "--help"]] {
        let o = run(args);
        assert_eq!(code(&o), 0, "{args:?}");
        assert!(stdout(&o).contains("Exit status:"), "{args:?}");
    }
}

#[test]
fn usage_errors_exit_2() {
    let o = run(&[]);
    assert_eq!(code(&o), 2);
    let o = run(&["frobnicate"]);
    assert_eq!(code(&o), 2);
    let o = run(&["help", "frobnicate"]);
    assert_eq!(code(&o), 2);
    let o = run(&["check", "--bogus"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("greenlight check --help"), "{}", stderr(&o));
    let o = run(&["check", "--threads"]);
    assert_eq!(code(&o), 2);
}

// The configuration's name before the project was renamed from dittomark is still read, and
// `greenlight.toml` wins when both are there.
#[test]
fn legacy_dittomark_toml_is_read() {
    let dir = temp_dir("legacy-config");
    std::fs::write(dir.join("dittomark.toml"), "[detekt]\nconfig-version = \"2.0.0-alpha.6\"\n").unwrap();
    std::fs::write(dir.join("Clean.kt"), "package p\n").unwrap();
    let o = run(&["check", s(&dir), "--quiet"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("dittomark.toml"), "{}", stderr(&o));
    std::fs::write(dir.join("greenlight.toml"), "").unwrap();
    let o = run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--quiet"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
}

#[test]
fn exit_codes_clean_findings_and_errors() {
    let dir = temp_dir("exit");
    std::fs::write(dir.join("Clean.kt"), "package p\n").unwrap();
    let clean = run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--quiet"]);
    assert_eq!(code(&clean), 0, "{}", stderr(&clean));

    std::fs::write(dir.join("Empty.kt"), "package p\n\nfun f() {}\n").unwrap();
    let found = run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--quiet"]);
    assert_eq!(code(&found), 1, "{}", stderr(&found));
    assert!(stdout(&found).contains("[EmptyFunctionBlock]"));

    // --exit-zero: the same report, exit 0.
    let shadow = run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--quiet", "--exit-zero"]);
    assert_eq!(code(&shadow), 0);
    assert_eq!(stdout(&shadow), stdout(&found));

    // Errors stay 2 with --exit-zero: a missing root, an invalid greenlight.toml, a bad format.
    let missing = dir.join("no-such-dir");
    assert_eq!(code(&run(&["check", s(&missing), "--exit-zero"])), 2);
    let toml = dir.join("bad.toml");
    std::fs::write(&toml, "[types]\nnonsense = 1\n").unwrap();
    assert_eq!(code(&run(&["check", s(&dir), "--config", s(&toml), "--exit-zero"])), 2);
    std::fs::write(&toml, "[types]\nenabled = maybe\n").unwrap();
    assert_eq!(code(&run(&["check", s(&dir), "--config", s(&toml)])), 2);
    assert_eq!(code(&run(&["check", s(&dir), "--format", "yaml"])), 2);

    // A stale baseline entry fails only with --strict.
    let baseline = dir.join("baseline.xml");
    assert_eq!(code(&run(&["baseline", s(&dir), "--only", "EmptyFunctionBlock", "--baseline", s(&baseline), "--quiet"])), 0);
    assert_eq!(code(&run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--baseline", s(&baseline), "--quiet"])), 0);
    std::fs::remove_file(dir.join("Empty.kt")).unwrap();
    assert_eq!(code(&run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--baseline", s(&baseline), "--quiet"])), 0);
    assert_eq!(code(&run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--baseline", s(&baseline), "--quiet", "--strict"])), 1);
    assert_eq!(code(&run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--baseline", s(&baseline), "--quiet", "--strict", "--exit-zero"])), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_types_turns_typed_rules_off_and_skips_the_second_pass() {
    let fixture = typed_fixture();
    let typed = run(&["check", s(&fixture), "--only", TYPED_RULE, "--no-baseline", "--stats"]);
    assert_eq!(code(&typed), 1, "{}", stderr(&typed));
    assert!(stdout(&typed).contains(TYPED_RULE));
    assert!(stderr(&typed).contains("type rules: 20 files again"), "{}", stderr(&typed));

    let fast = run(&["check", s(&fixture), "--only", TYPED_RULE, "--no-baseline", "--stats", "--no-types"]);
    assert_eq!(code(&fast), 0, "{}", stderr(&fast));
    assert_eq!(stdout(&fast), "");
    let err = stderr(&fast);
    assert!(!err.contains("files again"), "the second pass ran: {err}");
    assert!(err.contains("type rules: off"), "{err}");
    assert!(err.contains("0 rules on"), "{err}");

    // The same from greenlight.toml.
    let dir = temp_dir("no-types-toml");
    let toml = dir.join("greenlight.toml");
    std::fs::write(&toml, "[types]\nenabled = false # syntax only\n").unwrap();
    let from_toml = run(&["check", s(&fixture), "--only", TYPED_RULE, "--no-baseline", "--stats", "--config", s(&toml)]);
    assert_eq!(code(&from_toml), 0, "{}", stderr(&from_toml));
    assert!(stderr(&from_toml).contains("type rules: off"));

    // The typed rule's baseline entries are held, not reported gone: --strict still passes.
    let baseline = dir.join("baseline.xml");
    assert_eq!(code(&run(&["baseline", s(&fixture), "--only", TYPED_RULE, "--baseline", s(&baseline), "--quiet"])), 0);
    let strict = run(&["check", s(&fixture), "--only", TYPED_RULE, "--baseline", s(&baseline), "--strict", "--no-types"]);
    assert_eq!(code(&strict), 0, "{}", stderr(&strict));
    assert!(!stderr(&strict).contains("no longer found"), "{}", stderr(&strict));
    // Nor does writing the baseline without types drop them: it refuses instead.
    let rewrite = run(&["baseline", s(&fixture), "--only", TYPED_RULE, "--baseline", s(&baseline), "--quiet", "--no-types"]);
    assert_eq!(code(&rewrite), 2, "{}", stderr(&rewrite));
    assert!(std::fs::read_to_string(&baseline).unwrap().contains(TYPED_RULE));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_types_holds_the_baseline_entries_of_rules_typed_by_their_configuration() {
    // ForbiddenSuperclass has a second pass only with parent classes to forbid, which only the
    // `[[detekt.sets]]` run's configuration gives it: --no-types turns it off there, and the
    // baseline holds its entries rather than report them gone.
    let dir = temp_dir("no-types-sets");
    std::fs::create_dir_all(dir.join("src/main/kotlin")).unwrap();
    std::fs::create_dir_all(dir.join("src/test/kotlin")).unwrap();
    std::fs::write(dir.join("greenlight.toml"), "[lint]\nenabled = false\n\n[[detekt.sets]]\ninclude = [\"src/test/**\"]\nconfig = \"tests.yml\"\n").unwrap();
    std::fs::write(dir.join("tests.yml"), "style:\n  ForbiddenSuperclass:\n    active: true\n    parentClasses:\n      - value: 'p.Base'\n").unwrap();
    std::fs::write(dir.join("src/main/kotlin/A.kt"), "package p\n\nclass A\n").unwrap();
    std::fs::write(dir.join("src/test/kotlin/T.kt"), "package p\n\nopen class Base\n\nclass T : Base()\n").unwrap();
    let baseline = dir.join("baseline.xml");
    let only = ["--only", "ForbiddenSuperclass"];
    let typed = run(&[&["check", s(&dir), "--no-baseline"][..], &only].concat());
    assert_eq!(code(&typed), 1, "{}", stderr(&typed));
    assert!(stdout(&typed).contains("[ForbiddenSuperclass]"), "{}", stdout(&typed));
    assert_eq!(code(&run(&[&["baseline", s(&dir), "--baseline", s(&baseline), "--quiet"][..], &only].concat())), 0);
    let strict = run(&[&["check", s(&dir), "--baseline", s(&baseline), "--strict", "--no-types", "--stats"][..], &only].concat());
    assert_eq!(code(&strict), 0, "{}", stderr(&strict));
    assert!(!stderr(&strict).contains("no longer found"), "{}", stderr(&strict));
    assert!(!stderr(&strict).contains("files again"), "{}", stderr(&strict));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_types_holds_a_set_typed_rules_entries_only_in_that_sets_files() {
    // LongParameterList has a second pass only with `ignoreAnnotatedParameter`, which only the
    // `[[detekt.sets]]` run's configuration gives it: --no-types turns it off in the set's files
    // alone. The main run still runs it on its own files, so a stale entry there is gone, as with
    // types, while one in the set's files is held; and `baseline` refuses only a baseline holding
    // entries the set's run would drop.
    let dir = temp_dir("no-types-set-scope");
    std::fs::create_dir_all(dir.join("src/main/kotlin")).unwrap();
    std::fs::create_dir_all(dir.join("src/test/kotlin")).unwrap();
    std::fs::write(dir.join("greenlight.toml"), "[lint]\nenabled = false\n\n[[detekt.sets]]\ninclude = [\"src/test/**\"]\nconfig = \"tests.yml\"\n").unwrap();
    std::fs::write(dir.join("tests.yml"), "complexity:\n  LongParameterList:\n    active: true\n    ignoreAnnotatedParameter: ['Foo']\n").unwrap();
    let long = "fun f(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int) {}\n";
    let short = "fun f(a: Int) {}\n";
    let (main, set) = (dir.join("src/main/kotlin/A.kt"), dir.join("src/test/kotlin/T.kt"));
    let only = ["--only", "LongParameterList"];
    let baseline = |b: &Path, more: &[&str]| run(&[&["baseline", s(&dir), "--baseline", s(b), "--quiet"][..], &only, more].concat());
    let strict = |b: &Path, more: &[&str]| run(&[&["check", s(&dir), "--baseline", s(b), "--strict"][..], &only, more].concat());
    // An entry in a main-run file only: --no-types rewrites that baseline, as it would with no set.
    std::fs::write(&main, long).unwrap();
    std::fs::write(&set, "class T\n").unwrap();
    let b1 = dir.join("main-only.xml");
    assert_eq!(code(&baseline(&b1, &[])), 0);
    let o = baseline(&b1, &["--no-types"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // An entry in each: once both are gone, the main file's is reported gone, the set's held.
    std::fs::write(&set, long).unwrap();
    let b2 = dir.join("both.xml");
    assert_eq!(code(&baseline(&b2, &[])), 0);
    std::fs::write(&main, short).unwrap();
    std::fs::write(&set, short).unwrap();
    let typed = strict(&b2, &[]);
    assert_eq!(code(&typed), 1, "{}", stderr(&typed));
    assert!(stderr(&typed).contains("2 baseline entries no longer found"), "{}", stderr(&typed));
    let fast = strict(&b2, &["--no-types"]);
    assert_eq!(code(&fast), 1, "{}", stderr(&fast));
    assert!(stderr(&fast).contains("1 baseline entries no longer found"), "{}", stderr(&fast));
    let o = baseline(&b2, &["--no-types"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("write the baseline with types on"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `greenlight check FIXTURE ARGS…` with the fixture's own detekt configuration (`config.yml`),
/// if it has one, and `GREENLIGHT_CACHE_DIR` set to `cache`.
fn check_fixture(fixture: &Path, args: &[&str], cache: &str) -> Output {
    let mut c = Command::new(BIN);
    c.arg("check").arg(fixture).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", cache);
    let yml = fixture.join("config.yml");
    if yml.is_file() {
        c.arg("--detekt-config").arg(yml);
    }
    c.output().expect("run greenlight")
}

/// The fixtures (each a directory with the real tool's `expected*.xml`) under `tests/fixtures/<kind>`.
fn fixture_cases(kind: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        if entries.iter().any(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("expected"))) {
            out.push(dir.to_path_buf());
            return;
        }
        for p in entries.iter().filter(|p| p.is_dir()) {
            walk(p, out);
        }
    }
    let mut out = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(kind), &mut out);
    out
}

#[test]
fn no_types_with_every_rule_runs_no_second_pass_and_reads_no_library() {
    // Every rule on, among them those with a second pass only once configured (ForbiddenMethodCall
    // with its default methods, ForbiddenSuperclass, ForbiddenAnnotation, …): --no-types runs no
    // second pass and reads no library, though a classpath is given.
    let dir = temp_dir("no-types-libraries");
    let jar = dir.join("lib.jar");
    std::fs::write(&jar, "not an archive").unwrap();
    let list = dir.join("classpath.txt");
    std::fs::write(&list, format!("{}\n", jar.display())).unwrap();
    let mut cases = vec![typed_fixture()];
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for case in ["types/ForbiddenMethodCall", "types/ForbiddenSuperclass", "detekt/EmptyFunctionBlock"] {
        cases.push(base.join(case));
    }
    cases.extend(fixture_cases("lint-types/sdk_int").into_iter().take(1));
    cases.extend(fixture_cases("lint/gradle").into_iter().take(1));
    for (i, fixture) in cases.iter().enumerate() {
        assert!(fixture.is_dir(), "{}", fixture.display());
        let cache = dir.join(format!("cache-{i}"));
        std::fs::create_dir_all(&cache).unwrap();
        let o = check_fixture(fixture, &["--all-rules", "--ktlint", "--no-baseline", "--stats", "--no-types", "--classpath", s(&list)], s(&cache));
        let (case, err) = (fixture.display(), stderr(&o));
        assert!(code(&o) < 2, "{case}: {err}");
        assert!(err.contains("type rules: off"), "{case}: {err}");
        assert!(!err.contains("files again"), "{case}: the second pass ran: {err}");
        assert!(!err.contains("libraries:"), "{case}: libraries were read: {err}");
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 0, "{case}: libraries were read and kept");
    }
    // AppCompatResource reads the classpath outside the second pass, to learn whether AppCompat is
    // a dependency (lint's command-line layout): with a classpath given, --no-types turns it off
    // rather than have it read the libraries (or, with none read, report as if AppCompat were
    // absent). With types on it reads them, finds no AppCompat in the stub, and reports.
    let menus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-types/app_compat_resource/no_appcompat");
    let only = ["--only", "AppCompatResource", "--no-baseline", "--stats", "--classpath", s(&list)];
    let cache = dir.join("cache-menus");
    let typed = check_fixture(&menus, &only, s(&cache));
    assert_eq!(code(&typed), 1, "{}", stderr(&typed));
    assert!(stdout(&typed).contains("[AppCompatResource]"), "{}", stdout(&typed));
    let fast = check_fixture(&menus, &[&only[..], &["--no-types"]].concat(), s(&cache));
    assert_eq!(code(&fast), 0, "{}", stderr(&fast));
    assert_eq!(stdout(&fast), "", "{}", stderr(&fast));
    assert!(stderr(&fast).contains("0 rules on"), "{}", stderr(&fast));
    // With types on, the same run reads the library (and keeps what it read).
    let cache = dir.join("cache-typed");
    std::fs::create_dir_all(&cache).unwrap();
    let typed = check_fixture(&cases[0], &["--all-rules", "--no-baseline", "--stats", "--classpath", s(&list)], s(&cache));
    assert!(stderr(&typed).contains("files again"), "{}", stderr(&typed));
    assert_ne!(std::fs::read_dir(&cache).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_types_never_adds_findings() {
    // Every rule (detekt's all, lint's, ktlint's) over every fixture of detekt, of lint and of
    // the types: what --no-types reports is a subset of what the run with types reports, and a
    // rule it runs reports all it does with types: a rule with a part in the second pass is off
    // whole, never reporting from its first part alone.
    //
    // The second pass has its libraries in a type fixture's run of its own rules, when CI's list
    // of them is at hand (`tools/ci/test.sh`). (Not with every rule on: reading that much of the
    // libraries, unoptimized, takes minutes.) `tests/lint_types.rs` does the same for its fixtures,
    // whose libraries it has read.
    let detekt_cp = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").map(PathBuf::from).filter(|p| p.is_file());
    // What is read from the libraries is kept for the next fixture's run.
    let cache = temp_dir("no-types-sweep");
    // Each fixture, with the flags of each pair of runs (with types and without) over it.
    let mut cases: Vec<(PathBuf, Vec<Vec<String>>)> = Vec::new();
    for kind in ["types", "lint-types", "lint", "detekt"] {
        let found = fixture_cases(kind);
        assert!(!found.is_empty(), "no fixture under tests/fixtures/{kind}");
        for f in found {
            let mut runs = vec![vec!["--all-rules".to_string(), "--ktlint".to_string()]];
            // tests/fixtures/types/<Rule>: that rule, with kotlin-stdlib, kotlinx-coroutines and
            // java.base.
            if let ("types", Some(cp)) = (kind, &detekt_cp) {
                let rule = f.file_name().unwrap().to_string_lossy().into_owned();
                runs.push(vec!["--only".into(), rule, "--classpath".into(), s(cp).into()]);
            }
            cases.push((f, runs));
        }
    }
    let lines = |o: &Output| -> Vec<String> {
        let mut v: Vec<String> = stdout(o).lines().map(str::to_string).collect();
        v.sort();
        v
    };
    let work: Vec<(&Path, &[String])> = cases.iter().flat_map(|(fixture, runs)| runs.iter().map(move |r| (fixture.as_path(), r.as_slice()))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let results: Vec<(usize, usize, Vec<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let (mut all_n, mut fast_n, mut failures) = (0, 0, Vec::new());
                    while let Some(&(fixture, run)) = work.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let mut flags = vec!["--no-baseline", "--quiet", "--threads", "1"];
                        flags.extend(run.iter().map(String::as_str));
                        let at = format!("{} {}", fixture.display(), run.iter().take(2).cloned().collect::<Vec<_>>().join(" "));
                        let all = check_fixture(fixture, &flags, s(&cache));
                        flags.push("--no-types");
                        let fast = check_fixture(fixture, &flags, s(&cache));
                        match (code(&all), code(&fast)) {
                            // A configuration the run refuses, refused alike without types.
                            (2, 2) => continue,
                            (2, _) | (_, 2) => {
                                failures.push(format!("{at}: with types: {}; without: {}", stderr(&all), stderr(&fast)));
                                continue;
                            }
                            _ => {}
                        }
                        let (all, fast) = (lines(&all), lines(&fast));
                        all_n += all.len();
                        fast_n += fast.len();
                        failures.extend(no_types::broken_promises(&at, &all, &fast, |l| l.rsplit_once(" [").map(|(_, rule)| rule)));
                    }
                    (all_n, fast_n, failures)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let _ = std::fs::remove_dir_all(&cache);
    let (all_n, fast_n) = results.iter().fold((0, 0), |(a, f), r| (a + r.0, f + r.1));
    let failures: Vec<&str> = results.iter().flat_map(|r| r.2.iter().map(String::as_str)).collect();
    eprintln!("--no-types over {} fixtures ({} pairs of runs): {fast_n} findings of the {all_n} with types", cases.len(), work.len());
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
    assert!(fast_n < all_n);
}

#[test]
fn require_model_fails_without_a_fresh_model() {
    let dir = temp_dir("require-model");
    std::fs::write(dir.join("settings.gradle.kts"), "rootProject.name = \"p\"\n").unwrap();
    std::fs::write(dir.join("A.kt"), "package p\n\nabstract class A { fun f() = 1 }\n").unwrap();
    let args = |extra: &[&'static str]| -> Vec<String> {
        let mut v = vec!["check".to_string(), s(&dir).to_string(), "--only".into(), TYPED_RULE.into(), "--no-baseline".into(), "--quiet".into()];
        v.extend(extra.iter().map(|e| e.to_string()));
        v
    };
    let go = |extra: &[&'static str]| {
        let a = args(extra);
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        run(&refs)
    };
    let go_with = |extra: &[String]| {
        let mut a = args(&[]);
        a.extend(extra.iter().cloned());
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        run(&refs)
    };

    // Without --require-model, a missing model is a warning and the run goes on.
    let lenient = go(&[]);
    assert_ne!(code(&lenient), 2, "{}", stderr(&lenient));

    // Missing.
    let missing = go(&["--require-model", "--exit-zero"]);
    assert_eq!(code(&missing), 2, "{}", stderr(&missing));
    assert!(stderr(&missing).contains("--require-model: no .greenlight/model"), "{}", stderr(&missing));

    // Out of date.
    std::fs::create_dir_all(dir.join(".greenlight")).unwrap();
    let stale = Model { key: "00000000000000000000000000000000".into(), ..Model::default() };
    std::fs::write(dir.join(MODEL_FILE), stale.write()).unwrap();
    let out_of_date = go(&["--require-model"]);
    assert_eq!(code(&out_of_date), 2);
    assert!(stderr(&out_of_date).contains("out of date"), "{}", stderr(&out_of_date));

    // Unreadable.
    std::fs::write(dir.join(MODEL_FILE), "not a model\n").unwrap();
    assert_eq!(code(&go(&["--require-model"])), 2);

    // Fresh: the run goes on (and finds what it finds).
    let fresh = Model { key: key::staleness_key(&dir), ..Model::default() };
    std::fs::write(dir.join(MODEL_FILE), fresh.write()).unwrap();
    let ok = go(&["--require-model"]);
    assert_eq!(code(&ok), 1, "{}", stderr(&ok));

    // Fresh, but a library it names is not on disk: a warning, or with --require-model exit 2,
    // giving the count and the fix.
    let gone = dir.join("gone/lib.jar");
    let incomplete = Model { key: key::staleness_key(&dir), artifacts: vec![greenlight::model::Artifact { coordinates: "g:lib:1".into(), path: gone }], ..Model::default() };
    std::fs::write(dir.join(MODEL_FILE), incomplete.write()).unwrap();
    let lenient = go(&[]);
    assert_eq!(code(&lenient), 1, "{}", stderr(&lenient));
    assert!(stderr(&lenient).contains("1 of its 1 libraries are not on disk"), "{}", stderr(&lenient));
    let strict = go(&["--require-model"]);
    assert_eq!(code(&strict), 2, "{}", stderr(&strict));
    assert!(stderr(&strict).contains("--require-model: .greenlight/model is incomplete (1 of its 1 libraries are not on disk): run `greenlight model`"), "{}", stderr(&strict));
    // A bundle that is not there: the writer's directories do not stand in for it.
    let bundle = dir.join("no-bundle");
    let strict = go_with(&["--require-model".into(), "--libraries".into(), s(&bundle).to_string()]);
    assert_eq!(code(&strict), 2, "{}", stderr(&strict));
    assert!(stderr(&strict).contains("does not exist") && stderr(&strict).contains("greenlight model --bundle"), "{}", stderr(&strict));

    // Fresh, but Gradle could not resolve something when it was made (`model` exited 1): a
    // warning, or with --require-model exit 2, naming what failed and saying to fix the build.
    let text = format!("{}failed\t:app debugCompileClasspath: org.example:absent:1.0\tCould not find org.example:absent:1.0.\n", fresh.write());
    std::fs::write(dir.join(MODEL_FILE), text).unwrap();
    let lenient = go(&[]);
    assert_eq!(code(&lenient), 1, "{}", stderr(&lenient));
    assert!(stderr(&lenient).contains("warning: .greenlight/model is incomplete (Gradle could not resolve 1 thing for :app when it was made)"), "{}", stderr(&lenient));
    let strict = go(&["--require-model", "--exit-zero"]);
    assert_eq!(code(&strict), 2, "{}", stderr(&strict));
    assert!(
        stderr(&strict).contains("--require-model: .greenlight/model is incomplete (Gradle could not resolve 1 thing for :app when it was made): fix the build's dependencies or repositories, then run `greenlight model`\n  :app debugCompileClasspath: org.example:absent:1.0: Could not find org.example:absent:1.0."),
        "{}",
        stderr(&strict)
    );
    std::fs::write(dir.join("greenlight.toml"), "[types]\nrequire-model = true\n").unwrap();
    let strict = go(&[]);
    assert_eq!(code(&strict), 2, "{}", stderr(&strict));
    assert!(stderr(&strict).contains("Gradle could not resolve 1 thing"), "{}", stderr(&strict));
    std::fs::remove_file(dir.join("greenlight.toml")).unwrap();
    std::fs::write(dir.join(MODEL_FILE), fresh.write()).unwrap();

    // From greenlight.toml; the command line's --no-types over it; both on the command line clash.
    std::fs::remove_file(dir.join(MODEL_FILE)).unwrap();
    std::fs::write(dir.join("greenlight.toml"), "[types]\nrequire-model = true\n").unwrap();
    assert_eq!(code(&go(&[])), 2);
    assert_eq!(code(&go(&["--no-types"])), 0);
    assert_eq!(code(&go(&["--no-types", "--require-model"])), 2);
    std::fs::write(dir.join("greenlight.toml"), "[types]\nrequire-model = true\nenabled = false\n").unwrap();
    assert_eq!(code(&go(&[])), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stats_say_where_the_time_went() {
    let o = run(&["check", s(&typed_fixture()), "--only", TYPED_RULE, "--no-baseline", "--stats", "--format", "json"]);
    assert!(code(&o) < 2, "{}", stderr(&o));
    let err = stderr(&o);
    let time = err.lines().find(|l| l.starts_with("greenlight: time: pass one ")).unwrap_or_else(|| panic!("{err}"));
    assert!(time.contains(" ms, second pass "), "{time}");
    // Without --stats, nothing of it.
    let quiet = run(&["check", s(&typed_fixture()), "--only", TYPED_RULE, "--no-baseline", "--format", "json"]);
    assert!(!stderr(&quiet).contains("greenlight: time:"), "{}", stderr(&quiet));
}

#[test]
fn a_stale_model_holds_its_modules_or_fails_the_run_by_policy() {
    use greenlight::model::Module;
    let dir = temp_dir("stale-model");
    let write = |path: &str, text: &str| write_file(&dir.join(path), text);
    write("settings.gradle.kts", "rootProject.name = \"p\"\ninclude(\":app\", \":lib\")\n");
    write("build.gradle.kts", "");
    write("gradle/libs.versions.toml", "[versions]\ncore = \"1.13.0\"\n");
    write("app/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write("lib/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    for m in ["app", "lib"] {
        write(&format!("{m}/src/main/kotlin/A.kt"), "package p\n\nabstract class A { fun f() = 1 }\n");
    }
    let snapshot = key::Snapshot::of(&dir);
    let module = |path: &str, dir: &str| Module { path: path.into(), dir: dir.into(), ..Module::default() };
    let model = Model { key: snapshot.key(), key_files: snapshot.hashes, modules: vec![module(":app", "app"), module(":lib", "lib")], ..Model::default() };
    write(MODEL_FILE, &model.write());
    let baseline = dir.join("baseline.xml");
    let go = |cmd: &str, extra: &[&str]| {
        let mut v = vec![cmd, s(&dir), "--only", TYPED_RULE, "--format", "text"];
        v.extend_from_slice(extra);
        run(&v)
    };
    let check = |extra: &[&str]| go("check", &[&["--no-baseline"], extra].concat());
    let files = |o: &Output| {
        let mut f: Vec<String> = stdout(o).lines().filter(|l| l.contains(TYPED_RULE)).map(|l| l.split(':').next().unwrap().to_string()).collect();
        f.sort();
        f
    };

    let fresh = check(&[]);
    assert_eq!(code(&fresh), 1, "{}", stderr(&fresh));
    assert_eq!(files(&fresh), ["app/src/main/kotlin/A.kt", "lib/src/main/kotlin/A.kt"]);
    assert!(!stderr(&fresh).contains("out of date"), "{}", stderr(&fresh));
    assert_eq!(code(&go("baseline", &["--baseline", s(&baseline), "--quiet"])), 0);

    // A comment says nothing new.
    write("lib/build.gradle.kts", "// The library.\nplugins { kotlin(\"jvm\") }\n");
    assert!(!stderr(&check(&[])).contains("out of date"));

    // One module's own script: the model is kept, the rules that need it are not judged there.
    write("lib/build.gradle.kts", "plugins { kotlin(\"jvm\") }\ndependencies { implementation(\"a:b:1\") }\n");
    let partial = check(&[]);
    assert_eq!(code(&partial), 1, "{}", stderr(&partial));
    assert_eq!(files(&partial), ["app/src/main/kotlin/A.kt"]);
    assert!(stderr(&partial).contains(".greenlight/model is out of date for 1 module (lib): lib/build.gradle.kts changed since it was made"), "{}", stderr(&partial));
    assert!(stderr(&partial).contains("greenlight model --only-stale "), "{}", stderr(&partial));
    // Held, never more: what the held module loses, the others keep, under every spelling of `hold`.
    for (flag, toml) in [(Some("hold"), None), (Some("partial"), None), (None, Some("[model]\nstale = \"hold\"\n")), (None, Some("[types]\nstale-model = \"partial\"\n"))] {
        if let Some(toml) = toml {
            write("greenlight.toml", toml);
        }
        let held = match flag {
            Some(f) => check(&["--stale-model", f]),
            None => check(&[]),
        };
        assert_eq!((code(&held), files(&held)), (1, vec!["app/src/main/kotlin/A.kt".to_string()]), "{flag:?} {toml:?}: {}", stderr(&held));
        let _ = std::fs::remove_file(dir.join("greenlight.toml"));
    }
    // Its baseline entries there are held, not reported gone.
    let strict = go("check", &["--baseline", s(&baseline), "--strict"]);
    assert_eq!(code(&strict), 0, "{}", stderr(&strict));
    // Writing the baseline from such a run would drop them: it refuses.
    let rewrite = go("baseline", &["--baseline", s(&baseline), "--quiet"]);
    assert_eq!(code(&rewrite), 2, "{}", stderr(&rewrite));
    assert!(std::fs::read_to_string(&baseline).unwrap().contains("lib/src/main/kotlin/A.kt"));
    // `fail` (on the command line or in greenlight.toml) stops the run.
    let fail = check(&["--stale-model", "fail"]);
    assert_eq!(code(&fail), 2, "{}", stderr(&fail));
    assert!(stderr(&fail).contains("stale-model = \"fail\"") && stderr(&fail).contains("greenlight model "), "{}", stderr(&fail));
    assert!(stderr(&fail).contains("greenlight model --only-stale "), "{}", stderr(&fail));
    for toml in ["[types]\nstale-model = \"fail\"\n", "[model]\nstale = \"fail\"\n"] {
        write("greenlight.toml", toml);
        assert_eq!(code(&check(&[])), 2, "{toml}");
        assert_eq!(code(&check(&["--stale-model", "hold"])), 1, "{toml}");
    }
    write("greenlight.toml", "[types]\nstale-model = \"sometimes\"\n");
    assert_eq!(code(&check(&[])), 2);
    write("greenlight.toml", "[model]\nstale = \"sometimes\"\n");
    let bad = check(&[]);
    assert_eq!(code(&bad), 2);
    assert!(stderr(&bad).contains("[model] stale must be \"hold\", \"drop\" or \"fail\""), "{}", stderr(&bad));
    std::fs::remove_file(dir.join("greenlight.toml")).unwrap();
    assert_eq!(code(&check(&["--stale-model", "sometimes"])), 2);
    // `drop` (or `ignore`): the old warning, the model dropped whole.
    for policy in ["drop", "ignore"] {
        let ignore = check(&["--stale-model", policy]);
        assert_eq!(code(&ignore), 1, "{}", stderr(&ignore));
        assert!(stderr(&ignore).contains("out of date (lib/build.gradle.kts changed since it was made): library types are unknown"), "{}", stderr(&ignore));
    }

    // The version catalog: every module, so the run fails and says how to fix it.
    write("lib/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    assert!(!stderr(&check(&[])).contains("out of date"));
    write("gradle/libs.versions.toml", "[versions]\ncore = \"1.15.0\"\n");
    let global = check(&[]);
    assert_eq!(code(&global), 2, "{}", stderr(&global));
    let err = stderr(&global);
    assert!(err.contains("gradle/libs.versions.toml changed since it was made") && err.contains("To bring it up to date: greenlight model ") && err.contains("--stale-model drop"), "{err}");
    assert!(!err.contains("--only-stale"), "{err}");
    assert_eq!(code(&check(&["--stale-model", "drop"])), 1);
    assert_eq!(code(&check(&["--stale-model", "fail"])), 2);
    // `model --only-stale` on a model out of date as a whole resolves every module (here: no
    // wrapper, so it stops there).
    let only = run(&["model", s(&dir), "--only-stale"]);
    assert_eq!(code(&only), 2, "{}", stderr(&only));
    assert!(stderr(&only).contains("--only-stale: gradle/libs.versions.toml changed, which every module can depend on: resolving every module"), "{}", stderr(&only));
    // Without types the model judges nothing: a warning.
    let no_types = check(&["--no-types"]);
    assert_eq!(code(&no_types), 0, "{}", stderr(&no_types));
    assert!(stderr(&no_types).contains("checked without it"), "{}", stderr(&no_types));
    // Nor when no rule on needs it.
    let syntax = run(&["check", s(&dir), "--only", "EmptyFunctionBlock", "--no-baseline"]);
    assert_eq!(code(&syntax), 0, "{}", stderr(&syntax));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fix_in_parallel_reports_in_path_order() {
    let dir = temp_dir("fix-parallel");
    let mut expected = Vec::new();
    for i in 0..40 {
        let sub = dir.join(format!("m{}", i % 5));
        std::fs::create_dir_all(&sub).unwrap();
        let file = sub.join(format!("F{i:02}.kt"));
        // Every third file is already formatted.
        if i % 3 == 0 {
            std::fs::write(&file, "package p\n\nfun f(a: Int) {\n    val x = 1\n}\n").unwrap();
        } else {
            std::fs::write(&file, "package p\n\nfun f(a :Int): Unit {\n    val x = 1;  \n}\n").unwrap();
            expected.push(greenlight::paths::canonical(&file).unwrap());
        }
    }
    expected.sort();
    let want: String = expected.iter().map(|p| format!("would fix: {}\n", p.display())).collect();
    for threads in ["1", "3", "8"] {
        let o = run(&["fix", s(&dir), "--dry-run", "--threads", threads]);
        assert_eq!(code(&o), 1, "{}", stderr(&o));
        assert_eq!(stdout(&o), want, "--threads {threads}");
    }
    assert_eq!(code(&run(&["fix", s(&dir), "--dry-run", "--exit-zero", "--quiet"])), 0);

    let o = run(&["fix", s(&dir), "--threads", "4"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let fixed: Vec<String> = stdout(&o).lines().map(str::to_string).collect();
    assert_eq!(fixed.len(), expected.len());
    for (line, p) in fixed.iter().zip(&expected) {
        assert!(line.starts_with(&format!("fixed: {} (", p.display())), "{line}");
    }
    for p in &expected {
        assert_eq!(std::fs::read_to_string(p).unwrap(), "package p\n\nfun f(a: Int) {\n    val x = 1\n}\n");
    }
    let again = run(&["fix", s(&dir), "--dry-run"]);
    assert_eq!(code(&again), 0);
    assert_eq!(stdout(&again), "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fix_honors_include_and_exclude_globs() {
    let dir = temp_dir("fix-include-exclude");
    std::fs::create_dir_all(dir.join("app/src/main")).unwrap();
    std::fs::create_dir_all(dir.join("app/src/generated")).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    let bad_kt = "package p\n\nfun f(a :Int): Unit {\n    val x = 1;  \n}\n";
    let bad_kts = "val a :Int = 1;  \n";
    let main_kt = dir.join("app/src/main/A.kt");
    let gen_kt = dir.join("app/src/generated/Gen.kt");
    let gradle_kts = dir.join("build.gradle.kts");
    let script_kts = dir.join("scripts/Tool.kts");
    std::fs::write(&main_kt, bad_kt).unwrap();
    std::fs::write(&gen_kt, bad_kt).unwrap();
    std::fs::write(&gradle_kts, bad_kts).unwrap();
    std::fs::write(&script_kts, bad_kts).unwrap();

    let o = run(&["fix", s(&dir), "--include", "**/src/**/*.kt", "--exclude", "**/generated/**"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(std::fs::read_to_string(&main_kt).unwrap(), "package p\n\nfun f(a: Int) {\n    val x = 1\n}\n");
    assert_eq!(std::fs::read_to_string(&gen_kt).unwrap(), bad_kt, "--exclude must leave matching files alone");
    assert_eq!(std::fs::read_to_string(&gradle_kts).unwrap(), bad_kts, "--include '**/src/**/*.kt' must not touch .kts files");
    assert_eq!(std::fs::read_to_string(&script_kts).unwrap(), bad_kts, "--include '**/src/**/*.kt' must not touch scripts/*.kts");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn detekt_type_resolution_cli_flag_and_no_types_stats_note() {
    let dir = temp_dir("detekt-tr-cli");
    std::fs::create_dir_all(dir.join("src/main/kotlin")).unwrap();
    std::fs::write(dir.join("src/main/kotlin/A.kt"), "package p\n\nfun f(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int) {}\n").unwrap();
    // `--no-types` defaults detekt type-resolution to `off` so plain `--no-types` matches `./gradlew detekt`.
    let with_no_types = run(&["check", s(&dir), "--only", "LongParameterList", "--no-baseline", "--no-types", "--stats"]);
    assert_eq!(code(&with_no_types), 0, "{}", stderr(&with_no_types));
    assert!(stdout(&with_no_types).is_empty(), "{}", stdout(&with_no_types));
    assert!(!stderr(&with_no_types).contains("still ran syntactically"), "{}", stderr(&with_no_types));

    // Explicit `--detekt-type-resolution full` with `--no-types` runs syntactically and warns even without `--stats`.
    let with_full = run(&["check", s(&dir), "--only", "LongParameterList", "--no-baseline", "--no-types", "--detekt-type-resolution", "full"]);
    assert_eq!(code(&with_full), 1, "{}", stderr(&with_full));
    assert!(stderr(&with_full).contains("--detekt-type-resolution off"), "{}", stderr(&with_full));

    // `--build-type` without a model emits a clear warning.
    let no_model_bt = run(&["check", s(&dir), "--no-baseline", "--no-types", "--build-type", "debug"]);
    assert!(stderr(&no_model_bt).contains("--variant / --build-type has no effect without `.greenlight/model`"), "{}", stderr(&no_model_bt));

    let bad = run(&["check", s(&dir), "--detekt-type-resolution", "bogus"]);
    assert_eq!(code(&bad), 2);
    assert!(stderr(&bad).contains("--detekt-type-resolution takes full, auto or off"), "{}", stderr(&bad));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stats_reports_skipped_java_files() {
    let dir = temp_dir("stats-skipped-java");
    std::fs::create_dir_all(dir.join("src/main/kotlin/p")).unwrap();
    std::fs::create_dir_all(dir.join("src/main/java/p")).unwrap();
    std::fs::write(dir.join("src/main/kotlin/p/A.kt"), "package p\n\nclass A\n").unwrap();
    std::fs::write(dir.join("src/main/java/p/B.java"), "package p;\nclass B {}\n").unwrap();
    std::fs::write(dir.join("src/main/java/p/C.java"), "package p;\nclass C {}\n").unwrap();

    let o = run(&["check", s(&dir), "--no-baseline", "--no-types", "--stats"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("greenlight: skipped 2 .java files (Java sources are not parsed)"), "{}", stderr(&o));
    assert!(stderr(&o).contains("unported Android lint checks are not checked"), "{}", stderr(&o));

    // Excluded Java files are not counted.
    let o_ex = run(&["check", s(&dir), "--no-baseline", "--no-types", "--exclude", "**/*.java", "--stats"]);
    assert_eq!(code(&o_ex), 0, "{}", stderr(&o_ex));
    assert!(!stderr(&o_ex).contains("skipped "), "{}", stderr(&o_ex));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rules_json_lists_every_rule() {
    let text = run(&["rules"]);
    let json = run(&["rules", "--json"]);
    assert_eq!(code(&json), 0);
    let out = stdout(&json);
    assert!(out.starts_with("[\n") && out.ends_with("\n]\n"), "not a JSON array");
    let objects: Vec<&str> = out.lines().filter(|l| l.starts_with('{')).collect();
    // One per rule `rules` lists (its last line is the count).
    assert_eq!(objects.len(), stdout(&text).lines().count() - 1);
    for o in &objects {
        for field in ["\"id\":", "\"origin\":", "\"set\":", "\"implemented\":", "\"default_active\":", "\"severity\":", "\"requires_types\":", "\"aliases\":", "\"default_excludes\":"] {
            assert!(o.contains(field), "{o} lacks {field}");
        }
    }
    let find = |id: &str| objects.iter().find(|o| o.starts_with(&format!("{{\"id\":\"{id}\","))).copied().unwrap_or_else(|| panic!("no {id}"));
    assert!(find(TYPED_RULE).contains("\"requires_types\":true"));
    assert!(find("LongMethod").contains("\"origin\":\"detekt\",\"set\":\"complexity\",\"implemented\":true,\"default_active\":true"));
    assert!(find("LongMethod").contains("\"requires_types\":false"));
    // It reads the --classpath libraries outside the second pass: --no-types turns it off.
    assert!(find("AppCompatResource").contains("\"requires_types\":true"));
    assert!(find("NewApi").contains("\"origin\":\"lint\""));

    let unported = run(&["rules", "--unported", "--json"]);
    assert_eq!(code(&unported), 0);
    let u = stdout(&unported);
    assert!(u.starts_with("[\n") && u.lines().filter(|l| l.starts_with('{')).all(|l| l.contains("\"reason\":")));
}

#[test]
fn explain_describes_one_rule() {
    let o = run(&["explain", "LongMethod"]);
    assert_eq!(code(&o), 0);
    let t = stdout(&o);
    assert!(t.starts_with("LongMethod\n"), "{t}");
    assert!(t.contains("origin:            detekt") && t.contains("rule set:          complexity") && t.contains("needs types:       no"), "{t}");

    let o = run(&["explain", TYPED_RULE]);
    assert!(stdout(&o).contains("needs types:       yes"));
    let o = run(&["explain", "AppCompatResource"]);
    assert!(stdout(&o).contains("needs types:       yes, those of --classpath (off with --no-types when --classpath is given)"), "{}", stdout(&o));

    let o = run(&["explain", "LongMethod", "--json"]);
    assert_eq!(code(&o), 0);
    let j = stdout(&o);
    assert!(j.starts_with("[\n{\"id\":\"LongMethod\",\"origin\":\"detekt\""), "{j}");

    let o = run(&["explain", "NoSuchRuleAtAll"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("no rule `NoSuchRuleAtAll`"));
    assert_eq!(code(&run(&["explain"])), 2);
}

/// Under GitHub Actions the default text report becomes annotations, but an explicit `--format`
/// is kept (the release workflow's installed-copy check reads the text report there).
#[test]
fn github_actions_keeps_an_explicit_format() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/detekt-sets");
    let in_actions = |extra: &[&str]| {
        let mut args = vec!["check", s(&root), "--no-baseline"];
        args.extend_from_slice(extra);
        let o = Command::new(BIN).args(&args).env("GITHUB_ACTIONS", "true").env("GREENLIGHT_CACHE_DIR", "").output().expect("run greenlight");
        assert_eq!(code(&o), 1, "{extra:?}: {}", stderr(&o));
        stdout(&o)
    };
    let text = in_actions(&["--format", "text"]);
    assert!(text.contains(": error: ") && !text.contains("::error "), "explicit text under Actions:\n{text}");
    let default = in_actions(&[]);
    assert!(default.contains("::error file="), "default under Actions:\n{default}");
}

fn write_file(p: &Path, text: &str) {
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(p, text).unwrap();
}

#[test]
fn parity_loads_model_before_engine_and_honors_require_model() {
    use greenlight::lintopts::LintOptions;
    use greenlight::model::{DetektModel, Module};
    let dir = temp_dir("parity-model");
    write_file(&dir.join("settings.gradle.kts"), "include(\":app\")\n");
    write_file(&dir.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
    write_file(
        &dir.join("app/src/main/res/layout/main.xml"),
        "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Hello\"/>\n",
    );
    write_file(&dir.join("app/src/main/kotlin/Keep.kt"), "fun keep() {\n    // TODO: flag me\n}\n");
    write_file(&dir.join("app/src/main/kotlin/Skip.kt"), "fun skip() {\n    // TODO: ignored by model exclude\n}\n");
    write_file(&dir.join("detekt.yml"), "style:\n  ForbiddenComment:\n    active: true\n");

    let lint_report = dir.join("lint-results.xml");
    write_file(&lint_report, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<issues format=\"6\"></issues>\n");

    let detekt_report = dir.join("detekt-results.xml");
    let keep_abs = dir.join("app/src/main/kotlin/Keep.kt");
    write_file(
        &detekt_report,
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<checkstyle version=\"4.3\">\n  <file name=\"{}\">\n    <error line=\"2\" column=\"5\" severity=\"warning\" message=\"This comment contains &#39;TODO:&#39; that has been defined as forbidden.\" source=\"detekt.ForbiddenComment\"/>\n  </file>\n</checkstyle>\n",
            keep_abs.display()
        ),
    );

    // Without a model, --require-model fails with exit 2.
    let missing = run(&["parity", s(&dir), "--require-model", "--lint-report", s(&lint_report)]);
    assert_eq!(code(&missing), 2, "stdout:\n{}\nstderr:\n{}", stdout(&missing), stderr(&missing));
    assert!(stderr(&missing).contains("--require-model"), "{}", stderr(&missing));

    // Write a model that disables HardcodedText & UnusedResources in app's android.lint {} and excludes Skip.kt in detekt.
    let mut app_lint = LintOptions::default();
    app_lint.disable.push("HardcodedText".into());
    app_lint.disable.push("UnusedResources".into());
    let model = Model {
        key: key::staleness_key(&dir),
        modules: vec![
            Module {
                path: ":".into(),
                dir: ".".into(),
                detekt: vec![DetektModel {
                    task: "extension".into(),
                    config: vec!["detekt.yml".into()],
                    excludes: vec!["**/Skip.kt".into()],
                    build_upon_default_config: Some(false),
                    ..DetektModel::default()
                }],
                ..Module::default()
            },
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                lint: app_lint,
                ..Module::default()
            },
        ],
        ..Model::default()
    };
    write_file(&dir.join(MODEL_FILE), &model.write());

    // Lint parity must respect the model's `disable += HardcodedText` (0 extra findings).
    let lint_out = run(&["parity", s(&dir), "--require-model", "--lint-report", s(&lint_report)]);
    assert_eq!(code(&lint_out), 0, "stdout:\n{}\nstderr:\n{}", stdout(&lint_out), stderr(&lint_out));

    // Detekt parity must respect the model's config and excludes (Keep.kt matches, Skip.kt excluded).
    let detekt_out = run(&["parity", s(&dir), "--require-model", "--detekt-report", s(&detekt_report)]);
    assert_eq!(code(&detekt_out), 0, "stdout:\n{}\nstderr:\n{}", stdout(&detekt_out), stderr(&detekt_out));
    assert!(stdout(&detekt_out).contains("ForbiddenComment"), "{}", stdout(&detekt_out));

    // A model with something Gradle could not resolve fails --require-model too.
    write_file(&dir.join(MODEL_FILE), &format!("{}failed\t:app debugCompileClasspath\tnot found\n", model.write()));
    let incomplete = run(&["parity", s(&dir), "--require-model", "--lint-report", s(&lint_report)]);
    assert_eq!(code(&incomplete), 2, "stdout:\n{}\nstderr:\n{}", stdout(&incomplete), stderr(&incomplete));
    assert!(stderr(&incomplete).contains("Gradle could not resolve 1 thing for :app when it was made") && stderr(&incomplete).contains(":app debugCompileClasspath: not found"), "{}", stderr(&incomplete));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parity_accepts_repeatable_and_glob_reports() {
    let dir = temp_dir("parity-globs");
    write_file(&dir.join("detekt.yml"), "style:\n  ForbiddenComment:\n    active: true\n");
    write_file(&dir.join(".editorconfig"), "root = true\n\n[*.kt]\nktlint_standard = disabled\nktlint_standard_no-trailing-spaces = enabled\n");
    write_file(&dir.join("m1/src/main/kotlin/A.kt"), "fun a() {\n    // TODO: first\n}\n");
    write_file(&dir.join("m2/src/main/kotlin/B.kt"), "fun b() {\n    // TODO: second\n}\n");
    write_file(&dir.join("m1/src/main/kotlin/Space1.kt"), "val x = 1   \n");
    write_file(&dir.join("m2/src/main/kotlin/Space2.kt"), "val y = 2   \n");

    let r1 = dir.join("m1/build/reports/detekt/debug.xml");
    let r2 = dir.join("m2/build/reports/detekt/debug.xml");
    write_file(
        &r1,
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<checkstyle version=\"4.3\">\n  <file name=\"{}\">\n    <error line=\"2\" column=\"5\" severity=\"warning\" message=\"This comment contains &#39;TODO:&#39; that has been defined as forbidden.\" source=\"detekt.ForbiddenComment\"/>\n  </file>\n</checkstyle>\n",
            dir.join("m1/src/main/kotlin/A.kt").display()
        ),
    );
    write_file(
        &r2,
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<checkstyle version=\"4.3\">\n  <file name=\"{}\">\n    <error line=\"2\" column=\"5\" severity=\"warning\" message=\"This comment contains &#39;TODO:&#39; that has been defined as forbidden.\" source=\"detekt.ForbiddenComment\"/>\n  </file>\n</checkstyle>\n",
            dir.join("m2/src/main/kotlin/B.kt").display()
        ),
    );

    let k1 = dir.join("m1/build/reports/ktlint/main.xml");
    let k2 = dir.join("m2/build/reports/ktlint/main.xml");
    write_file(
        &k1,
        &format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<checkstyle version=\"8.0\">\n  <file name=\"{}\">\n    <error line=\"1\" column=\"10\" severity=\"error\" message=\"Trailing space(s)\" source=\"standard:no-trailing-spaces\" />\n  </file>\n</checkstyle>\n",
            dir.join("m1/src/main/kotlin/Space1.kt").display()
        ),
    );
    write_file(
        &k2,
        &format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<checkstyle version=\"8.0\">\n  <file name=\"{}\">\n    <error line=\"1\" column=\"10\" severity=\"error\" message=\"Trailing space(s)\" source=\"standard:no-trailing-spaces\" />\n  </file>\n</checkstyle>\n",
            dir.join("m2/src/main/kotlin/Space2.kt").display()
        ),
    );

    // Repeatable --detekt-report flags.
    let rep = run(&[
        "parity",
        s(&dir),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--detekt-report",
        s(&r1),
        "--detekt-report",
        s(&r2),
    ]);
    assert_eq!(code(&rep), 0, "stdout:\n{}\nstderr:\n{}", stdout(&rep), stderr(&rep));
    assert!(stdout(&rep).contains("2 matched, 0 missed, 0 extra"), "{}", stdout(&rep));

    // Glob --detekt-report matching reports inside build/.
    let glob = run(&[
        "parity",
        s(&dir),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--detekt-report",
        "**/build/reports/detekt/*.xml",
    ]);
    assert_eq!(code(&glob), 0, "stdout:\n{}\nstderr:\n{}", stdout(&glob), stderr(&glob));
    assert!(stdout(&glob).contains("2 matched, 0 missed, 0 extra"), "{}", stdout(&glob));

    // Glob --ktlint-report matching reports inside build/.
    let kglob = run(&[
        "parity",
        s(&dir),
        "--ktlint-report",
        "**/build/reports/ktlint/*.xml",
    ]);
    assert_eq!(code(&kglob), 0, "stdout:\n{}\nstderr:\n{}", stdout(&kglob), stderr(&kglob));
    assert!(stdout(&kglob).contains("2 matched, 0 missed, 0 extra"), "{}", stdout(&kglob));

    // Unmatched glob must fail with exit 2 instead of silently comparing against empty expected.
    let bad = run(&["parity", s(&dir), "--detekt-report", "**/no-such-report-*.xml"]);
    assert_eq!(code(&bad), 2, "stdout:\n{}\nstderr:\n{}", stdout(&bad), stderr(&bad));
    assert!(stderr(&bad).contains("no report files matched"), "{}", stderr(&bad));

    let _ = std::fs::remove_dir_all(&dir);
}

/// A Gradle wrapper that records its arguments and writes what the init script would (and the
/// records of `extra.tsv` beside it, when there is one, and `projects.txt` as the projects it
/// expects a module record of).
#[cfg(unix)]
fn fake_gradle(dir: &Path) {
    let script = r#"#!/bin/sh
printf '%s\n' "$@" > "$(dirname "$0")/gradle-args.txt"
for a in "$@"; do
  case "$a" in -Dgreenlight.outDir=*) out="${a#-Dgreenlight.outDir=}" ;; esac
done
mkdir -p "$out"
printf 'jdk\t/no/jdk\nmodule\t:app\t%s/app\nconfig\t:app\tdebugCompileClasspath\ntiming\tresolve\t1000\t3000\n' "$(pwd)" > "$out/app.tsv"
if [ -f "$(dirname "$0")/extra.tsv" ]; then cat "$(dirname "$0")/extra.tsv" >> "$out/app.tsv"; fi
if [ -f "$(dirname "$0")/projects.txt" ]; then cp "$(dirname "$0")/projects.txt" "$out/_projects.txt"; fi
printf 'init\t500\nhook\t800\t900\n' > "$out/_timing.txt"
"#;
    write_file(&dir.join("gradlew"), script);
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir.join("gradlew"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn model_passes_its_options_to_gradle_and_says_how_long_each_phase_took() {
    let dir = temp_dir("model-fake-gradle");
    write_file(&dir.join("settings.gradle.kts"), "include(\":app\")\n");
    write_file(&dir.join("app/build.gradle.kts"), "plugins { kotlin(\"jvm\") }\n");
    fake_gradle(&dir);
    let args = || std::fs::read_to_string(dir.join("gradle-args.txt")).unwrap();
    let o = run(&["model", s(&dir)]);
    // The JDK the fake names has no java.base: a model with a part missing.
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert!(dir.join(MODEL_FILE).is_file());
    assert!(!args().contains("-Dgreenlight.noTests"), "{}", args());
    // The fake's clock starts in 1970: only the shape of the line is certain.
    let err = stderr(&o);
    assert!(err.contains("greenlight: Gradle started in ") && err.contains(" s (greenlight's hook 0.1 s), resolved in 2.0 s (2.0 s summed over 1 tasks), finished in "), "{err}");
    let o = run(&["model", s(&dir), "--no-tests", "--quiet"]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert!(args().lines().any(|l| l == "-Dgreenlight.noTests=true"), "{}", args());
    assert!(!stderr(&o).contains("Gradle started"), "{}", stderr(&o));
    let help = stdout(&run(&["model", "--help"]));
    assert!(help.contains("--no-tests"), "{help}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #188: a jar the build adds with `lintChecks files('libs/checks.jar')` is listed by
/// `--lint-jars` and counted, with no library lint.jar in the model.
#[cfg(unix)]
#[test]
fn model_lint_jars_lists_a_local_lint_checks_jar() {
    let dir = temp_dir("model-local-lint-checks");
    write_file(&dir.join("settings.gradle.kts"), "include(\":app\")\n");
    write_file(&dir.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
    let checks = dir.join("app/libs/checks.jar");
    write_file(&checks, "not a zip");
    let entry = |out: &str| format!("Lint checks the build adds itself (greenlight does not run them; `[import] lint` takes their findings):\n{out}");

    // As greenlight 0.4.0 wrote it: the jar, and no declared record for it.
    let model = Model {
        key: key::staleness_key(&dir),
        modules: vec![greenlight::model::Module {
            path: ":app".into(),
            dir: "app".into(),
            lint_check_jars: vec![greenlight::model::Artifact { coordinates: "file:checks.jar".into(), path: checks.clone() }],
            ..Default::default()
        }],
        ..Model::default()
    };
    let text = model.write();
    assert!(text.contains("\nlint-checks-jar\tfile:checks.jar\t") && !text.contains("declared-dep"), "{text}");
    write_file(&dir.join(MODEL_FILE), &text);
    let o = run(&["model", s(&dir), "--lint-jars"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let canonical = dir.canonicalize().unwrap().join("app/libs/checks.jar");
    assert_eq!(stdout(&o), entry(&format!(":app\tlintChecks/lintPublish\tfile:checks.jar\t{}\n  not readable; its issues are unknown\n", checks.display())));
    assert!(stderr(&o).contains("greenlight: 0 library lint.jars, 1 lint check jar of the build's own in "), "{}", stderr(&o));

    // As `model` writes it now: with the declared record, under its configuration.
    fake_gradle(&dir);
    write_file(
        &dir.join("extra.tsv"),
        &format!("declared-dep\t:app\tlintChecks\tfile\tfile:checks.jar\nlint-checks-jar\t:app\tlintChecks\tfile:checks.jar\t{}\n", canonical.display()),
    );
    let o = run(&["model", s(&dir)]);
    // The JDK the fake names has no java.base: a model with a part missing.
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert!(stderr(&o).contains(" library files, 0 library lint.jars, 1 lint check jar of the build's own, in "), "{}", stderr(&o));
    let o = run(&["model", s(&dir), "--lint-jars"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(stdout(&o), entry(&format!(":app\tlintChecks\tfile:checks.jar\t{}\n  not readable; its issues are unknown\n", canonical.display())));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #187: what one configuration could not resolve, with its causes, and a module whose task
/// wrote nothing (named in `_projects.txt`, absent from the output) are `failed` records; `model`
/// sums them up by module and exits 1; `check --require-model` and the lint hand-off name the
/// modules, and the hand-off keeps the checks that need types or the model with lint.
#[cfg(unix)]
#[test]
fn model_names_the_modules_it_could_not_resolve_and_the_hand_off_says_so() {
    let dir = temp_dir("model-incomplete-modules");
    write_file(&dir.join("settings.gradle.kts"), "include(\":app\")\nincludeBuild(\"inc\")\n");
    write_file(&dir.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
    write_file(&dir.join("A.kt"), "package p\n\nabstract class A { fun f() = 1 }\n");
    fake_gradle(&dir);
    write_file(
        &dir.join("extra.tsv"),
        "kind\t:app\tapp\n\
         sdk\t:app\t24\t35\n\
         error\t:app\tdebugRuntimeClasspath\tCould not resolve all dependencies for configuration ':app:debugRuntimeClasspath'.; caused by: Problems writing to Binary store in /t/gradle1.bin (exist: true); caused by: java.nio.channels.ClosedByInterruptException\n",
    );
    write_file(&dir.join("projects.txt"), ":app\n:inc:lib\n");
    let o = run(&["model", s(&dir)]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    let err = stderr(&o);
    assert!(
        err.contains(
            "greenlight: warning: 2 of 2 modules are incomplete (what Gradle could not resolve, or nothing at all):\n  \
             :app\n    \
             debugRuntimeClasspath: Could not resolve all dependencies for configuration ':app:debugRuntimeClasspath'. … caused by: java.nio.channels.ClosedByInterruptException\n  \
             :inc:lib\n    \
             greenlightModel: the task did not run, or wrote nothing; Gradle's output says why\n  \
             no lint.jars recorded for 2 of them: :app, :inc:lib\n\
             greenlight: warning: 1 thing could not be resolved for the build as a whole:\n  \
             java.base: no jmods/java.base.jmod or rt.jar in the JDK /no/jdk\n\
             greenlight: the model is incomplete;"
        ),
        "{err}"
    );
    // The model has it all, the cause chain whole.
    let text = std::fs::read_to_string(dir.join(MODEL_FILE)).unwrap();
    assert!(text.contains("\nfailed\t:app debugRuntimeClasspath\tCould not resolve all dependencies for configuration ':app:debugRuntimeClasspath'.; caused by: Problems writing to Binary store in /t/gradle1.bin (exist: true); caused by: java.nio.channels.ClosedByInterruptException\n"), "{text}");
    assert!(text.contains("\nfailed\t:inc:lib greenlightModel\tthe task did not run, or wrote nothing; Gradle's output says why\n"), "{text}");
    // `--if-stale` does not take it for complete.
    assert!(!stderr(&run(&["model", s(&dir), "--if-stale"])).contains("is up to date"));

    // `check --require-model` fails, naming the modules.
    let o = run(&["check", s(&dir), "--only", TYPED_RULE, "--no-baseline", "--require-model"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("--require-model: .greenlight/model is incomplete (Gradle could not resolve 3 things for :app, :inc:lib when it was made)"), "{}", stderr(&o));
    let o = run(&["check", s(&dir), "--only", TYPED_RULE, "--no-baseline"]);
    assert!(stderr(&o).contains("warning: .greenlight/model is incomplete (Gradle could not resolve 3 things for :app, :inc:lib when it was made)"), "{}", stderr(&o));

    // The lint hand-off: a warning, a note naming the modules, and the typed checks kept.
    let typed = ["CommitPrefEdits", "DefaultLocale"];
    let o = run(&["rules", "--lint-handoff", s(&dir), "--format", "ids", "--only", &typed.join(",")]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(stdout(&o), "DefaultLocale\n");
    assert!(stderr(&o).contains("greenlight: warning: .greenlight/model is incomplete (Gradle could not resolve 3 things for :app, :inc:lib when it was made)"), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("greenlight: note: .greenlight/model is incomplete: Gradle could not resolve everything for 2 modules (:app, :inc:lib) when it was made. greenlight finds less there: the 1 active checks that need types or read the model stay with lint."),
        "{}",
        stderr(&o)
    );
    let o = run(&["rules", "--lint-handoff", s(&dir), "--only", &typed.join(",")]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).contains("// Note: .greenlight/model is incomplete: Gradle could not resolve everything for 2 modules (:app,\n// :inc:lib) when it was made."), "{}", stdout(&o));
    assert!(stderr(&o).contains("greenlight: warning: .greenlight/model is incomplete"), "{}", stderr(&o));
    // With --require-model (or `[types] require-model = true`) it fails as `check` does.
    let o = run(&["rules", "--lint-handoff", s(&dir), "--require-model"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("--require-model: .greenlight/model is incomplete (Gradle could not resolve 3 things for :app, :inc:lib when it was made)"), "{}", stderr(&o));
    write_file(&dir.join("greenlight.toml"), "[types]\nrequire-model = true\n");
    let o = run(&["rules", "--lint-handoff", s(&dir), "--format", "ids"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_print_key_if_stale_and_lint_jars_work_without_gradle() {
    use greenlight::model::{Artifact, Module};
    let dir = temp_dir("model-cli-ergonomics");
    write_file(&dir.join("settings.gradle.kts"), "include(\":app\")\n");
    write_file(&dir.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
    let fake_jar = dir.join("libs/sample.jar");
    write_file(&fake_jar, "dummy");

    // --help documents all Batch 2 options.
    let help = run(&["model", "--help"]);
    assert_eq!(code(&help), 0);
    for flag in ["--build-type", "--variant", "--no-manifests", "--detekt-only", "--print-key", "--if-stale", "--only-stale", "--lint-jars"] {
        assert!(stdout(&help).contains(flag), "model --help missing {flag}:\n{}", stdout(&help));
    }

    // --print-key outputs the 32-hex staleness key without needing a Gradle wrapper.
    let k1 = run(&["model", s(&dir), "--print-key"]);
    assert_eq!(code(&k1), 0, "{}", stderr(&k1));
    let key_str = stdout(&k1).trim().to_string();
    assert_eq!(key_str, key::staleness_key(&dir));
    assert_eq!(key_str.len(), 32);

    // Write a fresh, complete model pointing to existing files on disk (no gradlew exists).
    let model = Model {
        key: key_str.clone(),
        artifacts: vec![Artifact { coordinates: "com.example:lib:1.0".into(), path: fake_jar.clone() }],
        lint_jars: vec![Artifact { coordinates: "androidx.compose.runtime:runtime:1.7.0".into(), path: fake_jar.clone() }],
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            classpaths: vec![("debugCompileClasspath".into(), vec![0])],
            ..Module::default()
        }],
        ..Model::default()
    };
    write_file(&dir.join(MODEL_FILE), &model.write());

    // --if-stale skips Gradle and exits 0 when the model is already fresh and complete.
    let fresh = run(&["model", s(&dir), "--if-stale"]);
    assert_eq!(code(&fresh), 0, "stderr:\n{}", stderr(&fresh));
    assert!(stderr(&fresh).contains("is up to date"), "{}", stderr(&fresh));
    // So does --only-stale: no module is out of date.
    let fresh = run(&["model", s(&dir), "--only-stale"]);
    assert_eq!(code(&fresh), 0, "stderr:\n{}", stderr(&fresh));
    assert!(stderr(&fresh).contains("no module to resolve again"), "{}", stderr(&fresh));

    // --lint-jars lists the recorded library lint.jars without invoking Gradle.
    let jars = run(&["model", s(&dir), "--lint-jars"]);
    assert_eq!(code(&jars), 0, "{}", stderr(&jars));
    assert!(stdout(&jars).contains("androidx.compose.runtime:runtime:1.7.0"), "{}", stdout(&jars));
    assert!(stderr(&jars).contains("1 library lint.jars"), "{}", stderr(&jars));

    // A comment says nothing new: the key stays.
    write_file(&dir.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n// changed\n");
    assert_eq!(stdout(&run(&["model", s(&dir), "--print-key"])).trim(), key_str);
    // Changing what a build file says invalidates the staleness key so --if-stale attempts to run Gradle.
    write_file(&dir.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\ndependencies { implementation(\"a:b:1\") }\n");
    let k2 = run(&["model", s(&dir), "--print-key"]);
    assert_ne!(stdout(&k2).trim(), key_str);
    let stale = run(&["model", s(&dir), "--if-stale"]);
    assert_eq!(code(&stale), 2, "stale model without gradlew should try Gradle and fail");
    assert!(stderr(&stale).contains("no Gradle wrapper"), "{}", stderr(&stale));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parity_shadow_mode_targets_baseline_and_json() {
    let dir = temp_dir("parity-shadow-mode");
    write_file(&dir.join("detekt.yml"), "style:\n  ForbiddenComment:\n    active: true\n");
    write_file(
        &dir.join("m1/src/main/kotlin/A.kt"),
        "fun a() {\n    // TODO: legacy baselined\n}\n",
    );
    write_file(
        &dir.join("m2/src/main/kotlin/B.kt"),
        "fun b() {\n    // TODO: only in greenlight\n}\n",
    );

    // Record baseline when m1/A.kt has only the legacy TODO (m2/B.kt not yet touched or excluded via only m1).
    let bl = dir.join("greenlight-baseline.txt");
    let mk_bl = run(&[
        "baseline",
        s(&dir),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--baseline",
        s(&bl),
        "--exclude",
        "m2/**",
    ]);
    assert_eq!(code(&mk_bl), 0, "stderr:\n{}", stderr(&mk_bl));

    // Now add a NEW TODO in m1/A.kt.
    write_file(
        &dir.join("m1/src/main/kotlin/A.kt"),
        "fun a() {\n    // TODO: legacy baselined\n    // TODO: newly added\n}\n",
    );

    // Report lists BOTH m1/A.kt TODOs, and does NOT list m2/B.kt (so whole-repo parity would differ on m2/B.kt).
    let report = dir.join("detekt.xml");
    write_file(
        &report,
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<checkstyle version=\"4.3\">\n  <file name=\"{}\">\n    <error line=\"2\" column=\"5\" severity=\"error\" message=\"Forbidden TODO todo marker in comment, please do the changes.\" source=\"detekt.ForbiddenComment\"/>\n    <error line=\"3\" column=\"5\" severity=\"error\" message=\"Forbidden TODO todo marker in comment, please do the changes.\" source=\"detekt.ForbiddenComment\"/>\n  </file>\n</checkstyle>\n",
            dir.join("m1/src/main/kotlin/A.kt").display()
        ),
    );

    // Whole-repo parity fails because m2/B.kt has 1 extra finding.
    let whole = run(&[
        "parity",
        s(&dir),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--detekt-report",
        s(&report),
    ]);
    assert_eq!(code(&whole), 1, "stdout:\n{}", stdout(&whole));

    // Targeted parity via --files-from focuses only on m1/A.kt and passes (2 matched, 0 missed, 0 extra).
    let files_list = dir.join("changed.txt");
    write_file(&files_list, &format!("{}\n", dir.join("m1/src/main/kotlin/A.kt").display()));
    let targeted = run(&[
        "parity",
        s(&dir),
        "--files-from",
        s(&files_list),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--detekt-report",
        s(&report),
    ]);
    assert_eq!(code(&targeted), 0, "stdout:\n{}\nstderr:\n{}", stdout(&targeted), stderr(&targeted));
    assert!(stdout(&targeted).contains("2 matched, 0 missed, 0 extra"), "{}", stdout(&targeted));

    // Adding --baseline + --json drops the baselined line from BOTH sides, comparing only the 1 new finding!
    let shadow = run(&[
        "parity",
        s(&dir),
        "--files-from",
        s(&files_list),
        "--baseline",
        s(&bl),
        "--json",
        "--examples",
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--detekt-report",
        s(&report),
    ]);
    assert_eq!(code(&shadow), 0, "stdout:\n{}\nstderr:\n{}", stdout(&shadow), stderr(&shadow));
    let js = stdout(&shadow);
    assert!(js.contains("\"matched\": 1, \"missed\": 0, \"extra\": 0"), "{js}");
    assert!(js.contains("\"rule\":\"ForbiddenComment\""), "{js}");
    assert!(js.contains("\"status\":\"exact\""), "{js}");
    assert!(js.contains("\"missed_examples\":[]"), "{js}");

    // `parity --help` documents the new shadow-mode options.
    let help = run(&["parity", "--help"]);
    assert_eq!(code(&help), 0);
    for flag in ["--baseline", "--json", "--changed-since", "--staged", "--files-from"] {
        assert!(stdout(&help).contains(flag), "parity --help missing {flag}:\n{}", stdout(&help));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn baseline_prune_and_incremental_update() {
    let dir = temp_dir("baseline-incremental");
    write_file(&dir.join("detekt.yml"), "style:\n  ForbiddenComment:\n    active: true\n");
    write_file(
        &dir.join("m1/A.kt"),
        "fun a() {\n    // TODO: stay\n    // TODO: will be fixed\n}\n",
    );
    write_file(
        &dir.join("m2/B.kt"),
        "fun b() {\n    // TODO: untouched module\n}\n",
    );
    let bl = dir.join("greenlight-baseline.txt");

    // 1. Write initial whole-project baseline (3 findings).
    let init = run(&[
        "baseline",
        s(&dir),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--baseline",
        s(&bl),
    ]);
    assert_eq!(code(&init), 0, "stderr:\n{}", stderr(&init));
    assert!(stderr(&init).contains("wrote 3 findings"), "{}", stderr(&init));

    // 2. Fix one TODO in m1/A.kt AND introduce a brand-new TODO in m1/A.kt, plus a new TODO in m2/B.kt.
    write_file(
        &dir.join("m1/A.kt"),
        "fun a() {\n    // TODO: stay\n    // TODO: brand new in m1\n}\n",
    );
    write_file(
        &dir.join("m2/B.kt"),
        "fun b() {\n    // TODO: untouched module\n    // TODO: brand new in m2\n}\n",
    );

    // 3. `baseline --prune` drops ONLY the fixed TODO (1 stale removed, 2 remaining) and does NOT baseline either new TODO!
    let pruned = run(&[
        "baseline",
        s(&dir),
        "--prune",
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--baseline",
        s(&bl),
    ]);
    assert_eq!(code(&pruned), 0, "stderr:\n{}", stderr(&pruned));
    assert!(stderr(&pruned).contains("pruned 1 stale baseline entries (2 remaining)"), "{}", stderr(&pruned));

    // `check --strict` must report 2 new findings and 0 stale baseline entries.
    let chk1 = run(&[
        "check",
        s(&dir),
        "--strict",
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--baseline",
        s(&bl),
    ]);
    assert_eq!(code(&chk1), 1, "stdout:\n{}\nstderr:\n{}", stdout(&chk1), stderr(&chk1));
    assert!(stderr(&chk1).contains("2 new findings"), "{}", stderr(&chk1));
    assert!(!stderr(&chk1).contains("no longer found"), "{}", stderr(&chk1));

    // 4. `baseline --update` targeting ONLY `m1`: refreshes `m1/A.kt` (baselining its new TODO) while leaving `m2/B.kt` untouched!
    let updated = run(&[
        "baseline",
        "--update",
        "--root",
        s(&dir),
        s(&dir.join("m1")),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--baseline",
        s(&bl),
    ]);
    assert_eq!(code(&updated), 0, "stderr:\n{}", stderr(&updated));
    assert!(stderr(&updated).contains("updated 2 findings in targeted files (3 total)"), "{}", stderr(&updated));

    // `check` now reports ONLY the 1 new finding in `m2/B.kt`; `m1/A.kt` is clean!
    let chk2 = run(&[
        "check",
        s(&dir),
        "--detekt-config",
        s(&dir.join("detekt.yml")),
        "--no-default-config",
        "--baseline",
        s(&bl),
    ]);
    assert_eq!(code(&chk2), 1, "stdout:\n{}\nstderr:\n{}", stdout(&chk2), stderr(&chk2));
    assert!(stderr(&chk2).contains("1 new finding"), "{}", stderr(&chk2));
    assert!(stdout(&chk2).contains("m2/B.kt") && !stdout(&chk2).contains("m1/A.kt"), "{}", stdout(&chk2));

    // 5. Usage errors and help text.
    let both = run(&["baseline", s(&dir), "--prune", "--update", "--baseline", s(&bl)]);
    assert_eq!(code(&both), 2);
    let missing_bl = run(&["baseline", s(&dir), "--prune", "--baseline", s(&dir.join("does-not-exist.txt"))]);
    assert_eq!(code(&missing_bl), 2);
    let help = run(&["baseline", "--help"]);
    assert_eq!(code(&help), 0);
    assert!(stdout(&help).contains("--prune") && stdout(&help).contains("--update"), "{}", stdout(&help));

    let _ = std::fs::remove_dir_all(&dir);
}


/// A Gradle project with one module whose layout holds a hard-coded string (`HardcodedText`, a
/// warning by default) and whose `lint { }` block is `lint_block`.
fn lint_project(tag: &str, lint_block: &str) -> PathBuf {
    let dir = temp_dir(tag);
    write_file(&dir.join("settings.gradle.kts"), "include(\":app\")\n");
    write_file(&dir.join("app/build.gradle.kts"), &format!("plugins {{ id(\"com.android.application\") }}\nandroid {{\n    lint {{\n{lint_block}\n    }}\n}}\n"));
    write_file(
        &dir.join("app/src/main/res/layout/a.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"wrap_content\"\n    android:layout_height=\"wrap_content\"\n    android:text=\"Hello\" />\n",
    );
    dir
}

#[test]
fn only_keeps_the_severities_lint_options_give() {
    let dir = lint_project("only-sev", "        warningsAsErrors = true");
    let full = run(&["check", s(&dir), "--format", "json"]);
    let only = run(&["check", s(&dir), "--only", "HardcodedText", "--format", "json"]);
    for o in [&full, &only] {
        assert_eq!(code(o), 1, "{}", stderr(o));
        assert!(stdout(o).contains("\"rule\":\"HardcodedText\",\"origin\":\"lint\",\"file\":\"app/src/main/res/layout/a.xml\",\"line\":5,\"col\":5,\"severity\":\"error\""), "{}", stdout(o));
    }
    // An issue the build turns off still runs when --only names it, at the severity it would have.
    let dir = lint_project("only-forced", "        warningsAsErrors = true\n        disable += \"HardcodedText\"");
    let full = run(&["check", s(&dir), "--format", "json"]);
    assert!(!stdout(&full).contains("HardcodedText"), "{}", stdout(&full));
    let only = run(&["check", s(&dir), "--only", "HardcodedText", "--format", "json"]);
    assert_eq!(code(&only), 1, "{}", stderr(&only));
    assert!(stdout(&only).contains("\"rule\":\"HardcodedText\"") && stdout(&only).contains("\"severity\":\"error\""), "{}", stdout(&only));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn errors_lint_does_not_abort_on_are_reported_as_warnings() {
    let dir = lint_project("no-abort", "        warningsAsErrors = true\n        abortOnError = false");
    for only in [&[][..], &["--only", "HardcodedText"][..]] {
        let json = run(&[&["check", s(&dir), "--format", "json"][..], only].concat());
        assert_eq!(code(&json), 0, "{}", stderr(&json));
        assert!(stdout(&json).contains("\"rule\":\"HardcodedText\""), "{}", stdout(&json));
        assert!(!stdout(&json).contains("\"severity\":\"error\""), "{}", stdout(&json));
        assert!(stderr(&json).contains("(0 errors)"), "{}", stderr(&json));
        let sarif = run(&[&["check", s(&dir), "--format", "sarif"][..], only].concat());
        assert_eq!(code(&sarif), 0, "{}", stderr(&sarif));
        assert!(stdout(&sarif).contains("\"level\":\"warning\"") && !stdout(&sarif).contains("\"level\":\"error\""), "{}", stdout(&sarif));
    }
    // With lint aborting (the default), the same finding is an error and fails the run.
    let dir = lint_project("abort", "        warningsAsErrors = true");
    let sarif = run(&["check", s(&dir), "--only", "HardcodedText", "--format", "sarif"]);
    assert_eq!(code(&sarif), 1);
    assert!(stdout(&sarif).contains("\"level\":\"error\""), "{}", stdout(&sarif));
    assert!(stderr(&sarif).contains("(1 error)"), "{}", stderr(&sarif));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parse_check_parses_a_script_as_a_script() {
    let dir = temp_dir("parse-check-kts");
    let script = "plugins {\n    id(\"x\")\n}\n\nval v = 1\nprintln(v)\n";
    std::fs::write(dir.join("build.gradle.kts"), script).unwrap();
    std::fs::write(dir.join("A.kt"), "package p\n\nfun f() = 1\n").unwrap();
    let o = run(&["parse-check", s(&dir)]);
    assert_eq!(code(&o), 0, "{}", stdout(&o));
    assert!(stdout(&o).contains("0 files with errors"), "{}", stdout(&o));
    // The same statements in a `.kt` file are not Kotlin.
    std::fs::write(dir.join("B.kt"), script).unwrap();
    let o = run(&["parse-check", s(&dir)]);
    assert_eq!(code(&o), 1, "{}", stdout(&o));
    assert!(stdout(&o).contains("B.kt:1:1"), "{}", stdout(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #186, through the command line with a model and no `--classpath` (the run's classpath is the
/// model's): `check` reports what `lintDebug` reports (AGP 9.3.2,
/// measured on these projects) or `rules --lint-handoff` keeps the id with lint, and `check`
/// reports nothing lint does not.
///
/// 1. `exclude` leaves out the file declaring the view a layout names: lint reports nothing;
///    `check` neither, and the ids stay with lint (with the file read, the control, they go).
/// 2. An undecided module (`:b`, AIDL on) names a nested class of a library only `:app` has: lint
///    on `:b` reports `MissingClass` alone; `check` reports neither `Instantiatable` nor
///    `InnerclassSeparator` (the module's own classpath lacks the class), and the ids stay with
///    lint. With `:b` decided and the library its own, both are reported, as lint does.
/// 3. A view declared only in `src/release`, named from `main`: `lintDebug` reports it missing,
///    and so does `check`; the one in `src/debug` it finds.
#[test]
fn missing_class_with_a_model_only_is_reported_or_left_with_lint() {
    use greenlight::model::{Artifact, Module, SourceDir};
    use jar_support::{class_file, jar};
    let libs = temp_dir("mc-model-only-libs");
    let boot = libs.join("android.jar");
    std::fs::write(&boot, jar(&[("java/lang/Object.class", class_file("java/lang/Object", None, &[])), ("android/view/View.class", class_file("android/view/View", Some("java/lang/Object"), &[]))])).unwrap();
    let appcompat = libs.join("appcompat.jar");
    let menu = ("androidx/appcompat/widget/ActionMenuView$LayoutParams", "androidx/appcompat/widget/ActionMenuView", "LayoutParams");
    std::fs::write(
        &appcompat,
        jar(&[
            ("androidx/appcompat/widget/ActionMenuView.class", class_file(menu.1, Some("android/view/View"), &[menu])),
            ("androidx/appcompat/widget/ActionMenuView$LayoutParams.class", class_file(menu.0, Some("androidx/appcompat/Root"), &[menu])),
            ("androidx/appcompat/Root.class", class_file("androidx/appcompat/Root", None, &[])),
        ]),
    )
    .unwrap();
    let ids = "MissingClass,Instantiatable,InnerclassSeparator";
    const VIEW: &str = "import android.content.Context\nimport android.util.AttributeSet\nimport android.view.View\n\nclass NAME(context: Context, attrs: AttributeSet?) : View(context, attrs)\n";
    let view = |pkg: &str, name: &str| format!("package {pkg}\n\n{}", VIEW.replace("NAME", name));
    let layout = |inner: &str| format!("<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\">\n{inner}</LinearLayout>\n");
    let sd = |set: &str, kind: &str, path: &str| SourceDir { set: set.into(), kind: kind.into(), path: path.into() };
    // An Android module of the model: debug and release, `with` AppCompat, `codegen` as given.
    let module = |path: &str, with: bool, codegen: &[&str]| {
        let dir = path.trim_start_matches(':');
        let ids = if with { vec![0] } else { Vec::new() };
        Module {
            path: path.into(),
            dir: dir.into(),
            kind: Some(if path == ":app" { "app" } else { "lib" }.into()),
            min_sdk: Some(25),
            boot: vec![boot.clone()],
            classpaths: vec![("debugCompileClasspath".into(), ids.clone()), ("releaseCompileClasspath".into(), ids)],
            classpath_projects: vec![("debugCompileClasspath".into(), Vec::new()), ("releaseCompileClasspath".into(), Vec::new())],
            namespace: Some(format!("com.example.{dir}")),
            codegen: Some(codegen.iter().map(|s| s.to_string()).collect()),
            source_dirs: ["main", "debug", "release"]
                .iter()
                .flat_map(|set| [sd(set, "java", &format!("{dir}/src/{set}/java")), sd(set, "kotlin", &format!("{dir}/src/{set}/kotlin"))])
                .chain([sd("main", "res", &format!("{dir}/src/main/res")), sd("main", "manifest", &format!("{dir}/src/main/AndroidManifest.xml"))])
                .collect(),
            ..Module::default()
        }
    };
    let project = |tag: &str, files: &[(&str, String)], modules: Vec<Module>| -> PathBuf {
        let dir = temp_dir(tag);
        let names: Vec<String> = modules.iter().map(|m| format!("\"{}\"", m.path)).collect();
        write_file(&dir.join("settings.gradle.kts"), &format!("include({})\n", names.join(", ")));
        for m in &modules {
            write_file(&dir.join(&m.dir).join("build.gradle.kts"), "plugins { id(\"com.android.library\") }\n");
            write_file(&dir.join(&m.dir).join("src/main/AndroidManifest.xml"), "<manifest />\n");
        }
        for (rel, text) in files {
            write_file(&dir.join(rel), text);
        }
        let dir = greenlight::paths::canonical(&dir).unwrap();
        let model = Model { key: key::staleness_key(&dir), artifacts: vec![Artifact { coordinates: "androidx.appcompat:appcompat:1.7.1".into(), path: appcompat.clone() }], modules, ..Model::default() };
        write_file(&dir.join(MODEL_FILE), &model.write());
        dir
    };
    let check = |dir: &Path| run(&["check", s(dir), "--only", ids, "--no-baseline", "--format", "text"]);
    let handed = |dir: &Path| {
        let o = run(&["rules", "--lint-handoff", "--include-typed", s(dir), "--format", "ids", "--only", ids]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        let out = stdout(&o);
        let handed: Vec<&str> = ["MissingClass", "Instantiatable", "InnerclassSeparator"].into_iter().filter(|id| out.lines().any(|l| l == *id)).collect();
        assert!(handed.is_empty() || handed.len() == 3, "{out}");
        (!handed.is_empty(), stderr(&o))
    };

    // 1. `exclude`.
    let files = vec![
        ("app/src/main/java/com/example/app/excluded/ExcludedView.kt", view("com.example.app.excluded", "ExcludedView")),
        ("app/src/main/res/layout/main.xml", layout("    <com.example.app.excluded.ExcludedView\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n")),
    ];
    let dir = project("mc-model-only-exclude", &files, vec![module(":app", false, &[])]);
    let o = check(&dir);
    assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
    assert!(handed(&dir).0, "the control: every file read, the ids handed off");
    write_file(&dir.join("greenlight.toml"), "exclude = [\"**/excluded/**\"]\n");
    let o = check(&dir);
    assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
    let (handed_off, err) = handed(&dir);
    assert!(!handed_off, "{err}");
    assert!(err.contains("MissingClass, Instantiatable, InnerclassSeparator stay with lint") && err.contains("exclude = [\"**/excluded/**\"]"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);

    // 2. A nested library class in an undecided module, the library another module's.
    let nested = layout("    <view class=\"androidx.appcompat.widget.ActionMenuView.LayoutParams\"\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n");
    let files = vec![("b/src/main/res/layout/b.xml", nested.clone()), ("b/src/main/java/com/example/b/B.kt", "package com.example.b\n\nclass B\n".to_string())];
    let dir = project("mc-model-only-nested", &files, vec![module(":app", true, &[]), module(":b", false, &["aidl"])]);
    let o = check(&dir);
    assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
    let (handed_off, err) = handed(&dir);
    assert!(!handed_off && err.contains("aidl puts classes greenlight does not read on the class lookup of :b"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
    let dir = project("mc-model-only-nested-decided", &files, vec![module(":app", true, &[]), module(":b", true, &[])]);
    let o = check(&dir);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("b/src/main/res/layout/b.xml:4:18: error: `LayoutParams` must extend android.view.View [Instantiatable]"), "{out}");
    assert!(out.contains("b/src/main/res/layout/b.xml:4:18: warning: Use '$' instead of '.' for inner classes; replace \"androidx.appcompat.widget.ActionMenuView.LayoutParams\" with \"androidx.appcompat.widget.ActionMenuView$LayoutParams\" [InnerclassSeparator]"), "{out}");
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(handed(&dir).0);
    let _ = std::fs::remove_dir_all(&dir);

    // 3. A view only `src/release` declares.
    let files = vec![
        ("app/src/release/java/com/example/app/ReleaseView.kt", view("com.example.app", "ReleaseView")),
        ("app/src/debug/java/com/example/app/DebugView.kt", view("com.example.app", "DebugView")),
        ("app/src/main/res/layout/main.xml", layout("    <com.example.app.ReleaseView\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n    <com.example.app.DebugView\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n")),
    ];
    let dir = project("mc-model-only-variant", &files, vec![module(":app", false, &[])]);
    let o = check(&dir);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert_eq!(stdout(&o).trim_end(), "app/src/main/res/layout/main.xml:4:5: error: Class referenced in the layout file, `com.example.app.ReleaseView`, was not found in the project or the libraries [MissingClass]");
    assert!(handed(&dir).0);
    let _ = std::fs::remove_dir_all(&dir);

    // 4. Views in package directories greenlight's walk skips (`build`, a hidden one): lintDebug
    // finds both.
    let files = vec![
        ("app/src/main/java/com/example/app/App.kt", "package com.example.app\n\nclass App\n".to_string()),
        ("app/src/main/java/com/example/app/build/BuildView.kt", view("com.example.app.build", "BuildView")),
        ("app/src/main/java/com/example/app/.hidden/HiddenView.kt", view("com.example.app", "HiddenView")),
        ("app/src/main/res/layout/main.xml", layout("    <com.example.app.build.BuildView\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n    <com.example.app.HiddenView\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n")),
    ];
    let dir = project("mc-model-only-skipped-dirs", &files, vec![module(":app", false, &[])]);
    let o = check(&dir);
    assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
    let (handed_off, err) = handed(&dir);
    assert!(!handed_off && err.contains("a directory greenlight does not read"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);

    // 5. An undecided module (AIDL) whose release variant alone has AppCompat and `Outer`:
    // lintDebug reports both missing, and checks neither.
    let files = vec![
        ("app/src/main/java/com/example/app/App.kt", "package com.example.app\n\nclass App\n".to_string()),
        ("app/src/release/java/com/example/app/Outer.kt", format!("package com.example.app\n\n{}", VIEW.replace("class NAME", "class Outer {\n    class InnerView").replace(")\n", ")\n}\n"))),
        ("app/src/main/res/layout/main.xml", layout("    <view class=\"androidx.appcompat.widget.ActionMenuView.LayoutParams\"\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n    <view class=\"com.example.app.Outer.InnerView\"\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n")),
    ];
    let mut app = module(":app", false, &["aidl"]);
    app.classpaths[1].1 = vec![0];
    let dir = project("mc-model-only-release-only", &files, vec![app]);
    let o = check(&dir);
    assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
    let (handed_off, err) = handed(&dir);
    assert!(!handed_off && err.contains("aidl puts classes"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);

    // 6. A layout in `src/release`, which lintDebug does not check.
    let files = vec![
        ("app/src/main/java/com/example/app/App.kt", "package com.example.app\n\nclass App\n".to_string()),
        ("app/src/release/res/layout/rel.xml", "<com.example.app.RelGone xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\" />\n".to_string()),
    ];
    let mut app = module(":app", false, &[]);
    app.source_dirs.push(sd("release", "res", "app/src/release/res"));
    let dir = project("mc-model-only-release-xml", &files, vec![app]);
    let o = check(&dir);
    assert_eq!((code(&o), stdout(&o)), (0, String::new()), "{}", stderr(&o));
    let (handed_off, err) = handed(&dir);
    assert!(!handed_off && err.contains(":app has XML in app/src/release/res that the debug lint run does not check"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&libs);
}

#[test]
fn agent_format_and_rule_maturity_tiers() {
    let dir = temp_dir("agent-format-maturity");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/A.kt"), "package p\n\nfun BadName() {}\nfun g() {\n    val x = 1;\n}\n").unwrap();
    let o = run(&["check", "--no-types", "--ktlint", "--only", "EmptyFunctionBlock,standard:no-semi,standard:function-naming", "--format", "agent", dir.to_str().unwrap()]);
    let out = stdout(&o);
    assert!(out.contains("src/A.kt"), "missing file header: {out}");
    assert!(out.contains("L3:"), "missing line prefix: {out}");
    assert!(out.contains("EmptyFunctionBlock"), "missing rule id: {out}");
    // Fixable ktlint rule gets `autofix:ktlint`, report-only `function-naming` must NOT.
    assert!(out.contains("standard:no-semi autofix:ktlint"), "fixable ktlint rule should be tagged: {out}");
    assert!(out.contains("standard:function-naming]"), "report-only ktlint rule must not advertise autofix: {out}");
    assert!(out.contains("> fun BadName() {}"), "missing trimmed source snippet: {out}");
    assert!(out.contains("autofix:ktlint"), "missing autofix tag: {out}");
    assert!(out.contains("SUMMARY: 3 findings (3 errors, 0 warnings, 1 autofixable)"), "missing summary line: {out}");
    let _ = std::fs::remove_dir_all(&dir);

    let stable = run(&["rules", "--maturity", "stable", "--json"]);
    assert_eq!(code(&stable), 0, "{}", stderr(&stable));
    let s_out = stdout(&stable);
    assert!(s_out.contains("\"maturity\":\"stable\""));
    assert!(!s_out.contains("\"maturity\":\"beta\""));

    let beta = run(&["rules", "--maturity", "beta", "--json"]);
    assert_eq!(code(&beta), 0, "{}", stderr(&beta));
    let b_out = stdout(&beta);
    assert!(b_out.contains("\"maturity\":\"beta\""));
    assert!(!b_out.contains("\"maturity\":\"stable\""));

    let bad = run(&["rules", "--maturity", "unknown"]);
    assert_eq!(code(&bad), 2);

    let exp = run(&["explain", "MagicNumber"]);
    assert_eq!(code(&exp), 0, "{}", stderr(&exp));
    assert!(stdout(&exp).contains("maturity:          stable"), "{}", stdout(&exp));
}
