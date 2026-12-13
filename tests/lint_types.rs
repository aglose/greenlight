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
//! Each case runs three times: reading the libraries and keeping nothing, reading them and
//! keeping what was read, and from what was kept. The three must find the same, and the third
//! must open no archive.

use greenlight::classpath::Classpath;
use greenlight::config::Config;
use greenlight::engine::{Engine, Run};
use greenlight::oracle;
use std::path::{Path, PathBuf};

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

#[test]
fn lint_type_fixtures_never_over_report() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("lint type fixtures: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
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

    let ran = work.len();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::<(usize, u32, u32, Option<String>)>::with_capacity(ran));
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(ran.max(1));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((name, case, only, case_cp)) = work.get(idx) else { break };
                let case_kept = kept.join(format!("case-{idx}"));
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
                let (_, cold) = run_with(Some(&case_kept));
                let (_, warm) = run_with(Some(&case_kept));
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
                let err = if case_failures.is_empty() { None } else { Some(case_failures) };
                results.lock().unwrap().push((idx, case_both, case_missed, err));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(idx, _, _, _)| *idx);
    let (mut both, mut missed) = (0, 0);
    let mut failures = Vec::new();
    for (_, b, m, err) in results {
        both += b;
        missed += m;
        if let Some(e) = err {
            failures.push(e);
        }
    }
    let _ = std::fs::remove_dir_all(&kept);
    println!("lint type fixtures: {ran} run, {both} findings decided, {missed} left to the real tool");
    assert!(failures.is_empty(), "lint type fixtures differ:\n{}", failures.join("\n"));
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
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("lint type fixtures from the model: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-types");
    let modules = greenlight::rules::lint::modules();
    let tmp = std::env::temp_dir().join(format!("greenlight-test-{}-lint-types-model", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let mut work: Vec<(String, PathBuf, String, Vec<PathBuf>)> = Vec::new();
    for module_dir in dirs(&base) {
        let module = module_dir.file_name().unwrap().to_string_lossy().to_string();
        let Some((_, issues, true)) = modules.iter().find(|(m, _, _)| *m == module) else { continue };
        let only = issues.iter().map(|m| m.id).collect::<Vec<_>>().join(",");
        for case in dirs(&module_dir).into_iter().filter(|c| c.join("expected.xml").is_file()) {
            let requires = std::fs::read_to_string(case.join("requires.txt")).unwrap_or_default();
            let reqs: Vec<&str> = requires.lines().map(str::trim).filter(|r| !r.is_empty()).collect();
            if reqs.iter().any(|r| !cp_text.lines().any(|l| Path::new(l.trim()).file_name().is_some_and(|n| n.to_string_lossy().starts_with(r)))) {
                continue;
            }
            let name = format!("{module}/{}", case.file_name().unwrap().to_string_lossy());
            work.push((name, case, only.clone(), classpath_for_case(&cp_text, &reqs)));
        }
    }
    let bin = env!("CARGO_BIN_EXE_greenlight");
    let out = |args: &[&str]| {
        let o = std::process::Command::new(bin).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "").output().unwrap();
        // A run that fails finds nothing either way: that is no agreement.
        assert!(o.status.success(), "greenlight {args:?}: {}\n{}", o.status, String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    // One finding per line in `--format json`.
    let run = |args: &[&str]| {
        let mut lines: Vec<String> = out(args).lines().filter(|l| l.contains("\"rule\"")).map(|l| l.trim_end_matches(',').to_string()).collect();
        lines.sort();
        lines
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found_any = std::sync::atomic::AtomicUsize::new(0);
    let failures = std::sync::Mutex::new(Vec::<String>::new());
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(work.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((name, case, only, case_cp)) = work.get(idx) else { break };
                let dir = tmp.join(format!("case-{idx}"));
                copy_tree(case, &dir);
                let model = greenlight::model::Model {
                    key: greenlight::model::key::staleness_key(&dir),
                    artifacts: case_cp.iter().enumerate().map(|(i, p)| greenlight::model::Artifact { coordinates: format!("g:a{i:03}:1"), path: p.clone() }).collect(),
                    ..Default::default()
                };
                std::fs::create_dir_all(dir.join(".greenlight")).unwrap();
                std::fs::write(dir.join(greenlight::model::MODEL_FILE), model.write()).unwrap();
                let list = tmp.join(format!("case-{idx}.classpath"));
                std::fs::write(&list, case_cp.iter().map(|p| format!("{}\n", p.display())).collect::<String>()).unwrap();
                let d = dir.to_str().unwrap();
                let check = ["check", d, "--only", only.as_str(), "--format", "json", "--exit-zero", "--no-baseline"];
                let from_model = run(&check);
                let mut with = check.to_vec();
                with.extend(["--classpath", list.to_str().unwrap()]);
                let from_classpath = run(&with);
                if !from_classpath.is_empty() {
                    found_any.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                if from_model != from_classpath {
                    let ids = out(&["rules", "--lint-handoff", d, "--format", "ids"]);
                    let handed: Vec<&str> = only.split(',').filter(|id| ids.lines().any(|l| l == *id)).collect();
                    let missing: Vec<&String> = from_classpath.iter().filter(|f| !from_model.contains(f)).collect();
                    let extra: Vec<&String> = from_model.iter().filter(|f| !from_classpath.contains(f)).collect();
                    failures.lock().unwrap().push(format!(
                        "{name}: {} findings from the model, {} with the same libraries as --classpath; the hand-off from the model gives lint's {handed:?} to greenlight\n  only with --classpath: {missing:?}\n  only from the model: {extra:?}",
                        from_model.len(),
                        from_classpath.len(),
                    ));
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&tmp);
    let failures = failures.into_inner().unwrap();
    let found_any = found_any.into_inner();
    println!("lint type fixtures from the model: {} run, {found_any} with findings", work.len());
    assert!(failures.is_empty(), "lint type fixtures differ:\n{}", failures.join("\n"));
    // The comparison means something only if the runs find what the cases are made to show.
    assert!(work.is_empty() || found_any * 2 > work.len(), "only {found_any} of {} cases found anything", work.len());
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
