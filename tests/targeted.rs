//! Targeted runs, as the `greenlight` binary runs them: `check FILE…`, `--files-from`,
//! `--changed-since` / `--staged` in a git repository, `fix` on the same, and the baseline's
//! judging of the files a targeted run does not report on.
//!
//! The acceptance bar: a targeted run reports exactly the full run's findings in the targeted
//! files, whether it analyses the whole project or (no rule on looking across files) only them.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[path = "support/pool.rs"]
mod pool;

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

fn cmd(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args).current_dir(dir).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "");
    c
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    cmd(dir, args).output().expect("run greenlight")
}

fn run_stdin(dir: &Path, args: &[&str], input: &str) -> Output {
    let mut child = cmd(dir, args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("run greenlight");
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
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
    let dir = std::env::temp_dir().join(format!("greenlight-targeted-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    greenlight::paths::canonical(&dir).unwrap()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The findings of a `--format json` report, one line each, and the file of each.
fn findings(json: &str) -> Vec<(String, String)> {
    json.lines()
        .filter(|l| l.starts_with("{\"rule\":"))
        .map(|l| {
            let at = l.find("\"file\":\"").expect("file") + 8;
            let end = at + l[at..].find("\",\"line\"").expect("line");
            (l[at..end].to_string(), l.trim_end_matches(',').to_string())
        })
        .collect()
}

fn files_reported(o: &Output) -> Vec<String> {
    let mut v: Vec<String> = findings(&stdout(o)).into_iter().map(|(f, _)| f).collect();
    v.dedup();
    v
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every file of a fixture a rule could report on, relative to it, sorted.
fn fixture_files(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !name.starts_with('.') && name != "build" {
                    walk(&p, root, out);
                }
            } else if !name.starts_with("expected") && !matches!(name.as_str(), "missed.txt" | "runs.txt" | "make-expected.sh") {
                out.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn under(file: &str, target: &str) -> bool {
    file == target || (file.starts_with(target) && file.as_bytes().get(target.len()) == Some(&b'/'))
}

/// Run a fixture whole and targeted (by paths and by `--files-from -`), and check the targeted
/// runs report exactly the full run's findings in the targeted files. Returns how many findings
/// the targeted runs reported, and whether the run checked only the targeted files.
fn compare(fixture: &Path, flags: &[&str]) -> (usize, bool) {
    let mut full_args = vec!["check", fixture.to_str().unwrap(), "--no-baseline", "--format", "json", "--quiet"];
    full_args.extend(flags);
    let full = run_in(fixture, &full_args);
    assert!(code(&full) < 2, "{}: {flags:?}: {}", fixture.display(), stderr(&full));
    let full = findings(&stdout(&full));
    let files = fixture_files(fixture);
    // Every other file, and the first with a finding; then, the first directory.
    let mut picks: Vec<String> = files.iter().step_by(2).cloned().collect();
    if let Some((f, _)) = full.first() {
        picks.push(f.clone());
    }
    picks.sort();
    picks.dedup();
    let mut sets = vec![picks];
    if let Some(dir) = files.iter().find_map(|f| f.split_once('/').map(|(d, _)| d.to_string())) {
        sets.push(vec![dir]);
    }
    let (mut reported, mut narrowed) = (0, false);
    for targets in &sets {
        let want: Vec<&String> = full.iter().filter(|(f, _)| targets.iter().any(|t| under(f, t))).map(|(_, l)| l).collect();
        let mut args = vec!["check", "--root", ".", "--no-baseline", "--format", "json", "--stats"];
        args.extend(flags);
        let mut by_paths = args.clone();
        by_paths.extend(targets.iter().map(String::as_str));
        let o = run_in(fixture, &by_paths);
        assert!(code(&o) < 2, "{}: {flags:?} {targets:?}: {}", fixture.display(), stderr(&o));
        let got: Vec<String> = findings(&stdout(&o)).into_iter().map(|(_, l)| l).collect();
        assert_eq!(got.iter().collect::<Vec<_>>(), want, "{}: {flags:?}: targeted {targets:?} differs from the full run's findings in them", fixture.display());
        narrowed |= stderr(&o).contains("checked, and only they");
        reported += got.len();
        // The same files, listed on standard input (directories are not files: only the files).
        let listed: Vec<&String> = targets.iter().filter(|t| fixture.join(t).is_file()).collect();
        if listed.len() == targets.len() {
            let mut from = args.clone();
            from.extend(["--files-from", "-"]);
            let input: String = listed.iter().map(|t| format!("{t}\n")).collect();
            let o = run_stdin(fixture, &from, &input);
            assert!(code(&o) < 2, "{}: {flags:?} --files-from: {}", fixture.display(), stderr(&o));
            let got: Vec<String> = findings(&stdout(&o)).into_iter().map(|(_, l)| l).collect();
            assert_eq!(got.iter().collect::<Vec<_>>(), want, "{}: {flags:?}: --files-from {targets:?}", fixture.display());
        }
    }
    (reported, narrowed)
}

/// A package may be called `build`; a module's `build/` is output, and nothing in it is read. A file
/// of it named on the command line gets a note, one a list names does not.
#[test]
fn a_package_named_build_is_checked_and_build_output_is_not() {
    let root = temp_dir("build-package");
    let (package, output) = ("app/src/main/kotlin/com/example/build/Wallet.kt", "app/build/generated/Gen.kt");
    let source = "package com.example.build\n\nclass bad_name(val a :Int)\n";
    write(&root.join("settings.gradle.kts"), "include(\":app\")\n");
    write(&root.join("app/build.gradle.kts"), "plugins { kotlin(\"jvm\") }\n");
    write(&root.join(package), source);
    write(&root.join(output), source);
    let check = |dir: &str, args: &[&str]| {
        let mut all = vec!["check", "--no-baseline", "--format", "json", "--only", "ClassNaming"];
        all.extend(args);
        run_in(&root.join(dir), &all)
    };
    // The whole project, the file by name, and a run whose root is inside `src`.
    for (dir, args, file) in [("", vec!["."], package), ("", vec![package], package), ("", vec!["app/src/main/kotlin"], "com/example/build/Wallet.kt"), ("app/src/main", vec!["."], "kotlin/com/example/build/Wallet.kt")] {
        let o = check(dir, &args);
        assert_eq!((code(&o), files_reported(&o)), (1, vec![file.to_string()]), "{dir:?} {args:?}: {}", stderr(&o));
        assert!(!stderr(&o).contains("not checked"), "{}", stderr(&o));
    }
    // One note for each directory, and none for a hidden one: a hook passes what was committed.
    let (other, hidden) = ("app/build/generated/Other.kt", ".idea/Idea.kt");
    write(&root.join(other), source);
    write(&root.join(hidden), source);
    let note = format!("greenlight: note: {output} (and 1 more) not checked: greenlight takes app/build for dependencies or build output and reads nothing in it");
    let named = check("", &[output, other, hidden, package]);
    assert_eq!((code(&named), files_reported(&named)), (1, vec![package.to_string()]));
    assert_eq!(stderr(&named).lines().filter(|l| l.contains("not checked")).collect::<Vec<_>>(), [note]);
    assert!(!stderr(&check("", &[output, "--quiet"])).contains("not checked"));
    write(&root.join("list.txt"), &format!("{output}\n"));
    let listed = check("", &["--files-from", "list.txt"]);
    assert_eq!((code(&listed), files_reported(&listed)), (0, vec![]));
    assert!(!stderr(&listed).contains("not checked"), "{}", stderr(&listed));
    // `fix` formats what `check` reads, and does not reach the output through a link either.
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("app/build/generated"), root.join("app/src/main/kotlin/build")).unwrap();
    assert_eq!(code(&run_in(&root, &["fix", "."])), 0);
    let text = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap();
    assert!(text(package).contains("a: Int"), "{}", text(package));
    assert_eq!(text(output), source);
    let _ = std::fs::remove_dir_all(&root);
}

/// Without a model greenlight does not know that `lib` keeps its sources right below `src`, so it
/// takes the `build` there for output. It must not then call the class in it missing because the
/// package has a file in `app` that it does read.
#[test]
fn a_class_in_a_build_directory_taken_for_output_is_not_missing() {
    let root = temp_dir("build-package-elsewhere");
    let layout = "<com.x.build.BuildView xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\" />\n";
    write(&root.join("settings.gradle.kts"), "include(\":app\", \":lib\")\n");
    write(&root.join("app/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
    write(&root.join("app/src/main/java/com/x/build/BuildInfo.kt"), "package com.x.build\n\nclass BuildInfo\n");
    write(&root.join("app/src/main/res/layout/main.xml"), layout);
    write(&root.join("lib/build.gradle.kts"), "plugins { id(\"com.android.library\") }\nandroid { sourceSets[\"main\"].java.srcDirs(\"src\") }\n");
    let view = root.join("lib/src/com/x/build/BuildView.java");
    write(&view, "package com.x.build;\n\npublic class BuildView extends android.view.View {}\n");
    let missing = || files_reported(&run_in(&root, &["check", ".", "--no-baseline", "--format", "json", "--only", "MissingClass"]));
    assert_eq!(missing(), Vec::<String>::new());
    std::fs::remove_file(view).unwrap();
    assert_eq!(missing(), ["app/src/main/res/layout/main.xml"]);
    let _ = std::fs::remove_dir_all(&root);
}

/// The fixtures compared: typed rules, lint's Gradle and resource checks (project checks among
/// them), lint's typed checks, detekt sets, modules with baselines, ktlint.
fn fixtures() -> Vec<PathBuf> {
    let base = manifest_dir().join("tests/fixtures");
    let mut v = Vec::new();
    for dir in ["types", "lint-types", "lint/gradle_options", "lint/gradle", "ktlint"] {
        let mut subs: Vec<PathBuf> = std::fs::read_dir(base.join(dir)).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        subs.sort();
        // A spread of each kind, not all of them.
        let step = (subs.len() / 6).max(1);
        v.extend(subs.into_iter().step_by(step).take(6));
    }
    for one in ["lint/font", "lint/all_caps", "lint/comment", "detekt-sets/two-sets", "detekt-sets/types-two-runs", "baseline-import", "custom/element-x"] {
        v.push(base.join(one));
    }
    v
}

/// A Gradle build of an Android module and a JVM one (lint's findings in the latter dropped),
/// with lint's and detekt's findings in both.
fn two_modules() -> PathBuf {
    let root = temp_dir("two-modules");
    write(&root.join("settings.gradle.kts"), "include(\":app\", \":jvm\")\n");
    write(&root.join("build.gradle.kts"), "");
    write(&root.join("app/build.gradle.kts"), "plugins {\n    id(\"com.android.application\")\n}\n");
    write(&root.join("jvm/build.gradle.kts"), "plugins {\n    kotlin(\"jvm\")\n}\n");
    let src = "package p\n\nimport android.util.Log\n\nclass A {\n    fun ab() {\n        Log.d(\"T\", \"x\" + ab())\n        val p = \"/sdcard/x\"\n    }\n}\n";
    for m in ["app", "jvm"] {
        write(&root.join(m).join("src/main/kotlin/p/A.kt"), src);
        write(&root.join(m).join("src/main/kotlin/p/B.kt"), &src.replace("class A", "class B"));
        write(&root.join(m).join("src/main/res/layout/main.xml"), "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <TextView android:text=\"Hello\" />\n</LinearLayout>\n");
    }
    write(&root.join("app/src/main/AndroidManifest.xml"), "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"p\" />\n");
    root
}

#[test]
fn targeted_runs_report_exactly_the_full_runs_findings_in_those_files() {
    let no_lint = temp_dir("no-lint").join("greenlight.toml");
    write(&no_lint, "[lint]\nenabled = false\n");
    let no_lint = no_lint.to_str().unwrap().to_string();
    let variants: Vec<(&str, Vec<&str>)> = vec![
        // Typed rules and lint's project checks on: the whole project is analysed.
        ("everything", vec!["--all-rules", "--ktlint"]),
        ("no types", vec!["--all-rules", "--ktlint", "--no-types"]),
        // Typed rules on, lint off: the whole project analysed (of the other files, only their
        // declarations and project facts worked out), the targeted files' findings reported.
        ("typed, no lint", vec!["--all-rules", "--ktlint", "--config", &no_lint]),
        // detekt's and ktlint's per-file rules only: the targeted files alone are checked. With
        // --all-rules too: --no-types turns off every rule with a second pass once configured
        // (ForbiddenMethodCall with its default list among them).
        ("per-file", vec!["--ktlint", "--no-types", "--config", &no_lint]),
        ("all per-file", vec!["--all-rules", "--ktlint", "--no-types", "--config", &no_lint]),
        // lint's per-file checks, in Gradle builds of several modules: likewise.
        ("lint per-file", vec!["--no-types", "--only", "HardcodedText,IgnoreWithoutReason,LogConditional,SdCardPath"]),
    ];
    let mut all = fixtures();
    all.push(two_modules());
    let compared = pool::each(&all, |_, fixture| {
        let of_variant = |(name, flags): &(&str, Vec<&str>)| {
            let (n, narrowed) = compare(fixture, flags);
            match *name {
                "everything" => assert!(!narrowed, "{}: typed rules on, yet only the targeted files were checked", fixture.display()),
                "typed, no lint" => assert!(!narrowed, "{}: typed rules on, yet only the targeted files were checked", fixture.display()),
                "per-file" | "all per-file" | "lint per-file" => assert!(narrowed, "{}: {name}: no rule looks across files, yet the whole project was analysed", fixture.display()),
                _ => {}
            }
            n
        };
        variants.iter().map(of_variant).collect::<Vec<usize>>()
    });
    let total: Vec<usize> = (0..variants.len()).map(|i| compared.iter().map(|n| n[i]).sum()).collect();
    for (i, (name, _)) in variants.iter().enumerate() {
        eprintln!("{name}: {} findings of targeted runs compared, over {} projects", total[i], all.len());
        assert!(total[i] > 20, "{name}: the targeted runs reported only {} findings: the comparison proves little", total[i]);
    }
}

#[test]
fn paths_find_the_root_and_single_directory_is_the_root() {
    let repo = temp_dir("root");
    write(&repo.join("settings.gradle.kts"), "");
    write(&repo.join("app/src/main/kotlin/A.kt"), "fun ab() {}\n");
    write(&repo.join("app/src/main/kotlin/B.kt"), "fun cd() {}\n");
    write(&repo.join("lib/C.kt"), "fun ef() {}\n");
    let only = ["--only", "FunctionNameMinLength", "--no-baseline", "--format", "json"];
    fn with<'a>(extra: &[&'a str], only: &[&'a str]) -> Vec<&'a str> {
        [extra, only].concat()
    }
    // From a subdirectory: the root is the directory with settings.gradle.kts above, and paths
    // are reported relative to it.
    let o = run_in(&repo.join("app/src"), &with(&["check", "main/kotlin/A.kt"], &only));
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert_eq!(files_reported(&o), ["app/src/main/kotlin/A.kt"]);
    // Several paths, a directory among them.
    let o = run_in(&repo, &with(&["check", "lib", "app/src/main/kotlin/B.kt"], &only));
    assert_eq!(files_reported(&o), ["app/src/main/kotlin/B.kt", "lib/C.kt"]);
    // One directory alone is the root: the whole of it, paths relative to it.
    let o = run_in(&repo, &with(&["check", "app"], &only));
    assert_eq!(files_reported(&o), ["src/main/kotlin/A.kt", "src/main/kotlin/B.kt"]);
    // With --root, one directory is a target.
    let o = run_in(&repo, &with(&["check", "--root", ".", "app"], &only));
    assert_eq!(files_reported(&o), ["app/src/main/kotlin/A.kt", "app/src/main/kotlin/B.kt"]);
    // No path: the current directory is the root, as ever.
    let o = run_in(&repo, &with(&["check"], &only));
    assert_eq!(files_reported(&o).len(), 3);
    // A path that does not exist, or one outside the root, is an error.
    let o = run_in(&repo, &with(&["check", "Nope.kt", "lib"], &only));
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("Nope.kt"), "{}", stderr(&o));
    let o = run_in(&repo, &with(&["check", "--root", "app", "lib/C.kt"], &only));
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("is not under the root"), "{}", stderr(&o));
    // --files-from: missing files skipped; none left is a clean run with an empty report.
    let o = run_stdin(&repo, &with(&["check", "--files-from", "-"], &only), "lib/C.kt\nGone.kt\n\n");
    assert_eq!(files_reported(&o), ["lib/C.kt"]);
    let list = repo.join("list.txt");
    write(&list, "Gone.kt\n");
    let o = run_in(&repo, &with(&["check", "--files-from", list.to_str().unwrap()], &only));
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(stdout(&o).trim(), "[\n]", "{}", stdout(&o));
    assert!(stderr(&o).contains("no files to check"), "{}", stderr(&o));
    // `baseline` takes the whole project only.
    let o = run_in(&repo, &["baseline", "lib/C.kt", "--baseline", "b.txt"]);
    assert_eq!(code(&o), 2);
}

/// A file whose answer needs supertypes worked out 30 classes deep, targeted with and without a
/// file that works out the outer 10 first: it reports what the full run reports in it. The
/// resolver's depth limits count from the outermost question, so which answers reach them depends
/// on what was worked out before; the second pass therefore runs on every file of a targeted run,
/// as in the full run.
#[test]
fn targeted_runs_find_what_deep_supertypes_give() {
    let required = ["CI", "GREENLIGHT_REQUIRE_CLASSPATH"].iter().any(|v| std::env::var(v).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false")));
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_CLASSPATH") else {
        assert!(!required, "deep supertypes: GREENLIGHT_TEST_CLASSPATH is not set, and the libraries are required here (CI or GREENLIGHT_REQUIRE_CLASSPATH is set)");
        eprintln!("deep supertypes: skipped (GREENLIGHT_TEST_CLASSPATH is not set)");
        return;
    };
    let cp = cp.to_str().unwrap().to_string();
    let root = temp_dir("deep-supertypes");
    let mut body = String::new();
    for i in (0..33).rev() {
        body = if body.is_empty() { format!("open class L{i} : Base()") } else { format!("open class L{i} : Base() {{ {body} }}") };
    }
    write(&root.join("src/p/Deep.kt"), &format!("package p\n\nopen class Base {{ fun foo(): String = \"\" }}\n\n{body}\n"));
    let chain = |n: usize| (0..=n).map(|i| format!("L{i}")).collect::<Vec<_>>().join(".");
    write(&root.join("src/p/A.kt"), &format!("package p\n\nfun a(x: p.{}): String = x.foo()!!\n", chain(10)));
    write(&root.join("src/p/B.kt"), &format!("package p\n\nfun b(x: p.{}): String = x.foo()!!\n", chain(30)));
    write(&root.join("greenlight.toml"), "[lint]\nenabled = false\n");
    let args = ["check", "--root", ".", "--no-baseline", "--format", "json", "--stats", "--only", "UnnecessaryNotNullOperator", "--classpath", &cp];
    let in_b = |o: &Output| -> Vec<String> { findings(&stdout(o)).into_iter().filter(|(f, _)| f == "src/p/B.kt").map(|(_, l)| l).collect() };
    let full = run_in(&root, &[&args[..], &["--threads", "1"]].concat());
    assert!(code(&full) < 2, "{}", stderr(&full));
    let want = in_b(&full);
    for targets in [&["src/p/B.kt"][..], &["src/p/B.kt", "src/p/A.kt"]] {
        let o = run_in(&root, &[&args[..], targets].concat());
        assert!(code(&o) < 2, "{targets:?}: {}", stderr(&o));
        assert_eq!(in_b(&o), want, "{targets:?}: {}", stderr(&o));
    }
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("run git");
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

/// A repository with a committed file left alone, one staged, one changed but not staged, one
/// untracked, one ignored, one deleted, one renamed and one newly added (staged): each with a
/// finding of FunctionNameMinLength.
fn git_repo(tag: &str) -> PathBuf {
    let repo = temp_dir(tag);
    git(&repo, &["init", "-q"]);
    write(&repo.join("settings.gradle.kts"), "");
    write(&repo.join(".gitignore"), "Ignored.kt\n");
    for f in ["Committed.kt", "Staged.kt", "Unstaged.kt", "Deleted.kt", "Old.kt"] {
        write(&repo.join("src").join(f), "fun ab() {}\n");
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    write(&repo.join("src/Staged.kt"), "fun ab() {}\nfun cd() {}\n");
    git(&repo, &["add", "src/Staged.kt"]);
    write(&repo.join("src/Unstaged.kt"), "fun ab() {}\nfun ef() {}\n");
    write(&repo.join("src/Untracked.kt"), "fun ab() {}\n");
    write(&repo.join("src/Ignored.kt"), "fun ab() {}\n");
    std::fs::remove_file(repo.join("src/Deleted.kt")).unwrap();
    git(&repo, &["mv", "src/Old.kt", "src/New.kt"]);
    write(&repo.join("src/Added.kt"), "fun ab() {}\n");
    git(&repo, &["add", "src/Added.kt"]);
    repo
}

const ONLY: [&str; 5] = ["--only", "FunctionNameMinLength", "--no-baseline", "--format", "json"];

#[test]
fn changed_since_and_staged_take_the_files_git_says() {
    let repo = git_repo("git");
    let check = |extra: &[&str]| run_in(&repo, &[&["check"], extra, &ONLY[..]].concat());
    let o = check(&["--changed-since", "HEAD", "--stats"]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert_eq!(files_reported(&o), ["src/Added.kt", "src/New.kt", "src/Staged.kt", "src/Unstaged.kt", "src/Untracked.kt"]);
    assert!(stderr(&o).contains("checked, and only they"), "{}", stderr(&o));
    // Staged: the index against HEAD (a rename's new name; not what is only in the working tree).
    let o = check(&["--staged"]);
    assert_eq!(files_reported(&o), ["src/Added.kt", "src/New.kt", "src/Staged.kt"]);
    // With paths: the changed files under them.
    let o = check(&["--changed-since", "HEAD", "src/Unstaged.kt", "src/Committed.kt"]);
    assert_eq!(files_reported(&o), ["src/Unstaged.kt"]);
    // From a subdirectory: the root is found above, and git's paths are the repository's.
    let o = run_in(&repo.join("src"), &[&["check", "--changed-since", "HEAD"], &ONLY[..]].concat());
    assert_eq!(files_reported(&o).len(), 5, "{}", stderr(&o));
    // After a commit, nothing has changed since HEAD: a clean run.
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "more"]);
    let o = check(&["--changed-since", "HEAD"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(files_reported(&o).is_empty());
    let o = check(&["--changed-since", "HEAD~1"]);
    assert_eq!(files_reported(&o), ["src/Added.kt", "src/New.kt", "src/Staged.kt", "src/Unstaged.kt", "src/Untracked.kt"]);
    // A bad ref, and a directory outside any repository: exit 2, saying why.
    let o = check(&["--changed-since", "no-such-ref"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("`no-such-ref` is not a commit"), "{}", stderr(&o));
    let o = check(&["--changed-since", "--all"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    let outside = temp_dir("no-git");
    write(&outside.join("A.kt"), "fun ab() {}\n");
    let o = Command::new(BIN)
        .args([&["check", "--changed-since", "HEAD"], &ONLY[..]].concat())
        .current_dir(&outside)
        .env("GIT_CEILING_DIRECTORIES", outside.parent().unwrap())
        .env("GREENLIGHT_CACHE_DIR", "")
        .output()
        .unwrap();
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("not in a git repository"), "{}", stderr(&o));
}

#[test]
fn changed_since_asks_git_about_the_root_only_and_can_leave_out_untracked_files() {
    // A monorepo: the project is `proj/`; changes elsewhere are not its.
    let repo = temp_dir("git-monorepo");
    git(&repo, &["init", "-q"]);
    let proj = repo.join("proj");
    write(&proj.join("settings.gradle.kts"), "");
    for f in ["proj/src/A.kt", "proj/src/B.kt", "other/src/C.kt"] {
        write(&repo.join(f), "fun ab() {}\n");
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    for f in ["proj/src/A.kt", "other/src/C.kt"] {
        write(&repo.join(f), "fun ab() {}\nfun cd() {}\n");
    }
    write(&repo.join("proj/src/New.kt"), "fun ab() {}\n");
    write(&repo.join("other/src/New.kt"), "fun ab() {}\n");
    let check = |extra: &[&str]| run_in(&proj, &[&["check"], extra, &ONLY[..]].concat());
    let o = check(&["--changed-since", "HEAD"]);
    assert_eq!(files_reported(&o), ["src/A.kt", "src/New.kt"], "{}", stderr(&o));
    let o = check(&["--changed-since", "HEAD", "--no-untracked"]);
    assert_eq!(files_reported(&o), ["src/A.kt"], "{}", stderr(&o));
    // From the repository's top, the whole repository.
    let o = run_in(&repo, &[&["check", "--root", ".", "--changed-since", "HEAD", "--no-untracked"], &ONLY[..]].concat());
    assert_eq!(files_reported(&o), ["other/src/C.kt", "proj/src/A.kt"], "{}", stderr(&o));
    // Alone it means nothing.
    let o = check(&["--no-untracked"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("--no-untracked goes with --changed-since"), "{}", stderr(&o));
}

#[test]
fn baseline_entries_of_untargeted_files_are_held() {
    let repo = git_repo("baseline");
    let b = repo.join("baseline.txt");
    let bl = b.to_str().unwrap();
    let only = ["--only", "FunctionNameMinLength", "--baseline", bl];
    let o = run_in(&repo, &[&["baseline"], &only[..]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // Every finding of the targeted files is in the baseline; the other files' entries, not
    // looked for, are not gone: --strict passes.
    let o = run_in(&repo, &[&["check", "--strict", "src/Staged.kt"], &only[..]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(!stderr(&o).contains("no longer found"), "{}", stderr(&o));
    let o = run_in(&repo, &[&["check", "--strict", "--changed-since", "HEAD"], &only[..]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // A targeted file's finding fixed: its entry is gone, and --strict fails.
    write(&repo.join("src/Staged.kt"), "fun abc() {}\nfun cd() {}\n");
    let o = run_in(&repo, &[&["check", "--strict", "src/Staged.kt"], &only[..]].concat());
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    assert!(stderr(&o).contains("1 baseline entries no longer found"), "{}", stderr(&o));
    // The same with typed rules on (the whole project analysed): the same answer.
    let typed = ["--only", "FunctionNameMinLength,AbstractClassCanBeConcreteClass", "--baseline", bl];
    let o = run_in(&repo, &[&["check", "--strict", "src/Unstaged.kt"], &typed[..]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
}

#[test]
fn fix_takes_the_same_targets() {
    let repo = git_repo("fix");
    // Trailing spaces, which ktlint's standard fixers remove: committed in one file (unchanged
    // since HEAD, so not a target), staged in one, changed but not staged in another.
    write(&repo.join("src/Committed.kt"), "fun ab() {}   \n");
    git(&repo, &["commit", "-q", "-m", "spaces", "--", "src/Committed.kt"]);
    for f in ["Staged.kt", "Unstaged.kt"] {
        write(&repo.join("src").join(f), "fun ab() {}   \n");
    }
    git(&repo, &["add", "src/Staged.kt"]);
    let o = run_in(&repo, &["fix", "--staged"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).contains("src/Staged.kt"), "{}", stdout(&o));
    assert!(!stdout(&o).contains("Unstaged"), "{}", stdout(&o));
    assert_eq!(std::fs::read_to_string(repo.join("src/Staged.kt")).unwrap(), "fun ab() {}\n");
    assert_eq!(std::fs::read_to_string(repo.join("src/Unstaged.kt")).unwrap(), "fun ab() {}   \n");
    // Files given (as pre-commit passes them), and --dry-run.
    let o = run_in(&repo, &["fix", "--dry-run", "src/Unstaged.kt"]);
    assert_eq!(code(&o), 1);
    assert!(stdout(&o).contains("would fix") && stdout(&o).contains("Unstaged.kt") && !stdout(&o).contains("Committed"), "{}", stdout(&o));
    let o = run_in(&repo, &["fix", "--changed-since", "HEAD", "--dry-run"]);
    assert!(stdout(&o).contains("Unstaged.kt") && !stdout(&o).contains("Committed"), "{}", stdout(&o));
}

#[test]
fn check_and_fix_help_show_the_target_options() {
    for c in ["check", "fix"] {
        let o = run_in(&manifest_dir(), &[c, "--help"]);
        assert_eq!(code(&o), 0);
        for opt in ["PATH...", "--root DIR", "--changed-since REF", "--staged", "--files-from FILE"] {
            assert!(stdout(&o).contains(opt), "{c} --help lacks {opt}");
        }
    }
    let o = run_in(&manifest_dir(), &["help"]);
    assert!(stdout(&o).contains("--changed-since REF"), "{}", stdout(&o));
}

/// Random subsets of a real project's files, targeted, against its full run: for a project too
/// large (or too private) to be a fixture. Outside CI:
///
/// ```text
/// GREENLIGHT_EQUIV_ROOT=/path/to/project cargo test --release --test targeted -- --ignored
/// ```
///
/// `GREENLIGHT_EQUIV_SUBSETS` (default 50) subsets of 1–5 files each, chosen by fixed seeds (half
/// among the files with findings), in each of four configurations: the project's own, with lint
/// off, with --no-types, and with --all-rules
/// --ktlint. Run it on a copy: it writes nothing there, but reads the libraries' cache as usual.
#[test]
#[ignore]
fn random_subsets_of_a_project_report_exactly_the_full_runs_findings() {
    let Ok(root) = std::env::var("GREENLIGHT_EQUIV_ROOT") else {
        eprintln!("GREENLIGHT_EQUIV_ROOT is not set: nothing to compare");
        return;
    };
    let root = greenlight::paths::canonical(Path::new(&root)).expect("GREENLIGHT_EQUIV_ROOT");
    let subsets: u64 = std::env::var("GREENLIGHT_EQUIV_SUBSETS").ok().and_then(|v| v.parse().ok()).unwrap_or(50);
    // The project's configuration with lint off (its paths are the root's, wherever it is).
    let own = std::fs::read_to_string(root.join("greenlight.toml")).unwrap_or_default();
    let no_lint_text = if own.lines().any(|l| l.trim() == "[lint]") {
        own.lines().map(|l| if l.trim() == "[lint]" { "[lint]\nenabled = false".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n"
    } else {
        format!("{own}\n[lint]\nenabled = false\n")
    };
    let tmp = temp_dir("equiv");
    let no_lint = tmp.join("greenlight.toml");
    write(&no_lint, &no_lint_text);
    let no_lint = no_lint.to_str().unwrap().to_string();
    let cache = tmp.join("cache");
    let configs: Vec<(&str, Vec<&str>)> = vec![
        ("own", vec![]),
        ("no lint", vec!["--config", &no_lint]),
        ("no types", vec!["--no-types"]),
        ("all rules", vec!["--all-rules", "--ktlint"]),
    ];
    // Every file a rule could report on: Kotlin, Gradle scripts, XML, outside build output.
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "build" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else if name.ends_with(".kt") || name.ends_with(".kts") || name.ends_with(".xml") {
                out.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    assert!(!files.is_empty(), "{}: no source files", root.display());
    let run = |args: &[&str]| -> Output {
        let o = Command::new(BIN).args(args).current_dir(&root).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", &cache).output().expect("run greenlight");
        assert!(code(&o) < 2, "{args:?}: {}", stderr(&o));
        o
    };
    let mut compared = 0;
    for (name, flags) in &configs {
        let mut full_args = vec!["check", "--no-baseline", "--format", "json", "--quiet"];
        full_args.extend(flags);
        let full = findings(&stdout(&run(&full_args)));
        let mut with_findings: Vec<&String> = full.iter().map(|(f, _)| f).collect();
        with_findings.dedup();
        let mut same = 0;
        for seed in 0..subsets {
            // xorshift64*, from the seed: the same subsets every run.
            let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
            let mut next = |n: usize| -> usize {
                x ^= x >> 12;
                x ^= x << 25;
                x ^= x >> 27;
                (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
            };
            let k = 1 + next(5);
            let mut targets: Vec<String> = (0..k)
                .map(|i| if i % 2 == (seed % 2) as usize && !with_findings.is_empty() { with_findings[next(with_findings.len())].clone() } else { files[next(files.len())].clone() })
                .collect();
            targets.sort();
            targets.dedup();
            let want: Vec<&String> = full.iter().filter(|(f, _)| targets.contains(f)).map(|(_, l)| l).collect();
            let mut args = vec!["check", "--root", ".", "--no-baseline", "--format", "json", "--stats"];
            args.extend(flags);
            args.extend(targets.iter().map(String::as_str));
            let o = run(&args);
            let got: Vec<String> = findings(&stdout(&o)).into_iter().map(|(_, l)| l).collect();
            assert_eq!(got.iter().collect::<Vec<_>>(), want, "{name}: seed {seed}: targeted {targets:?} differs from the full run's findings in them");
            same += got.len();
        }
        eprintln!("{name}: {subsets} subsets, {same} findings the same as the full run's ({} in all)", full.len());
        compared += same;
    }
    assert!(compared > 0, "{}: no finding in any subset: the comparison proves nothing", root.display());
}
