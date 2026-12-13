//! `[[lint.modules]]` in greenlight.toml: a module's minSdk and lint options where its build script
//! does not state them (a convention plugin does), and the note a run prints when checks that
//! need the minSdk are silent for want of it. (The options' parity with lint is
//! `tests/fixtures/lint/gradle_options/toml-modules-own-options`, in `tests/lint_options.rs`.)

use greenlight::config::Config;
use greenlight::engine::Engine;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-lint-modules-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

/// Two Android modules with right-to-left support whose layouts set `android:paddingStart` alone
/// (RtlCompat asks for `paddingLeft` too below API 17): `app` states minSdk 16 in its script;
/// `lib`'s comes from a convention plugin greenlight does not run.
fn project(tag: &str) -> PathBuf {
    let dir = temp_dir(tag);
    write(&dir, "settings.gradle.kts", "include(\":app\", \":lib\")\n");
    write(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 16; targetSdk = 35 } }\n");
    write(&dir, "lib/build.gradle.kts", "plugins { id(\"com.android.library\"); id(\"company.android.library\") }\nandroid { defaultConfig { targetSdk = 35 } }\n");
    let manifest = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application android:supportsRtl=\"true\" />\n</manifest>\n";
    let layout = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\"\n    android:paddingStart=\"4dp\" />\n";
    for m in ["app", "lib"] {
        write(&dir, &format!("{m}/src/main/AndroidManifest.xml"), manifest);
        write(&dir, &format!("{m}/src/main/res/layout/{m}.xml"), layout);
    }
    dir
}

fn run(dir: &Path, toml: Option<&str>) -> (Vec<(String, String)>, Vec<String>) {
    let mut cfg = match toml {
        Some(t) => {
            write(dir, "greenlight.toml", t);
            Config::load(dir.to_path_buf(), &dir.join("greenlight.toml")).unwrap()
        }
        None => Config::new(dir.to_path_buf()),
    };
    cfg.detekt_enabled = false;
    cfg.only = vec!["RtlCompat".into()];
    cfg.exclude.push("greenlight.toml".into());
    let engine = Engine::new(cfg);
    let run = engine.run();
    let mut got: Vec<(String, String)> = run.findings.iter().map(|f| (run.files[f.file as usize].rel.clone(), f.msg.clone())).collect();
    got.sort();
    let notes = engine.notes.lock().unwrap().clone();
    (got, notes)
}

#[test]
fn a_modules_min_sdk_comes_from_lint_modules_where_its_script_says_none() {
    let dir = project("min-sdk");
    // lib's minSdk is unknown: the check is silent there, and the run says so once.
    let (got, notes) = run(&dir, None);
    assert_eq!(got.iter().map(|(f, _)| f.as_str()).collect::<Vec<_>>(), vec!["app/src/main/res/layout/app.xml"]);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("minSdk is not known for 1 Android module (lib): RtlCompat report nothing there"), "{}", notes[0]);

    // `[[lint.modules]]` gives lib the level its convention plugin sets: the same as app's script
    // gives the same finding. The first table naming a module is its.
    let (got, notes) = run(&dir, Some("[[lint.modules]]\npath = [\"lib\", \":app\"]\nmin-sdk = 16\n\n[[lint.modules]]\npath = \"*\"\nmin-sdk = 30\n"));
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0].1, got[1].1, "the same level gives the same message: {got:?}");
    assert!(notes.is_empty(), "{notes:?}");

    // A level at API 17 or above: nothing to report in lib; app's own script wins over a table
    // that names every module.
    let (got, _) = run(&dir, Some("[[lint.modules]]\npath = \"*\"\nmin-sdk = 17\n"));
    assert_eq!(got.iter().map(|(f, _)| f.as_str()).collect::<Vec<_>>(), vec!["app/src/main/res/layout/app.xml"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_modules_tables_are_checked_when_read() {
    let dir = temp_dir("errors");
    let load = |t: &str| {
        write(&dir, "greenlight.toml", t);
        Config::load(dir.clone(), &dir.join("greenlight.toml"))
    };
    let err = load("[[lint.modules]]\nmin-sdk = 17\n").err().unwrap();
    assert!(err.ends_with(":1: [[lint.modules]] has no `path`: it would name no module"), "{err}");
    let err = load("[[lint.modules]]\npath = \"app\"\nmin-sdk = x\n").err().unwrap();
    assert!(err.ends_with(":3: [[lint.modules]] min-sdk must be a number"), "{err}");
    let err = load("[[lint.modules]]\npath = \"app\"\nsdk = 3\n").err().unwrap();
    assert!(err.contains("unknown key `sdk` in [[lint.modules]]"), "{err}");
    let err = load("[[lint.modules]]\npath = \"app\"\npath = \"lib\"\n").err().unwrap();
    assert!(err.contains("duplicate key `path` in [[lint.modules]]"), "{err}");
    let cfg = load("[lint]\nmin-sdk = 17\n\n[[lint.modules]]\npath = \"feature/*\"\ndisable = [\"A\"]\nconfig = \"lint/f.xml\"\n\n[ktlint]\nenabled = true\n").unwrap();
    assert!(cfg.min_sdk_known && cfg.ktlint_enabled);
    let m = cfg.lint_module("feature/home").unwrap();
    assert_eq!((m.opts.disable.clone(), m.opts.lint_config.clone()), (vec!["A".to_string()], vec!["lint/f.xml".to_string()]));
    assert!(cfg.lint_module("feature").is_none() && cfg.lint_module("app").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// lint analyses only Android modules: a lint finding in a module that applies no Android plugin
/// is dropped (`Engine::run_one`), which takes the plugins each module applies from its build
/// script. Those are read whenever a lint rule is on, not only when a project check is: here two
/// modules and no settings or root build script, with `lib` a Kotlin JVM module. `HardcodedText`
/// alone (no project check) once reported in `lib` too.
#[test]
fn lint_findings_stay_in_android_modules_without_a_project_check() {
    let dir = temp_dir("android-only");
    write(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write(&dir, "lib/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    for m in ["app", "lib"] {
        write(&dir, &format!("{m}/src/main/res/layout/main.xml"), "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Hello\" />\n");
    }
    let run = |only: &[&str]| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = only.iter().map(|s| s.to_string()).collect();
        let run = Engine::new(cfg).run();
        let mut got: Vec<String> = run.findings.iter().map(|f| format!("{} {}", run.files[f.file as usize].rel, run.metas[f.rule as usize].id)).collect();
        got.sort();
        got
    };
    assert_eq!(run(&["HardcodedText"]), ["app/src/main/res/layout/main.xml HardcodedText"]);
    // With a project check on as well: the same, as before.
    assert_eq!(
        run(&["HardcodedText", "UnusedResources"]),
        ["app/src/main/res/layout/main.xml HardcodedText", "app/src/main/res/layout/main.xml UnusedResources"]
    );
    // A project with no Android module keeps every lint finding: nothing says which are lint's.
    write(&dir, "app/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    assert_eq!(run(&["HardcodedText"]), ["app/src/main/res/layout/main.xml HardcodedText", "lib/src/main/res/layout/main.xml HardcodedText"]);
    let _ = std::fs::remove_dir_all(&dir);
}
