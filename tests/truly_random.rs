//! Dedicated tests for `TrulyRandom` (`src/rules/lint/truly_random.rs`):
//! - Exact parity with real Android lint 9.6 across all `tests/fixtures/lint/truly_random/*` cases.
//! - Gradle `build/classes` and `build/tmp/kotlin-classes` discovery, test-variant filtering,
//!   and multi-module `minSdk` / `NativeCrypto` workaround scoping.

use greenlight::config::Config;
use greenlight::engine::Engine;
use greenlight::oracle;
use greenlight::rules::Severity;
use std::fs;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-truly-random-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_truly_random(root: &Path) -> Vec<(String, u32, u32, String)> {
    let mut cfg = Config::new(root.to_path_buf());
    cfg.detekt_enabled = false;
    cfg.only = vec!["TrulyRandom".into()];
    cfg.exclude.push("expected.xml".into());
    let run = Engine::new(cfg).run();
    run.findings
        .iter()
        .map(|f| (run.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone()))
        .collect()
}

#[test]
fn truly_random_registered_with_expected_metadata() {
    let known = greenlight::rules::lint::known();
    let (meta, implemented) = known
        .iter()
        .find(|(m, _)| m.id == "TrulyRandom")
        .expect("TrulyRandom missing from known lint rules");
    assert!(*implemented);
    assert!(meta.default_active);
    assert_eq!(meta.set, "Security");
    assert_eq!(meta.severity, Severity::Warning);
    assert!(
        !greenlight::rules::lint::unported().iter().any(|(id, _)| *id == "TrulyRandom"),
        "TrulyRandom should not be in unported()"
    );
}

#[test]
fn truly_random_fixtures_match_lint_96() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint/truly_random");
    let mut cases: Vec<PathBuf> = fs::read_dir(&base)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("expected.xml").is_file())
        .collect();
    cases.sort();
    assert!(cases.len() >= 10, "expected at least 10 truly_random fixtures, got {}", cases.len());

    let mut failures = Vec::new();
    for case in cases {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let mut cfg = Config::new(case.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["TrulyRandom".into()];
        cfg.exclude.push("expected.xml".into());
        let expected = oracle::read_lint(&case.join("expected.xml"), &case, Some("")).unwrap();
        let engine = Engine::new(cfg);
        let run = engine.run();
        let active = |id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| m.id == id && st.active);
        let table = oracle::compare(&run, &expected, &active, false);
        for (rule, p) in &table {
            if !p.exact() {
                failures.push(format!(
                    "{name}/{rule}: both={} missed={} extra={} col_ok={} msg_ok={} sev_ok={} missed={:?} extra={:?}",
                    p.both, p.missed, p.extra, p.same_col, p.same_msg, p.same_sev, p.missed_examples, p.extra_examples
                ));
            }
        }
    }
    assert!(failures.is_empty(), "TrulyRandom fixture mismatches:\n{}", failures.join("\n"));
}

#[test]
fn gradle_class_dirs_and_test_variant_filtering() {
    let fixture_base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint/truly_random");
    let basic_class = fs::read(fixture_base.join("basic_kt/bin/classes/test/pkg/Basic.class")).unwrap();
    let basic_kt = fs::read_to_string(fixture_base.join("basic_kt/src/test/pkg/Basic.kt")).unwrap();

    // 1. Kotlin classes under `build/tmp/kotlin-classes/debug` map back to `src/main/kotlin`.
    let dir = temp_dir("gradle-kotlin-classes");
    fs::create_dir_all(dir.join("app/src/main/kotlin/test/pkg")).unwrap();
    fs::create_dir_all(dir.join("app/build/tmp/kotlin-classes/debug/test/pkg")).unwrap();
    fs::create_dir_all(dir.join("app/build/tmp/kotlin-classes/debugUnitTest/test/pkg")).unwrap();
    fs::write(dir.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    fs::write(
        dir.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 16 } }\n",
    )
    .unwrap();
    fs::write(dir.join("app/src/main/kotlin/test/pkg/Basic.kt"), &basic_kt).unwrap();
    fs::write(dir.join("app/build/tmp/kotlin-classes/debug/test/pkg/Basic.class"), &basic_class).unwrap();
    fs::write(dir.join("app/build/tmp/kotlin-classes/debugUnitTest/test/pkg/Basic.class"), &basic_class).unwrap();

    let got = run_truly_random(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(got.len(), 1, "expected 1 finding, got {got:?}");
    assert_eq!(got[0].0, "app/src/main/kotlin/test/pkg/Basic.kt");
    assert_eq!((got[0].1, got[0].2), (7, 16));

    // 2. Test-only compiled classes (`build/classes/java/test` and `build/tmp/kotlin-classes/debugUnitTest`) are ignored.
    let dir_test = temp_dir("gradle-test-only");
    fs::create_dir_all(dir_test.join("app/build/classes/java/test/test/pkg")).unwrap();
    fs::create_dir_all(dir_test.join("app/build/tmp/kotlin-classes/debugUnitTest/test/pkg")).unwrap();
    fs::write(dir_test.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    fs::write(
        dir_test.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 16 } }\n",
    )
    .unwrap();
    fs::write(dir_test.join("app/build/classes/java/test/test/pkg/Basic.class"), &basic_class).unwrap();
    fs::write(dir_test.join("app/build/tmp/kotlin-classes/debugUnitTest/test/pkg/Basic.class"), &basic_class).unwrap();

    let got_test = run_truly_random(&dir_test);
    let _ = fs::remove_dir_all(&dir_test);
    assert!(got_test.is_empty(), "test variant .class files must be ignored, got {got_test:?}");

    // 3. `build/classes/java/main` without source falls back to the `.class` file itself.
    let dir_cls = temp_dir("gradle-build-classes");
    fs::create_dir_all(dir_cls.join("app/build/classes/java/main/test/pkg")).unwrap();
    fs::write(dir_cls.join("settings.gradle.kts"), "include(\":app\")\n").unwrap();
    fs::write(
        dir_cls.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 16 } }\n",
    )
    .unwrap();
    fs::write(dir_cls.join("app/build/classes/java/main/test/pkg/Basic.class"), &basic_class).unwrap();

    let got_cls = run_truly_random(&dir_cls);
    let _ = fs::remove_dir_all(&dir_cls);
    assert_eq!(got_cls.len(), 1, "expected 1 finding, got {got_cls:?}");
    assert_eq!(got_cls[0].0, "app/build/classes/java/main/test/pkg/Basic.class");
    assert_eq!((got_cls[0].1, got_cls[0].2), (0, 0));
}

