//! The lint checks that resolve names and types (`rules::lint::types`), against the real lint.
//!
//! `tests/fixtures/lint-types/<module>/<case>/` is a project in lint's command-line layout with
//! lint's own report of it beside it (`expected.xml`, written by `tools/lint/oracle.sh`).
//! greenlight may leave a finding to lint where it cannot resolve (`missed.txt` holds how many it
//! is known to; more is a regression), but must never report one lint does not, nor at another
//! place or with another message.
//!
//! Needs the libraries the reports were made against: `GREENLIGHT_TEST_LINT_CLASSPATH` names a
//! file listing the SDK's `android.jar` (of the platform `oracle.sh` compiled against, with its
//! `data/` beside it), kotlin-stdlib's jar, and the jars the cases name in `requires.txt` (the
//! start of a jar's file name per line). Skipped without it; a case whose libraries are not
//! listed is skipped too.
//!
//! Each case runs three times: reading the libraries and keeping nothing, keeping what it reads
//! beside what the cases before it kept, and from what was kept. The three must find the same, and
//! the third must open no archive. Then the binary runs over it: with the libraries from a model,
//! as `--classpath`, and with `--no-types`. It answers from what was kept, but for the first of
//! these over a case that several threads share: that one reads the libraries, on all of them. It is
//! one pass over the cases for the tests that read them (`passes`), as reading the libraries is most
//! of the time.

use greenlight::classpath::Classpath;
use greenlight::config::Config;
use greenlight::engine::{Engine, Run};
use greenlight::oracle;
use std::path::{Path, PathBuf};

#[path = "support/no_types.rs"]
mod no_types;
#[path = "support/pool.rs"]
mod pool;

fn dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match std::fs::read_dir(p) {
        Ok(rd) => rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v
}

/// `android:minSdkVersion` of the fixture's manifest, if it has one.
fn manifest_min_sdk(root: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(root.join("AndroidManifest.xml")).ok()?;
    let at = text.find("minSdkVersion=\"")? + "minSdkVersion=\"".len();
    text[at..].split('"').next()?.parse().ok()
}

/// `android:targetSdkVersion` of the fixture's manifest, if it has one.
fn manifest_target_sdk(root: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(root.join("AndroidManifest.xml")).ok()?;
    let at = text.find("targetSdkVersion=\"")? + "targetSdkVersion=\"".len();
    text[at..].split('"').next()?.parse().ok()
}

/// Filters `cp_text` down to `android.jar`, `kotlin-stdlib*`, and the libraries named in
/// `requires.txt` so fixtures tested without a library (such as `app_compat_resource/no_appcompat`)
/// do not falsely see unrelated AARs on their classpath.
fn classpath_for_case(cp_text: &str, reqs: &[&str]) -> Vec<PathBuf> {
    let wants_compose_runtime = reqs.iter().any(|r| r.starts_with("runtime-android"));
    cp_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| {
            let name = Path::new(l).file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
            name == "android.jar"
                || name.starts_with("kotlin-stdlib")
                || reqs.iter().any(|r| name.starts_with(r))
                || (wants_compose_runtime && (name.starts_with("runtime-annotation-android") || name.starts_with("collection-jvm")))
        })
        .map(PathBuf::from)
        .collect()
}

/// What the pass over the cases found: each of the tests that read it asserts its part.
struct Passes {
    ran: usize,
    /// The findings greenlight and lint agree on, and those left to lint.
    both: u32,
    missed: u32,
    /// Where the library's runs differ from lint's report, or from each other.
    differ: Vec<String>,
    /// The cases the binary found something in, and where its runs with the libraries in a model
    /// and as `--classpath` differ.
    found_any: usize,
    from_model: Vec<String>,
    /// Where its run with `--no-types` breaks what that promises.
    no_types: Vec<String>,
}

/// The pass, made once for this process; `None` without the libraries.
fn passes() -> Option<&'static Passes> {
    static PASSES: std::sync::OnceLock<Option<Passes>> = std::sync::OnceLock::new();
    PASSES.get_or_init(run_passes).as_ref()
}