#[test]
fn gradle_multi_module_min_sdk_and_native_crypto_workaround() {
    let fixture_base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint/truly_random");
    let basic_class = fs::read(fixture_base.join("basic_kt/bin/classes/test/pkg/Basic.class")).unwrap();
    let fix_class = fs::read(fixture_base.join("native_crypto_fix/bin/classes/test/pkg/Z.class")).unwrap();

    // 1. `:app` (minSdk 21) depending on `:lib` (minSdk 16) -> main project minSdk >= 19, silent.
    let dir_hi = temp_dir("multi-mod-hi");
    fs::create_dir_all(dir_hi.join("app/src/main")).unwrap();
    fs::create_dir_all(dir_hi.join("lib/build/classes/kotlin/main/test/pkg")).unwrap();
    fs::write(dir_hi.join("settings.gradle.kts"), "include(\":app\", \":lib\")\n").unwrap();
    fs::write(
        dir_hi.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21 } }\ndependencies { implementation(project(\":lib\")) }\n",
    )
    .unwrap();
    fs::write(
        dir_hi.join("lib/build.gradle.kts"),
        "plugins { id(\"com.android.library\") }\nandroid { defaultConfig { minSdk = 16 } }\n",
    )
    .unwrap();
    fs::write(dir_hi.join("lib/build/classes/kotlin/main/test/pkg/Basic.class"), &basic_class).unwrap();

    let got_hi = run_truly_random(&dir_hi);
    let _ = fs::remove_dir_all(&dir_hi);
    assert!(got_hi.is_empty(), "app with minSdk 21 should suppress lib TrulyRandom, got {got_hi:?}");

    // 2. `:app` (minSdk 16) calling SecureRandom(), `:lib` applying NativeCrypto workaround -> silent.
    let dir_fix = temp_dir("multi-mod-fix");
    fs::create_dir_all(dir_fix.join("app/build/tmp/kotlin-classes/debug/test/pkg")).unwrap();
    fs::create_dir_all(dir_fix.join("lib/build/tmp/kotlin-classes/debug/test/pkg")).unwrap();
    fs::write(dir_fix.join("settings.gradle.kts"), "include(\":app\", \":lib\")\n").unwrap();
    fs::write(
        dir_fix.join("app/build.gradle.kts"),
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 16 } }\ndependencies { implementation(project(\":lib\")) }\n",
    )
    .unwrap();
    fs::write(
        dir_fix.join("lib/build.gradle.kts"),
        "plugins { id(\"com.android.library\") }\nandroid { defaultConfig { minSdk = 16 } }\n",
    )
    .unwrap();
    fs::write(dir_fix.join("app/build/tmp/kotlin-classes/debug/test/pkg/Basic.class"), &basic_class).unwrap();
    fs::write(dir_fix.join("lib/build/tmp/kotlin-classes/debug/test/pkg/Z.class"), &fix_class).unwrap();

    let got_fix = run_truly_random(&dir_fix);
    let _ = fs::remove_dir_all(&dir_fix);
    assert!(got_fix.is_empty(), "NativeCrypto workaround in :lib should suppress :app TrulyRandom, got {got_fix:?}");
}