fn run_passes() -> Option<Passes> {
    let cp = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH")?;
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-types");
    let modules = greenlight::rules::lint::modules();
    let kept = std::env::temp_dir().join(format!("greenlight-test-{}-lint-types", std::process::id()));
    let _ = std::fs::remove_dir_all(&kept);
    let mut work: Vec<(String, PathBuf, Vec<String>, Vec<PathBuf>)> = Vec::new();
    for module_dir in dirs(&base) {
        let module = module_dir.file_name().unwrap().to_string_lossy().to_string();
        let Some((_, issues, true)) = modules.iter().find(|(m, _, _)| *m == module) else { continue };
        let only: Vec<String> = issues.iter().map(|m| m.id.to_string()).collect();
        for case in dirs(&module_dir).into_iter().filter(|c| c.join("expected.xml").is_file()) {
            let name = format!("{module}/{}", case.file_name().unwrap().to_string_lossy());
            let requires = std::fs::read_to_string(case.join("requires.txt")).unwrap_or_default();
            let reqs: Vec<&str> = requires.lines().map(str::trim).filter(|r| !r.is_empty()).collect();
            let lacking: Vec<&str> = reqs.iter().copied().filter(|r| !cp_text.lines().any(|l| Path::new(l.trim()).file_name().is_some_and(|n| n.to_string_lossy().starts_with(r)))).collect();
            if !lacking.is_empty() {
                println!("lint type fixtures: {name} skipped (the classpath has no {})", lacking.join(", "));
                continue;
            }
            let case_cp = classpath_for_case(&cp_text, &reqs);
            work.push((name, case, only.clone(), case_cp));
        }
    }

    let tmp = std::env::temp_dir().join(format!("greenlight-test-{}-lint-types-model", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let results = pool::each(&work, |worker, (name, case, only, case_cp)| {
        // One for the cases of a thread: of two runs that keep something at once, the later to end
        // keeps only its own.
        let kept = kept.join(worker.to_string());
        let run_with = |lib_cache: Option<&Path>| {
            let toml = case.join("greenlight.toml");
            let mut cfg = if toml.is_file() { Config::load(case.clone(), &toml).unwrap() } else { Config::new(case.clone()) };
            cfg.only = only.clone();
            cfg.detekt_enabled = false;
            cfg.threads = 1;
            for f in ["expected.xml", "missed.txt", "requires.txt", "greenlight.toml"] {
                cfg.exclude.push(f.into());
            }
            if let (false, Some(sdk)) = (cfg.min_sdk_known, manifest_min_sdk(case)) {
                cfg.min_sdk = sdk;
                cfg.min_sdk_known = true;
            }
            if cfg.target_sdk.is_none() {
                cfg.target_sdk = manifest_target_sdk(case);
            }
            cfg.classpath = case_cp.clone();
            cfg.lib_cache = lib_cache.map(Path::to_path_buf);
            let engine = Engine::new(cfg);
            let run = engine.run();
            (engine, run)
        };
        let found = |run: &Run| run.findings.iter().map(|f| (f.rule, f.file, f.line, f.col, f.msg.clone())).collect::<Vec<_>>();
        let (engine, run) = run_with(None);
        let (_, cold) = run_with(Some(&kept));
        let (_, warm) = run_with(Some(&kept));
        let mut case_failures = String::new();
        if found(&cold) != found(&run) || found(&warm) != found(&run) {
            case_failures.push_str(&format!("{name}: the findings differ with the libraries kept between runs ({} plain, {} keeping, {} from what was kept)\n", run.findings.len(), cold.findings.len(), warm.findings.len()));
        }
        if warm.stats.lib_opened {
            case_failures.push_str(&format!("{name}: the second run read the libraries again\n"));
        }
        let expected = oracle::read_lint(&case.join("expected.xml"), case, Some("")).unwrap();
        let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
        let allowed: u32 = std::fs::read_to_string(case.join("missed.txt")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let (mut case_both, mut case_missed) = (0u32, 0u32);
        let mut out = String::new();
        for (r, p) in &oracle::compare(&run, &expected, &active, false) {
            case_both += p.both;
            case_missed += p.missed;
            if p.extra != 0 || p.same_col != p.both || p.same_msg != p.both || p.same_sev != p.both {
                out.push_str(&format!("  {r}: both {} missed {} extra {} col ok {} msg ok {} severity ok {}\n", p.both, p.missed, p.extra, p.same_col, p.same_msg, p.same_sev));
                for e in p.extra_examples.iter().chain(&p.msg_examples).chain(&p.sev_examples) {
                    out.push_str(&format!("    {e}\n"));
                }
            }
        }
        if case_missed > allowed {
            out.push_str(&format!("  missed {case_missed}, where missed.txt allows {allowed}\n"));
        }
        if !out.is_empty() {
            case_failures.push_str(&format!("{name}\n{out}"));
        }
        let binary = run_binary(name, case, &only.join(","), case_cp, &kept, &tmp.join(name));
        (case_both, case_missed, case_failures, binary)
    });
    let _ = std::fs::remove_dir_all(&kept);
    let _ = std::fs::remove_dir_all(&tmp);
    let mut p = Passes { ran: work.len(), both: 0, missed: 0, differ: Vec::new(), found_any: 0, from_model: Vec::new(), no_types: Vec::new() };
    for (both, missed, differ, binary) in results {
        p.both += both;
        p.missed += missed;
        p.differ.extend((!differ.is_empty()).then_some(differ));
        p.found_any += usize::from(binary.found_any);
        p.from_model.extend(binary.from_model);
        p.no_types.extend(binary.no_types);
    }
    Some(p)
}

#[test]
fn lint_type_fixtures_never_over_report() {
    let Some(p) = passes() else {
        println!("lint type fixtures: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    println!("lint type fixtures: {} run, {} findings decided, {} left to the real tool", p.ran, p.both, p.missed);
    assert!(p.differ.is_empty(), "lint type fixtures differ:\n{}", p.differ.join("\n"));
}

/// How many files are below `dir`.
fn files_in(dir: &Path) -> usize {
    std::fs::read_dir(dir).unwrap().flatten().map(|e| if e.path().is_dir() { files_in(&e.path()) } else { 1 }).sum()
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_tree(&src, &dst);
        } else if !matches!(e.file_name().to_str(), Some("expected.xml" | "missed.txt" | "requires.txt")) {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// #209: `check` with `.greenlight/model` and no `--classpath` (the normal run) must find what it
/// finds with the same libraries given as `--classpath`. A check that keeps the classpath it is
/// configured with saw none in the first run while `check` attached the model's after configuring
/// the checks, and `rules --lint-handoff` handed its ids off all the same: lint stopped reporting
/// them and greenlight found nothing (the false pass of #186). Runs the binary, as a user does.
#[test]
fn lint_type_fixtures_find_the_same_from_the_model_as_from_the_classpath() {
    let Some(p) = passes() else {
        println!("lint type fixtures from the model: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    println!("lint type fixtures from the model: {} run, {} with findings", p.ran, p.found_any);
    assert!(p.from_model.is_empty(), "lint type fixtures differ:\n{}", p.from_model.join("\n"));
    // The comparison means something only if the runs find what the cases are made to show.
    assert!(p.ran == 0 || p.found_any * 2 > p.ran, "only {} of {} cases found anything", p.found_any, p.ran);
}

/// `--no-types` over the same fixtures: what it reports is a subset of what the run with types
/// reports, and of a rule it runs, all of it (`tests/cli.rs` has the other fixtures).
#[test]
fn lint_type_fixtures_without_types_find_a_subset() {
    let Some(p) = passes() else {
        println!("lint type fixtures with --no-types: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    assert!(p.no_types.is_empty(), "{} failures:\n{}", p.no_types.len(), p.no_types.join("\n"));
}

/// The part of `Passes` that the runs of the binary over one case say.
#[derive(Default)]
struct Binary {
    found_any: bool,
    from_model: Option<String>,
    no_types: Vec<String>,
}

/// The runs of the binary over a copy of `case` in `dir`: with the libraries in the model, with
/// them as `--classpath`, and so with `--no-types`. The libraries are answered from `kept`, where
/// the library's runs of the case kept what they read; they are found by what they are, so a model
/// that gave others would have them read. The library's runs have one thread. So where the case has
/// files enough for several (the engine hands out `CHUNK`, 8, at a time), the first run keeps
/// nothing: its threads read the libraries at once, as a user's first run does.
fn run_binary(name: &str, case: &Path, only: &str, case_cp: &[PathBuf], kept: &Path, dir: &Path) -> Binary {
    let bin = env!("CARGO_BIN_EXE_greenlight");
    let out_with = |args: &[&str], libraries: &Path| {
        let o = std::process::Command::new(bin).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", libraries).output().unwrap();
        // A run that fails finds nothing either way: that is no agreement.
        if !o.status.success() {
            return Err(format!("{name}: greenlight {args:?}: {}\n{}", o.status, String::from_utf8_lossy(&o.stderr)));
        }
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    };
    // One finding per line in `--format json`.
    let run = |args: &[&str], libraries: &Path| {
        let mut lines: Vec<String> = out_with(args, libraries)?.lines().filter(|l| l.contains("\"rule\"")).map(|l| l.trim_end_matches(',').to_string()).collect();
        lines.sort();
        Ok(lines)
    };
    copy_tree(case, dir);
    let model = greenlight::model::Model {
        key: greenlight::model::key::staleness_key(dir),
        artifacts: case_cp.iter().enumerate().map(|(i, p)| greenlight::model::Artifact { coordinates: format!("g:a{i:03}:1"), path: p.clone() }).collect(),
        ..Default::default()
    };
    std::fs::create_dir_all(dir.join(".greenlight")).unwrap();
    std::fs::write(dir.join(greenlight::model::MODEL_FILE), model.write()).unwrap();
    let list = PathBuf::from(format!("{}.classpath", dir.display()));
    std::fs::write(&list, case_cp.iter().map(|p| format!("{}\n", p.display())).collect::<String>()).unwrap();
    let d = dir.to_str().unwrap();
    let check = ["check", d, "--only", only, "--format", "json", "--exit-zero", "--no-baseline"];
    let mut with = check.to_vec();
    with.extend(["--classpath", list.to_str().unwrap()]);
    let first = if files_in(case) > 8 { Path::new("") } else { kept };
    let (from_model, from_classpath) = match (run(&check, first), run(&with, kept)) {
        (Ok(model), Ok(classpath)) => (model, classpath),
        (Err(failed), _) | (_, Err(failed)) => return Binary { from_model: Some(failed), ..Default::default() },
    };
    with.push("--no-types");
    let no_types = match run(&with, kept) {
        Ok(fast) => no_types::broken_promises(name, &from_classpath, &fast, |l| l.split_once("\"rule\":\"")?.1.split('"').next()),
        Err(failed) => vec![failed],
    };
    let differ = (from_model != from_classpath).then(|| {
        let ids = out_with(&["rules", "--lint-handoff", d, "--format", "ids"], kept).unwrap_or_else(|failed| failed);
        let handed: Vec<&str> = only.split(',').filter(|id| ids.lines().any(|l| l == *id)).collect();
        let missing: Vec<&String> = from_classpath.iter().filter(|f| !from_model.contains(f)).collect();
        let extra: Vec<&String> = from_model.iter().filter(|f| !from_classpath.contains(f)).collect();
        format!(
            "{name}: {} findings from the model, {} with the same libraries as --classpath; the hand-off from the model gives lint's {handed:?} to greenlight\n  only with --classpath: {missing:?}\n  only from the model: {extra:?}",
            from_model.len(),
            from_classpath.len(),
        )
    });
    Binary { found_any: !from_classpath.is_empty(), from_model: differ, no_types }
}

/// The run's class path is every module's, so the model says which module has the annotations lint's
/// keep checks ask for: `ReflectionAnnotation` is for the one that has them, and `AnimatorKeep`,
/// which lint reports in its place, for the other.
#[test]
fn keep_annotations_count_in_the_module_that_has_them() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("keep annotations by module: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let libraries = classpath_for_case(&std::fs::read_to_string(&cp).unwrap_or_default(), &["keep-android-"]);
    let Some(keep) = libraries.iter().position(|l| l.file_name().is_some_and(|n| n.to_string_lossy().starts_with("keep-android-"))) else {
        println!("keep annotations by module: skipped (the classpath has no keep-android-)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("greenlight-test-{}-keep-modules", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let every: Vec<usize> = (0..libraries.len()).collect();
    let mut modules = Vec::new();
    for (name, has) in [("having", every.clone()), ("lacking", every.iter().copied().filter(|&i| i != keep).collect())] {
        let src = dir.join(name).join("src/main/kotlin").join(name);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join(name).join("build.gradle.kts"), "plugins { id(\"com.android.library\") }\nandroid { buildTypes { release { isMinifyEnabled = true } } }\n").unwrap();
        std::fs::write(
            src.join("Uses.kt"),
            format!("package {name}\n\nimport android.animation.ObjectAnimator\n\nclass Shape {{\n    fun setSide(side: Float) {{}}\n}}\n\nfun named() = Class.forName(\"a.b.C\")\nfun animated(shape: Shape) = ObjectAnimator.ofFloat(shape, \"side\", 1f)\n"),
        )
        .unwrap();
        modules.push(greenlight::model::Module { path: format!(":{name}"), dir: name.into(), kind: Some("lib".into()), classpaths: vec![("debug".into(), has)], ..Default::default() });
    }
    std::fs::write(dir.join("settings.gradle.kts"), "include(\":having\", \":lacking\")\n").unwrap();
    let artifact = |(i, path): (usize, &PathBuf)| greenlight::model::Artifact {
        coordinates: if i == keep { "androidx.annotation.keep:keep-android:1.0.0-alpha01".into() } else { format!("g:a{i}:1") },
        path: path.clone(),
    };
    let model = greenlight::model::Model { key: greenlight::model::key::staleness_key(&dir), artifacts: libraries.iter().enumerate().map(artifact).collect(), modules, ..Default::default() };
    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["ReflectionAnnotation".into(), "AnimatorKeep".into()];
    cfg.classpath = libraries;
    cfg.model = Some(std::sync::Arc::new(model));
    let run = Engine::new(cfg).run();
    let mut got: Vec<(String, &str)> = run.findings.iter().map(|f| (run.files[f.file as usize].rel.clone(), run.metas[f.rule as usize].id)).collect();
    got.sort();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got, [("having/src/main/kotlin/having/Uses.kt".to_string(), "ReflectionAnnotation"), ("lacking/src/main/kotlin/lacking/Uses.kt".to_string(), "AnimatorKeep")]);
}

#[test]
fn lint_classpath_opens_and_caches_cleanly() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("lint classpath check: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let entries: Vec<PathBuf> = std::fs::read_to_string(&cp)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect();
    let kept = std::env::temp_dir().join(format!("greenlight-test-{}-lint-cp-all", std::process::id()));
    let _ = std::fs::remove_dir_all(&kept);
    std::fs::create_dir_all(&kept).unwrap();

    let classes = [
        "androidx.appcompat.app.AppCompatActivity",
        "androidx.fragment.app.Fragment",
        "androidx.activity.ComponentActivity",
        "androidx.lifecycle.LiveData",
        "androidx.lifecycle.Lifecycle",
        "androidx.lifecycle.ViewModel",
        "androidx.navigation.NavController",
        "androidx.navigation.NavDestination",
        "androidx.work.WorkManager",
        "androidx.work.RxWorker",
        "androidx.recyclerview.widget.RecyclerView",
        "androidx.test.uiautomator.UiObject2",
        "androidx.compose.ui.Modifier",
        "androidx.compose.foundation.layout.BoxWithConstraintsScope",
        "androidx.core.app.NotificationCompat",
        "androidx.annotation.RequiresOptIn",
        "androidx.startup.Initializer",
    ];
    let tops = [
        ("androidx.activity.compose", "BackHandler"),
        ("androidx.compose.material3", "Scaffold"),
        ("androidx.compose.animation", "AnimatedContent"),
    ];

    let cold = Classpath::open_cached(&entries, Some(&kept));
    let cold_classes: Vec<_> = classes.iter().map(|fq| cold.class(fq)).collect();
    let cold_tops: Vec<_> = tops.iter().map(|(pkg, name)| cold.callables(pkg, name)).collect();
    for (fq, cls) in classes.iter().zip(&cold_classes) {
        assert!(cls.is_some(), "missing class on lint classpath: {fq}");
    }
    for ((pkg, name), cands) in tops.iter().zip(&cold_tops) {
        assert!(!cands.is_empty(), "missing top-level callable on lint classpath: {pkg}.{name}");
    }
    assert_eq!(cold.failures(), 0, "classpath decode failures on lint classpath");
    assert!(cold.save(), "cold lint classpath did not write cache");

    let warm = Classpath::open_cached(&entries, Some(&kept));
    let warm_classes: Vec<_> = classes.iter().map(|fq| warm.class(fq)).collect();
    let warm_tops: Vec<_> = tops.iter().map(|(pkg, name)| warm.callables(pkg, name)).collect();
    assert!(!warm.opened(), "warm lint classpath opened archives again");
    assert_eq!(warm.stats().archives, 0);
    assert!(warm.stats().cached > 0);
    for (fq, (c, w)) in classes.iter().zip(cold_classes.iter().zip(&warm_classes)) {
        assert_eq!(w.as_deref(), c.as_deref(), "warm mismatch for {fq}");
    }
    for ((pkg, name), (c, w)) in tops.iter().zip(cold_tops.iter().zip(&warm_tops)) {
        assert_eq!(&**w, &**c, "warm mismatch for {pkg}.{name}");
    }

    let _ = std::fs::remove_dir_all(&kept);
}

/// A typed lint check's findings do not depend on which project checks are on (#208). The run's
/// list of files has `.java` files only while a check with a project hook is on, and leaves out
/// those `exclude` names; the typed checks take a package's `package-info.java` from neither, so a
/// `package-info.java` in an excluded path leaves its package unknown (lint still reads it: the
/// exclusion is greenlight's own) whether or not `UnusedResources` is on. A call into that package
/// is silent; without the file the same calls are reported, in both runs alike.
#[test]
fn typed_findings_do_not_depend_on_project_checks() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("typed findings and project checks: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    let libs = classpath_for_case(&cp_text, &["annotation-jvm"]);
    if !libs.iter().any(|l| l.file_name().is_some_and(|n| n.to_string_lossy().starts_with("annotation-jvm"))) {
        println!("typed findings and project checks: skipped (the classpath has no annotation-jvm)");
        return;
    }
    let root = std::env::temp_dir().join(format!("greenlight-test-{}-typed-project-checks", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("AndroidManifest.xml", "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.ex\">\n    <uses-sdk android:minSdkVersion=\"21\" />\n    <application />\n</manifest>\n");
    write("src/p/Api.kt", "package p\n\nimport androidx.annotation.CheckResult\n\nclass Api {\n    @CheckResult\n    fun compute(): Int = 1\n}\n");
    write("src/p/Use.kt", "package p\n\nfun use(a: Api) {\n    a.compute()\n}\n");
    write("src/q/Other.kt", "package q\n\nimport p.Api\n\nfun other(a: Api) {\n    a.compute()\n}\n");
    let info = "src/p/package-info.java";
    let run = |only: &str, exclude: &[&str]| {
        let mut cfg = Config::new(root.clone());
        cfg.only = only.split(',').map(str::to_string).collect();
        cfg.exclude = exclude.iter().map(|s| s.to_string()).collect();
        cfg.detekt_enabled = false;
        cfg.threads = 1;
        cfg.classpath = libs.clone();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let listed = run.files.iter().any(|f| f.rel == info);
        let mut found: Vec<String> = run.findings.iter().map(|f| format!("{}:{}:{} {} [{}]", run.files[f.file as usize].rel, f.line, f.col, f.msg, engine.metas[f.rule as usize].id)).collect();
        found.sort();
        (found, listed)
    };
    let reported = ["src/p/Use.kt:4:5 The result of `compute` is not used [CheckResult]", "src/q/Other.kt:6:5 The result of `compute` is not used [CheckResult]"];
    let none: &[&str] = &[];
    for (with_info, exclude) in [(false, none), (true, none), (true, &[info][..]), (true, &["src/**/package-info.java"][..])] {
        if with_info {
            write(info, "@Deprecated\npackage p;\n");
        } else {
            let _ = std::fs::remove_file(root.join(info));
        }
        let (alone, listed_alone) = run("CheckResult", exclude);
        let (with_project, listed_with_project) = run("CheckResult,UnusedResources", exclude);
        // The two runs do take different paths: only the one with a project check lists the
        // project's `.java` files, and only those not excluded.
        assert!(!listed_alone, "exclude {exclude:?}: listed without a project check");
        assert_eq!(listed_with_project, with_info && exclude.is_empty(), "exclude {exclude:?}: listed with UnusedResources");
        assert_eq!(alone, with_project, "package-info.java {with_info}, exclude {exclude:?}: the findings depend on UnusedResources being on");
        let expected: Vec<String> = if with_info { Vec::new() } else { reported.iter().map(|s| s.to_string()).collect() };
        assert_eq!(alone, expected, "package-info.java {with_info}, exclude {exclude:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
