//! Integration tests for `.greenlight/model`-backed lint checks:
//! - `MissingPermission` in Gradle multi-module projects (merged project + AAR library manifests,
//!   `tools:node="remove"`, and safe fallback to silent when manifest info is absent/missing).
//! - `AppCompatResource` per-module transitive `Model::depends_on`, and `UnusedAttribute`'s
//!   AppCompat exemption for gradients and `fillType` by it.
//! - `CredentialDependency` via `Model::depends_on` + `Model::module_manifests` + `minSdk`.
//! - `AppBundleLocaleChanges` with Gradle `bundle { language { enableSplit = false } }` and
//!   partial-analysis suppression.
//! - `PictureInPictureIssue` detecting PiP activities merged from external AAR manifests.

use greenlight::config::Config;
use greenlight::engine::Engine;
use greenlight::model::{key, Artifact, Model, Module, SourceDir, MODEL_FILE};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "support/jar.rs"]
mod jar_support;
use jar_support::{class_file, jar};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-model-lint-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(root: &Path, rel: &str, content: &str) -> PathBuf {
    let p = root.join(rel);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&p, content).unwrap();
    p
}

/// A detector class whose `<clinit>` creates an issue as Kotlin 2 compiles
/// `Issue.create(id = "…", …)`: `getstatic Issue.Companion; astore_0; aload_0; ldc "<id>"; …`.
fn detector_class(id: &str) -> Vec<u8> {
    let utf8 = |s: &str| {
        let mut v = vec![1u8];
        v.extend((s.len() as u16).to_be_bytes());
        v.extend(s.as_bytes());
        v
    };
    let refs = |tag: u8, a: u16, b: u16| {
        let mut v = vec![tag];
        v.extend(a.to_be_bytes());
        v.extend(b.to_be_bytes());
        v
    };
    let one = |tag: u8, a: u16| {
        let mut v = vec![tag];
        v.extend(a.to_be_bytes());
        v
    };
    let pool: Vec<Vec<u8>> = vec![
        utf8("test/FooDetector"),                                         // 1
        one(7, 1),                                                         // 2
        utf8("java/lang/Object"),                                          // 3
        one(7, 3),                                                         // 4
        utf8("com/android/tools/lint/detector/api/Issue"),                 // 5
        one(7, 5),                                                         // 6
        utf8("Companion"),                                                 // 7
        utf8("Lcom/android/tools/lint/detector/api/Issue$Companion;"),     // 8
        refs(12, 7, 8),                                                    // 9
        refs(9, 6, 9),                                                     // 10
        utf8("<clinit>"),                                                  // 11
        utf8("()V"),                                                       // 12
        utf8("Code"),                                                      // 13
        utf8(id),                                                          // 14
        one(8, 14),                                                        // 15
    ];
    let mut c = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 61];
    c.extend(((pool.len() + 1) as u16).to_be_bytes());
    for e in &pool {
        c.extend(e);
    }
    c.extend([0x00, 0x21, 0, 2, 0, 4, 0, 0, 0, 0]); // access, this, super, interfaces, fields
    c.extend(1u16.to_be_bytes()); // methods
    let code: &[u8] = &[0xb2, 0, 10, 0x4b, 0x2a, 0x12, 15, 0x57, 0x57, 0xb1];
    c.extend([0x00, 0x08, 0, 11, 0, 12, 0, 1, 0, 13]);
    c.extend(((12 + code.len()) as u32).to_be_bytes());
    c.extend([0, 2, 0, 1]);
    c.extend((code.len() as u32).to_be_bytes());
    c.extend(code);
    c.extend([0, 0, 0, 0]); // exception table, attributes
    c.extend(0u16.to_be_bytes()); // class attributes
    c
}

#[test]
fn a_library_check_runs_where_a_modules_lint_jar_has_the_issue() {
    let dir = temp_dir("lint-jar-gate");
    write_file(&dir, "settings.gradle.kts", "include(\":new\", \":old\", \":unsaid\")\n");
    let src = "package p\n\nimport androidx.compose.runtime.Composable\nimport java.util.Locale\n\n@Composable\nfun F() {\n    val a = Locale.getDefault()\n}\n";
    for m in ["new", "old", "unsaid"] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.library\") }\n");
        write_file(&dir, &format!("{m}/src/main/kotlin/p/F.kt"), src);
    }
    // Compose UI 1.11 and later ship NonObservableLocale; 1.10 does not.
    let new_jar = write_file(&dir, "jars/ui-1.13/lint.jar", "");
    std::fs::write(&new_jar, jar(&[("test/FooDetector.class", detector_class("NonObservableLocale"))])).unwrap();
    let old_jar = write_file(&dir, "jars/ui-1.10/lint.jar", "");
    std::fs::write(&old_jar, jar(&[("test/FooDetector.class", detector_class("ModifierParameter"))])).unwrap();
    assert_eq!(greenlight::classpath::lint_jar_ids(&new_jar).unwrap().0, vec!["NonObservableLocale".to_string()]);

    let module = |name: &str, jars: Option<Vec<usize>>| Module { path: format!(":{name}"), dir: name.into(), kind: Some("lib".into()), lint_jars: jars, ..Module::default() };
    let model = Model {
        key: key::staleness_key(&dir),
        lint_jars: vec![
            Artifact { coordinates: "androidx.compose.ui:ui-android:1.10.0".into(), path: old_jar.clone() },
            Artifact { coordinates: "androidx.compose.ui:ui-android:1.13.0".into(), path: new_jar.clone() },
        ],
        modules: vec![module("new", Some(vec![1])), module("old", Some(vec![0])), module("unsaid", None)],
        ..Model::default()
    };
    let run = |model: Option<Model>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["NonObservableLocale".into()];
        cfg.model = model.map(Arc::new);
        let run = Engine::new(cfg).run();
        let mut got: Vec<String> = run.findings.iter().map(|f| run.files[f.file as usize].rel.clone()).collect();
        got.sort();
        got
    };
    // Kept where the module's lint.jar has the issue, and where the model does not say.
    assert_eq!(run(Some(model)), vec!["new/src/main/kotlin/p/F.kt", "unsaid/src/main/kotlin/p/F.kt"]);
    // Without a model, as before.
    assert_eq!(run(None).len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The checks of build scripts that ship in a library run where the model has the library, with its
/// lint.jar, on the debug classpath, whatever the script declares (recorded with the real lint, one
/// module each, in `tests/fixtures/lint/androidx_activity_fragment/*gradle_fragment_testing`).
#[test]
fn a_librarys_build_script_check_runs_where_the_debug_classpath_has_its_lint_jar() {
    const FRAGMENT: &str = "FragmentGradleConfiguration";
    const COMPOSE: &str = "TestManifestGradleConfiguration";
    const KEEP: &str = "MissingKeepAnnotationPlugin";
    let dir = temp_dir("library-gradle");
    let libraries = [
        ("androidx.fragment:fragment-testing:1.9.2", FRAGMENT),
        ("androidx.fragment:fragment-testing-manifest:1.9.2", FRAGMENT),
        ("androidx.compose.ui:ui-test-manifest:1.13.1", COMPOSE),
        ("androidx.annotation.keep:keep-android:1.0.0-alpha01", KEEP),
    ];
    let artifacts = |what: &str| -> Vec<Artifact> {
        let file = |i: usize, c: &str| Artifact { coordinates: c.into(), path: dir.join(format!("jars/{i}/{what}")) };
        libraries.iter().enumerate().map(|(i, (c, _))| file(i, c)).collect()
    };
    for (i, (_, id)) in libraries.iter().enumerate() {
        std::fs::write(write_file(&dir, &format!("jars/{i}/lint.jar"), ""), jar(&[("test/FooDetector.class", detector_class(id))])).unwrap();
        write_file(&dir, &format!("jars/{i}/AndroidManifest.xml"), "<manifest/>\n");
    }
    // Every statement the four checks look at, none on the debug classpath by itself.
    let script = "plugins { id(\"com.android.library\") }\n\
        dependencies {\n\
        \x20   androidTestImplementation(\"androidx.fragment:fragment-testing:1.9.2\")\n\
        \x20   androidTestImplementation(\"androidx.fragment:fragment-testing-manifest:1.9.2\")\n\
        \x20   androidTestImplementation(\"androidx.compose.ui:ui-test-manifest:1.13.1\")\n\
        \x20   androidTestImplementation(\"androidx.annotation.keep:keep:1.0.0-alpha01\")\n\
        }\n";
    // Per module: the libraries on its debug and release runtime classpaths, `None` when the model
    // does not say, and lint's findings by line.
    type Classpaths = Option<(&'static [usize], &'static [usize])>;
    let modules: [(&str, Classpaths, &[(u32, &str)]); 10] = [
        ("all", Some((&[0, 1, 2, 3], &[])), &[(3, FRAGMENT), (4, FRAGMENT), (4, FRAGMENT), (5, COMPOSE), (6, KEEP)]),
        ("testing", Some((&[0], &[0])), &[(3, FRAGMENT), (4, FRAGMENT)]),
        ("manifest", Some((&[1], &[])), &[(4, FRAGMENT)]),
        ("keep", Some((&[3], &[])), &[(6, KEEP)]),
        ("release", Some((&[], &[0, 1, 2, 3])), &[]),
        // lint may analyse the release variant (`testBuildType`, below).
        ("other-variant", Some((&[0, 1, 2, 3], &[])), &[]),
        ("other-variant-too", Some((&[0, 1], &[1])), &[(4, FRAGMENT)]),
        // So may a plugin greenlight does not know have it.
        ("plugin", Some((&[0, 1, 2, 3], &[])), &[]),
        ("nothing", Some((&[], &[])), &[]),
        ("unsaid", None, &[]),
    ];
    let include: String = modules.iter().map(|(m, _, _)| format!("include(\":{m}\")\n")).collect();
    write_file(&dir, "settings.gradle.kts", &include);
    for (m, _, _) in &modules {
        let variant = match *m {
            "plugin" => "apply(plugin = \"tests\")\n",
            _ if m.starts_with("other-variant") => "android { testBuildType = \"release\" }\n",
            _ => "",
        };
        write_file(&dir, &format!("{m}/build.gradle.kts"), &format!("{script}{variant}"));
    }
    let module = |m: &str, on: &Classpaths| Module {
        path: format!(":{m}"),
        dir: m.into(),
        kind: Some("lib".into()),
        lint_jars: on.map(|(debug, release)| (0..libraries.len()).filter(|i| debug.contains(i) || release.contains(i)).collect()),
        manifests: on.map_or(Vec::new(), |(debug, release)| {
            vec![("debugRuntimeClasspath".to_string(), debug.to_vec()), ("releaseRuntimeClasspath".to_string(), release.to_vec())]
        }),
        ..Module::default()
    };
    let model = Model {
        key: key::staleness_key(&dir),
        lint_jars: artifacts("lint.jar"),
        lib_manifests: artifacts("AndroidManifest.xml"),
        modules: modules.iter().map(|(m, on, _)| module(m, on)).collect(),
        ..Model::default()
    };
    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec![FRAGMENT.into(), COMPOSE.into(), KEEP.into()];
    cfg.model = Some(Arc::new(model));
    let run = Engine::new(cfg).run();
    for (m, _, expected) in &modules {
        let script = format!("{m}/build.gradle.kts");
        let mut got: Vec<(u32, &str)> = run.findings.iter().filter(|f| run.files[f.file as usize].rel == script).map(|f| (f.line, run.metas[f.rule as usize].id)).collect();
        got.sort();
        assert_eq!(&got[..], *expected, "{m}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn issue_ids_a_jar_builds_at_run_time_are_read_from_their_stem() {
    // annotation-experimental creates `"UnsafeOptInUsage" + level`: no class holds the ids whole,
    // and the lint.jar gate turned both checks off in every module (HomeSafe: 0 of lint's 96).
    let dir = temp_dir("runtime-ids");
    let ae = write_file(&dir, "jars/annotation-experimental-1.5.0/lint.jar", "");
    // As Kotlin compiles `"UnsafeOptInUsage$level"`: a `makeConcatWithConstants` recipe.
    std::fs::write(&ae, jar(&[("androidx/annotation/experimental/lint/ExperimentalDetector.class", detector_class("UnsafeOptInUsage\u{1}"))])).unwrap();
    let (issues, names) = greenlight::classpath::lint_jar_ids(&ae).unwrap();
    assert_eq!(issues, vec!["UnsafeOptInUsageError".to_string(), "UnsafeOptInUsageWarning".to_string()]);
    assert!(names.contains("UnsafeOptInUsageError") && names.contains("UnsafeOptInUsageWarning"), "{names:?}");
    let other = write_file(&dir, "jars/other/lint.jar", "");
    std::fs::write(&other, jar(&[("test/FooDetector.class", detector_class("WrongRequiresOptIn"))])).unwrap();
    assert_eq!(greenlight::classpath::lint_jar_ids(&other).unwrap().0, vec!["WrongRequiresOptIn".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_builds_own_lint_checks_are_listed_and_noted() {
    let dir = temp_dir("own-lint-checks");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":lint-rules\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\ndependencies { lintChecks(project(\":lint-rules\")) }\n");
    write_file(&dir, "app/src/main/res/layout/a.xml", "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Hello\" />\n");
    write_file(&dir, "lint-rules/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    write_file(&dir, "lint-rules/src/main/java/x/Ours.kt", "val ISSUE = Issue.create(\n    id = \"OurOwnIssue\",\n    briefDescription = \"Ours\",\n)\n");
    let slack = write_file(&dir, "jars/slack-lint-checks.jar", "");
    std::fs::write(&slack, jar(&[("slack/Detector.class", detector_class("DoNotMockAnything"))])).unwrap();
    // `lintChecks files('libs/checks.jar')`, as a model of greenlight 0.4.0 has it: no declared record.
    let local = write_file(&dir, "app/libs/checks.jar", "");
    std::fs::write(&local, jar(&[("x/Detector.class", detector_class("OurLocalIssue"))])).unwrap();
    let model = Model {
        key: key::staleness_key(&dir),
        modules: vec![
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                declared: vec![
                    ("lintChecks".into(), "project".into(), ":lint-rules".into()),
                    ("lintChecks".into(), "module".into(), "com.slack.lint:slack-lint-checks:0.9.0".into()),
                    ("detektPlugins".into(), "module".into(), "io.nlopez.compose.rules:detekt:0.6.2".into()),
                ],
                lint_check_jars: vec![
                    Artifact { coordinates: "com.slack.lint:slack-lint-checks:0.9.0".into(), path: slack.clone() },
                    Artifact { coordinates: "file:checks.jar".into(), path: local.clone() },
                ],
                ..Module::default()
            },
            Module { path: ":lint-rules".into(), dir: "lint-rules".into(), ..Module::default() },
        ],
        ..Model::default()
    };
    let inventory = greenlight::lintjars::print_inventory(&model, &dir);
    assert!(inventory.contains(":app\tlintChecks\t:lint-rules\tlint-rules\n  not ported 1: OurOwnIssue\n"), "{inventory}");
    assert!(inventory.contains(&format!(":app\tlintChecks\tcom.slack.lint:slack-lint-checks:0.9.0\t{}\n  not ported 1: DoNotMockAnything\n", slack.display())), "{inventory}");
    assert!(inventory.contains(&format!(":app\tlintChecks/lintPublish\tfile:checks.jar\t{}\n  not ported 1: OurLocalIssue\n", local.display())), "{inventory}");
    assert!(!inventory.contains("detektPlugins"), "{inventory}");

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["HardcodedText".into()];
    cfg.model = Some(Arc::new(model));
    let engine = Engine::new(cfg);
    let run = engine.run();
    assert_eq!(run.findings.len(), 1);
    let notes = engine.notes.lock().unwrap().clone();
    assert_eq!(
        notes,
        vec!["the build adds lint checks of its own (lintChecks/lintPublish: :lint-rules (1 issues), com.slack.lint:slack-lint-checks:0.9.0 (1 issues), file:checks.jar (1 issues)); greenlight does not run them, so their issues are reported only through `[import] lint` (`greenlight model --lint-jars` lists their ids)".to_string()]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn app_compat_resource_uses_model_depends_on_per_module() {
    let dir = temp_dir("appcompat-res");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":plain\", \":unknown\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(&dir, "plain/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(&dir, "unknown/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");

    let menu = r#"<menu xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:app="http://schemas.android.com/apk/res-auto">
    <item
        android:id="@+id/a"
        android:showAsAction="always"
        app:actionViewClass="android.widget.SearchView" />
</menu>
"#;
    write_file(&dir, "app/src/main/res/menu/main.xml", menu);
    write_file(&dir, "app/src/main/res/menu-v14/main.xml", menu);
    write_file(&dir, "plain/src/main/res/menu/main.xml", menu);
    write_file(&dir, "unknown/src/main/res/menu/main.xml", menu);

    let model = Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "androidx.appcompat:appcompat:1.7.0".into(), path: dir.join("appcompat.jar") },
            Artifact { coordinates: "org.jetbrains.kotlin:kotlin-stdlib:2.4.21".into(), path: dir.join("stdlib.jar") },
        ],
        modules: vec![
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                classpaths: vec![("debugCompileClasspath".into(), vec![0, 1])],
                ..Module::default()
            },
            Module {
                path: ":plain".into(),
                dir: "plain".into(),
                kind: Some("lib".into()),
                classpaths: vec![("debugCompileClasspath".into(), vec![1])],
                ..Module::default()
            },
            Module {
                path: ":unknown".into(),
                dir: "unknown".into(),
                kind: Some("lib".into()),
                ..Module::default()
            },
        ],
        ..Model::default()
    };

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["AppCompatResource".into()];
    cfg.model = Some(Arc::new(model));
    let run = Engine::new(cfg).run();
    let got: Vec<(String, u32, String)> = run
        .findings
        .iter()
        .map(|f| (run.files[f.file as usize].rel.clone(), f.line, f.msg.clone()))
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "app/src/main/res/menu/main.xml".into(),
                5,
                "Should use `app:showAsAction` with the appcompat library with `xmlns:app=\"http://schemas.android.com/apk/res-auto\"`".into(),
            ),
            (
                "plain/src/main/res/menu/main.xml".into(),
                6,
                "Should use `android:actionViewClass` when not using the appcompat library".into(),
            ),
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn credential_dependency_uses_model_and_library_manifests() {
    let dir = temp_dir("cred-dep");
    write_file(&dir, "settings.gradle.kts", "include(\":app_bad\", \":app_ok_auth\", \":app_ok_min34\", \":app_ok_wear\", \":lib\")\n");
    for m in ["app_bad", "app_ok_auth", "app_ok_min34", "app_ok_wear"] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
        write_file(
            &dir,
            &format!("{m}/src/main/AndroidManifest.xml"),
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application android:label=\"App\" />\n</manifest>\n",
        );
    }
    write_file(&dir, "lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(
        &dir,
        "lib/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application />\n</manifest>\n",
    );
    let wear_aar_manifest = write_file(
        &dir,
        "aar-cache/wear/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <uses-feature android:name=\"android.hardware.type.watch\" />\n</manifest>\n",
    );

    let model = Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "androidx.credentials:credentials:1.3.0".into(), path: dir.join("cred.jar") },
            Artifact { coordinates: "androidx.credentials:credentials-play-services-auth:1.3.0".into(), path: dir.join("cred-auth.jar") },
        ],
        lib_manifests: vec![Artifact { coordinates: "androidx.wear:wear:1.3.0".into(), path: wear_aar_manifest }],
        modules: vec![
            Module {
                path: ":app_bad".into(),
                dir: "app_bad".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
            Module {
                path: ":app_ok_auth".into(),
                dir: "app_ok_auth".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                classpaths: vec![("debugCompileClasspath".into(), vec![0, 1])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
            Module {
                path: ":app_ok_min34".into(),
                dir: "app_ok_min34".into(),
                kind: Some("app".into()),
                min_sdk: Some(34),
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
            Module {
                path: ":app_ok_wear".into(),
                dir: "app_ok_wear".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                ..Module::default()
            },
            Module {
                path: ":lib".into(),
                dir: "lib".into(),
                kind: Some("lib".into()),
                min_sdk: Some(24),
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
        ],
        ..Model::default()
    };

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["CredentialDependency".into()];
    cfg.model = Some(Arc::new(model));
    let run = Engine::new(cfg).run();
    let got: Vec<(String, u32, u32, String)> = run
        .findings
        .iter()
        .map(|f| (run.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone()))
        .collect();
    assert_eq!(
        got,
        vec![(
            "app_bad/src/main/AndroidManifest.xml".into(),
            2,
            5,
            "This app supports Android 13 and depends on `androidx.credentials:credentials`, and so should also depend on `androidx.credentials:credentials-play-services-auth`".into(),
        )]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The target SDK checks take a module's kind from the build model, and say nothing of an
/// application with a library that may make it a Wear app, which has another required level.
#[test]
fn target_sdk_asks_the_model_for_wear_libraries() {
    let dir = temp_dir("target-sdk");
    write_file(&dir, "settings.gradle.kts", "include(\":phone\", \":wear\", \":lib\", \":watch\")\n");
    let script = |plugin: &str| format!("plugins {{ id(\"{plugin}\") }}\nandroid {{ defaultConfig {{ targetSdk = 29 }} }}\n");
    for m in ["phone", "wear", "lib"] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), &script("com.example.convention"));
    }
    write_file(&dir, "watch/build.gradle.kts", "plugins { id(\"com.example.convention\") }\nandroid { }\n");
    let manifest = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <uses-feature android:name=\"android.hardware.type.watch\" />\n</manifest>\n";
    write_file(&dir, "watch/src/main/AndroidManifest.xml", manifest);
    let watch = write_file(&dir, "aar-cache/watch/AndroidManifest.xml", manifest);
    let module = |name: &str, kind: &str, manifests: Vec<usize>| Module {
        path: format!(":{name}"),
        dir: name.into(),
        kind: Some(kind.into()),
        manifests: vec![("debugRuntimeClasspath".into(), manifests)],
        ..Module::default()
    };
    let new_model = || Model {
        key: key::staleness_key(&dir),
        lib_manifests: vec![Artifact { coordinates: "com.example:watch:1.0".into(), path: watch.clone() }],
        modules: vec![module("phone", "app", vec![]), module("wear", "app", vec![0]), module("lib", "lib", vec![0]), module("watch", "lib", vec![])],
        ..Model::default()
    };
    let model = Arc::new(new_model());
    let run = |model: Option<&Arc<Model>>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["ExpiredTargetSdkVersion".into()];
        cfg.model = model.cloned();
        let r = Engine::new(cfg).run();
        r.findings.iter().map(|f| format!("{}:{}:{} {}", r.files[f.file as usize].rel, f.line, f.col, f.msg)).collect::<Vec<_>>()
    };
    // A library's own manifest is not merged with those of its dependencies.
    let expired = |m: &str| format!("{m}/build.gradle.kts:2:27 Google Play requires that apps target API level 33 or higher.");
    assert_eq!(run(Some(&model)), [expired("lib"), expired("phone")]);
    // One that does not know the libraries is as good as none: not resolved, not asked for, or gone.
    let without = |change: &dyn Fn(&mut Model)| {
        let mut model = new_model();
        change(&mut model);
        run(Some(&Arc::new(model)))
    };
    assert_eq!(without(&|_| ()), [expired("lib"), expired("phone")]);
    assert_eq!(without(&|m| m.failed.push((":phone debugRuntimeClasspath".into(), "x".into()))), [expired("lib")]);
    assert_eq!(without(&|m| m.modules[0].manifests.clear()), [expired("lib")]);
    assert_eq!(without(&|m| { m.modules[0].manifests[0].1.push(0); m.lib_manifests[0].path = dir.join("gone.xml") }), [expired("lib")]);
    // Without it, the convention plugin may have them depend on `:watch`, or a script may.
    assert_eq!(run(None), [] as [&str; 0]);
    write_file(&dir, "phone/build.gradle.kts", &script("com.android.application"));
    assert_eq!(run(None), [expired("phone")]);
    write_file(&dir, "build.gradle.kts", "subprojects { apply(from = rootProject.file(\"wear.gradle\")) }\n");
    assert_eq!(run(None), [] as [&str; 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `LifecycleAnnotationProcessorWithJava8` goes by the model's Java source level, and without one
/// says nothing where a plugin or a script greenlight does not follow may set it.
#[test]
fn the_lifecycle_processor_is_judged_by_the_java_level() {
    let dir = temp_dir("lifecycle-java8");
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\n");
    let run = |plugin: &str, android: &str, model: Option<Option<u32>>| {
        write_file(&dir, "app/build.gradle.kts", &format!("plugins {{ {plugin} }}\nandroid {{ {android} }}\ndependencies {{ kapt(\"androidx.lifecycle:lifecycle-compiler:2.8.0\") }}\n"));
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["LifecycleAnnotationProcessorWithJava8".into()];
        cfg.model = model.map(|java_source| {
            Arc::new(Model {
                key: key::staleness_key(&dir),
                modules: vec![Module { path: ":app".into(), dir: "app".into(), kind: Some("app".into()), java_source, ..Module::default() }],
                ..Model::default()
            })
        });
        Engine::new(cfg).run().findings.iter().map(|f| (f.line, f.col)).collect::<Vec<_>>()
    };
    let (app, convention) = ("id(\"com.android.application\")", "id(\"com.example.convention\")");
    let own = "compileOptions { sourceCompatibility = JavaVersion.VERSION_17 }";
    let (found, silent) = (vec![(3, 21)], vec![]);
    // The model knows what a convention plugin sets.
    for (level, expected) in [(8, &found), (17, &found), (7, &silent), (6, &silent), (99, &silent)] {
        assert_eq!(&run(convention, "", Some(Some(level))), expected, "{level}");
    }
    // One written before the record is as good as none.
    for model in [None, Some(None)] {
        assert_eq!(run(app, "", model), found);
        assert_eq!(run(convention, "", model), silent);
        assert_eq!(run("`some-plugin`; id(\"com.android.application\")", "", model), silent);
        // A plugin may lower the level the script sets, or have an id greenlight does not read.
        assert_eq!(run(convention, own, model), silent);
        assert_eq!(run(&format!("{app}; {convention}"), own, model), silent);
        assert_eq!(run(&format!("{app}; id(libs.plugins.other.get().pluginId)"), own, model), silent);
        assert_eq!(run(convention, &format!("if (x) {{ {own} }}"), model), silent);
        assert_eq!(run(app, "compileOptions { sourceCompatibility = JavaVersion.VERSION_1_7 }", model), silent);
        assert_eq!(run(app, &format!("}}\napply(from = \"levels.gradle\")\nrun {{ {own}"), model), silent);
    }
    // Without a Java plugin, `com.android.lint` has no task.
    let lint = "id(\"com.android.lint\")";
    assert_eq!(run(lint, "", None), silent);
    assert_eq!(run(&format!("{lint}; `java-library`"), "", None), silent);
    assert_eq!(run(&format!("{lint}; id(\"java-library\")"), "", None), found);
    // A multiplatform module needs a JVM target.
    let multiplatform = |statement: &str| run(&format!("{lint}; id(\"org.jetbrains.kotlin.multiplatform\")"), &format!("}}\n{statement}\nrun {{"), None);
    for statement in ["kotlin { jvm() }", "kotlin { jvm(\"desktop\") }"] {
        assert_eq!(multiplatform(statement), [(5, 21)], "{statement}");
    }
    for statement in ["kotlin { js() }", "kotlin { if (x) { jvm() } }", "kotlin { jvm(\"android\") }", "java { sourceCompatibility = JavaVersion.VERSION_17 }"] {
        assert_eq!(multiplatform(statement), silent, "{statement}");
    }
    // What is applied, or put on the classpath, beside the `plugins { }`.
    let applying = |statement: &str| run(app, &format!("{own} }}\n{statement}\nrun {{"), None);
    for statement in ["apply(plugin = \"com.android.application\")", "buildscript { dependencies { classpath(\"com.android.tools.build:gradle:9.0.0\") } }"] {
        assert_eq!(applying(statement), [(5, 21)], "{statement}");
    }
    for statement in ["apply(from = \"jdk.gradle\")", "apply { from(\"jdk.gradle\") }", "apply(plugin = \"x\")", "pluginManager.apply(\"x\")", "buildscript { dependencies { classpath(\"com.example:levels:1\") } }"] {
        assert_eq!(applying(statement), silent, "{statement}");
    }
    // Gradle takes the Groovy script of the two.
    write_file(&dir, "app/build.gradle", "");
    assert_eq!(run(app, own, None), silent);
    std::fs::remove_file(dir.join("app/build.gradle")).unwrap();
    // Without variants lint does not run, which no model says.
    for model in [None, Some(Some(17))] {
        assert_eq!(run(app, &format!("{own} }}\nandroidComponents {{ beforeVariants {{ it.enable = false }}"), model), silent);
    }
    write_file(&dir, "known/settings.gradle.kts", "");
    // The root project's script, and one of the build's.
    let old = "subprojects { afterEvaluate { x.sourceCompatibility = JavaVersion.VERSION_1_7 } }\n";
    for (file, text, unset, set) in [
        ("build.gradle.kts", "subprojects { x.sourceCompatibility = JavaVersion.VERSION_1_8 }\n", &found, &found),
        // A level greenlight does not read may be one below 8, and come later than the module's own.
        ("build.gradle.kts", "subprojects { x.sourceCompatibility = level }\n", &silent, &silent),
        ("build.gradle.kts", "plugins { id(\"com.example.levels\") }\n", &silent, &silent),
        ("build.gradle.kts", "subprojects { afterEvaluate { lint.disable += ids } }\n", &silent, &silent),
        ("build.gradle.kts", old, &silent, &silent),
        ("buildSrc/src/main/kotlin/Levels.kt", old, &silent, &silent),
        ("buildSrc/src/main/kotlin/com/example/build/Levels.kt", old, &silent, &silent),
        ("gradle/jdk.gradle", "java.toolchain.languageVersion = JavaLanguageVersion.of(7)\n", &silent, &found),
        // The build's own `JavaVersion`.
        ("buildSrc/src/main/kotlin/JavaVersion.kt", "object JavaVersion { val VERSION_17 = old() }\n", &silent, &silent),
        // More sources, and builds outside the root.
        ("buildSrc/build.gradle.kts", "sourceSets { main { java.srcDir(\"../levels\") } }\n", &silent, &silent),
        ("settings.gradle.kts", "include(\":app\")\nincludeBuild(\"../logic\")\n", &silent, &silent),
        ("settings.gradle.kts", "include(\":app\")\nincludeBuild(\"known\")\n", &found, &found),
    ] {
        write_file(&dir, file, text);
        assert_eq!((&run(app, "", None), &run(app, own, None)), (unset, set), "{text}");
        std::fs::remove_file(dir.join(file)).unwrap();
        write_file(&dir, "settings.gradle.kts", "include(\":app\")\n");
    }
    // The settings can give the catalog another version.
    write_file(&dir, "gradle/libs.versions.toml", "[versions]\njava = \"17\"\n");
    let from_catalog = "compileOptions { sourceCompatibility = JavaVersion.toVersion(libs.versions.java.get()) }";
    assert_eq!(run(app, from_catalog, None), found);
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\ndependencyResolutionManagement { versionCatalogs { create(\"libs\") { version(\"java\", \"1.7\") } } }\n");
    assert_eq!((run(app, from_catalog, None), run(app, own, None)), (silent.clone(), found.clone()));
    // Another module's script.
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":other\")\n");
    let level = "x.compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7";
    for (text, expected) in [(format!("project(\":app\") {{ {level} }}"), &silent), (format!("project(\":app\").afterEvaluate {{ {level} }}"), &silent), (format!("dependencies {{ api(project(\":app\")) }}\n{level}"), &found)] {
        write_file(&dir, "other/build.gradle.kts", &text);
        assert_eq!(&run(app, own, None), expected, "{text}");
    }
    // `gradle lint` does not run in the projects of an included build, which the model has too.
    std::fs::remove_file(dir.join("other/build.gradle.kts")).unwrap();
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\nincludeBuild(\"known\")\n");
    assert_eq!(run(app, own, Some(Some(17))), found);
    write_file(&dir, "app/settings.gradle.kts", "");
    assert_eq!(run(app, own, Some(Some(17))), silent);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A manifest two modules share is each one's: an application that depends on the second is a Wear
/// app as well.
#[test]
fn target_sdk_counts_a_shared_manifest_for_each_module() {
    let dir = temp_dir("target-sdk-shared");
    write_file(&dir, "settings.gradle.kts", "include(\":first\", \":app\", \":watch\")\n");
    for m in ["first", "app"] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), "plugins { id(\"com.example.convention\") }\nandroid { defaultConfig { targetSdk = 31 } }\n");
    }
    write_file(&dir, "watch/build.gradle.kts", "plugins { id(\"com.example.convention\") }\nandroid { }\n");
    let manifest = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <uses-feature android:name=\"android.hardware.type.watch\" />\n</manifest>\n";
    write_file(&dir, "watch/src/main/AndroidManifest.xml", manifest);
    let source = || SourceDir { set: "main".into(), kind: "manifest".into(), path: "watch/src/main/AndroidManifest.xml".into() };
    let module = |name: &str, kind: &str| Module { path: format!(":{name}"), dir: name.into(), kind: Some(kind.into()), manifests: vec![("debugRuntimeClasspath".into(), vec![])], ..Module::default() };
    let run = |project_deps: Vec<String>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["ExpiredTargetSdkVersion".into()];
        cfg.model = Some(Arc::new(Model {
            key: key::staleness_key(&dir),
            modules: vec![
                Module { source_dirs: vec![source()], ..module("first", "app") },
                Module { project_deps, ..module("app", "app") },
                Module { source_dirs: vec![source()], ..module("watch", "lib") },
            ],
            ..Model::default()
        }));
        let r = Engine::new(cfg).run();
        r.findings.iter().map(|f| r.files[f.file as usize].rel.clone()).collect::<Vec<_>>()
    };
    assert_eq!(run(vec![":watch".into()]), [] as [&str; 0]);
    assert_eq!(run(vec![]), ["app/build.gradle.kts"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Without a build model, an application is a phone's only where no part of the build that is out of
/// sight may name the watch feature: one of these at a time (real lint takes each for a Wear app; most
/// of them together are the case `gap-target-sdk-outside`).
#[test]
fn target_sdk_is_silent_where_the_build_reaches_out_of_sight() {
    let dir = temp_dir("target-sdk-outside");
    let watch = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <uses-feature android:name=\"android.hardware.type.watch\" />\n</manifest>\n";
    let horologist = "com.google.android.horologist:horologist-compose-layout:0.8.4-alpha";
    let run = |name: &str, root: &str, settings: &str, dependency: &str, files: &[(&str, &str)]| {
        let dir = dir.join(name);
        write_file(&dir, "settings.gradle.kts", &format!("include(\":app\", \":lib\")\n{settings}\n"));
        write_file(&dir, "app/build.gradle.kts", &format!("plugins {{ id(\"com.android.application\") }}\nandroid {{ defaultConfig {{ targetSdk = 31 }} }}\ndependencies {{ {dependency} }}\n"));
        write_file(&dir, "lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\nandroid { }\n");
        for (path, text) in files {
            write_file(&dir, path, text);
        }
        let mut cfg = Config::new(dir.join(root));
        cfg.detekt_enabled = false;
        cfg.only = vec!["ExpiredTargetSdkVersion".into()];
        Engine::new(cfg).run().findings.len()
    };
    let lib = "implementation(project(\":lib\"))";
    let watched: &[(&str, &str)] = &[("lib/src/main/AndroidManifest.xml", watch)];
    // What is in sight and names it nowhere, and a watch module the application does not have.
    assert_eq!(run("phone", "", "", lib, &[]), 1);
    assert_eq!(run("beside", "", "", "", watched), 1);
    assert_eq!(run("logic", "", "pluginManagement { includeBuild(\"build-logic\") }", lib, &[("build-logic/settings.gradle.kts", ""), ("build-logic/src/main/kotlin/A.kt", "fun Project.a() = project(\":lib\")")]), 1);
    // Libraries none of whose manifests names it, files in sight and jars, a namespace.
    for (n, d) in ["\"androidx.wear:wear:1.3.0\"", "\"com.google.android.gms:play-services-wearable:19.0.0\"", "fileTree(mapOf(\"dir\" to \"libs\", \"include\" to listOf(\"*.jar\")))", "files(\"../../x.jar\")"].iter().enumerate() {
        assert_eq!(run(&format!("known-{n}"), "", "", &format!("implementation({d}) }}\nandroid {{ namespace = \"test.wear\""), &[]), 1, "{d}");
    }
    let outer = format!("[libraries]\nround = \"{horologist}\"\n");
    let shapes: &[(&str, &str, &str, &str, &[(&str, &str)])] = &[
        ("part", "app", "", lib, watched),
        ("included", "", "includeBuild(\"other\")", "implementation(\"test:wear:1.0\")", &[("other/settings.gradle.kts", ""), ("other/src/main/AndroidManifest.xml", watch)]),
        ("included-outside", "", "includeBuild(\"../other\")", "implementation(\"test:wear:1.0\")", &[]),
        ("flat", "", "includeFlat(\"wear\")", "implementation(project(\":wear\"))", &[]),
        ("moved", "", "include(\":wear\")\nproject(\":wear\").projectDir = file(\"../wear\")", "implementation(project(\":wear\"))", &[]),
        ("aar", "", "", "implementation(files(\"libs/wear.aar\"))", &[("app/libs/wear.aar", "")]),
        ("function", "", "", "implementation(wear())", &[watched[0], ("buildSrc/src/main/kotlin/Deps.kt", "fun Project.wear() = findProject(\":lib\")!!")]),
        ("hook", "", "gradle.rootProject { subprojects { dependencies.add(\"implementation\", project(\":lib\")) } }", "", watched),
        ("applied", "", "apply(from = \"more.settings.gradle.kts\")", "", &[watched[0], ("more.settings.gradle.kts", "gradle.beforeProject { dependencies.add(\"implementation\", project(\":lib\")) }")]),
        ("catalog", "", "", "implementation(outer.round)", &[("catalogs/outer.versions.toml", &outer)]),
        ("computed", "", "include(\":wear\")\nlistOf(\"wear\").forEach { project(\":$it\").projectDir = file(\"x-$it\") }", "implementation(project(\":wear\"))", &[("x-wear/build.gradle.kts", "plugins { id(\"com.android.library\") }"), ("x-wear/src/main/AndroidManifest.xml", watch), ("wear/build.gradle.kts", "plugins { id(\"com.android.library\") }")]),
        ("output", "", "", "implementation(files(\"../lib/build/outputs/aar/lib-debug.aar\"))", watched),
        ("properties", "", "", "implementation(providers.gradleProperty(\"round\").get())", &[("gradle.properties", &format!("round={horologist}\n"))]),
        ("library", "", "", "implementation(\"co.tryterra:terra-wearos:0.0.6\")", &[]),
        ("library-parts", "", "", "implementation(group = \"org.jraf\", name = \"android-wear-color-picker\", version = \"3.0.0\")", &[]),
        ("library-alias", "", "", "implementation(libs.gauge)", &[("gradle/libs.versions.toml", "[libraries]\ngauge = { group = \"org.jraf\", name = \"android-wear-color-picker\", version = \"3.0.0\" }\n")]),
        ("library-constant", "", "", "implementation(Deps.KIT)", &[("buildSrc/src/main/kotlin/Deps.kt", "object Deps { const val KIT = \"co.tryterra:terra-wearos:0.0.6\" }")]),
        ("library-settings", "", "dependencyResolutionManagement { versionCatalogs { create(\"more\") { library(\"gauge\", \"co.tryterra\", \"terra-wearos\").version(\"0.0.6\") } } }", "implementation(more.gauge)", &[]),
        ("file-outside", "", "", "implementation(files(\"../../kit.aar\"))", &[]),
        ("tree-outside", "", "", "implementation(fileTree(\"../../libs\"))", &[]),
        ("file-in-sources", "", "", "implementation(files(\"src/main/libs/kit.aar\"))", &[]),
        ("file-by-name", "", "", "implementation(files(kit))", &[]),
        ("manifest", "", "", "}\napply(from = \"wear.gradle\")\nrun {", &[("app/wear.gradle", "android.sourceSets.main.manifest { srcFile \"Wear.xml\" }")]),
    ];
    let reported: Vec<&str> = shapes.iter().filter(|(name, root, settings, dependency, files)| run(name, root, settings, dependency, files) != 0).map(|s| s.0).collect();
    assert_eq!(reported, [] as [&str; 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The model lists an included build's projects, and `gradle lint` runs none of theirs. A manifest
/// the run leaves out still makes a Wear app of the application that depends on it.
#[test]
fn target_sdk_leaves_out_included_builds_and_reads_excluded_manifests() {
    let dir = temp_dir("target-sdk-included");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":watch\")\nincludeBuild(\"other\")\n");
    write_file(&dir, "other/settings.gradle.kts", "include(\":app\")\n");
    for m in ["app", "other/app"] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 24 } }\n");
        write_file(&dir, &format!("{m}/src/main/AndroidManifest.xml"), "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application android:targetSdkVersion=\"31\" />\n</manifest>\n");
    }
    write_file(&dir, "watch/build.gradle.kts", "plugins { id(\"com.android.library\") }\nandroid { }\n");
    let watch = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <uses-feature android:name=\"android.hardware.type.watch\" />\n</manifest>\n";
    write_file(&dir, "watch/src/main/AndroidManifest.xml", watch);
    let module = |path: &str, dir: &str, kind: &str| Module {
        path: path.into(),
        dir: dir.into(),
        kind: Some(kind.into()),
        source_dirs: vec![SourceDir { set: "main".into(), kind: "manifest".into(), path: format!("{dir}/src/main/AndroidManifest.xml") }],
        ..Module::default()
    };
    let run = |project_deps: Vec<String>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["ExpiredTargetSdkVersion".into()];
        cfg.exclude = vec!["watch/**".into()];
        cfg.model = Some(Arc::new(Model {
            key: key::staleness_key(&dir),
            modules: vec![Module { project_deps, ..module(":app", "app", "app") }, module(":other:app", "other/app", "app"), module(":watch", "watch", "lib")],
            ..Model::default()
        }));
        let r = Engine::new(cfg).run();
        r.findings.iter().map(|f| r.files[f.file as usize].rel.clone()).collect::<Vec<_>>()
    };
    assert_eq!(run(vec![]), ["app/src/main/AndroidManifest.xml"]);
    assert_eq!(run(vec![":watch".into()]), [] as [&str; 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_permission_and_pip_and_locale_in_gradle_with_model() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("model_lint gradle semantic tests: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_path = Path::new(&cp);

    let dir = temp_dir("gradle-sem");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":lib\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(&dir, "lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");

    // :app declares ACCESS_NETWORK_STATE and removes VIBRATE (which the AAR declares).
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:tools="http://schemas.android.com/tools">
    <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />
    <uses-permission android:name="android.permission.VIBRATE" tools:node="remove" />
    <application android:label="App" />
</manifest>
"#,
    );
    // :lib declares BLUETOOTH (merged into :app).
    write_file(
        &dir,
        "lib/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.BLUETOOTH" />
</manifest>
"#,
    );
    // External AAR manifest declares CAMERA, VIBRATE, and a PiP activity.
    let aar_manifest = write_file(
        &dir,
        "aar-cache/camera-pip/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.CAMERA" />
    <uses-permission android:name="android.permission.VIBRATE" />
    <application>
        <activity android:name="com.lib.PipActivity" android:supportsPictureInPicture="true" />
    </application>
</manifest>
"#,
    );

    write_file(
        &dir,
        "app/src/main/java/test/pkg/AppCode.kt",
        r#"package test.pkg

import android.annotation.SuppressLint
import android.app.Activity
import android.app.PictureInPictureParams
import android.content.res.Configuration
import androidx.annotation.RequiresPermission
import java.util.Locale

object Api {
    @RequiresPermission("android.permission.ACCESS_NETWORK_STATE")
    fun needsNet() {}

    @RequiresPermission("android.permission.BLUETOOTH")
    fun needsBt() {}

    @RequiresPermission("android.permission.CAMERA")
    fun needsCamera() {}

    @RequiresPermission("android.permission.VIBRATE")
    fun needsVibrate() {}

    @RequiresPermission("android.permission.ACCESS_FINE_LOCATION")
    fun needsLoc() {}
}

class MyActivity : Activity() {
    fun useApis(config: Configuration) {
        Api.needsNet()
        Api.needsBt()
        try {
            Api.needsCamera()
        } catch (_: SecurityException) {}
        Api.needsVibrate()
        try {
            Api.needsLoc()
        } catch (_: SecurityException) {}
        enterPictureInPictureMode(PictureInPictureParams.Builder().build())
    }

    @SuppressLint("AppBundleLocaleChanges")
    fun suppressedLocale(config: Configuration) {
        config.setLocale(Locale.FRENCH)
    }

    fun realLocale(config: Configuration) {
        config.locale = Locale.GERMAN
    }
}
"#,
    );

    let model = Model {
        key: key::staleness_key(&dir),
        lib_manifests: vec![Artifact { coordinates: "com.lib:camera-pip:1.0.0".into(), path: aar_manifest.clone() }],
        modules: vec![
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                min_sdk: Some(26),
                target_sdk: Some(33),
                project_deps: vec![":lib".into()],
                manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                ..Module::default()
            },
            Module {
                path: ":lib".into(),
                dir: "lib".into(),
                kind: Some("lib".into()),
                min_sdk: Some(26),
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
        ],
        ..Model::default()
    };
    write_file(&dir, MODEL_FILE, &model.write());

    let run_checks = |only: &[&str], with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = only.iter().map(|s| s.to_string()).collect();
        cfg.read_classpath_file(cp_path);
        if with_model {
            cfg.model = Some(Arc::new(Model::parse(&std::fs::read_to_string(dir.join(MODEL_FILE)).unwrap()).unwrap()));
        }
        let run = Engine::new(cfg).run();
        run.findings
            .iter()
            .map(|f| (run.metas[f.rule as usize].id.to_string(), run.files[f.file as usize].rel.clone(), f.line, f.msg.clone()))
            .collect::<Vec<_>>()
    };

    // 1. MissingPermission with model library manifests:
    //    - needsNet (app manifest), needsBt (lib manifest), needsCamera (AAR manifest) => held!
    //    - needsVibrate (removed via tools:node="remove") and needsLoc (missing) => reported!
    let perm = run_checks(&["MissingPermission"], true);
    assert_eq!(perm.len(), 2, "expected VIBRATE + ACCESS_FINE_LOCATION, got: {perm:?}");
    assert!(perm.iter().any(|(_, _, line, msg)| *line == 34 && msg.contains("VIBRATE")), "{perm:?}");
    assert!(perm.iter().any(|(_, _, line, msg)| *line == 36 && msg.contains("ACCESS_FINE_LOCATION")), "{perm:?}");

    // 2. MissingPermission WITHOUT model: manifest half stays silent (zero over-reports!).
    let perm_no_model = run_checks(&["MissingPermission"], false);
    assert!(perm_no_model.is_empty(), "without model, manifest half must stay silent: {perm_no_model:?}");

    // 3. PictureInPictureIssue picks up supportsPictureInPicture="true" from the AAR library manifest!
    let pip = run_checks(&["PictureInPictureIssue"], true);
    assert_eq!(pip.len(), 1, "expected PiP finding from AAR manifest: {pip:?}");
    assert_eq!(pip[0].1, "app/src/main/AndroidManifest.xml");
    assert_eq!(pip[0].2, 5);

    // 4. AppBundleLocaleChanges in Gradle partial-analysis mode skips @SuppressLint on first call
    //    and reports the second unsuppressed assignment `config.locale = Locale.GERMAN`.
    let locale = run_checks(&["AppBundleLocaleChanges"], true);
    assert_eq!(locale.len(), 1, "expected second locale change reported: {locale:?}");
    assert_eq!(locale[0].2, 47);

    // 5. Adding `bundle { language { enableSplit = false } }` to app/build.gradle.kts clears it!
    write_file(
        &dir,
        "app/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\nandroid { bundle { language { enableSplit = false } } }\n",
    );
    let locale_disabled = run_checks(&["AppBundleLocaleChanges"], true);
    assert!(locale_disabled.is_empty(), "bundle.language.enableSplit = false should silence: {locale_disabled:?}");

    // 6. Deleting the AAR manifest on disk makes MissingPermission fall back to silent!
    std::fs::remove_file(&aar_manifest).unwrap();
    let perm_missing_aar = run_checks(&["MissingPermission"], true);
    assert!(perm_missing_aar.is_empty(), "missing AAR manifest on disk must fall back to silent: {perm_missing_aar:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn query_permissions_needed_and_batch2_in_gradle_with_model() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("model_lint gradle batch2 tests: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_path = Path::new(&cp);

    let dir = temp_dir("gradle-batch2");
    write_file(
        &dir,
        "settings.gradle.kts",
        "include(\":app_plain\", \":app_queries_aar\", \":app_query_all_aar\", \":lib_clear\")\n",
    );
    for m in ["app_plain", "app_queries_aar", "app_query_all_aar"] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
        write_file(
            &dir,
            &format!("{m}/src/main/AndroidManifest.xml"),
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application android:label=\"App\" />\n</manifest>\n",
        );
    }
    write_file(&dir, "lib_clear/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(
        &dir,
        "lib_clear/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" />\n",
    );

    let aar_queries = write_file(
        &dir,
        "aar-cache/queries/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <queries><package android:name=\"com.example.other\" /></queries>\n</manifest>\n",
    );
    let aar_query_all = write_file(
        &dir,
        "aar-cache/query-all/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <uses-permission android:name=\"android.permission.QUERY_ALL_PACKAGES\" />\n</manifest>\n",
    );

    let query_kt = r#"package test.pkg

import android.content.Intent
import android.content.pm.PackageManager

fun query(pm: PackageManager, intent: Intent) {
    pm.getInstalledPackages(0)
    pm.queryIntentActivities(intent, 0)
}
"#;
    for m in ["app_plain", "app_queries_aar", "app_query_all_aar"] {
        write_file(&dir, &format!("{m}/src/main/java/test/pkg/QueryUse.kt"), query_kt);
    }

    // AudioManager: app_plain calls setCommunicationDevice with no clear anywhere;
    // app_queries_aar calls setCommunicationDevice and depends on :lib_clear which calls clearCommunicationDevice.
    let set_audio_kt = r#"package test.pkg

import android.media.AudioDeviceInfo
import android.media.AudioManager

fun startAudio(am: AudioManager, dev: AudioDeviceInfo) {
    am.setCommunicationDevice(dev)
}
"#;
    write_file(&dir, "app_plain/src/main/java/test/pkg/AudioUse.kt", set_audio_kt);
    write_file(&dir, "app_queries_aar/src/main/java/test/pkg/AudioUse.kt", set_audio_kt);
    write_file(
        &dir,
        "lib_clear/src/main/java/test/pkg/AudioClear.kt",
        "package test.pkg\nimport android.media.AudioManager\nfun stopAudio(am: AudioManager) { am.clearCommunicationDevice() }\n",
    );

    // Test sources in Gradle must be ignored for CustomSplashScreen / JavascriptInterface.
    write_file(
        &dir,
        "app_plain/src/test/java/test/pkg/TestOnly.kt",
        r#"package test.pkg

import android.app.Activity
import android.webkit.JavascriptInterface

class FakeSplashActivity : Activity() {
    @JavascriptInterface
    private fun testOnly() {}
}
"#,
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        lib_manifests: vec![
            Artifact { coordinates: "com.lib:queries:1.0.0".into(), path: aar_queries },
            Artifact { coordinates: "com.lib:query-all:1.0.0".into(), path: aar_query_all },
        ],
        modules: vec![
            Module {
                path: ":app_plain".into(),
                dir: "app_plain".into(),
                kind: Some("app".into()),
                min_sdk: Some(26),
                target_sdk: Some(33),
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
            Module {
                path: ":app_queries_aar".into(),
                dir: "app_queries_aar".into(),
                kind: Some("app".into()),
                min_sdk: Some(26),
                target_sdk: Some(33),
                project_deps: vec![":lib_clear".into()],
                manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                ..Module::default()
            },
            Module {
                path: ":app_query_all_aar".into(),
                dir: "app_query_all_aar".into(),
                kind: Some("app".into()),
                min_sdk: Some(26),
                target_sdk: Some(33),
                manifests: vec![("debugRuntimeClasspath".into(), vec![1])],
                ..Module::default()
            },
            Module {
                path: ":lib_clear".into(),
                dir: "lib_clear".into(),
                kind: Some("lib".into()),
                min_sdk: Some(26),
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
        ],
        ..Model::default()
    });

    let run_checks = |only: &[&str], with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = only.iter().map(|s| s.to_string()).collect();
        cfg.read_classpath_file(cp_path);
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let run = Engine::new(cfg).run();
        run.findings
            .iter()
            .map(|f| (run.metas[f.rule as usize].id.to_string(), run.files[f.file as usize].rel.clone(), f.line))
            .collect::<Vec<_>>()
    };

    // 1. QueryPermissionsNeeded with model library manifests:
    //    - app_plain: both getInstalledPackages (line 7) and queryIntentActivities (line 8) reported
    //    - app_queries_aar: AAR <queries> suppresses queryIntentActivities; getInstalledPackages (line 7) still reported
    //    - app_query_all_aar: AAR QUERY_ALL_PACKAGES suppresses both
    let qp = run_checks(&["QueryPermissionsNeeded"], true);
    assert_eq!(
        qp,
        vec![
            ("QueryPermissionsNeeded".into(), "app_plain/src/main/java/test/pkg/QueryUse.kt".into(), 7),
            ("QueryPermissionsNeeded".into(), "app_plain/src/main/java/test/pkg/QueryUse.kt".into(), 8),
            ("QueryPermissionsNeeded".into(), "app_queries_aar/src/main/java/test/pkg/QueryUse.kt".into(), 7),
        ]
    );

    // 2. QueryPermissionsNeeded WITHOUT model: must stay silent (AAR manifests unknown).
    let qp_no_model = run_checks(&["QueryPermissionsNeeded"], false);
    assert!(qp_no_model.is_empty(), "without model, QueryPermissionsNeeded must stay silent: {qp_no_model:?}");

    // 3. SetAndClearCommunicationDevice across modules: app_plain reports; app_queries_aar is cleared by :lib_clear.
    let comm = run_checks(&["SetAndClearCommunicationDevice"], true);
    assert_eq!(
        comm,
        vec![("SetAndClearCommunicationDevice".into(), "app_plain/src/main/java/test/pkg/AudioUse.kt".into(), 7)]
    );

    // 4. Gradle test sources (src/test/...) are ignored by CustomSplashScreen and JavascriptInterface.
    let test_only = run_checks(&["CustomSplashScreen", "JavascriptInterface"], true);
    assert!(test_only.is_empty(), "Gradle test sources should not report: {test_only:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch3_model_and_gradle_lint_checks() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("model_lint gradle batch3 tests: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_path = Path::new(&cp);

    let dir = temp_dir("gradle-batch3");
    write_file(
        &dir,
        "settings.gradle.kts",
        "include(\":app_bad\", \":app_ok_aar\", \":app_ok_min28\", \":app_no_dep\", \":lib_check\")\n",
    );
    for m in ["app_bad", "app_ok_aar", "app_ok_min28", "app_no_dep"] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
    }
    write_file(&dir, "lib_check/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(
        &dir,
        "lib_check/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" />\n",
    );

    // Manifests:
    // - app_bad: SCHEDULE_EXACT_ALARM only (no USE_EXACT_ALARM, no POST_NOTIFICATIONS), bad watchface meta-data
    write_file(
        &dir,
        "app_bad/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" />
    <application android:label="Bad">
        <meta-data
            android:name="com.google.android.wearable.watchface.wearableConfigurationAction"
            android:value="com.example.OLD_CONFIG" />
    </application>
</manifest>
"#,
    );
    // - app_ok_aar: SCHEDULE_EXACT_ALARM in app, USE_EXACT_ALARM + POST_NOTIFICATIONS in AAR, good watchface meta-data
    write_file(
        &dir,
        "app_ok_aar/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" />
    <application android:label="OkAar">
        <meta-data
            android:name="com.google.android.wearable.watchface.wearableConfigurationAction"
            android:value="androidx.wear.watchface.editor.action.WATCH_FACE_EDITOR" />
    </application>
</manifest>
"#,
    );
    // - app_ok_min28: depends on :lib_check (which calls canScheduleExactAlarms), minSdk=28
    write_file(
        &dir,
        "app_ok_min28/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" />
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    <application android:label="Min28" />
</manifest>
"#,
    );
    // - app_no_dep: no credentials-play-services-auth and no androidx.wear.watchface:watchface
    write_file(
        &dir,
        "app_no_dep/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application android:label="NoDep">
        <meta-data
            android:name="com.google.android.wearable.watchface.wearableConfigurationAction"
            android:value="com.example.LEGACY" />
    </application>
</manifest>
"#,
    );

    let aar_perms = write_file(
        &dir,
        "aar-cache/perms/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.USE_EXACT_ALARM" />
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
</manifest>
"#,
    );

    // Local stub for androidx.credentials.CreatePublicKeyCredentialRequest (declared once so it is unambiguous in World).
    write_file(
        &dir,
        "lib_check/src/main/java/androidx/credentials/Stub.kt",
        "package androidx.credentials\nclass CreatePublicKeyCredentialRequest(val requestJson: String)\n",
    );
    let code = r#"package test.pkg

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.os.Build
import androidx.credentials.CreatePublicKeyCredentialRequest

fun runAll(am: AlarmManager, pi: PendingIntent, nm: NotificationManager, n: Notification) {
    am.setExact(AlarmManager.RTC_WAKEUP, 10_000L, pi)
    nm.notify(1, n)
    CreatePublicKeyCredentialRequest("{}")
    if (Build.VERSION.SDK_INT >= 28) {
        CreatePublicKeyCredentialRequest("{}")
    }
}
"#;
    for m in ["app_bad", "app_ok_aar", "app_ok_min28", "app_no_dep"] {
        write_file(&dir, &format!("{m}/src/main/java/test/pkg/UseAll.kt"), code);
    }
    write_file(
        &dir,
        "lib_check/src/main/java/test/pkg/CheckExact.kt",
        "package test.pkg\nimport android.app.AlarmManager\nfun canSched(am: AlarmManager): Boolean = am.canScheduleExactAlarms()\n",
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "androidx.credentials:credentials-play-services-auth:1.3.0".into(), path: dir.join("cred-auth.jar") },
            Artifact { coordinates: "androidx.wear.watchface:watchface:1.2.1".into(), path: dir.join("watchface.jar") },
        ],
        lib_manifests: vec![Artifact { coordinates: "com.lib:perms:1.0.0".into(), path: aar_perms }],
        modules: vec![
            Module {
                path: ":app_bad".into(),
                dir: "app_bad".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                target_sdk: Some(33),
                classpaths: vec![("debugCompileClasspath".into(), vec![0, 1])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
            Module {
                path: ":app_ok_aar".into(),
                dir: "app_ok_aar".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                target_sdk: Some(33),
                classpaths: vec![("debugCompileClasspath".into(), vec![1])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
                ..Module::default()
            },
            Module {
                path: ":app_ok_min28".into(),
                dir: "app_ok_min28".into(),
                kind: Some("app".into()),
                min_sdk: Some(28),
                target_sdk: Some(33),
                project_deps: vec![":lib_check".into()],
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
            Module {
                path: ":app_no_dep".into(),
                dir: "app_no_dep".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                target_sdk: Some(33),
                classpaths: vec![("debugCompileClasspath".into(), vec![])],
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
            Module {
                path: ":lib_check".into(),
                dir: "lib_check".into(),
                kind: Some("lib".into()),
                min_sdk: Some(24),
                manifests: vec![("debugRuntimeClasspath".into(), vec![])],
                ..Module::default()
            },
        ],
        ..Model::default()
    });

    let run_checks = |only: &[&str], with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = only.iter().map(|s| s.to_string()).collect();
        cfg.read_classpath_file(cp_path);
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let run = Engine::new(cfg).run();
        run.findings
            .iter()
            .map(|f| (run.metas[f.rule as usize].id.to_string(), run.files[f.file as usize].rel.clone(), f.line))
            .collect::<Vec<_>>()
    };

    // 1. ScheduleExactAlarm: only app_bad reports (app_ok_aar has USE_EXACT_ALARM from AAR;
    //    app_ok_min28 depends on :lib_check which calls canScheduleExactAlarms; app_no_dep has no SCHEDULE_EXACT_ALARM).
    let exact = run_checks(&["ScheduleExactAlarm"], true);
    assert_eq!(exact, vec![("ScheduleExactAlarm".into(), "app_bad/src/main/java/test/pkg/UseAll.kt".into(), 11)]);
    assert!(run_checks(&["ScheduleExactAlarm"], false).is_empty());

    // 2. NotificationPermission: app_bad and app_no_dep lack POST_NOTIFICATIONS; app_ok_aar gets it from AAR; app_ok_min28 declares it.
    let notif = run_checks(&["NotificationPermission"], true);
    assert_eq!(
        notif,
        vec![
            ("NotificationPermission".into(), "app_bad/src/main/java/test/pkg/UseAll.kt".into(), 12),
            ("NotificationPermission".into(), "app_no_dep/src/main/java/test/pkg/UseAll.kt".into(), 12),
        ]
    );
    assert!(run_checks(&["NotificationPermission"], false).is_empty());

    // 3. PublicKeyCredential: only app_bad line 13 (minSdk 24 + play-services-auth, unguarded; line 15 is SDK_INT >= 28 guarded).
    let cred = run_checks(&["PublicKeyCredential"], true);
    assert_eq!(cred, vec![("PublicKeyCredential".into(), "app_bad/src/main/java/test/pkg/UseAll.kt".into(), 13)]);
    assert!(run_checks(&["PublicKeyCredential"], false).is_empty());

    // 4. WatchFaceForAndroidX: only app_bad line 6 (app_ok_aar has WATCH_FACE_EDITOR; app_no_dep lacks watchface dep).
    let wf = run_checks(&["WatchFaceForAndroidX"], true);
    assert_eq!(wf, vec![("WatchFaceForAndroidX".into(), "app_bad/src/main/AndroidManifest.xml".into(), 6)]);
    assert!(run_checks(&["WatchFaceForAndroidX"], false).is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wearable_configuration_action_uses_model_and_aar_manifests() {
    let dir = temp_dir("wearable_config_action");

    write_file(&dir, "settings.gradle.kts", "include(\":app_no_act\", \":app_no_cat\", \":app_no_cat_30\", \":app_no_meta\", \":app_dup\", \":app_aar_ok\", \":app_no_dep\")\n");
    for (m, min_sdk) in [
        ("app_no_act", 28),
        ("app_no_cat", 28),
        ("app_no_cat_30", 30),
        ("app_no_meta", 28),
        ("app_dup", 28),
        ("app_aar_ok", 28),
        ("app_no_dep", 28),
    ] {
        write_file(
            &dir,
            &format!("{m}/build.gradle.kts"),
            &format!("plugins {{ id(\"com.android.application\") }}\nandroid {{ defaultConfig {{ minSdk = {min_sdk}; targetSdk = 33 }} }}\n"),
        );
    }

    let meta_tag = r#"<meta-data android:name="com.google.android.wearable.watchface.wearableConfigurationAction" android:value="androidx.wear.watchface.editor.action.WATCH_FACE_EDITOR"/>"#;
    let action_tag = r#"<action android:name="androidx.wear.watchface.editor.action.WATCH_FACE_EDITOR"/>"#;
    let cat_tag = r#"<category android:name="com.google.android.wearable.watchface.category.WEARABLE_CONFIGURATION"/>"#;

    // 1. Metadata without activity -> WearableConfigurationAction ("Watch face configuration activity is missing")
    write_file(
        &dir,
        "app_no_act/src/main/AndroidManifest.xml",
        &format!(
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example.noact\">\n\
             <application>\n\
               <service android:name=\".MyWatchFace\">\n\
                 {meta_tag}\n\
               </service>\n\
             </application>\n\
             </manifest>\n"
        ),
    );

    // 2. Metadata + activity without category at minSdk 28 -> WearableConfigurationAction ("Watch face configuration tag is required")
    let no_cat_manifest = format!(
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example.nocat\">\n\
         <application>\n\
           <service android:name=\".MyWatchFace\">\n\
             {meta_tag}\n\
           </service>\n\
           <activity android:name=\".Editor\">\n\
             <intent-filter>\n\
               {action_tag}\n\
             </intent-filter>\n\
           </activity>\n\
         </application>\n\
         </manifest>\n"
    );
    write_file(&dir, "app_no_cat/src/main/AndroidManifest.xml", &no_cat_manifest);
    // 3. Same manifest at minSdk 30 -> OK
    write_file(&dir, "app_no_cat_30/src/main/AndroidManifest.xml", &no_cat_manifest);

    // 4. Activity without metadata at minSdk 28 -> WearableConfigurationAction ("`wearableConfigurationAction` metadata is missing")
    write_file(
        &dir,
        "app_no_meta/src/main/AndroidManifest.xml",
        &format!(
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example.nometa\">\n\
             <application>\n\
               <activity android:name=\".Editor\">\n\
                 <intent-filter>\n\
                   {action_tag}\n\
                   {cat_tag}\n\
                 </intent-filter>\n\
               </activity>\n\
             </application>\n\
             </manifest>\n"
        ),
    );

    // 5. Duplicate configuration activities -> WearableActionDuplicate
    write_file(
        &dir,
        "app_dup/src/main/AndroidManifest.xml",
        &format!(
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example.dup\">\n\
             <application>\n\
               <service android:name=\".MyWatchFace\">\n\
                 {meta_tag}\n\
               </service>\n\
               <activity android:name=\".Editor1\">\n\
                 <intent-filter>\n\
                   {action_tag}\n\
                   {cat_tag}\n\
                 </intent-filter>\n\
               </activity>\n\
               <activity android:name=\".Editor2\">\n\
                 <intent-filter>\n\
                   {action_tag}\n\
                   {cat_tag}\n\
                 </intent-filter>\n\
               </activity>\n\
             </application>\n\
             </manifest>\n"
        ),
    );

    // 6. Metadata in app, matching activity + category in AAR -> OK
    write_file(
        &dir,
        "app_aar_ok/src/main/AndroidManifest.xml",
        &format!(
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example.aarok\">\n\
             <application>\n\
               <service android:name=\".MyWatchFace\">\n\
                 {meta_tag}\n\
               </service>\n\
             </application>\n\
             </manifest>\n"
        ),
    );
    let aar_editor = dir.join("aar-editor/AndroidManifest.xml");
    write_file(
        &dir,
        "aar-editor/AndroidManifest.xml",
        &format!(
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.lib.editor\">\n\
             <application>\n\
               <activity android:name=\".LibEditor\">\n\
                 <intent-filter>\n\
                   {action_tag}\n\
                   {cat_tag}\n\
                 </intent-filter>\n\
               </activity>\n\
             </application>\n\
             </manifest>\n"
        ),
    );

    // 7. Missing dependency on androidx.wear.watchface:watchface -> silent
    write_file(
        &dir,
        "app_no_dep/src/main/AndroidManifest.xml",
        &format!(
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example.nodep\">\n\
             <application>\n\
               <service android:name=\".MyWatchFace\">\n\
                 {meta_tag}\n\
               </service>\n\
             </application>\n\
             </manifest>\n"
        ),
    );

    let make_mod = |name: &str, min_sdk: u32, cp: Vec<usize>, mans: Vec<usize>| Module {
        path: format!(":{name}"),
        dir: name.into(),
        kind: Some("app".into()),
        min_sdk: Some(min_sdk),
        target_sdk: Some(33),
        classpaths: vec![("debugCompileClasspath".into(), cp)],
        manifests: vec![("debugRuntimeClasspath".into(), mans)],
        ..Module::default()
    };

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![Artifact {
            coordinates: "androidx.wear.watchface:watchface:1.2.1".into(),
            path: dir.join("watchface.jar"),
        }],
        lib_manifests: vec![Artifact {
            coordinates: "com.lib:editor:1.0.0".into(),
            path: aar_editor,
        }],
        modules: vec![
            make_mod("app_no_act", 28, vec![0], vec![]),
            make_mod("app_no_cat", 28, vec![0], vec![]),
            make_mod("app_no_cat_30", 30, vec![0], vec![]),
            make_mod("app_no_meta", 28, vec![0], vec![]),
            make_mod("app_dup", 28, vec![0], vec![]),
            make_mod("app_aar_ok", 28, vec![0], vec![0]),
            make_mod("app_no_dep", 28, vec![], vec![]),
        ],
        ..Model::default()
    });

    let run = |with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["WearableConfigurationAction".into(), "WearableActionDuplicate".into()];
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let r = Engine::new(cfg).run();
        r.findings
            .iter()
            .map(|f| (r.metas[f.rule as usize].id.to_string(), r.files[f.file as usize].rel.clone(), f.line, f.msg.clone()))
            .collect::<Vec<_>>()
    };

    let got = run(true);
    assert_eq!(
        got,
        vec![
            (
                "WearableActionDuplicate".into(),
                "app_dup/src/main/AndroidManifest.xml".into(),
                14,
                "Duplicate watch face configuration activities found".into(),
            ),
            (
                "WearableConfigurationAction".into(),
                "app_no_act/src/main/AndroidManifest.xml".into(),
                4,
                "Watch face configuration activity is missing".into(),
            ),
            (
                "WearableConfigurationAction".into(),
                "app_no_cat/src/main/AndroidManifest.xml".into(),
                8,
                "Watch face configuration tag is required".into(),
            ),
            (
                "WearableConfigurationAction".into(),
                "app_no_meta/src/main/AndroidManifest.xml".into(),
                5,
                "`wearableConfigurationAction` metadata is missing".into(),
            ),
        ]
    );
    assert!(run(false).is_empty(), "without .greenlight/model, WearableConfigurationAction/WearableActionDuplicate must stay silent");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_fragment_version_for_activity_result_model_and_gradle() {
    let dir = temp_dir("act-result-frag-ver");
    write_file(
        &dir,
        "settings.gradle.kts",
        "include(\":app_old\", \":app_old_rc\", \":app_ok_130\", \":app_ok_alpha\", \":app_ok_191\", \":app_ok_1100\", \":app_ktx_only\", \":app_no_frag\", \":lib_old\", \":lib_api_dsl\")\n",
    );
    for m in [
        "app_old",
        "app_old_rc",
        "app_ok_130",
        "app_ok_alpha",
        "app_ok_191",
        "app_ok_1100",
        "app_ktx_only",
        "app_no_frag",
    ] {
        write_file(&dir, &format!("{m}/build.gradle.kts"), "plugins { id(\"com.android.application\") }\n");
    }
    write_file(&dir, "lib_old/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(
        &dir,
        "lib_api_dsl/build.gradle.kts",
        "plugins { id(\"com.android.library\") }\ndependencies {\n    api(\"androidx.fragment:fragment:1.2.5\")\n}\n",
    );

    let sample_kt = r#"package test.pkg

import android.annotation.SuppressLint

class Caller {
    fun registerForActivityResult(x: Int) {}

    fun bad() {
        registerForActivityResult(1)
        this.registerForActivityResult(2)
        val registerForActivityResult: (Int) -> Unit = {}
        registerForActivityResult(3)
    }

    @Suppress("InvalidFragmentVersionForActivityResult")
    fun suppressedKotlin() {
        registerForActivityResult(4)
    }

    @SuppressLint("InvalidFragmentVersionForActivityResult")
    fun suppressedLint() {
        registerForActivityResult(5)
    }
}
"#;
    for m in [
        "app_old",
        "app_old_rc",
        "app_ok_130",
        "app_ok_alpha",
        "app_ok_191",
        "app_ok_1100",
        "app_ktx_only",
        "app_no_frag",
        "lib_old",
        "lib_api_dsl",
    ] {
        write_file(&dir, &format!("{m}/src/main/java/test/pkg/Caller.kt"), sample_kt);
    }
    // Test source in :app_old must NOT be reported (Scope.JAVA_FILE + Scope.GRADLE_FILE, no TEST_SOURCES).
    write_file(
        &dir,
        "app_old/src/test/java/test/pkg/CallerTest.kt",
        "package test.pkg\nclass CallerTest { fun registerForActivityResult() {} fun t() { registerForActivityResult() } }\n",
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "androidx.fragment:fragment:1.2.5".into(), path: dir.join("frag-1.2.5.aar") },
            Artifact { coordinates: "androidx.fragment:fragment:1.2.5-rc01".into(), path: dir.join("frag-1.2.5-rc01.aar") },
            Artifact { coordinates: "androidx.fragment:fragment:1.3.0".into(), path: dir.join("frag-1.3.0.aar") },
            Artifact { coordinates: "androidx.fragment:fragment:1.3.0-alpha01".into(), path: dir.join("frag-1.3.0-alpha01.aar") },
            Artifact { coordinates: "androidx.fragment:fragment:1.9.1".into(), path: dir.join("frag-1.9.1.aar") },
            Artifact { coordinates: "androidx.fragment:fragment:1.10.0".into(), path: dir.join("frag-1.10.0.aar") },
            Artifact { coordinates: "androidx.fragment:fragment-ktx:1.2.5".into(), path: dir.join("frag-ktx-1.2.5.aar") },
            Artifact { coordinates: "androidx.fragment:fragment:1.2.0".into(), path: dir.join("frag-1.2.0.aar") },
        ],
        modules: vec![
            Module { path: ":app_old".into(), dir: "app_old".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![0])], ..Module::default() },
            Module { path: ":app_old_rc".into(), dir: "app_old_rc".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![1])], ..Module::default() },
            Module { path: ":app_ok_130".into(), dir: "app_ok_130".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![2])], ..Module::default() },
            Module { path: ":app_ok_alpha".into(), dir: "app_ok_alpha".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![3])], ..Module::default() },
            Module { path: ":app_ok_191".into(), dir: "app_ok_191".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![4])], ..Module::default() },
            Module { path: ":app_ok_1100".into(), dir: "app_ok_1100".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![5])], ..Module::default() },
            Module { path: ":app_ktx_only".into(), dir: "app_ktx_only".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![6])], ..Module::default() },
            Module { path: ":app_no_frag".into(), dir: "app_no_frag".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![])], ..Module::default() },
            Module { path: ":lib_old".into(), dir: "lib_old".into(), kind: Some("lib".into()), classpaths: vec![("debugCompileClasspath".into(), vec![7])], ..Module::default() },
            Module { path: ":lib_api_dsl".into(), dir: "lib_api_dsl".into(), kind: Some("lib".into()), classpaths: vec![("debugCompileClasspath".into(), vec![0])], ..Module::default() },
        ],
        ..Model::default()
    });

    let run = |with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["InvalidFragmentVersionForActivityResult".into()];
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let r = Engine::new(cfg).run();
        r.findings
            .iter()
            .map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone()))
            .collect::<Vec<_>>()
    };

    let msg = "Upgrade Fragment version to at least 1.3.0.".to_string();
    let got = run(true);
    assert_eq!(
        got,
        vec![
            ("app_old/src/main/java/test/pkg/Caller.kt".into(), 9, 9, msg.clone()),
            ("app_old/src/main/java/test/pkg/Caller.kt".into(), 10, 9, msg.clone()),
            ("app_old_rc/src/main/java/test/pkg/Caller.kt".into(), 9, 9, msg.clone()),
            ("app_old_rc/src/main/java/test/pkg/Caller.kt".into(), 10, 9, msg.clone()),
            ("lib_api_dsl/src/main/java/test/pkg/Caller.kt".into(), 9, 9, msg.clone()),
            ("lib_api_dsl/src/main/java/test/pkg/Caller.kt".into(), 10, 9, msg.clone()),
            ("lib_old/src/main/java/test/pkg/Caller.kt".into(), 9, 9, msg.clone()),
            ("lib_old/src/main/java/test/pkg/Caller.kt".into(), 10, 9, msg.clone()),
        ]
    );

    // Without .greenlight/model, only the explicit `api("androidx.fragment:fragment:1.2.5")` DSL module reports.
    let no_model = run(false);
    assert_eq!(
        no_model,
        vec![
            ("lib_api_dsl/src/main/java/test/pkg/Caller.kt".into(), 9, 9, msg.clone()),
            ("lib_api_dsl/src/main/java/test/pkg/Caller.kt".into(), 10, 9, msg.clone()),
        ]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Build a minimal uncompressed (stored) ZIP archive on disk for testing AAR reading.
fn write_stored_zip(path: &Path, entries: &[(&str, &[u8])]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let mut out: Vec<u8> = Vec::new();
    let mut cd: Vec<u8> = Vec::new();
    for &(name, data) in entries {
        let local_off = out.len() as u32;
        let name_b = name.as_bytes();
        // Local file header
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes()); // version
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method = stored
        out.extend_from_slice(&0u32.to_le_bytes()); // time/date
        out.extend_from_slice(&0u32.to_le_bytes()); // crc32 (unchecked by reader)
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);

        // Central directory header
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&20u16.to_le_bytes()); // version made by
        cd.extend_from_slice(&20u16.to_le_bytes()); // version needed
        cd.extend_from_slice(&0u16.to_le_bytes()); // flags
        cd.extend_from_slice(&0u16.to_le_bytes()); // method = stored
        cd.extend_from_slice(&0u32.to_le_bytes()); // time/date
        cd.extend_from_slice(&0u32.to_le_bytes()); // crc32
        cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // extra len
        cd.extend_from_slice(&0u16.to_le_bytes()); // comment len
        cd.extend_from_slice(&0u16.to_le_bytes()); // disk number
        cd.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        cd.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        cd.extend_from_slice(&local_off.to_le_bytes());
        cd.extend_from_slice(name_b);
    }
    let cd_off = out.len() as u32;
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);
    // End of central directory
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    std::fs::write(path, out).unwrap();
}

#[test]
fn gradle_kapt_duplicate_platform_and_compatible_checks() {
    let dir = temp_dir("gradle-model-checks");
    write_file(
        &dir,
        "settings.gradle.kts",
        "include(\":app_bad\", \":app_min23_ok\", \":app_min23_legacy\", \":app_gms14_ok\", \":app_wear_mismatch\", \":app_wear_compile\", \":jvm_mod\")\n",
    );
    write_file(
        &dir,
        "gradle/libs.versions.toml",
        r#"[libraries]
moshi-codegen = "com.squareup.moshi:moshi-kotlin-codegen:1.15.1"
org-json = "org.json:json:20240303"
"#,
    );
    write_file(
        &dir,
        "app_bad/build.gradle.kts",
        r#"plugins { id("com.android.application") }
val glideVer = "4.16.0"
dependencies {
    kapt("androidx.room:room-compiler:2.6.1")
    kapt("com.github.bumptech.glide:compiler:$glideVer")
    kapt(libs.moshi.codegen)
    kapt("com.google.dagger:dagger-compiler:2.50")
    ksp("androidx.room:room-compiler:2.6.1")
    implementation("org.apache.httpcomponents:httpclient:4.5.14")
    implementation(libs.org.json)
    testImplementation("org.json:json:20240303")
    implementation("com.google.android.gms:play-services-maps:11.0.4")
    implementation("com.google.android.gms:play-services-auth:10.2.6")
    implementation("com.google.android.support:wearable:2.3.0")
}
"#,
    );
    write_file(
        &dir,
        "app_min23_ok/build.gradle.kts",
        r#"plugins { id("com.android.application") }
dependencies {
    implementation("org.apache.httpcomponents:httpclient:4.5.14")
}
"#,
    );
    write_file(
        &dir,
        "app_min23_legacy/build.gradle.kts",
        r#"plugins { id("com.android.application") }
dependencies {
    implementation("org.apache.httpcomponents:httpclient:4.5.14")
}
"#,
    );
    write_file(
        &dir,
        "app_gms14_ok/build.gradle.kts",
        r#"plugins { id("com.android.application") }
dependencies {
    implementation("com.google.android.gms:play-services-maps:18.1.0")
    implementation("com.google.android.gms:play-services-auth:15.0.0")
}
"#,
    );
    write_file(
        &dir,
        "app_wear_mismatch/build.gradle.kts",
        r#"plugins { id("com.android.application") }
dependencies {
    implementation("com.google.android.support:wearable:2.3.0")
    compileOnly("com.google.android.wearable:wearable:2.4.0")
}
"#,
    );
    write_file(
        &dir,
        "app_wear_compile/build.gradle.kts",
        r#"plugins { id("com.android.application") }
dependencies {
    implementation("com.google.android.support:wearable:2.3.0")
    implementation("com.google.android.wearable:wearable:2.3.0")
}
"#,
    );
    write_file(
        &dir,
        "jvm_mod/build.gradle.kts",
        r#"plugins { id("org.jetbrains.kotlin.jvm") }
dependencies {
    kapt("androidx.room:room-compiler:2.6.1")
}
"#,
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "org.apache.httpcomponents:httpclient:4.5.14".into(), path: dir.join("http.jar") },
            Artifact { coordinates: "org.json:json:20240303".into(), path: dir.join("json.jar") },
            Artifact { coordinates: "com.google.android.gms:play-services-maps:11.0.4".into(), path: dir.join("maps11.aar") },
            Artifact { coordinates: "com.google.android.gms:play-services-auth:10.2.6".into(), path: dir.join("auth10.aar") },
            Artifact { coordinates: "com.google.android.gms:play-services-maps:18.1.0".into(), path: dir.join("maps18.aar") },
            Artifact { coordinates: "com.google.android.gms:play-services-auth:15.0.0".into(), path: dir.join("auth15.aar") },
            Artifact { coordinates: "com.google.android.support:wearable:2.3.0".into(), path: dir.join("sw23.aar") },
            Artifact { coordinates: "com.google.android.wearable:wearable:2.4.0".into(), path: dir.join("gw24.jar") },
            Artifact { coordinates: "com.google.android.wearable:wearable:2.3.0".into(), path: dir.join("gw23.jar") },
        ],
        modules: vec![
            Module {
                path: ":app_bad".into(),
                dir: "app_bad".into(),
                kind: Some("app".into()),
                min_sdk: Some(21),
                classpaths: vec![("debugCompileClasspath".into(), vec![0, 1, 2, 3, 6])],
                ..Module::default()
            },
            Module {
                path: ":app_min23_ok".into(),
                dir: "app_min23_ok".into(),
                kind: Some("app".into()),
                min_sdk: Some(23),
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                ..Module::default()
            },
            Module {
                path: ":app_min23_legacy".into(),
                dir: "app_min23_legacy".into(),
                kind: Some("app".into()),
                min_sdk: Some(23),
                boot: vec![dir.join("optional/org.apache.http.legacy.jar")],
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                ..Module::default()
            },
            Module {
                path: ":app_gms14_ok".into(),
                dir: "app_gms14_ok".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                classpaths: vec![("debugCompileClasspath".into(), vec![4, 5])],
                ..Module::default()
            },
            Module {
                path: ":app_wear_mismatch".into(),
                dir: "app_wear_mismatch".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                classpaths: vec![("debugCompileClasspath".into(), vec![6, 7])],
                ..Module::default()
            },
            Module {
                path: ":app_wear_compile".into(),
                dir: "app_wear_compile".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                classpaths: vec![("debugCompileClasspath".into(), vec![6, 8])],
                ..Module::default()
            },
        ],
        ..Model::default()
    });

    let run = |only: &[&str], with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = only.iter().map(|s| s.to_string()).collect();
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let r = Engine::new(cfg).run();
        r.findings
            .iter()
            .map(|f| (r.metas[f.rule as usize].id.to_string(), r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone()))
            .collect::<Vec<_>>()
    };

    // 1. KaptUsageInsteadOfKsp (works with or without model; literal, template, and catalog alias).
    let kapt_msg = "This library supports using KSP instead of kapt, which greatly improves performance. Learn more: https://developer.android.com/studio/build/migrate-to-ksp".to_string();
    let kapt = run(&["KaptUsageInsteadOfKsp"], false);
    assert_eq!(
        kapt,
        vec![
            ("KaptUsageInsteadOfKsp".into(), "app_bad/build.gradle.kts".into(), 4, 5, kapt_msg.clone()),
            ("KaptUsageInsteadOfKsp".into(), "app_bad/build.gradle.kts".into(), 5, 5, kapt_msg.clone()),
            ("KaptUsageInsteadOfKsp".into(), "app_bad/build.gradle.kts".into(), 6, 5, kapt_msg),
        ]
    );

    // 2. DuplicatePlatformClasses: minSdk<23 or org.apache.http.legacy.jar; silent on minSdk>=23 and without model.
    let dup = run(&["DuplicatePlatformClasses"], true);
    assert_eq!(dup.len(), 3, "{dup:?}");
    assert_eq!(dup[0].1, "app_bad/build.gradle.kts");
    assert_eq!((dup[0].2, dup[0].3), (9, 5));
    assert!(dup[0].4.starts_with("`httpclient` defines classes that conflict with classes now provided by Android."));
    assert_eq!(dup[1].1, "app_bad/build.gradle.kts");
    assert_eq!((dup[1].2, dup[1].3), (10, 5));
    assert!(dup[1].4.starts_with("`json` defines classes that conflict with classes now provided by Android."));
    assert_eq!(dup[2].1, "app_min23_legacy/build.gradle.kts");
    assert_eq!((dup[2].2, dup[2].3), (3, 5));
    assert!(run(&["DuplicatePlatformClasses"], false).is_empty());

    // 3. GradleCompatible: GMS<14 mismatch, wearable missing, wearable version mismatch, wearable non-compileOnly.
    let compat = run(&["GradleCompatible"], true);
    assert_eq!(
        compat,
        vec![
            (
                "GradleCompatible".into(),
                "app_bad/build.gradle.kts".into(),
                12,
                21,
                "All gms/firebase libraries must use the exact same version specification (mixing versions can lead to runtime crashes). Found versions 11.0.4, 10.2.6. Examples include `com.google.android.gms:play-services-maps:11.0.4` and `com.google.android.gms:play-services-auth:10.2.6`".into(),
            ),
            (
                "GradleCompatible".into(),
                "app_bad/build.gradle.kts".into(),
                14,
                21,
                "Project depends on com.google.android.support:wearable:2.3.0, so it must also depend (as a provided dependency) on com.google.android.wearable:wearable:2.3.0".into(),
            ),
            (
                "GradleCompatible".into(),
                "app_wear_compile/build.gradle.kts".into(),
                4,
                5,
                "This dependency should be marked as `compileOnly`, not `compile`".into(),
            ),
            (
                "GradleCompatible".into(),
                "app_wear_mismatch/build.gradle.kts".into(),
                3,
                21,
                "The wearable libraries for com.google.android.support and com.google.android.wearable must use **exactly** the same versions; found 2.3.0 and 2.4.0".into(),
            ),
        ]
    );
    assert!(run(&["GradleCompatible"], false).is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

/// `GradleDeprecatedConfiguration` asks the build model first whether the application has a dynamic
/// feature.
#[test]
fn deprecated_configurations_ask_the_model() {
    let dir = temp_dir("gradle-names");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":feature\")\n");
    let script = |plugin: &str| {
        format!(
            r#"plugins {{
    id("{plugin}")
    id("kotlin-android")
}}
dependencies {{
    fooCompile("androidx.core:core:1.12.0")
}}
"#
        )
    };
    let app = |plugin: &str, android: &str| write_file(&dir, "app/build.gradle.kts", &script(plugin).replace("dependencies", &format!("{android}\ndependencies")));
    app("com.android.application", "android { dynamicFeatures += setOf(\":feature\") }");
    write_file(&dir, "feature/build.gradle.kts", &script("com.example.feature").replace("dependencies", "android { }\ndependencies"));

    let stdlib = Artifact { coordinates: "org.jetbrains.kotlin:kotlin-stdlib:2.2.10".into(), path: dir.join("stdlib.jar") };
    let core = Artifact { coordinates: "androidx.core:core:1.12.0".into(), path: dir.join("core.aar") };
    let module = |name: &str, kind: &str, deps: &[&str], compile: Vec<usize>, test: Vec<usize>| Module {
        path: format!(":{name}"),
        dir: name.into(),
        kind: Some(kind.into()),
        project_deps: deps.iter().map(|d| d.to_string()).collect(),
        classpaths: vec![("debugCompileClasspath".into(), compile), ("debugUnitTestCompileClasspath".into(), test)],
        ..Module::default()
    };
    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![stdlib, core],
        modules: vec![module("app", "app", &[], vec![0, 1], vec![0, 1]), module("feature", "feature", &[":app"], vec![1], vec![0, 1])],
        ..Model::default()
    });
    let run = |model: Option<&Arc<Model>>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["GradleDeprecatedConfiguration".into()];
        cfg.model = model.cloned();
        let r = Engine::new(cfg).run();
        r.findings.iter().map(|f| format!("{}:{}:{} {}", r.files[f.file as usize].rel, f.line, f.col, f.msg)).collect::<Vec<_>>()
    };
    let either = "`fooCompile` is deprecated; replace with either `fooApi` to maintain current behavior, or `fooImplementation` to improve build performance by not sharing this dependency transitively.";
    let plain = "`fooCompile` is deprecated; replace with `fooImplementation`";
    let feature = format!("feature/build.gradle.kts:7:5 {either}");
    assert_eq!(run(Some(&model)), [format!("app/build.gradle.kts:7:5 {either}"), feature.clone()]);
    // Without it, only the other module's convention plugin knows what that module is.
    assert_eq!(run(None), [] as [&str; 0]);
    // lint reads `dynamicFeatures`: that a dynamic feature depends on the application is not enough,
    // and one that no application lists is in no report.
    app("com.android.application", "android { }");
    assert_eq!(run(Some(&model)), [format!("app/build.gradle.kts:7:5 {plain}")]);
    assert_eq!(run(None), [format!("app/build.gradle.kts:7:5 {plain}")]);
    // A convention plugin may set them.
    app("com.example.application", "android { }");
    assert_eq!(run(Some(&model)), [] as [&str; 0]);
    app("com.android.application", "android { } // dynamicFeatures");
    assert_eq!(run(Some(&model)), [] as [&str; 0]);
    for unsure in ["android { if (big) { dynamicFeatures += \":feature\" } }", "android { println(dynamicFeatures) }"] {
        app("com.android.application", unsure);
        assert_eq!(run(Some(&model)), [feature.clone()], "{unsure}");
    }
    // A script it applies, or the root project's, may too.
    app("com.android.application", "apply(from = \"features.gradle\")");
    assert_eq!(run(None), [] as [&str; 0]);
    app("com.android.application", "android { }");
    write_file(&dir, "build.gradle.kts", "subprojects { apply(from = rootProject.file(\"features.gradle\")) }\n");
    assert_eq!(run(None), [] as [&str; 0]);
    // A test-only module has no lint task, whatever applies its plugin.
    for test_only in ["apply(plugin = \"com.android.test\")", "android { targetProjectPath = \":app\" }"] {
        app("com.example.application", test_only);
        assert_eq!(run(None), [] as [&str; 0], "{test_only}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_app_indexing_overrides_wearable_and_mock_location() {
    let dir = temp_dir("manifest-model-checks");
    write_file(&dir, "settings.gradle.kts", "include(\":app_bad\", \":app_ok\")\n");
    write_file(
        &dir,
        "app_bad/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21; targetSdk = 34 } }\n",
    );
    write_file(
        &dir,
        "app_ok/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21; targetSdk = 25 } }\n",
    );
    write_file(
        &dir,
        "app_bad/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="${applicationId}.test">
    <uses-sdk android:minSdkVersion="19" android:targetSdkVersion="30" />
    <uses-permission android:name="android.permission.ACCESS_MOCK_LOCATION" />
    <application android:label="App">
        <service android:name=".MyIndexService">
            <intent-filter>
                <action android:name="com.google.firebase.appindexing.UPDATE_INDEX" />
            </intent-filter>
        </service>
        <service android:name=".MyWearService">
            <intent-filter>
                <action android:name="com.google.android.gms.wearable.BIND_LISTENER" />
            </intent-filter>
        </service>
    </application>
</manifest>
"#,
    );
    // Debug manifest with ACCESS_MOCK_LOCATION must NOT be reported.
    write_file(
        &dir,
        "app_bad/src/debug/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.ACCESS_MOCK_LOCATION" />
</manifest>
"#,
    );
    // Negative cases: targetSdk=25 (AppIndexingService), tools:overrideLibrary (GradleOverrides minSdk),
    // play-services-wearable 8.1.0 (< 8.2.0).
    write_file(
        &dir,
        "app_ok/src/main/AndroidManifest.xml",
        r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:tools="http://schemas.android.com/tools"
    package="com.example.ok">
    <uses-sdk android:minSdkVersion="19" tools:overrideLibrary="com.lib" />
    <application android:label="Ok">
        <service android:name=".MyIndexService">
            <intent-filter>
                <action android:name="com.google.firebase.appindexing.UPDATE_INDEX" />
            </intent-filter>
        </service>
        <service android:name=".MyWearService">
            <intent-filter>
                <action android:name="com.google.android.gms.wearable.BIND_LISTENER" />
            </intent-filter>
        </service>
    </application>
</manifest>
"#,
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "com.google.android.gms:play-services-wearable:18.1.0".into(), path: dir.join("w18.aar") },
            Artifact { coordinates: "com.google.android.gms:play-services-wearable:8.1.0".into(), path: dir.join("w81.aar") },
        ],
        modules: vec![
            Module {
                path: ":app_bad".into(),
                dir: "app_bad".into(),
                kind: Some("app".into()),
                min_sdk: Some(21),
                target_sdk: Some(34),
                classpaths: vec![("debugCompileClasspath".into(), vec![0])],
                ..Module::default()
            },
            Module {
                path: ":app_ok".into(),
                dir: "app_ok".into(),
                kind: Some("app".into()),
                min_sdk: Some(21),
                target_sdk: Some(25),
                classpaths: vec![("debugCompileClasspath".into(), vec![1])],
                ..Module::default()
            },
        ],
        ..Model::default()
    });

    let run = |with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec![
            "AppIndexingService".into(),
            "GradleOverrides".into(),
            "WearableBindListener".into(),
            "MockLocation".into(),
        ];
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let r = Engine::new(cfg).run();
        r.findings
            .iter()
            .map(|f| (r.metas[f.rule as usize].id.to_string(), r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone()))
            .collect::<Vec<_>>()
    };

    let got = run(true);
    assert_eq!(
        got,
        vec![
            (
                "GradleOverrides".into(),
                "app_bad/src/main/AndroidManifest.xml".into(),
                2,
                5,
                "Cannot use placeholder for the package in the manifest; set `applicationId` in `build.gradle` instead".into(),
            ),
            (
                "GradleOverrides".into(),
                "app_bad/src/main/AndroidManifest.xml".into(),
                3,
                15,
                "This `minSdkVersion` value (`19`) is not used; it is always overridden by the value specified in the Gradle build script (`21`)".into(),
            ),
            (
                "GradleOverrides".into(),
                "app_bad/src/main/AndroidManifest.xml".into(),
                3,
                42,
                "This `targetSdkVersion` value (`30`) is not used; it is always overridden by the value specified in the Gradle build script (`34`)".into(),
            ),
            (
                "MockLocation".into(),
                "app_bad/src/main/AndroidManifest.xml".into(),
                4,
                22,
                "Mock locations should only be requested in a test or debug-specific manifest file (typically `src/debug/AndroidManifest.xml`)".into(),
            ),
            (
                "AppIndexingService".into(),
                "app_bad/src/main/AndroidManifest.xml".into(),
                8,
                25,
                "`UPDATE_INDEX` is configured as a service in your app, which is no longer supported for the API level you're targeting. Use a `BroadcastReceiver` instead.".into(),
            ),
            (
                "WearableBindListener".into(),
                "app_bad/src/main/AndroidManifest.xml".into(),
                13,
                25,
                "The `com.google.android.gms.wearable.BIND_LISTENER` action is deprecated".into(),
            ),
        ]
    );

    // Without .greenlight/model: MockLocation, WearableBindListener, and uses-sdk GradleOverrides stay silent.
    let no_model = run(false);
    let ids: Vec<&str> = no_model.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(ids, vec!["GradleOverrides", "AppIndexingService"], "{no_model:?}");

    let _ = std::fs::remove_dir_all(&dir);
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

/// `tests/fixtures/lint-model/private_resource`: an app that checks its dependencies (`:feature`,
/// `:ds`), run through AGP 9.3.2's `:app:lintDebug` (`expected.xml`, its report with the paths made
/// relative). What a dependency module defines is public in the modules that depend on it, and a
/// Kotlin reference to what the app's dependency closure defines is dropped (`filterIncident`).
/// The library is appcompat 1.6.1 as Gradle unpacks it: its `public.txt`, and the lines of its
/// `R.txt` for the resources the project names.
#[test]
fn private_resource_matches_agp_lint_on_an_app_that_checks_its_dependencies() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-model/private_resource");
    let dir = temp_dir("private-resource-agp");
    copy_dir(&fixture.join("project"), &dir);
    let dir = greenlight::paths::canonical(&dir).unwrap();
    let manifests = vec![("debugRuntimeClasspath".to_string(), vec![0])];
    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        lib_manifests: vec![Artifact { coordinates: "androidx.appcompat:appcompat:1.6.1".into(), path: fixture.join("libs/appcompat-1.6.1/AndroidManifest.xml") }],
        modules: vec![
            Module { path: ":app".into(), dir: "app".into(), kind: Some("app".into()), project_deps: vec![":feature".into(), ":ds".into()], manifests: manifests.clone(), ..Module::default() },
            Module { path: ":feature".into(), dir: "feature".into(), kind: Some("lib".into()), project_deps: vec![":ds".into()], manifests, ..Module::default() },
            Module { path: ":ds".into(), dir: "ds".into(), kind: Some("lib".into()), ..Module::default() },
        ],
        ..Model::default()
    });
    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["PrivateResource".into()];
    cfg.model = Some(model);
    let r = Engine::new(cfg).run();
    let mut got: Vec<(String, u32, u32, String)> = r.findings.iter().map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone())).collect();
    got.sort();
    let mut want: Vec<(String, u32, u32, String)> = greenlight::oracle::read_lint(&fixture.join("expected.xml"), &dir, Some("")).unwrap().into_iter().map(|e| (e.file, e.line, e.col, e.msg)).collect();
    want.sort();
    assert_eq!(got, want);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tests/fixtures/lint-model/check_dependencies`: two apps that check their dependencies, run
/// through AGP 9.3.2 (`expected.xml`: the reports of `:app:lintDebug` and `:app2:lintDebug`, paths
/// made relative). lint judges a dependency's files as part of the app: the app's minSdkVersion
/// (`Lib.kt:9`, API 26, is not reported under `:app`'s 26; its message's "current min" is 26), the
/// app's core library desugaring (`Time.kt:6`, `Instant.now()`), D8's backports (`Time.kt:8`), and
/// a KTX extension only where the module's classpath has it (`Deeplinks.kt:5` is not reported).
/// The libraries are those of `tools/ci/lint-classpath.sh` (`core-1.19.1` holds the KTX classes
/// core-ktx 1.13.0 held), and appcompat 1.6.1 as `private_resource` has it.
#[test]
fn check_dependencies_apps_judge_their_dependencies_as_agp_lint_does() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("check_dependencies fixture: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    let lib = |prefix: &str| cp_text.lines().map(str::trim).find(|l| Path::new(l).file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix))).map(PathBuf::from);
    let (Some(android), Some(stdlib), Some(core)) = (lib("android.jar"), lib("kotlin-stdlib"), lib("core-1.19.1")) else {
        println!("check_dependencies fixture: skipped (the lint classpath lacks android.jar, kotlin-stdlib or core-1.19.1)");
        return;
    };
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-model");
    let fixture = fixtures.join("check_dependencies");
    let ids = ["NewApi", "InlinedApi", "UseKtx", "PrivateResource"];
    let mut want: Vec<(String, u32, u32, String)> = Vec::new();
    // `desugar`: whether the model, rather than `app2`'s build script, says it desugars (as a
    // convention plugin's setting reaches the model only); `None`: neither says.
    let run = |tag: &str, desugar: Option<bool>| {
        let dir = temp_dir(tag);
        copy_dir(&fixture.join("project"), &dir);
        let dir = greenlight::paths::canonical(&dir).unwrap();
        if desugar != Some(false) {
            let script = dir.join("app2/build.gradle.kts");
            let text = std::fs::read_to_string(&script).unwrap();
            let text = text.replace("    compileOptions { isCoreLibraryDesugaringEnabled = true }\n", "").replace("    coreLibraryDesugaring(\"com.android.tools:desugar_jdk_libs:2.1.5\")\n", "");
            std::fs::write(&script, text).unwrap();
        }
        let module = |path: &str, kind: &str, min: u32, deps: &[&str], cp: Vec<usize>| Module {
            path: path.into(),
            dir: path.trim_start_matches(':').into(),
            kind: Some(kind.into()),
            min_sdk: Some(min),
            target_sdk: (kind == "app").then_some(35),
            compile_sdk: Some(35),
            boot: vec![android.clone()],
            project_deps: deps.iter().map(|d| d.to_string()).collect(),
            classpaths: vec![("debugCompileClasspath".into(), cp)],
            manifests: if kind == "lib" && path != ":feature" { Vec::new() } else { vec![("debugRuntimeClasspath".into(), vec![0])] },
            ..Module::default()
        };
        let mut app2 = module(":app2", "app", 21, &[":lib2", ":plain"], vec![1]);
        if desugar == Some(true) {
            app2.desugaring = Some(true);
            app2.desugaring_libs = vec!["com.android.tools:desugar_jdk_libs:2.1.5".into()];
        }
        let model = Arc::new(Model {
            key: key::staleness_key(&dir),
            artifacts: vec![
                Artifact { coordinates: "androidx.core:core:1.19.1".into(), path: core.clone() },
                Artifact { coordinates: "org.jetbrains.kotlin:kotlin-stdlib:2.4.21".into(), path: stdlib.clone() },
            ],
            lib_manifests: vec![Artifact { coordinates: "androidx.appcompat:appcompat:1.6.1".into(), path: fixtures.join("private_resource/libs/appcompat-1.6.1/AndroidManifest.xml") }],
            modules: vec![
                module(":app", "app", 26, &[":feature", ":ds"], vec![0, 1]),
                app2,
                module(":feature", "lib", 21, &[":ds"], vec![0, 1]),
                module(":ds", "lib", 21, &[], vec![1]),
                module(":lib2", "lib", 21, &[], vec![1]),
                module(":plain", "lib", 21, &[], vec![1]),
            ],
            ..Model::default()
        });
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = ids.iter().map(|s| s.to_string()).collect();
        cfg.classpath = vec![android.clone(), stdlib.clone(), core.clone()];
        cfg.model = Some(model);
        let r = Engine::new(cfg).run();
        let mut got: Vec<(String, u32, u32, String)> = r.findings.iter().map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone())).collect();
        got.sort();
        let _ = std::fs::remove_dir_all(&dir);
        got
    };
    for e in greenlight::oracle::read_lint(&fixture.join("expected.xml"), &fixture, Some("")).unwrap() {
        if ids.contains(&e.rule.as_str()) {
            want.push((e.file, e.line, e.col, e.msg));
        }
    }
    want.sort();
    assert_eq!(run("check-deps", Some(false)), want, "the build scripts as AGP read them");
    assert_eq!(run("check-deps-model", Some(true)), want, "app2's desugaring from the model only");
    // Neither says: `Instant.now()` in `:lib2` is then reported under `:app2`.
    let without = run("check-deps-none", None);
    assert!(without.iter().any(|(f, l, _, m)| f == "lib2/src/main/java/com/ex/lib2/Time.kt" && *l == 6 && m.contains("java.time.Instant#now")), "{without:?}");
}

/// `tests/fixtures/lint-model/cross_module_resources`: `textSize` and margins given as `@dimen/x`
/// where `x` is defined in another module, and App Links hosts given as `@string/x`, run through
/// `:app:lint` (`checkDependencies`) with AGP 9.3.2 and again with 9.6.0-alpha02, the same findings
/// (`expected.xml`: `:app`'s report, paths made relative; `model`: what `greenlight model` wrote
/// for the build). `:app` depends on `:lib` and `:ds`, on `:dbg` through `debugImplementation`
/// (seen) and on `:rel` through `releaseImplementation` (not seen); `:lib` on `:lib2`
/// (`implementation`, not seen from `:app`) and `:lib4` (`api`, seen); `:other` is no dependency.
/// lint looks at the module of the use's file first, then its dependencies in the order declared;
/// greenlight leaves alone what that order decides, a definition in `src/debug` or `src/release`
/// (`:app`'s own too), a `resValue`, and a dependency's definition that has `tools:ignore`. A host
/// defined in `:lib2` stays `@string/host_lib2` for lint (not a valid web domain); greenlight does
/// not take `:lib2`'s value either, nor `:rel`'s.
#[test]
fn cross_module_resources_are_found_where_agp_lint_finds_them() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-model/cross_module_resources");
    let ids = ["SpUsage", "NegativeMargin", "AppLinkUrlError"];
    let mut want: Vec<(String, u32, u32, String)> = Vec::new();
    for e in greenlight::oracle::read_lint(&fixture.join("expected.xml"), &fixture, Some("")).unwrap() {
        if ids.contains(&e.rule.as_str()) {
            want.push((e.file, e.line, e.col, e.msg));
        }
    }
    want.sort();
    assert_eq!(want.len(), 25, "{want:?}");
    let dir = temp_dir("cross-module-resources");
    copy_dir(&fixture.join("project"), &dir);
    let dir = greenlight::paths::canonical(&dir).unwrap();
    let text = std::fs::read_to_string(fixture.join("model")).unwrap();
    let recorded = Model::parse(&text).unwrap();
    let projects = |m: &Model, path: &str, classpath: &str| -> Vec<String> {
        let module = m.modules.iter().find(|m| m.path == path).unwrap();
        module.classpath_projects.iter().find(|(c, _)| c == classpath).map(|(_, p)| p.clone()).unwrap_or_default()
    };
    // What the code relies on in the model: the project modules on each compile classpath (not
    // those only `release` or the tests name), the source sets' res directories, the `resValue`s.
    assert_eq!(projects(&recorded, ":app", "debugCompileClasspath"), [":dbg", ":ds", ":lib", ":lib4"]);
    assert_eq!(projects(&recorded, ":app", "releaseCompileClasspath"), [":ds", ":lib", ":lib4", ":rel"]);
    assert_eq!(projects(&recorded, ":lib", "debugCompileClasspath"), [":lib2", ":lib4"]);
    // The model with `edit` applied to each of its modules, as of the copy in `dir`.
    let model = |edit: &dyn Fn(&mut Module)| {
        let mut m = Model::parse(&text).unwrap();
        m.key = key::staleness_key(&dir);
        m.modules.iter_mut().for_each(edit);
        Arc::new(m)
    };
    let run = |model: Option<Arc<Model>>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = ids.iter().map(|s| s.to_string()).collect();
        cfg.model = model;
        let r = Engine::new(cfg).run();
        let mut got: Vec<(String, u32, u32, String)> = r.findings.iter().map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone())).collect();
        got.sort();
        for g in &got {
            assert!(want.contains(g), "not in lint's report: {g:?}");
        }
        got
    };
    // The `@dimen/x` or `@string/x` a finding is about.
    let manifest = std::fs::read_to_string(dir.join("app/src/main/AndroidManifest.xml")).unwrap();
    let named = |f: &(String, u32, u32, String)| -> String {
        if f.0.ends_with("AndroidManifest.xml") {
            let line = manifest.lines().nth(f.1 as usize - 1).unwrap_or("");
            return line.split('"').find(|s| s.starts_with("@string/")).unwrap_or("").to_string();
        }
        f.3.split('`').find(|s| s.starts_with("@dimen/")).unwrap_or("").to_string()
    };
    let missed = |got: &[(String, u32, u32, String)]| -> Vec<String> {
        let mut m: Vec<String> = want.iter().filter(|w| !got.contains(w)).map(named).collect();
        m.sort();
        m
    };
    // Each left alone for its own reason: which of two dependencies is declared first
    // (`two_libs`, `neg_two`), a definition in `src/debug/res` (`debug_dp`, `debug_mixed`) or in
    // `:app`'s own `src/release/res` (`rel_own`, whose `release` value lint does not see), a
    // `resValue` (`gen_dp`, `gen_shadow`), `tools:ignore` on the dependency's definition. And the
    // hosts `:lib2` and `:rel` define: lint keeps `@string/host_lib2` and `@string/host_rel`,
    // which greenlight does not decide (the resource may be a `resValue` or a library's).
    let silent = ["@dimen/debug_dp", "@dimen/debug_mixed", "@dimen/gen_dp", "@dimen/gen_shadow", "@dimen/ignored", "@dimen/neg_two", "@dimen/rel_own", "@dimen/two_libs", "@string/host_lib2", "@string/host_rel"];
    let got = run(Some(model(&|_| {})));
    assert_eq!(missed(&got), silent, "{got:?}");
    assert!(got.iter().any(|g| g.0 == "app/src/main/AndroidManifest.xml" && g.1 == 16 && g.3.starts_with("Host matching is case sensitive")), "{got:?}");
    assert!(got.iter().any(|g| g.3.contains("@dimen/dbg_dp")), "{got:?}");
    // Without the model, or where it does not say a module's classpath, only the module's own
    // dimensions (not those with a definition in `src/release/res`); the hosts by what the build
    // scripts declare (`implementation` of `:lib`, not seen; `debugImplementation`, seen;
    // `releaseImplementation`, not seen).
    let own_only = ["@dimen/both_dp", "@dimen/two_libs", "@string/host_dbg", "@string/host_lib"];
    let mut own: Vec<String> = run(None).iter().map(named).collect();
    own.sort();
    assert_eq!(own, own_only);
    let mut own: Vec<String> = run(Some(model(&|m| m.classpath_projects.clear()))).iter().map(named).collect();
    own.sort();
    assert_eq!(own, own_only);
    // A module whose debug variants (flavors) see different modules: its own dimensions only (the
    // hosts again by the build scripts).
    let flavors = |m: &mut Module| {
        if m.path == ":app" {
            let free: Vec<String> = [":dbg", ":ds", ":lib", ":lib4"].map(String::from).to_vec();
            let paid: Vec<String> = [":dbg", ":lib", ":lib4"].map(String::from).to_vec();
            m.classpath_projects = vec![("freeDebugCompileClasspath".into(), free), ("paidDebugCompileClasspath".into(), paid)];
            m.classpaths = m.classpath_projects.iter().map(|(c, _)| (c.clone(), Vec::new())).collect();
        }
    };
    let got = run(Some(model(&flavors)));
    assert!(got.iter().all(|g| g.0.starts_with("lib/") || g.3.contains("@dimen/both_dp") || g.0.ends_with("AndroidManifest.xml")), "{got:?}");
    assert_eq!(got.iter().filter(|g| g.0.starts_with("lib/")).count(), 4, "{got:?}");
    assert_eq!(got.iter().filter(|g| g.0.ends_with("AndroidManifest.xml")).count(), 2, "{got:?}");
    // A build script naming a flavor's configuration, with no model to say what lint's variant
    // compiles against: a host is taken only from the manifest's own module, which defines none.
    let script = dir.join("app/build.gradle.kts");
    let declared = std::fs::read_to_string(&script).unwrap();
    std::fs::write(&script, declared.replace("    debugImplementation(", "    paidImplementation(project(\":other\"))\n    debugImplementation(")).unwrap();
    let got = run(None);
    assert!(!got.iter().any(|g| g.0.ends_with("AndroidManifest.xml")), "{got:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tests/fixtures/lint-model/unused_attribute_appcompat`: two apps with minSdk 21 and the same
/// resources, `:app` depending on `androidx.appcompat:appcompat:1.7.1` and `:plain` on nothing,
/// run through AGP 9.3.2 with lint 9.6.0-alpha02 (`expected.xml`: the reports of `:app:lintDebug`
/// and `:plain:lintDebug`, paths made relative). A `<vector>` as SVG importers write it, with
/// `android:fillType` and an `aapt:attr` `<gradient>` (`startX`…, `<item android:offset>`, all
/// API 24): lint leaves those alone in a module that depends on AppCompat
/// (`ApiDetector.isAttributeOfGradientOrGradientItem`) and reports them in `:plain`. `offset` on a
/// `<layer-list>` item and `tooltipText` are reported in both.
#[test]
fn unused_attribute_leaves_gradients_alone_where_the_module_depends_on_appcompat() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("unused_attribute_appcompat fixture: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    let lib = |prefix: &str| cp_text.lines().map(str::trim).find(|l| Path::new(l).file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix))).map(PathBuf::from);
    let (Some(android), Some(appcompat)) = (lib("android.jar"), lib("appcompat-1.7.1")) else {
        println!("unused_attribute_appcompat fixture: skipped (the lint classpath lacks android.jar or appcompat-1.7.1)");
        return;
    };
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-model/unused_attribute_appcompat");
    let dir = temp_dir("unused-attr-appcompat");
    copy_dir(&fixture.join("project"), &dir);
    let dir = greenlight::paths::canonical(&dir).unwrap();
    let run = |model: Option<Arc<Model>>, classpath: Vec<PathBuf>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["UnusedAttribute".into()];
        cfg.classpath = classpath;
        cfg.model = model;
        let r = Engine::new(cfg).run();
        let mut got: Vec<(String, u32, u32, String)> = r.findings.iter().map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone())).collect();
        got.sort();
        got
    };
    let module = |name: &str, cp: Vec<usize>| Module {
        path: format!(":{name}"),
        dir: name.into(),
        kind: Some("app".into()),
        min_sdk: Some(21),
        target_sdk: Some(35),
        compile_sdk: Some(35),
        boot: vec![android.clone()],
        classpaths: vec![("debugCompileClasspath".into(), cp)],
        ..Module::default()
    };
    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "androidx.appcompat:appcompat:1.7.1".into(), path: appcompat.clone() },
            Artifact { coordinates: "org.jetbrains.kotlin:kotlin-stdlib:2.4.21".into(), path: dir.join("stdlib.jar") },
        ],
        modules: vec![module("app", vec![0, 1]), module("plain", vec![1])],
        ..Model::default()
    });
    let mut want: Vec<(String, u32, u32, String)> = greenlight::oracle::read_lint(&fixture.join("expected.xml"), &fixture, Some("")).unwrap().into_iter().map(|e| (e.file, e.line, e.col, e.msg)).collect();
    want.sort();
    // As `check` runs with the model only: the model's classpath, given before the engine is made.
    assert_eq!(run(Some(model), vec![android.clone(), appcompat.clone()]), want);
    // A Gradle build without a model, whose classpath has AppCompat: greenlight cannot tell which
    // module depends on it, so it leaves the gradients alone in both and reports no more than lint.
    let unsure = run(None, vec![android.clone(), appcompat.clone()]);
    assert!(unsure.iter().all(|f| want.contains(f)), "{unsure:?}");
    assert!(!unsure.iter().any(|(f, ..)| f.ends_with("ic_star.xml")), "{unsure:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn private_resource_reads_aar_zip_and_unpacked_dirs() {
    let dir = temp_dir("private-resource-aar");
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"test.pkg\"><application/></manifest>\n",
    );

    // Library 1: real `.aar` ZIP archive on disk with `public.txt` and `R.txt`.
    let aar_path = dir.join("cache/priv-1.0.0.aar");
    write_stored_zip(
        &aar_path,
        &[
            ("public.txt", b"string pub_str\nattr pub_attr\n"),
            (
                "R.txt",
                b"int string pub_str 0x7f010001\nint string priv_str 0x7f010002\nint string reexported_str 0x7f010003\nint attr pub_attr 0x7f020001\nint attr priv_attr 0x7f020002\nint color priv_color 0x7f030001\nint drawable priv_bg 0x7f040001\nint id priv_id 0x7f050001\n",
            ),
        ],
    );
    // Library 2: unpacked AAR directory exposing `reexported_str` as public (public wins over private).
    let unpacked_manifest = write_file(&dir, "cache/unpacked/AndroidManifest.xml", "<manifest package=\"com.lib.pub\"/>\n");
    write_file(&dir, "cache/unpacked/public.txt", "string reexported_str\n");
    write_file(&dir, "cache/unpacked/R.txt", "int string reexported_str 0x7f010003\n");

    write_file(
        &dir,
        "app/src/main/res/layout/main.xml",
        r#"<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android">
    <TextView
        android:text="@string/priv_str"
        android:hint="@string/pub_str"
        android:contentDescription="@string/reexported_str"
        android:background="?attr/priv_attr"
        android:id="@+id/priv_id" />
</LinearLayout>
"#,
    );
    write_file(
        &dir,
        "app/src/main/res/values/strings.xml",
        r#"<resources xmlns:tools="http://schemas.android.com/tools">
    <string name="priv_str">override bad</string>
    <color name="priv_color" tools:override="true">#fff</color>
    <style name="MyStyle">
        <item name="foo">@string/priv_str</item>
        <item name="bar">?attr/priv_attr</item>
    </style>
</resources>
"#,
    );
    write_file(&dir, "app/src/main/res/drawable/priv_bg.xml", "<shape xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    // Qualified folder (`drawable-v21`) is NOT checked by `beforeCheckFile`.
    write_file(&dir, "app/src/main/res/drawable-v21/priv_bg.xml", "<shape xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    write_file(
        &dir,
        "app/src/main/java/test/pkg/UseRes.kt",
        r#"package test.pkg
fun use(): Int {
    val a = R.attr.priv_attr
    val b = R.string.priv_str
    val c = com.lib.priv.R.string.priv_str
    val d = android.R.string.priv_str
    val e = R.id.priv_id
    return a + b + c + d + e
}
"#,
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![Artifact { coordinates: "com.lib:priv:1.0.0".into(), path: aar_path }],
        lib_manifests: vec![Artifact { coordinates: "com.lib:pub:1.0.0".into(), path: unpacked_manifest }],
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            classpaths: vec![("debugCompileClasspath".into(), vec![0])],
            manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
            ..Module::default()
        }],
        ..Model::default()
    });

    let run = |with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["PrivateResource".into()];
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let r = Engine::new(cfg).run();
        r.findings
            .iter()
            .map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone()))
            .collect::<Vec<_>>()
    };

    let got = run(true);
    assert_eq!(
        got,
        vec![
            (
                "app/src/main/java/test/pkg/UseRes.kt".into(),
                3,
                13,
                "The resource `@attr/priv_attr` is marked as private in com.lib:priv:1.0.0".into(),
            ),
            // `com.lib.priv.R.string.priv_str` (line 5) is not: the app defines `priv_str` itself
            // (`filterIncident`; as `Res.kt:8` of the AGP fixture above).
            (
                "app/src/main/res/drawable/priv_bg.xml".into(),
                0,
                0,
                "Overriding `@drawable/priv_bg` which is marked as private in com.lib:priv:1.0.0. If deliberate, use tools:override=\"true\", otherwise pick a different name.".into(),
            ),
            (
                "app/src/main/res/layout/main.xml".into(),
                3,
                23,
                "The resource `@string/priv_str` is marked as private in com.lib:priv:1.0.0".into(),
            ),
            (
                "app/src/main/res/layout/main.xml".into(),
                6,
                29,
                "The resource `@attr/priv_attr` is marked as private in com.lib:priv:1.0.0".into(),
            ),
            (
                "app/src/main/res/values/strings.xml".into(),
                2,
                19,
                "Overriding `@string/priv_str` which is marked as private in com.lib:priv:1.0.0. If deliberate, use tools:override=\"true\", otherwise pick a different name.".into(),
            ),
            (
                "app/src/main/res/values/strings.xml".into(),
                5,
                26,
                "The resource `@string/priv_str` is marked as private in com.lib:priv:1.0.0".into(),
            ),
            (
                "app/src/main/res/values/strings.xml".into(),
                6,
                26,
                "The resource `@attr/priv_attr` is marked as private in com.lib:priv:1.0.0".into(),
            ),
        ]
    );
    assert!(run(false).is_empty(), "without .greenlight/model, PrivateResource must stay silent");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn incompatible_media_browser_service_compat_version_model_and_hierarchy() {
    let dir = temp_dir("mbsc-version");
    write_file(&dir, "settings.gradle.kts", "include(\":app_old\", \":app_alpha\", \":app_ok\", \":app_no_sub\")\n");
    write_file(
        &dir,
        "app_old/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(\"com.android.support:support-v4:23.4.0\")\n}\n",
    );
    write_file(
        &dir,
        "app_alpha/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(\"com.android.support:support-v4:24.0.0-alpha1\")\n}\n",
    );
    write_file(
        &dir,
        "app_ok/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(\"com.android.support:support-v4:24.0.0\")\n}\n",
    );
    write_file(
        &dir,
        "app_no_sub/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\ndependencies {\n    implementation(\"com.android.support:support-v4:23.2.0\")\n}\n",
    );

    // Base class stub (strict=true: declaring the base class itself must NOT trigger).
    write_file(
        &dir,
        "app_no_sub/src/main/java/android/support/v4/media/MediaBrowserServiceCompat.kt",
        "package android.support.v4.media\nabstract class MediaBrowserServiceCompat\n",
    );
    // Test source subclass in app_no_sub must NOT trigger.
    write_file(
        &dir,
        "app_no_sub/src/test/java/test/pkg/TestSvc.kt",
        "package test.pkg\nimport android.support.v4.media.MediaBrowserServiceCompat\nclass TestSvc : MediaBrowserServiceCompat()\n",
    );
    // Transitive subclass in app_old.
    write_file(
        &dir,
        "app_old/src/main/java/test/pkg/Services.kt",
        "package test.pkg\nimport android.support.v4.media.MediaBrowserServiceCompat\nopen class BaseSvc : MediaBrowserServiceCompat()\nclass ChildSvc : BaseSvc()\n",
    );
    // Anonymous object literal in app_alpha.
    write_file(
        &dir,
        "app_alpha/src/main/java/test/pkg/Anon.kt",
        "package test.pkg\nimport android.support.v4.media.MediaBrowserServiceCompat\nfun make() = object : MediaBrowserServiceCompat() {}\n",
    );
    // Direct subclass in app_ok (support-v4 24.0.0 -> OK).
    write_file(
        &dir,
        "app_ok/src/main/java/test/pkg/OkSvc.kt",
        "package test.pkg\nimport android.support.v4.media.MediaBrowserServiceCompat\nclass OkSvc : MediaBrowserServiceCompat()\n",
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        artifacts: vec![
            Artifact { coordinates: "com.android.support:support-v4:23.4.0".into(), path: dir.join("s234.aar") },
            Artifact { coordinates: "com.android.support:support-v4:24.0.0-alpha1".into(), path: dir.join("s24a.aar") },
            Artifact { coordinates: "com.android.support:support-v4:24.0.0".into(), path: dir.join("s240.aar") },
            Artifact { coordinates: "com.android.support:support-v4:23.2.0".into(), path: dir.join("s232.aar") },
        ],
        modules: vec![
            Module { path: ":app_old".into(), dir: "app_old".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![0])], ..Module::default() },
            Module { path: ":app_alpha".into(), dir: "app_alpha".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![1])], ..Module::default() },
            Module { path: ":app_ok".into(), dir: "app_ok".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![2])], ..Module::default() },
            Module { path: ":app_no_sub".into(), dir: "app_no_sub".into(), kind: Some("app".into()), classpaths: vec![("debugCompileClasspath".into(), vec![3])], ..Module::default() },
        ],
        ..Model::default()
    });

    let run = |with_model: bool| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["IncompatibleMediaBrowserServiceCompatVersion".into()];
        if with_model {
            cfg.model = Some(Arc::clone(&model));
        }
        let r = Engine::new(cfg).run();
        r.findings
            .iter()
            .map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone()))
            .collect::<Vec<_>>()
    };

    let msg = "Using a version of the class that is not forward compatible".to_string();
    assert_eq!(
        run(true),
        vec![
            ("app_alpha/build.gradle.kts".into(), 3, 21, msg.clone()),
            ("app_old/build.gradle.kts".into(), 3, 21, msg),
        ]
    );
    assert!(run(false).is_empty(), "without .greenlight/model, IncompatibleMediaBrowserServiceCompatVersion must stay silent");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_placeholders_res_values_and_build_config_fields_round_trip_and_compat() {
    use greenlight::model::{GeneratedField, Placeholder};

    let model = Model {
        key: "00112233445566778899aabbccddeeff".into(),
        modules: vec![
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                target_sdk: Some(35),
                placeholders: vec![
                    Placeholder { scope: "defaultConfig".into(), name: "appAuthRedirectScheme".into(), value: "com.example.app".into() },
                    Placeholder { scope: "flavor:paid".into(), name: "appAuthRedirectScheme".into(), value: "com.example.paid".into() },
                    Placeholder { scope: "buildType:debug".into(), name: "empty".into(), value: String::new() },
                ],
                res_values: vec![
                    GeneratedField { scope: "defaultConfig".into(), kind: "string".into(), name: "api_host".into(), value: "api.example.com".into() },
                    GeneratedField { scope: "buildType:debug".into(), kind: "bool".into(), name: "use_staging".into(), value: "true".into() },
                ],
                build_config_fields: vec![
                    GeneratedField { scope: "defaultConfig".into(), kind: "String".into(), name: "API_URL".into(), value: "\"https://api.example.com\"".into() },
                    GeneratedField { scope: "buildType:release".into(), kind: "boolean".into(), name: "LOG_HTTP".into(), value: "false".into() },
                ],
                ..Module::default()
            },
            Module {
                path: ":lib".into(),
                dir: "lib".into(),
                kind: Some("lib".into()),
                ..Module::default()
            },
        ],
        ..Model::default()
    };

    let written = model.write();
    let reparsed = Model::parse(&written).unwrap();
    assert_eq!(reparsed, model);

    let app = reparsed.find_module("app").unwrap();
    assert_eq!(app.placeholder("appAuthRedirectScheme"), Some("com.example.app"));
    assert_eq!(app.placeholders_named("appAuthRedirectScheme").map(|p| p.scope.as_str()).collect::<Vec<_>>(), ["defaultConfig", "flavor:paid"]);
    assert_eq!(app.placeholder("empty"), None);
    assert_eq!(app.res_values_named("api_host").next().map(|g| (g.kind.as_str(), g.value.as_str())), Some(("string", "api.example.com")));
    assert_eq!(app.build_config_fields_named("LOG_HTTP").next().map(|g| (g.scope.as_str(), g.value.as_str())), Some(("buildType:release", "false")));

    // Backward compatibility: an old v1 model without placeholder/res-value/build-config-field lines
    // still parses cleanly with empty Vecs.
    let legacy_v1 = "greenlight-model\t1\n\
                     key\t00112233445566778899aabbccddeeff\n\
                     module\t:app\tapp\n\
                     kind\tapp\n\
                     sdk\t24\t35\n";
    let parsed_legacy = Model::parse(legacy_v1).unwrap();
    assert_eq!(parsed_legacy.modules.len(), 1);
    assert!(parsed_legacy.modules[0].placeholders.is_empty());
    assert!(parsed_legacy.modules[0].res_values.is_empty());
    assert!(parsed_legacy.modules[0].build_config_fields.is_empty());

    // Integration: `.greenlight/model` on disk is loaded by `model::apply` for a Gradle project.
    let dir = temp_dir("model-build-fields");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":lib\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(&dir, "lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(&dir, "app/src/main/kotlin/App.kt", "class App\n");
    let disk_model = Model { key: key::staleness_key(&dir), ..model };
    write_file(&dir, MODEL_FILE, &disk_model.write());

    let mut cfg = Config::new(dir.clone());
    greenlight::model::apply(&mut cfg);
    let loaded = cfg.model.as_ref().expect("model loaded from .greenlight/model");
    let loaded_app = loaded.module_for_file("app/src/main/kotlin/App.kt").unwrap();
    assert_eq!(loaded_app.placeholder("appAuthRedirectScheme"), Some("com.example.app"));
    assert_eq!(loaded_app.res_values.len(), 2);
    assert_eq!(loaded_app.build_config_fields.len(), 2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_lint_options_apply_to_groovy_module_without_warning() {
    use greenlight::lintopts::LintOptions;
    use greenlight::rules::Severity;

    let dir = temp_dir("model-lint-opts");
    write_file(&dir, "settings.gradle", "include ':app'\n");
    write_file(
        &dir,
        "app/build.gradle",
        "plugins { id 'com.android.application' }\nandroid {\n  lint {\n    disable 'HardcodedText'\n    warningsAsErrors = true\n  }\n}\n",
    );
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example\">\n  <application android:debuggable=\"true\"/>\n</manifest>\n",
    );
    write_file(
        &dir,
        "app/src/main/res/layout/main.xml",
        "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Hello\"/>\n",
    );

    let mut lint = LintOptions::default();
    lint.disable.push("HardcodedText".into());
    lint.warnings_as_errors = Some(true);

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            min_sdk: Some(24),
            lint,
            ..Module::default()
        }],
        ..Model::default()
    });

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.model = Some(model);
    let engine = Engine::new(cfg);
    assert!(
        !engine.cfg.warnings.iter().any(|w| w.contains("Groovy")),
        "model-covered Groovy module must not emit Groovy lint warning: {:?}",
        engine.cfg.warnings
    );

    let run = engine.run();
    let ids: Vec<(&str, Severity)> = run.findings.iter().map(|f| (run.metas[f.rule as usize].id, run.severity(f))).collect();
    assert!(!ids.iter().any(|(id, _)| *id == "HardcodedText"), "expected HardcodedText disabled, got {ids:?}");
    assert!(ids.iter().any(|(id, sev)| *id == "HardcodedDebugMode" && *sev == Severity::Error), "expected HardcodedDebugMode promoted to Error, got {ids:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_vector_support_lib_controls_vector_checks_in_groovy_module() {
    let dir = temp_dir("model-vector-support");
    write_file(&dir, "settings.gradle", "include ':app'\n");
    write_file(&dir, "app/build.gradle", "plugins { id 'com.android.application' }\n");
    write_file(&dir, "app/src/main/AndroidManifest.xml", "<manifest package=\"com.example\"><application/></manifest>\n");
    let long_path = format!("M0,0 {}", "L1,1 ".repeat(700));
    write_file(
        &dir,
        "app/src/main/res/drawable/ic_vec.xml",
        &format!(
            "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\" android:width=\"24dp\" android:height=\"24dp\" android:viewportWidth=\"24\" android:viewportHeight=\"24\">\n  <path android:fillColor=\"@android:color/black\" android:pathData=\"{long_path}\"/>\n</vector>\n"
        ),
    );

    let run_with = |support: bool| {
        let model = Arc::new(Model {
            key: key::staleness_key(&dir),
            modules: vec![Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                min_sdk: Some(19),
                vector_support_lib: Some(support),
                ..Module::default()
            }],
            ..Model::default()
        });
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["VectorRaster".into(), "VectorPath".into()];
        cfg.model = Some(model);
        let run = Engine::new(cfg).run();
        run.findings.iter().map(|f| run.metas[f.rule as usize].id).collect::<Vec<_>>()
    };

    let without_support = run_with(false);
    assert!(without_support.contains(&"VectorRaster"), "expected VectorRaster when vector_support_lib=false, got {without_support:?}");
    assert!(!without_support.contains(&"VectorPath"), "expected no VectorPath when vector_support_lib=false, got {without_support:?}");

    let with_support = run_with(true);
    assert!(with_support.contains(&"VectorPath"), "expected VectorPath when vector_support_lib=true, got {with_support:?}");
    assert!(!with_support.contains(&"VectorRaster"), "expected no VectorRaster when vector_support_lib=true, got {with_support:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_custom_source_dirs_discover_res_manifest_and_test_sets() {
    use greenlight::model::SourceDir;

    let dir = temp_dir("model-source-dirs");
    write_file(&dir, "settings.gradle", "include ':app'\n");
    write_file(&dir, "app/build.gradle", "plugins { id 'com.android.application' }\n");
    write_file(
        &dir,
        "app/alt/CustomManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"com.example\">\n  <application android:debuggable=\"true\"/>\n</manifest>\n",
    );
    write_file(
        &dir,
        "app/custom-res/layout/screen.xml",
        "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Custom Res Text\"/>\n",
    );
    write_file(&dir, "app/custom-main/com/example/MainFoo.kt", "package com.example\nconst val P = \"/sdcard/main\"\n");
    write_file(&dir, "app/custom-tests/com/example/TestFoo.kt", "package com.example\nconst val T = \"/sdcard/test\"\n");

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            min_sdk: Some(24),
            source_dirs: vec![
                SourceDir { set: "main".into(), kind: "manifest".into(), path: "app/alt/CustomManifest.xml".into() },
                SourceDir { set: "main".into(), kind: "res".into(), path: "app/custom-res".into() },
                SourceDir { set: "main".into(), kind: "kotlin".into(), path: "app/custom-main".into() },
                SourceDir { set: "test".into(), kind: "kotlin".into(), path: "app/custom-tests".into() },
            ],
            ..Module::default()
        }],
        ..Model::default()
    });

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.only = vec!["HardcodedDebugMode".into(), "HardcodedText".into(), "SdCardPath".into()];
    cfg.model = Some(model);
    let run = Engine::new(cfg).run();
    let got: Vec<(&str, &str)> = run.findings.iter().map(|f| (run.metas[f.rule as usize].id, run.files[f.file as usize].rel.as_str())).collect();
    assert!(got.contains(&("HardcodedDebugMode", "app/alt/CustomManifest.xml")), "got {got:?}");
    assert!(got.contains(&("HardcodedText", "app/custom-res/layout/screen.xml")), "got {got:?}");
    assert!(got.contains(&("SdCardPath", "app/custom-main/com/example/MainFoo.kt")), "got {got:?}");
    assert!(!got.iter().any(|(_, rel)| rel.contains("custom-tests")), "custom test source set must be skipped by default, got {got:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_detekt_synthesis_honors_configs_excludes_and_sets_keeping_lint_on() {
    use greenlight::model::DetektModel;

    let dir = temp_dir("model-detekt");
    write_file(&dir, "settings.gradle.kts", "include(\":feature\")\n");
    write_file(&dir, "build.gradle.kts", "fun emptyBuild() {}\n");
    write_file(&dir, "feature/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(&dir, "root-detekt.yml", "style:\n  ForbiddenComment:\n    active: true\n");
    write_file(&dir, "kts-detekt.yml", "empty-blocks:\n  EmptyFunctionBlock:\n    active: true\n");
    write_file(&dir, "feature/feature-detekt.yml", "empty-blocks:\n  EmptyClassBlock:\n    active: true\n");

    write_file(&dir, "src/main/kotlin/RootMain.kt", "// TODO: root\nclass RootMain { fun emptyRoot() {} }\n");
    write_file(&dir, "src/main/kotlin/GenExcluded.kt", "// TODO: excluded\n");
    write_file(&dir, "feature/src/main/kotlin/Feat.kt", "// TODO: feat\nclass EmptyFeat {}\n");
    write_file(
        &dir,
        "feature/src/main/res/layout/feat.xml",
        "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Feat\"/>\n",
    );

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![
            Module {
                path: ":".into(),
                dir: ".".into(),
                detekt: vec![
                    DetektModel {
                        task: "extension".into(),
                        config: vec!["root-detekt.yml".into()],
                        excludes: vec!["**/GenExcluded.kt".into()],
                        build_upon_default_config: Some(false),
                        ..DetektModel::default()
                    },
                    DetektModel {
                        task: "detektBuildScripts".into(),
                        config: vec!["kts-detekt.yml".into()],
                        build_upon_default_config: Some(false),
                        ..DetektModel::default()
                    },
                ],
                ..Module::default()
            },
            Module {
                path: ":feature".into(),
                dir: "feature".into(),
                kind: Some("lib".into()),
                detekt: vec![DetektModel {
                    task: "extension".into(),
                    config: vec!["feature/feature-detekt.yml".into()],
                    build_upon_default_config: Some(false),
                    ..DetektModel::default()
                }],
                ..Module::default()
            },
        ],
        ..Model::default()
    });

    let mut cfg = Config::new(dir.clone());
    cfg.ktlint_enabled = false;
    cfg.model = Some(model);
    let engine = Engine::new(cfg);
    assert!(engine.needs_types(), "model-synthesized module sets must not disable semantic checks");
    let run = engine.run();
    let got: Vec<(&str, &str)> = run.findings.iter().map(|f| (run.metas[f.rule as usize].id, run.files[f.file as usize].rel.as_str())).collect();

    assert!(got.contains(&("ForbiddenComment", "src/main/kotlin/RootMain.kt")), "got {got:?}");
    assert!(!got.iter().any(|(_, rel)| rel.contains("GenExcluded.kt")), "excluded file must not report, got {got:?}");
    assert!(got.contains(&("EmptyFunctionBlock", "build.gradle.kts")), "detektBuildScripts kts set must report EmptyFunctionBlock, got {got:?}");
    assert!(got.contains(&("EmptyClassBlock", "feature/src/main/kotlin/Feat.kt")), "submodule distinct detekt config must apply, got {got:?}");
    assert!(!got.contains(&("ForbiddenComment", "feature/src/main/kotlin/Feat.kt")), "submodule config has buildUponDefaultConfig=false without ForbiddenComment, got {got:?}");
    assert!(got.contains(&("HardcodedText", "feature/src/main/res/layout/feat.xml")), "lint must remain active alongside model detekt sets, got {got:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rtl_enabled_uses_merged_manifest_in_gradle_builds() {
    let layout_rtl = "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:textAlignment=\"viewStart\" android:gravity=\"start\"/>\n";
    let layout_left = "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:paddingLeft=\"8dp\"/>\n";

    // Case 1: App sets android:supportsRtl="true"; library dependencies use RTL attributes
    // (one with no <application>, one with <application><activity/></application>). Neither
    // library nor app should get RtlEnabled.
    let dir1 = temp_dir("rtl-app-sets-true");
    write_file(&dir1, "settings.gradle.kts", "include(\":app\", \":lib1\", \":lib2\")\n");
    write_file(
        &dir1,
        "app/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21; targetSdk = 34 } }\ndependencies { implementation(project(\":lib1\")); implementation(project(\":lib2\")) }\n",
    );
    write_file(
        &dir1,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:supportsRtl=\"true\"/></manifest>\n",
    );
    write_file(&dir1, "lib1/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(&dir1, "lib1/src/main/AndroidManifest.xml", "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    write_file(&dir1, "lib1/src/main/res/layout/a.xml", layout_rtl);
    write_file(&dir1, "lib2/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(
        &dir1,
        "lib2/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application><activity android:name=\".A\"/></application></manifest>\n",
    );
    write_file(&dir1, "lib2/src/main/res/layout/b.xml", layout_rtl);

    let mut cfg1 = Config::new(dir1.clone());
    cfg1.detekt_enabled = false;
    cfg1.only = vec!["RtlEnabled".into()];
    let run1 = Engine::new(cfg1).run();
    assert!(run1.findings.is_empty(), "expected 0 RtlEnabled when app sets supportsRtl, got {:?}", run1.findings);
    let _ = std::fs::remove_dir_all(&dir1);

    // Case 2: App has <application> WITHOUT android:supportsRtl, and library uses RTL attributes.
    // RtlEnabled must report ONCE on app's manifest, NOT on the library's manifest.
    let dir2 = temp_dir("rtl-app-omits");
    write_file(&dir2, "settings.gradle.kts", "include(\":app\", \":lib\")\n");
    write_file(
        &dir2,
        "app/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21; targetSdk = 34 } }\ndependencies { implementation(project(\":lib\")) }\n",
    );
    write_file(
        &dir2,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application/></manifest>\n",
    );
    write_file(&dir2, "lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(&dir2, "lib/src/main/AndroidManifest.xml", "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    write_file(&dir2, "lib/src/main/res/layout/a.xml", layout_rtl);

    let mut cfg2 = Config::new(dir2.clone());
    cfg2.detekt_enabled = false;
    cfg2.only = vec!["RtlEnabled".into()];
    let run2 = Engine::new(cfg2).run();
    let files2: Vec<&str> = run2.findings.iter().map(|f| run2.files[f.file as usize].rel.as_str()).collect();
    assert_eq!(files2, vec!["app/src/main/AndroidManifest.xml"], "expected RtlEnabled only on app manifest");
    let _ = std::fs::remove_dir_all(&dir2);

    // Case 3: App omits supportsRtl in source, but external AAR manifest in .greenlight/model
    // sets android:supportsRtl="true" -> 0 RtlEnabled.
    let dir3 = temp_dir("rtl-aar-manifest");
    let aar_dir = temp_dir("rtl-aar-ext");
    write_file(&dir3, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&dir3, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21; targetSdk = 34 } }\n");
    write_file(
        &dir3,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application/></manifest>\n",
    );
    write_file(&dir3, "app/src/main/res/layout/a.xml", layout_rtl);
    let aar_manifest = write_file(
        &aar_dir,
        "AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:supportsRtl=\"true\"/></manifest>\n",
    );
    let model3 = Arc::new(Model {
        key: key::staleness_key(&dir3),
        lib_manifests: vec![Artifact { coordinates: "com.example:rtl:1.0".into(), path: aar_manifest }],
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            min_sdk: Some(21),
            target_sdk: Some(34),
            manifests: vec![("debugRuntimeClasspath".into(), vec![0])],
            ..Module::default()
        }],
        ..Model::default()
    });
    let mut cfg3 = Config::new(dir3.clone());
    cfg3.detekt_enabled = false;
    cfg3.only = vec!["RtlEnabled".into()];
    cfg3.model = Some(model3);
    let run3 = Engine::new(cfg3).run();
    assert!(run3.findings.is_empty(), "expected 0 RtlEnabled when AAR manifest sets supportsRtl, got {:?}", run3.findings);
    let _ = std::fs::remove_dir_all(&dir3);
    let _ = std::fs::remove_dir_all(&aar_dir);

    // Case 4: Unlinked module (convention plugin -> ModuleKind::Unknown) with no <application>
    // element must not report RtlEnabled (mirrors RtlDetector.getMergedManifestRtlSetting == null).
    let dir4 = temp_dir("rtl-lib-no-app-tag");
    write_file(&dir4, "settings.gradle.kts", "include(\":lib\")\n");
    write_file(&dir4, "lib/build.gradle.kts", "plugins { id(\"my.custom.android.library\") }\n");
    write_file(&dir4, "lib/src/main/AndroidManifest.xml", "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    write_file(&dir4, "lib/src/main/res/layout/a.xml", layout_rtl);
    let mut cfg4 = Config::new(dir4.clone());
    cfg4.detekt_enabled = false;
    cfg4.only = vec!["RtlEnabled".into()];
    let run4 = Engine::new(cfg4).run();
    assert!(run4.findings.is_empty(), "expected 0 RtlEnabled on manifest without <application>, got {:?}", run4.findings);
    let _ = std::fs::remove_dir_all(&dir4);

    // Case 5: Two apps in one build — app_off sets supportsRtl="false" (dep lib_off), app_on sets
    // supportsRtl="true" (dep lib_on). RtlHardcoded fires only on lib_on, not lib_off.
    let dir5 = temp_dir("rtl-two-apps");
    write_file(&dir5, "settings.gradle.kts", "include(\":app_off\", \":app_on\", \":lib_off\", \":lib_on\")\n");
    write_file(
        &dir5,
        "app_off/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21; targetSdk = 34 } }\ndependencies { implementation(project(\":lib_off\")) }\n",
    );
    write_file(
        &dir5,
        "app_off/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:supportsRtl=\"false\"/></manifest>\n",
    );
    write_file(
        &dir5,
        "app_on/build.gradle.kts",
        "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 21; targetSdk = 34 } }\ndependencies { implementation(project(\":lib_on\")) }\n",
    );
    write_file(
        &dir5,
        "app_on/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:supportsRtl=\"true\"/></manifest>\n",
    );
    write_file(&dir5, "lib_off/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(&dir5, "lib_off/src/main/AndroidManifest.xml", "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    write_file(&dir5, "lib_off/src/main/res/layout/a.xml", layout_left);
    write_file(&dir5, "lib_on/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(&dir5, "lib_on/src/main/AndroidManifest.xml", "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    write_file(&dir5, "lib_on/src/main/res/layout/b.xml", layout_left);

    let mut cfg5 = Config::new(dir5.clone());
    cfg5.detekt_enabled = false;
    cfg5.min_sdk = 21;
    cfg5.min_sdk_known = true;
    cfg5.only = vec!["RtlHardcoded".into(), "RtlEnabled".into()];
    let run5 = Engine::new(cfg5).run();
    let got5: Vec<(&str, &str)> = run5.findings.iter().map(|f| (run5.metas[f.rule as usize].id, run5.files[f.file as usize].rel.as_str())).collect();
    assert_eq!(got5, vec![("RtlHardcoded", "lib_on/src/main/res/layout/b.xml")], "got {got5:?}");
    let _ = std::fs::remove_dir_all(&dir5);
}

#[test]
fn model_detekt_prefers_enabled_variant_task_and_excludes_ignored_build_types() {
    use greenlight::model::DetektModel;
    let dir = temp_dir("model-detekt-enabled-bt");
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&dir, "build.gradle.kts", "fun emptyRoot() {}\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(&dir, "disabled-detekt.yml", "empty-blocks:\n  EmptyClassBlock:\n    active: true\n");
    write_file(&dir, "debug-detekt.yml", "style:\n  ForbiddenComment:\n    active: true\n");
    write_file(&dir, "kts-detekt.yml", "empty-blocks:\n  EmptyFunctionBlock:\n    active: true\n");
    write_file(&dir, "app/src/main/kotlin/Main.kt", "class EmptyMain {}\nfun m() {\n    // TODO: main\n}\n");
    write_file(&dir, "app/src/debug/kotlin/Dbg.kt", "fun d() {\n    // TODO: debug\n}\n");
    write_file(&dir, "app/src/release/kotlin/Rel.kt", "fun r() {\n    // TODO: release ignored\n}\n");
    write_file(&dir, "app/src/freeRelease/kotlin/FreeRel.kt", "fun fr() {\n    // TODO: flavor+release ignored\n}\n");
    write_file(&dir, "app/src/benchmark/kotlin/Bench.kt", "fun b() {\n    // TODO: benchmark ignored\n}\n");

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![
            Module {
                path: ":".into(),
                dir: ".".into(),
                detekt: vec![DetektModel {
                    task: "detektBuildScripts".into(),
                    config: vec!["kts-detekt.yml".into()],
                    build_upon_default_config: Some(false),
                    enabled: Some(false),
                    ..DetektModel::default()
                }],
                ..Module::default()
            },
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                detekt: vec![
                    DetektModel {
                        task: "extension".into(),
                        ignored_build_types: vec!["release".into(), "benchmark".into()],
                        build_upon_default_config: Some(false),
                        ..DetektModel::default()
                    },
                    DetektModel {
                        task: "detekt".into(),
                        config: vec!["disabled-detekt.yml".into()],
                        build_upon_default_config: Some(false),
                        enabled: Some(false),
                        ..DetektModel::default()
                    },
                    DetektModel {
                        task: "detektDebug".into(),
                        config: vec!["debug-detekt.yml".into()],
                        build_upon_default_config: Some(false),
                        enabled: Some(true),
                        ..DetektModel::default()
                    },
                ],
                ..Module::default()
            },
        ],
        ..Model::default()
    });

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_defaults = false;
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.model = Some(model);
    let run = Engine::new(cfg).run();
    let got: Vec<(&str, &str)> = run.findings.iter().map(|f| (run.metas[f.rule as usize].id, run.files[f.file as usize].rel.as_str())).collect();

    assert!(got.contains(&("ForbiddenComment", "app/src/main/kotlin/Main.kt")), "enabled detektDebug config must apply: {got:?}");
    assert!(got.contains(&("ForbiddenComment", "app/src/debug/kotlin/Dbg.kt")), "debug source set must be checked: {got:?}");
    assert!(!got.iter().any(|(r, _)| *r == "EmptyClassBlock"), "disabled :app:detekt config must not apply: {got:?}");
    assert!(!got.iter().any(|(_, rel)| rel.contains("src/release/") || rel.contains("src/freeRelease/") || rel.contains("src/benchmark/")), "ignoredBuildTypes must be excluded: {got:?}");
    assert!(!got.iter().any(|(r, rel)| *r == "EmptyFunctionBlock" && *rel == "build.gradle.kts"), "disabled detektBuildScripts must not run: {got:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

/// `Project.getApplicableDensities` from the model, whose `res_configs` are the `defaultConfig`'s and
/// every flavor's together: `MipmapIcons` where every variant keeps a density, and the folders
/// `IconMissingDensityFolder` asks for.
#[test]
fn densities_the_build_keeps_from_the_model() {
    let dir = temp_dir("densities");
    let manifest = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application android:icon=\"@drawable/a\" />\n</manifest>\n";
    let app = "plugins { id(\"com.android.application\") }\n";
    let convention = "plugins { id(\"acme.app\") }\n";
    let own = "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { resourceConfigurations += \"hdpi\" } }\n";
    let debug = |ids| vec![("debugCompileClasspath".to_string(), ids)];
    let flavored = |ids| vec![("freeDebugCompileClasspath".to_string(), ids)];
    let configs = |c: &[&str]| -> Vec<String> { c.iter().map(|s| s.to_string()).collect() };
    let sources = |set: &str, path: &str| greenlight::model::SourceDir { set: set.into(), kind: "manifest".into(), path: path.into() };
    let mut modules = Vec::new();
    let mut module = |name: &str, script: &str, classpaths, res_configs, source_dirs| {
        write_file(&dir, &format!("{name}/build.gradle.kts"), script);
        write_file(&dir, &format!("{name}/src/main/AndroidManifest.xml"), manifest);
        write_file(&dir, &format!("{name}/src/main/res/drawable-xhdpi/a.png"), "");
        modules.push(Module { path: format!(":{name}"), dir: name.into(), kind: Some("app".into()), classpaths, res_configs, source_dirs, ..Module::default() });
    };
    // A convention plugin's density: the module has no flavors, so it is every variant's.
    module("convention", convention, debug(vec![]), configs(&["en", "xhdpi"]), vec![]);
    module("locales", convention, debug(vec![]), configs(&["en", "nodpi"]), vec![]);
    // With flavors, the model does not say whose it is; the script may.
    module("flavored", convention, flavored(vec![]), configs(&["hdpi"]), vec![]);
    module("own", own, flavored(vec![]), configs(&["hdpi"]), vec![]);
    module("own_and_flavor", own, flavored(vec![]), configs(&["hdpi", "xhdpi"]), vec![]);
    // The model and the script disagree (a model written before it had them, another plugin).
    module("unsaid", own, debug(vec![]), vec![], vec![]);
    // The manifest at its usual place is not the module's.
    module("moved", app, debug(vec![]), configs(&["hdpi"]), vec![sources("main", "moved/Manifest/AndroidManifest.xml")]);
    write_file(&dir, "moved/Manifest/AndroidManifest.xml", manifest);
    write_file(&dir, "settings.gradle.kts", "include(\":convention\", \":locales\", \":flavored\", \":own\", \":own_and_flavor\", \":unsaid\", \":moved\")\n");
    let model = Arc::new(Model { key: key::staleness_key(&dir), modules, ..Model::default() });

    let found = |id: &str, model: Option<&Arc<Model>>| -> Vec<(String, String)> {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec![id.into()];
        cfg.model = model.cloned();
        let run = Engine::new(cfg).run();
        let mut v: Vec<_> = run.findings.iter().map(|f| (run.files[f.file as usize].rel.clone(), f.msg.clone())).collect();
        v.sort();
        v
    };
    let files = |v: Vec<(String, String)>| -> Vec<String> { v.into_iter().map(|(f, _)| f).collect() };
    assert_eq!(
        files(found("MipmapIcons", Some(&model))),
        ["convention/src/main/AndroidManifest.xml", "moved/Manifest/AndroidManifest.xml", "own/src/main/AndroidManifest.xml", "own_and_flavor/src/main/AndroidManifest.xml"]
    );
    assert_eq!(
        files(found("MipmapIcons", None)),
        ["own/src/main/AndroidManifest.xml", "own_and_flavor/src/main/AndroidManifest.xml", "unsaid/src/main/AndroidManifest.xml"]
    );
    // `locales` keeps every density; the others keep `xhdpi`, which is there, or `hdpi`, whose
    // folder is not (lint asks for a missing one only beside another it wants), or are undecided.
    let folders = found("IconMissingDensityFolder", Some(&model));
    assert_eq!(folders.len(), 1, "{folders:?}");
    assert_eq!(folders[0].0, "locales/src/main/res");
    assert!(folders[0].1.ends_with(": drawable-hdpi, drawable-mdpi, drawable-xxhdpi"), "{folders:?}");
    // A module whose part of the model is out of date is undecided.
    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["IconMissingDensityFolder".into()];
    cfg.stale_modules = vec!["locales".into()];
    cfg.model = Some(model.clone());
    assert!(Engine::new(cfg).run().findings.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Without a model, the icon checks say nothing where `resourceConfigurations` is named in a part of
/// the build greenlight does not follow: each such place alone.
#[test]
fn icon_densities_where_the_build_is_not_followed() {
    let kotlin = "fun ApplicationExtension.keep() { defaultConfig { resourceConfigurations += \"xhdpi\" } }\n";
    let groovy = "android { defaultConfig { resConfigs 'en', 'xhdpi' } }\n";
    let places = [
        ("", "", true),
        ("app/notes.txt", kotlin, true),
        ("app/src/main/java/Notes.kt", kotlin, true),
        ("build.gradle.kts", "subprojects { extensions.configure<ApplicationExtension> { defaultConfig { resConfigs(\"xhdpi\") } } }\n", false),
        ("gradle/android.gradle", groovy, false),
        ("app/android.gradle", groovy, false),
        ("android.gradle", groovy, false),
        ("config/android/scripts/android.gradle", groovy, false),
        ("other/build.gradle.kts", "project(\":app\") { extensions.configure<ApplicationExtension> { defaultConfig { resConfigs(\"xhdpi\") } } }\n", false),
        ("other/build.gradle.kts", "android { productFlavors { create(\"a\") { resConfigs(\"xhdpi\") } } }\n", true),
        ("buildSrc/src/main/kotlin/Keep.kt", kotlin, false),
        ("build-logic/convention/src/main/kotlin/acme.keep.gradle.kts", "android { defaultConfig { resourceConfigurations += \"xhdpi\" } }\n", false),
    ];
    for (i, (place, text, reported)) in places.into_iter().enumerate() {
        let dir = temp_dir(&format!("densities_elsewhere_{i}"));
        write_file(&dir, "settings.gradle.kts", "includeBuild(\"build-logic\")\ninclude(\":app\", \":other\")\n");
        write_file(&dir, "build-logic/settings.gradle.kts", "include(\":convention\")\n");
        write_file(&dir, "build-logic/convention/build.gradle.kts", "plugins { `kotlin-dsl` }\n");
        write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { minSdk = 24 } }\n");
        write_file(&dir, "app/src/main/AndroidManifest.xml", "<manifest />\n");
        write_file(&dir, "app/src/main/res/drawable-xhdpi/a.png", "");
        if !place.is_empty() {
            write_file(&dir, place, text);
        }
        let found = |model: Option<Arc<Model>>| {
            let mut cfg = Config::new(dir.clone());
            cfg.detekt_enabled = false;
            cfg.only = vec!["IconMissingDensityFolder".into()];
            cfg.model = model;
            Engine::new(cfg).run().findings.len()
        };
        assert_eq!(found(None), usize::from(reported), "{place}");
        // A script the run leaves out (`exclude`) is one greenlight does not follow either.
        if place.ends_with(".gradle.kts") {
            let mut cfg = Config::new(dir.clone());
            cfg.detekt_enabled = false;
            cfg.only = vec!["IconMissingDensityFolder".into()];
            cfg.exclude.push("**/*.gradle.kts".into());
            assert_eq!(Engine::new(cfg).run().findings.len(), 0, "{place} left out");
        }
        let app = Module { path: ":app".into(), dir: "app".into(), kind: Some("app".into()), ..Module::default() };
        let model = Model { key: key::staleness_key(&dir), modules: vec![app], ..Model::default() };
        // The model is the build's own word, but for a script that says otherwise (`Densities::of_model`).
        assert_eq!(found(Some(Arc::new(model))), usize::from(reported || !place.ends_with("/build.gradle.kts") && place != "build.gradle.kts"), "{place} with a model");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The same for `MipmapIcons`: another part of the build may take the module's densities away, move
/// its manifest, or turn a library's resources off.
#[test]
fn mipmap_icons_where_the_build_is_not_followed() {
    let manifest = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application android:icon=\"@drawable/a\" />\n</manifest>\n";
    let kotlin = "fun ApplicationExtension.all() { defaultConfig.resourceConfigurations.clear() }\n";
    let groovy = "android { defaultConfig { resourceConfigurations.clear() } }\n";
    let moved = "android { sourceSets { getByName(\"main\") { manifest.srcFile(\"other/AndroidManifest.xml\") } } }\n";
    // (where, its text, reported in an application, in a library)
    let places = [
        ("", "", true, true),
        ("app/notes.txt", kotlin, true, true),
        ("app/src/main/java/Notes.kt", kotlin, true, true),
        // Another module's own.
        ("other/build.gradle.kts", groovy, true, true),
        ("other/build.gradle.kts", moved, true, true),
        ("other/build.gradle.kts", "android { androidResources { enable = false } }\n", true, true),
        ("build.gradle.kts", "subprojects { extensions.configure<ApplicationExtension> { defaultConfig.resourceConfigurations.clear() } }\n", false, false),
        ("other/build.gradle.kts", "subprojects { android.defaultConfig.resourceConfigurations.clear() }\n", false, false),
        ("other/build.gradle.kts", "project(\":app\").extensions.configure<ApplicationExtension> { defaultConfig { resourceConfigurations.clear() } }\n", false, false),
        ("other/build.gradle.kts", "val app = project(\":app\")\napp.extensions.configure<ApplicationExtension> { defaultConfig { resourceConfigurations.clear() } }\n", false, false),
        ("other/build.gradle.kts", "configure(listOf(project(\":app\"))) { android { defaultConfig { resourceConfigurations.clear() } } }\n", false, false),
        ("other/build.gradle.kts", "fun ApplicationExtension.all() { defaultConfig.resourceConfigurations.clear() }\nsubprojects { the<ApplicationExtension>().all() }\n", false, false),
        ("other/build.gradle.kts", "val all: ApplicationExtension.() -> Unit = { defaultConfig.resourceConfigurations.clear() }\nsubprojects { configure(all) }\n", false, false),
        ("other/build.gradle.kts", "val all = { app: ApplicationExtension -> app.defaultConfig.resourceConfigurations.clear() }\nsubprojects { all(the()) }\n", false, false),
        ("other/build.gradle.kts", "fun all(app: Project) = app.run { android.defaultConfig.resourceConfigurations.clear() }\n", false, false),
        ("other/build.gradle.kts", "fun all() { android.defaultConfig.resourceConfigurations.clear() }\nall()\n", true, true),
        ("build.gradle.kts", "subprojects { android { sourceSets[\"main\"].manifest.srcFile(\"other/AndroidManifest.xml\") } }\n", false, false),
        ("build.gradle.kts", "subprojects { android { androidResources.enable = false } }\n", true, false),
        ("gradle.properties", "android.library.defaults.buildfeatures.androidresources = false\n", true, false),
        ("gradle.properties", "android.library.defaults.buildfeatures.androidresources=true\n", true, true),
        ("gradle/all.gradle", groovy, false, false),
        ("config/android/scripts/all.gradle", groovy, false, false),
        ("gradle/resources.gradle", "android { androidResources { enable = false } }\n", true, false),
        ("buildSrc/src/main/kotlin/All.kt", kotlin, false, false),
        ("build-logic/convention/src/main/java/All.java", "class All { void all(DefaultConfig c) { c.getResourceConfigurations().clear(); } }\n", false, false),
        // Gradle takes the Groovy script of the two.
        ("app/build.gradle", "plugins { id 'com.android.application' }\n", false, false),
    ];
    for (i, (place, text, app, library)) in places.into_iter().enumerate() {
        for (plugin, reported) in [("application", app), ("library", library)] {
            let dir = temp_dir(&format!("mipmap_elsewhere_{i}_{plugin}"));
            write_file(&dir, "settings.gradle.kts", "includeBuild(\"build-logic\")\ninclude(\":app\", \":other\")\n");
            write_file(&dir, "build-logic/settings.gradle.kts", "include(\":convention\")\n");
            write_file(&dir, "app/build.gradle.kts", &format!("plugins {{ id(\"com.android.{plugin}\") }}\nandroid {{ defaultConfig {{ resourceConfigurations += \"hdpi\" }} }}\n"));
            write_file(&dir, "app/src/main/AndroidManifest.xml", manifest);
            write_file(&dir, "other/src/main/AndroidManifest.xml", "<manifest />\n");
            if !place.is_empty() {
                write_file(&dir, place, text);
            }
            let mut cfg = Config::new(dir.clone());
            cfg.detekt_enabled = false;
            cfg.only = vec!["MipmapIcons".into()];
            assert_eq!(Engine::new(cfg).run().findings.len(), usize::from(reported), "{plugin}: {place}: {text}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[test]
fn merged_manifest_placeholders_res_configs_and_app_modules() {
    use greenlight::model::Placeholder;

    // 1. Manifest placeholder substitution in merged RTL evaluation.
    let dir = temp_dir("merged-placeholder-rtl");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":lib\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\ndependencies { implementation(project(\":lib\")) }\n");
    write_file(&dir, "lib/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:supportsRtl=\"${enableRtl}\"/></manifest>\n",
    );
    write_file(&dir, "lib/src/main/AndroidManifest.xml", "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n");
    write_file(
        &dir,
        "lib/src/main/res/layout/item.xml",
        "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\" android:paddingLeft=\"8dp\"/>\n",
    );

    let make_model = |rtl_val: &str| {
        Arc::new(Model {
            key: key::staleness_key(&dir),
            modules: vec![
                Module {
                    path: ":app".into(),
                    dir: "app".into(),
                    kind: Some("app".into()),
                    min_sdk: Some(24),
                    target_sdk: Some(35),
                    project_deps: vec![":lib".into()],
                    placeholders: vec![Placeholder { scope: "defaultConfig".into(), name: "enableRtl".into(), value: rtl_val.into() }],
                    ..Module::default()
                },
                Module { path: ":lib".into(), dir: "lib".into(), kind: Some("lib".into()), min_sdk: Some(24), target_sdk: Some(35), ..Module::default() },
            ],
            ..Model::default()
        })
    };

    let mut cfg_off = Config::new(dir.clone());
    cfg_off.detekt_enabled = false;
    cfg_off.only = vec!["RtlHardcoded".into(), "RtlEnabled".into()];
    cfg_off.model = Some(make_model("false"));
    let run_off = Engine::new(cfg_off).run();
    assert!(run_off.findings.is_empty(), "supportsRtl=\"${{enableRtl}}\" -> false must suppress RTL: {:?}", run_off.findings);

    let mut cfg_on = Config::new(dir.clone());
    cfg_on.detekt_enabled = false;
    cfg_on.only = vec!["RtlHardcoded".into()];
    cfg_on.model = Some(make_model("true"));
    let run_on = Engine::new(cfg_on).run();
    assert_eq!(run_on.findings.len(), 1, "supportsRtl=\"${{enableRtl}}\" -> true must report RtlHardcoded: {:?}", run_on.findings);
    let _ = std::fs::remove_dir_all(&dir);

    // 2. `res_configs` limits MissingTranslation to configured locales.
    let dir2 = temp_dir("res-configs-translation");
    write_file(&dir2, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&dir2, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(&dir2, "app/src/main/res/values/strings.xml", "<resources><string name=\"a\">A</string><string name=\"b\">B</string></resources>\n");
    write_file(&dir2, "app/src/main/res/values-fr/strings.xml", "<resources><string name=\"a\">A fr</string></resources>\n");
    write_file(&dir2, "app/src/main/res/values-de/strings.xml", "<resources><string name=\"a\">A de</string></resources>\n");
    let model2 = Arc::new(Model {
        key: key::staleness_key(&dir2),
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            res_configs: vec!["en".into(), "fr".into()],
            ..Module::default()
        }],
        ..Model::default()
    });
    let mut cfg2 = Config::new(dir2.clone());
    cfg2.detekt_enabled = false;
    cfg2.only = vec!["MissingTranslation".into()];
    cfg2.model = Some(model2);
    let run2 = Engine::new(cfg2).run();
    assert_eq!(run2.findings.len(), 1, "expected 1 MissingTranslation: {:?}", run2.findings);
    assert!(run2.findings[0].msg.contains("French"), "expected only French, got: {}", run2.findings[0].msg);
    assert!(!run2.findings[0].msg.contains("German"), "German is excluded by resConfigs: {}", run2.findings[0].msg);
    let _ = std::fs::remove_dir_all(&dir2);

    // 3. `[lint] app-modules` scopes lint findings to reachable modules while leaving detekt untouched.
    let dir3 = temp_dir("app-modules-scope");
    write_file(&dir3, "settings.gradle.kts", "include(\":app\", \":used\", \":transitive\", \":unused\", \":other_app\", \":other_lib\")\n");
    for m in ["app", "used", "transitive", "unused", "other_app", "other_lib"] {
        let plugin = if m.contains("app") { "com.android.application" } else { "com.android.library" };
        write_file(&dir3, &format!("{m}/build.gradle.kts"), &format!("plugins {{ id(\"{plugin}\") }}\n"));
        write_file(
            &dir3,
            &format!("{m}/src/main/res/layout/l.xml"),
            "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:text=\"Hardcoded\"/>\n",
        );
        write_file(&dir3, &format!("{m}/src/main/kotlin/Foo.kt"), "class Empty {}\n");
    }
    write_file(&dir3, "greenlight.toml", "[detekt]\nenabled = true\n[lint]\napp-modules = [\":app\"]\n");
    let model3 = Arc::new(Model {
        key: key::staleness_key(&dir3),
        modules: vec![
            Module { path: ":app".into(), dir: "app".into(), kind: Some("app".into()), project_deps: vec![":used".into()], ..Module::default() },
            Module { path: ":used".into(), dir: "used".into(), kind: Some("lib".into()), project_deps: vec![":transitive".into()], ..Module::default() },
            Module { path: ":transitive".into(), dir: "transitive".into(), kind: Some("lib".into()), ..Module::default() },
            Module { path: ":unused".into(), dir: "unused".into(), kind: Some("lib".into()), ..Module::default() },
            Module { path: ":other_app".into(), dir: "other_app".into(), kind: Some("app".into()), project_deps: vec![":other_lib".into()], ..Module::default() },
            Module { path: ":other_lib".into(), dir: "other_lib".into(), kind: Some("lib".into()), ..Module::default() },
        ],
        ..Model::default()
    });

    let mut cfg3 = Config::load(dir3.clone(), &dir3.join("greenlight.toml")).unwrap();
    assert_eq!(cfg3.lint_app_modules, vec![":app"]);
    cfg3.only = vec!["HardcodedText".into(), "EmptyClassBlock".into()];
    cfg3.model = Some(model3.clone());
    let run3 = Engine::new(cfg3).run();
    let mut lint_files: Vec<&str> = run3
        .findings
        .iter()
        .filter(|f| run3.metas[f.rule as usize].id == "HardcodedText")
        .map(|f| run3.files[f.file as usize].rel.as_str())
        .collect();
    lint_files.sort();
    assert_eq!(
        lint_files,
        vec![
            "app/src/main/res/layout/l.xml",
            "transitive/src/main/res/layout/l.xml",
            "used/src/main/res/layout/l.xml",
        ]
    );
    let detekt_unused = run3
        .findings
        .iter()
        .any(|f| run3.metas[f.rule as usize].id == "EmptyClassBlock" && run3.files[f.file as usize].rel == "unused/src/main/kotlin/Foo.kt");
    assert!(detekt_unused, "app-modules must only scope lint findings, not detekt");

    // Wildcard `"*"` includes every app module and its transitive deps, still dropping `:unused`.
    let mut cfg3_all = Config::new(dir3.clone());
    cfg3_all.detekt_enabled = false;
    cfg3_all.lint_app_modules = vec!["*".into()];
    cfg3_all.only = vec!["HardcodedText".into()];
    cfg3_all.model = Some(model3);
    let run3_all = Engine::new(cfg3_all).run();
    let mut all_files: Vec<&str> = run3_all.findings.iter().map(|f| run3_all.files[f.file as usize].rel.as_str()).collect();
    all_files.sort();
    assert_eq!(
        all_files,
        vec![
            "app/src/main/res/layout/l.xml",
            "other_app/src/main/res/layout/l.xml",
            "other_lib/src/main/res/layout/l.xml",
            "transitive/src/main/res/layout/l.xml",
            "used/src/main/res/layout/l.xml",
        ]
    );
    let _ = std::fs::remove_dir_all(&dir3);
}

#[test]
fn over_report_audit_regression_tests() {
    let dir = temp_dir("audit-over-reports");
    write_file(
        &dir,
        "src/Audit.kt",
        r#"package p

import android.app.Activity
import android.app.AlarmManager
import android.content.Context
import android.media.ExifInterface
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Build.SERIAL
import android.os.Bundle
import com.google.android.gms.common.GooglePlayServicesNotAvailableException
import com.google.firebase.analytics.FirebaseAnalytics

typealias AlarmAlias = AlarmManager

class Audit : Activity() {
    fun serviceCastOk(ctx: Context): Boolean {
        val check = ctx.getSystemService(Context.ALARM_SERVICE) is WifiManager
        val notCheck = ctx.getSystemService(Context.ALARM_SERVICE) !is WifiManager
        val aliased = ctx.getSystemService(Context.ALARM_SERVICE) as AlarmAlias
        val wifiOk = application.getSystemService(Context.WIFI_SERVICE)
        val wifiOk2 = getApplication().getSystemService(Context.WIFI_SERVICE)
        return check && notCheck && aliased != null && wifiOk != null && wifiOk2 != null
    }

    fun hardwareIdShadowed(SERIAL: String, Build: Holder): String {
        try {
            return SERIAL + Build.SERIAL
        } catch (e: GooglePlayServicesNotAvailableException) {
            val c = Class.forName("android.os.SystemProperties")
            val m = c.getMethod("get", String::class.java)
            return m.invoke(null, "ro.serialno") as String
        }
    }

    fun analyticsShadowed(fa: FirebaseAnalytics) {
        val bundle = Bundle()
        bundle.putString("good_key", "v")
        run {
            val bundle = OtherBag()
            bundle.putString("bad key", "v")
        }
        fa.logEvent("ok_event", bundle)
    }

    fun exifShadowed(): Int {
        fun ExifInterface(x: Int) = x
        return ExifInterface(42)
    }
}

class Holder { val SERIAL = "safe" }
class OtherBag { fun putString(k: String, v: String) {} }
"#,
    );

    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.min_sdk = 21;
    cfg.min_sdk_known = true;
    cfg.only = vec![
        "ServiceCast".into(),
        "WifiManagerLeak".into(),
        "WifiManagerPotentialLeak".into(),
        "HardwareIds".into(),
        "InvalidAnalyticsName".into(),
        "ExifInterface".into(),
    ];
    let run = Engine::new(cfg).run();
    // Only the explicit `import android.media.ExifInterface` line should be reported.
    let got: Vec<(&str, u32, &str)> = run
        .findings
        .iter()
        .map(|f| (run.metas[f.rule as usize].id, f.line, f.msg.as_str()))
        .collect();
    assert_eq!(got.len(), 1, "unexpected over-reports: {got:?}");
    assert_eq!(got[0].0, "ExifInterface");
    assert_eq!(got[0].1, 6);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rtl_enabled_stays_silent_on_convention_plugin_libraries_without_model() {
    let layout_rtl = "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:textAlignment=\"viewStart\" android:gravity=\"start\"/>\n";
    let dir = temp_dir("rtl-conv-plugins");
    write_file(&dir, "settings.gradle.kts", "include(\":app\", \":ui\", \":sessions:repository\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"company.android.application\") }\n");
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:supportsRtl=\"true\"/></manifest>\n",
    );
    for lib in ["ui", "sessions/repository"] {
        write_file(&dir, &format!("{lib}/build.gradle.kts"), "plugins { id(\"company.android.library\") }\n");
        write_file(
            &dir,
            &format!("{lib}/src/main/AndroidManifest.xml"),
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application><service android:name=\".Svc\"/></application></manifest>\n",
        );
        write_file(&dir, &format!("{lib}/src/main/res/layout/a.xml"), layout_rtl);
    }

    // Without .greenlight/model, all module kinds are Unknown -> must not over-report RtlEnabled on library manifests.
    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["RtlEnabled".into()];
    let run = Engine::new(cfg).run();
    assert!(run.findings.is_empty(), "expected 0 RtlEnabled on convention-plugin libraries without model, got {:?}", run.findings);

    // With .greenlight/model identifying :app as Application and libraries as Library, if :app omits
    // supportsRtl, RtlEnabled reports ONLY on :app's manifest (never on the libraries).
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application/></manifest>\n",
    );
    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                min_sdk: Some(24),
                target_sdk: Some(35),
                project_deps: vec![":ui".into(), ":sessions:repository".into()],
                ..Module::default()
            },
            Module { path: ":ui".into(), dir: "ui".into(), kind: Some("lib".into()), min_sdk: Some(24), target_sdk: Some(35), ..Module::default() },
            Module { path: ":sessions:repository".into(), dir: "sessions/repository".into(), kind: Some("lib".into()), min_sdk: Some(24), target_sdk: Some(35), ..Module::default() },
        ],
        ..Model::default()
    });
    let mut cfg_model = Config::new(dir.clone());
    cfg_model.detekt_enabled = false;
    cfg_model.only = vec!["RtlEnabled".into()];
    cfg_model.model = Some(model);
    let run_model = Engine::new(cfg_model).run();
    let files: Vec<&str> = run_model.findings.iter().map(|f| run_model.files[f.file as usize].rel.as_str()).collect();
    assert_eq!(files, vec!["app/src/main/AndroidManifest.xml"], "expected RtlEnabled only on :app with model");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_detekt_coalesces_uniform_monorepo_modules_without_sub_engine_explosion() {
    use greenlight::model::{DetektModel, SourceDir};

    let dir = temp_dir("model-detekt-coalesce");
    write_file(
        &dir,
        "detekt.yml",
        "style:\n  MagicNumber:\n    active: false\n  WildcardImport:\n    active: true\n",
    );
    write_file(
        &dir,
        "ratchet.yml",
        "style:\n  WildcardImport:\n    active: false\n  MaxLineLength:\n    active: true\n    maxLineLength: 20\n",
    );
    write_file(
        &dir,
        "detekt-kts.yml",
        "style:\n  MaxLineLength:\n    active: true\n    maxLineLength: 30\n",
    );

    let mut modules = vec![Module {
        path: ":".into(),
        dir: ".".into(),
        ..Module::default()
    }];
    let total_subs = 60usize;
    for i in 0..total_subs {
        let mdir = format!("features/m{i:02}");
        let is_ratchet = i >= total_subs - 2;
        write_file(
            &dir,
            &format!("{mdir}/build.gradle.kts"),
            if i == 0 {
                "// this line in build.gradle.kts is definitely longer than thirty chars\n"
            } else {
                "plugins {}\n"
            },
        );
        write_file(
            &dir,
            &format!("{mdir}/src/main/kotlin/Foo.kt"),
            if i == 0 {
                "import kotlin.collections.*\nfun f0() = 1\n"
            } else if is_ratchet {
                "import kotlin.collections.*\nval aVeryLongLineInRatchetModule = 1\n"
            } else {
                "fun ok() = 1\n"
            },
        );
        // Should be excluded by lifted `ignoredBuildTypes = [release]` and `**/generated/**`.
        if i == 0 {
            write_file(&dir, &format!("{mdir}/src/release/kotlin/Rel.kt"), "import kotlin.collections.*\n");
            write_file(&dir, &format!("{mdir}/src/main/kotlin/generated/Gen.kt"), "import kotlin.collections.*\n");
        }
        let cfg_path = if is_ratchet {
            dir.join("ratchet.yml").to_string_lossy().into_owned()
        } else {
            dir.join("detekt.yml").to_string_lossy().into_owned()
        };
        let kts_path = dir.join("detekt-kts.yml").to_string_lossy().into_owned();
        modules.push(Module {
            path: format!(":features:m{i:02}"),
            dir: mdir.clone(),
            kind: Some("lib".into()),
            source_dirs: vec![
                SourceDir { set: "main".into(), kind: "kotlin".into(), path: format!("{mdir}/src/main/kotlin") },
                SourceDir { set: "release".into(), kind: "kotlin".into(), path: format!("{mdir}/src/release/kotlin") },
            ],
            detekt: vec![
                DetektModel {
                    task: "detekt".into(),
                    enabled: Some(false),
                    ..DetektModel::default()
                },
                DetektModel {
                    task: "detektDebug".into(),
                    enabled: Some(true),
                    config: vec![cfg_path],
                    excludes: vec!["**/generated/**".into()],
                    ignored_build_types: vec!["release".into()],
                    build_upon_default_config: Some(false),
                    ..DetektModel::default()
                },
                DetektModel {
                    task: "detektBuildScripts".into(),
                    enabled: Some(true),
                    config: vec![kts_path],
                    includes: vec!["build.gradle.kts".into()],
                    build_upon_default_config: Some(false),
                    ..DetektModel::default()
                },
            ],
            ..Module::default()
        });
    }

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules,
        ..Model::default()
    });

    // 1. No explicit detekt config: uniform 58 modules adopt base config (0 sets), 2 ratchet modules
    //    coalesce into 1 set, and all 60 build.gradle.kts scripts coalesce into 1 set (total 2 sets).
    let mut cfg = Config::new(dir.clone());
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.detekt_defaults = false;
    cfg.model = Some(model.clone());
    let engine = Engine::new(cfg);
    assert_eq!(
        engine.cfg.detekt_sets.len(),
        2,
        "expected 2 coalesced detekt_sets (1 kts + 1 ratchet), got {}: {:?}",
        engine.cfg.detekt_sets.len(),
        engine.cfg.detekt_sets.iter().map(|s| &s.include).collect::<Vec<_>>()
    );
    assert_eq!(engine.cfg.detekt_sets[0].include, vec!["*/**/build.gradle.kts"]);
    assert!(
        engine.cfg.detekt_exclude.len() <= 5,
        "expected shared excludes/ignoredBuildTypes to lift into global globs, got {:?}",
        engine.cfg.detekt_exclude
    );
    let run = engine.run();
    let got: Vec<(String, &'static str)> = run
        .findings
        .iter()
        .map(|f| (run.files[f.file as usize].rel.clone(), run.metas[f.rule as usize].id))
        .collect();
    assert_eq!(
        got,
        vec![
            ("features/m00/build.gradle.kts".into(), "MaxLineLength"),
            ("features/m00/src/main/kotlin/Foo.kt".into(), "WildcardImport"),
            ("features/m58/src/main/kotlin/Foo.kt".into(), "MaxLineLength"),
            ("features/m59/src/main/kotlin/Foo.kt".into(), "MaxLineLength"),
        ]
    );

    // 2. Explicit detekt config already loaded (like greenlight.toml) must NOT be overwritten by
    //    the uniform submodule base config, and still coalesces cleanly.
    let override_yml = write_file(&dir, "override.yml", "style:\n  WildcardImport:\n    active: false\n");
    let mut cfg_explicit = Config::new(dir.clone());
    cfg_explicit.lint_enabled = false;
    cfg_explicit.ktlint_enabled = false;
    cfg_explicit.detekt_defaults = false;
    cfg_explicit.load_detekt_configs(&[override_yml]).unwrap();
    cfg_explicit.model = Some(model.clone());
    let eng_explicit = Engine::new(cfg_explicit);
    assert_eq!(eng_explicit.cfg.detekt_sets.len(), 2);
    let run_explicit = eng_explicit.run();
    let got_explicit: Vec<(String, &'static str)> = run_explicit
        .findings
        .iter()
        .map(|f| (run_explicit.files[f.file as usize].rel.clone(), run_explicit.metas[f.rule as usize].id))
        .collect();
    assert!(
        !got_explicit.iter().any(|(_, r)| *r == "WildcardImport"),
        "explicit greenlight.toml detekt config should not be overridden by uniform submodule config: {got_explicit:?}"
    );

    // 3. Verify PathIndex lookups match exact module and source_dir.
    assert_eq!(model.find_module("features/m42").map(|m| m.path.as_str()), Some(":features:m42"));
    assert_eq!(model.module_for_file("features/m42/src/main/kotlin/Foo.kt").map(|m| m.path.as_str()), Some(":features:m42"));
    assert_eq!(
        model.source_dir_for_file("features/m42/src/main/kotlin/Foo.kt").map(|(m, sd)| (m.path.as_str(), sd.set.as_str())),
        Some((":features:m42", "main"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn rtl_compat_stays_silent_where_the_min_sdk_is_unknown() {
    // `textAlignment` without a gravity, and `paddingStart` alone, ask a project below API 17 for
    // their pre-17 forms too (RtlCompat).
    let layout = "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" android:paddingStart=\"4dp\" android:textAlignment=\"viewStart\"/>\n";
    let dir = temp_dir("rtl-compat-unknown-min");
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"company.android.application\") }\n");
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:supportsRtl=\"true\"/></manifest>\n",
    );
    write_file(&dir, "app/src/main/res/layout/a.xml", layout);
    let run_with = |min: Option<u32>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["RtlCompat".into()];
        if let Some(m) = min {
            cfg.min_sdk = m;
            cfg.min_sdk_known = true;
        }
        cfg.target_sdk = Some(34);
        Engine::new(cfg).run()
    };
    // No level greenlight can read: silent, not "project specifies 1".
    let unknown = run_with(None);
    assert!(unknown.findings.is_empty(), "expected no RtlCompat with an unknown minSdk, got {:?}", unknown.findings);
    // A configured level below 17 still reports.
    let low = run_with(Some(14));
    assert_eq!(low.findings.len(), 2, "{:?}", low.findings);
    assert!(low.findings.iter().all(|f| f.msg.contains("project specifies 14")), "{:?}", low.findings);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_detekt_build_scripts_skips_settings_and_defaults_budc_false() {
    use greenlight::model::DetektModel;

    let dir = temp_dir("model-detekt-build-scripts");
    // Main config enables build-upon-default-config = true; kts config turns on ONLY ForbiddenComment.
    let main_yml = write_file(&dir, "detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    let kts_yml = write_file(&dir, "detekt-kts.yml", "style:\n  ForbiddenComment:\n    active: true\n");

    // `settings.gradle.kts` has a ForbiddenComment AND default-config violations; must NOT be checked
    // by `detektBuildScripts` when `includes` is empty.
    write_file(&dir, "settings.gradle.kts", "// TODO: settings\nfun emptySettings() {}\n");
    // `build.gradle.kts` and `app/build.gradle.kts` have both a ForbiddenComment (configured in
    // detekt-kts.yml) AND an EmptyFunctionBlock (only active if build-upon-default-config = true!).
    write_file(&dir, "build.gradle.kts", "// TODO: root build\nfun emptyRoot() {}\n");
    write_file(&dir, "app/build.gradle.kts", "// TODO: app build\nfun emptyApp() {}\n");
    write_file(&dir, "app/src/main/kotlin/Ok.kt", "fun ok(x: Int) = x + 1\n");

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![
            Module {
                path: ":".into(),
                dir: ".".into(),
                detekt: vec![DetektModel {
                    task: "detektBuildScripts".into(),
                    enabled: Some(true),
                    config: vec![kts_yml.to_string_lossy().into_owned()],
                    // Empty includes (e.g. `setSource(file("build.gradle.kts"))`) and unset BUDC.
                    includes: vec![],
                    build_upon_default_config: None,
                    ..DetektModel::default()
                }],
                ..Module::default()
            },
            Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                detekt: vec![
                    DetektModel {
                        task: "detektDebug".into(),
                        enabled: Some(true),
                        config: vec![main_yml.to_string_lossy().into_owned()],
                        build_upon_default_config: Some(true),
                        ..DetektModel::default()
                    },
                    DetektModel {
                        task: "detektBuildScripts".into(),
                        enabled: Some(true),
                        config: vec![kts_yml.to_string_lossy().into_owned()],
                        includes: vec![],
                        build_upon_default_config: None,
                        ..DetektModel::default()
                    },
                ],
                ..Module::default()
            },
        ],
        ..Model::default()
    });

    let mut cfg = Config::new(dir.clone());
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.detekt_defaults = true;
    cfg.load_detekt_configs(&[main_yml]).unwrap();
    cfg.model = Some(model);

    let run = Engine::new(cfg).run();
    let got: Vec<(String, &'static str)> = run
        .findings
        .iter()
        .map(|f| (run.files[f.file as usize].rel.clone(), run.metas[f.rule as usize].id))
        .collect();
    assert_eq!(
        got,
        vec![
            ("app/build.gradle.kts".into(), "ForbiddenComment"),
            ("build.gradle.kts".into(), "ForbiddenComment"),
        ],
        "expected only ForbiddenComment on build.gradle.kts (no settings.gradle.kts, no default-config EmptyFunctionBlock), got {got:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A project with no `detektBuildScripts` task (the root, which applies no convention plugin) has
/// its `build.gradle.kts` checked by no detekt task: the main run must not check it under the main
/// configuration, as it would any Kotlin file no set takes.
#[test]
fn model_scripts_no_build_script_task_takes_are_not_checked() {
    use greenlight::model::DetektModel;

    let dir = temp_dir("model-detekt-root-script");
    let main_yml = write_file(&dir, "detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    let kts_yml = write_file(&dir, "detekt-kts.yml", "style:\n  ForbiddenComment:\n    active: true\n");
    // The root script and one in a directory that is no project: an EmptyFunctionBlock each, which
    // the main configuration (build-upon-default-config = true) reports.
    write_file(&dir, "build.gradle.kts", "// TODO: root build\nfun emptyRoot() {}\n");
    write_file(&dir, "gradle/extra.gradle.kts", "fun emptyExtra() {}\n");
    write_file(&dir, "app/build.gradle.kts", "// TODO: app build\nfun emptyApp() {}\n");
    write_file(&dir, "app/src/main/kotlin/Empty.kt", "fun emptyMain() {}\n");

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            detekt: vec![
                DetektModel {
                    task: "detektDebug".into(),
                    enabled: Some(true),
                    config: vec![main_yml.to_string_lossy().into_owned()],
                    build_upon_default_config: Some(true),
                    ..DetektModel::default()
                },
                DetektModel {
                    task: "detektBuildScripts".into(),
                    enabled: Some(true),
                    config: vec![kts_yml.to_string_lossy().into_owned()],
                    includes: vec!["build.gradle.kts".into()],
                    build_upon_default_config: None,
                    ..DetektModel::default()
                },
            ],
            ..Module::default()
        }],
        ..Model::default()
    });

    let mut cfg = Config::new(dir.clone());
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.detekt_defaults = true;
    cfg.load_detekt_configs(&[main_yml]).unwrap();
    cfg.model = Some(model);

    let run = Engine::new(cfg).run();
    let mut got: Vec<(String, &'static str)> = run.findings.iter().map(|f| (run.files[f.file as usize].rel.clone(), run.metas[f.rule as usize].id)).collect();
    got.sort();
    assert_eq!(
        got,
        vec![("app/build.gradle.kts".into(), "ForbiddenComment"), ("app/src/main/kotlin/Empty.kt".into(), "EmptyFunctionBlock")],
        "the module's script is checked by its task alone, the sources by the main run, and the scripts no task takes by nothing: {got:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn vector_checks_stay_silent_when_gradle_min_sdk_is_unknown() {
    let dir = temp_dir("vector-unknown-min-sdk");
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"company.android.application\") }\n");
    write_file(
        &dir,
        "app/src/main/AndroidManifest.xml",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application/></manifest>\n",
    );
    // Leading `.5` triggers InvalidVectorPath when minSdk < 23; vector + app:srcCompat triggers
    // VectorDrawableCompat when minSdk < 21.
    write_file(
        &dir,
        "app/src/main/res/drawable/ic_sample.xml",
        "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\" android:width=\"24dp\" android:height=\"24dp\" android:viewportWidth=\"24\" android:viewportHeight=\"24\"><path android:pathData=\"M.5,1e-2 L10,10\"/></vector>\n",
    );
    write_file(
        &dir,
        "app/src/main/res/layout/screen.xml",
        "<ImageView xmlns:android=\"http://schemas.android.com/apk/res/android\" xmlns:app=\"http://schemas.android.com/apk/res-auto\" app:srcCompat=\"@drawable/ic_sample\"/>\n",
    );

    let run_with = |min: Option<u32>| {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["InvalidVectorPath".into(), "VectorDrawableCompat".into()];
        if let Some(m) = min {
            cfg.min_sdk = m;
            cfg.min_sdk_known = true;
        }
        Engine::new(cfg).run()
    };

    // Unknown minSdk in a Gradle project: both checks stay silent (matching RtlCompat & ConvertToWebp).
    let unknown = run_with(None);
    assert!(
        unknown.findings.is_empty(),
        "expected 0 InvalidVectorPath/VectorDrawableCompat with unknown minSdk, got {:?}",
        unknown.findings
    );

    // Known low minSdk (19): both checks fire.
    let low = run_with(Some(19));
    let ids: Vec<&str> = low.findings.iter().map(|f| low.metas[f.rule as usize].id).collect();
    assert!(ids.contains(&"InvalidVectorPath"), "expected InvalidVectorPath at minSdk 19, got {ids:?}");
    assert!(ids.contains(&"VectorDrawableCompat"), "expected VectorDrawableCompat at minSdk 19, got {ids:?}");

    // Known minSdk >= 23: neither check fires.
    let high = run_with(Some(24));
    assert!(high.findings.is_empty(), "expected 0 findings at minSdk 24, got {:?}", high.findings);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch3_typed_detekt_and_lint_over_report_regressions() {
    let dir = temp_dir("batch3-over-reports");

    // 1. NoNameShadowing: function type param labels, non-local member properties, anonymous
    //    objects inside companion/object methods, and qualified/named-arg `it` must not report;
    //    real local shadowing and real nested implicit `it` still report.
    write_file(
        &dir,
        "shadow/Sample.kt",
        r#"package shadow

interface Callback {
    val state: Int
    fun onEvent(state: Int)
}

object Holder {
    val it: Int = 0
}

fun accept(it: Int) {}

object Factory {
    fun create(state: Int): Callback {
        val cb: (state: Int) -> Unit = { _ -> }
        fun nested(listener: (state: Int) -> Unit) {}
        val obj = object : Callback {
            override val state: Int = 1
            override fun onEvent(state: Int) {}
        }
        return obj
    }

    fun realShadow(x: Int) {
        val x = 2
        println(x)
    }

    fun lambdaQualifiedIt(xs: List<Int>, ys: List<Int>) {
        xs.forEach {
            ys.forEach {
                println(Holder.it)
                accept(it = 1)
            }
        }
    }

    fun lambdaRealImplicitIt(xs: List<Int>, ys: List<Int>) {
        xs.forEach {
            ys.forEach {
                println(it)
            }
        }
    }
}
"#,
    );
    {
        let mut cfg = Config::new(dir.join("shadow"));
        cfg.lint_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["NoNameShadowing".into()];
        if let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") {
            cfg.read_classpath_file(Path::new(&cp));
        }
        let run = Engine::new(cfg).run();
        let got: Vec<(u32, String)> = run.findings.iter().map(|f| (f.line, f.msg.clone())).collect();
        let has_cp = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH").is_some();
        if has_cp {
            assert_eq!(
                got,
                vec![
                    (26, "Name shadowed: x".to_string()),
                    (41, "Name shadowed: implicit lambda parameter 'it'".to_string()),
                ],
                "unexpected NoNameShadowing findings: {got:?}"
            );
        } else {
            assert_eq!(got, vec![(26, "Name shadowed: x".to_string())], "unexpected NoNameShadowing findings: {got:?}");
        }
    }

    // 2. PrivateResource: an AAR directory with public.txt but NO R.txt must not claim arbitrary
    //    resources are private, and XML refs to a `tools:override="true"` resource stay silent.
    let pr_dir = dir.join("priv");
    write_file(&pr_dir, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&pr_dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(&pr_dir, "app/src/main/AndroidManifest.xml", "<manifest package=\"app.pkg\"><application/></manifest>\n");
    let no_r_manifest = write_file(&pr_dir, "aar-no-r/AndroidManifest.xml", "<manifest package=\"lib.no_r\"/>\n");
    write_file(&pr_dir, "aar-no-r/public.txt", "string only_public\n");
    let with_r_manifest = write_file(&pr_dir, "aar-with-r/AndroidManifest.xml", "<manifest package=\"lib.with_r\"/>\n");
    write_file(&pr_dir, "aar-with-r/public.txt", "string pub_a\n");
    write_file(&pr_dir, "aar-with-r/R.txt", "int string pub_a 0x1\nint color priv_override 0x2\n");
    write_file(
        &pr_dir,
        "app/src/main/res/values/colors.xml",
        r#"<resources xmlns:tools="http://schemas.android.com/tools">
    <color name="priv_override" tools:override="true">#ffffff</color>
</resources>
"#,
    );
    write_file(
        &pr_dir,
        "app/src/main/res/layout/screen.xml",
        r#"<View xmlns:android="http://schemas.android.com/apk/res/android"
    android:background="@color/priv_override"
    android:contentDescription="@string/unrelated_app_string" />
"#,
    );
    {
        let model = Arc::new(Model {
            key: key::staleness_key(&pr_dir),
            lib_manifests: vec![
                Artifact { coordinates: "com.lib:no-r:1.0".into(), path: no_r_manifest },
                Artifact { coordinates: "com.lib:with-r:1.0".into(), path: with_r_manifest },
            ],
            modules: vec![Module {
                path: ":app".into(),
                dir: "app".into(),
                kind: Some("app".into()),
                manifests: vec![("debugRuntimeClasspath".into(), vec![0, 1])],
                ..Module::default()
            }],
            ..Model::default()
        });
        let mut cfg = Config::new(pr_dir.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["PrivateResource".into()];
        cfg.model = Some(model);
        let run = Engine::new(cfg).run();
        assert!(run.findings.is_empty(), "expected 0 PrivateResource over-reports, got {:?}", run.findings);
    }

    // 3. DoubleMutabilityForCollection + NewApi / InlinedApi per-module minSdk & coreLibraryDesugaring
    //    (requires GREENLIGHT_TEST_LINT_CLASSPATH).
    if let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") {
        let cp_path = Path::new(&cp);

        // 3a. DoubleMutabilityForCollection must stay silent on mutability-flexible Java
        //     collections (even when annotated @NonNull/@Nullable in SDK or followed by `!!`),
        //     while still reporting explicit MutableList.
        let dm_dir = dir.join("dm");
        write_file(
            &dm_dir,
            "Sample.kt",
            r#"package dm
import android.content.SharedPreferences
import java.util.Collections

fun check(prefs: SharedPreferences) {
    var fromSdkNullable = prefs.getStringSet("k", null)
    var fromSdkNonNull = prefs.getStringSet("k", null)!!
    var fromCollections = Collections.emptyList<String>()!!
    var explicit: MutableList<String> = mutableListOf()
    println("$fromSdkNullable $fromSdkNonNull $fromCollections $explicit")
}
"#,
        );
        let mut cfg = Config::new(dm_dir);
        cfg.lint_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["DoubleMutabilityForCollection".into()];
        cfg.read_classpath_file(cp_path);
        let run = Engine::new(cfg).run();
        let got: Vec<u32> = run.findings.iter().map(|f| f.line).collect();
        assert_eq!(got, vec![9], "expected only explicit MutableList on line 9, got {:?}", run.findings);

        // 3b. NewApi & InlinedApi honor per-module minSdk from `.greenlight/model` and suppress
        //     `java.time.*` when `isCoreLibraryDesugaringEnabled = true`.
        let api_dir = dir.join("api");
        write_file(&api_dir, "settings.gradle.kts", "include(\":legacy\", \":modern\", \":desugared\")\n");
        write_file(&api_dir, "legacy/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
        write_file(&api_dir, "modern/build.gradle.kts", "plugins { id(\"com.android.library\") }\n");
        write_file(
            &api_dir,
            "desugared/build.gradle.kts",
            "plugins { id(\"com.android.library\") }\nandroid { compileOptions { isCoreLibraryDesugaringEnabled = true } }\n",
        );
        let kt_src = r#"package api
import java.time.Instant

fun now(): Instant = Instant.now()
"#;
        write_file(&api_dir, "legacy/src/main/java/api/Use.kt", kt_src);
        write_file(&api_dir, "modern/src/main/java/api/Use.kt", kt_src);
        write_file(&api_dir, "desugared/src/main/java/api/Use.kt", kt_src);

        let model = Arc::new(Model {
            key: key::staleness_key(&api_dir),
            modules: vec![
                Module { path: ":legacy".into(), dir: "legacy".into(), kind: Some("lib".into()), min_sdk: Some(24), ..Module::default() },
                Module { path: ":modern".into(), dir: "modern".into(), kind: Some("lib".into()), min_sdk: Some(29), ..Module::default() },
                Module { path: ":desugared".into(), dir: "desugared".into(), kind: Some("lib".into()), min_sdk: Some(24), ..Module::default() },
            ],
            ..Model::default()
        });
        let mut cfg = Config::new(api_dir);
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.min_sdk = 24;
        cfg.min_sdk_known = true;
        cfg.only = vec!["NewApi".into()];
        cfg.model = Some(model);
        cfg.read_classpath_file(cp_path);
        let run = Engine::new(cfg).run();
        let files: Vec<&str> = run.findings.iter().map(|f| run.files[f.file as usize].rel.as_str()).collect();
        assert_eq!(files, vec!["legacy/src/main/java/api/Use.kt"], "expected NewApi only in :legacy, got {:?}", run.findings);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// The model of `tests/fixtures/lint-model/missing_class`'s project as `greenlight model` writes
/// it: `:app` (whose debug compile classpath holds `:lib`, and `appcompat` when `with` has it),
/// `:lib` (whose own `implementation(project(":deep"))` the app does not see) and `:deep`.
fn missing_class_model(dir: &Path, boot: &Path, with: Option<&Path>) -> Model {
    use greenlight::model::SourceDir;
    let sd = |set: &str, kind: &str, path: &str| SourceDir { set: set.into(), kind: kind.into(), path: path.into() };
    let module = |path: &str, kind: &str, ns: &str, projects: &[&str], ids: Vec<usize>, dirs: Vec<SourceDir>| Module {
        path: path.into(),
        dir: path.trim_start_matches(':').into(),
        kind: Some(kind.into()),
        min_sdk: Some(21),
        compile_sdk: Some(35),
        boot: vec![boot.to_path_buf()],
        classpaths: vec![("debugCompileClasspath".into(), ids)],
        classpath_projects: vec![("debugCompileClasspath".into(), projects.iter().map(|p| p.to_string()).collect())],
        namespace: Some(ns.into()),
        codegen: Some(Vec::new()),
        source_dirs: dirs,
        ..Module::default()
    };
    let main = |m: &str| vec![sd("main", "manifest", &format!("{m}/src/main/AndroidManifest.xml")), sd("main", "res", &format!("{m}/src/main/res")), sd("main", "kotlin", &format!("{m}/src/main/java"))];
    let mut app_dirs = main("app");
    app_dirs.push(sd("debug", "res", "app/src/debug/res"));
    let artifacts: Vec<Artifact> = with.map(|p| Artifact { coordinates: "androidx.appcompat:appcompat:1.7.1".into(), path: p.to_path_buf() }).into_iter().collect();
    let ids: Vec<usize> = (0..artifacts.len()).collect();
    Model {
        key: key::staleness_key(dir),
        artifacts,
        modules: vec![
            module(":app", "app", "com.example.app", &[":lib"], ids, app_dirs),
            module(":lib", "lib", "com.example.lib", &[":deep"], Vec::new(), main("lib")),
            module(":deep", "lib", "com.example.deep", &[], Vec::new(), main("deep")),
        ],
        ..Model::default()
    }
}

/// `tests/fixtures/lint-model/missing_class` (#186): a Kotlin-only app without AppCompat whose
/// layouts, menus, drawables, transitions, preference headers and manifest name AppCompat's (and
/// others') classes, run through AGP 9.3.2's `:app:lintDebug` (`expected.xml`, paths made
/// relative): lint reports every class its lookup does not find, whatever its package, in `main`
/// and in `debug`, and a class of a library module's own `implementation` dependency (`DeepView`).
/// `expected-present.xml` is the same app with `implementation("androidx.appcompat:appcompat:1.7.1")`.
#[test]
fn missing_class_matches_agp_lint_where_the_model_says_all_its_lookup_sees() {
    let Some(cp) = std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH") else {
        println!("missing_class fixture: skipped (GREENLIGHT_TEST_LINT_CLASSPATH is not set)");
        return;
    };
    let cp_text = std::fs::read_to_string(&cp).unwrap_or_default();
    let lib = |prefix: &str| cp_text.lines().map(str::trim).find(|l| Path::new(l).file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix))).map(PathBuf::from);
    let (Some(android), Some(appcompat)) = (lib("android.jar"), lib("appcompat-1.7.1")) else {
        println!("missing_class fixture: skipped (the lint classpath lacks android.jar or appcompat-1.7.1)");
        return;
    };
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-model/missing_class");
    let ids = ["MissingClass", "Instantiatable", "InnerclassSeparator"];
    let run = |tag: &str, with: bool| {
        let dir = temp_dir(tag);
        copy_dir(&fixture.join("project"), &dir);
        let dir = greenlight::paths::canonical(&dir).unwrap();
        if with {
            let script = dir.join("app/build.gradle.kts");
            let text = std::fs::read_to_string(&script).unwrap();
            std::fs::write(&script, format!("{text}dependencies {{ implementation(\"androidx.appcompat:appcompat:1.7.1\") }}\n")).unwrap();
        }
        let model = missing_class_model(&dir, &android, with.then_some(appcompat.as_path()));
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = ids.iter().map(|s| s.to_string()).collect();
        cfg.classpath = std::iter::once(android.clone()).chain(with.then(|| appcompat.clone())).collect();
        cfg.model = Some(Arc::new(model));
        let engine = Engine::new(cfg);
        let r = engine.run();
        let mut got: Vec<(String, String, u32, u32, String)> = r.findings.iter().map(|f| (r.files[f.file as usize].rel.clone(), engine.metas[f.rule as usize].id.to_string(), f.line, f.col, f.msg.clone())).collect();
        got.sort();
        let handoff = greenlight::lint_handoff::plan(&engine, &greenlight::lint_handoff::Options::default());
        let _ = std::fs::remove_dir_all(&dir);
        (got, handoff)
    };
    let want = |file: &str| {
        let mut want: Vec<(String, String, u32, u32, String)> =
            greenlight::oracle::read_lint(&fixture.join(file), &fixture, Some("")).unwrap().into_iter().map(|e| (e.file, e.rule, e.line, e.col, e.msg)).collect();
        want.sort();
        want
    };
    for (tag, with, file) in [("missing-class-absent", false, "expected.xml"), ("missing-class-present", true, "expected-present.xml")] {
        let (got, handoff) = run(tag, with);
        assert_eq!(got, want(file), "{file}");
        for id in ids {
            assert!(handoff.ids.contains(&id), "{file}: {id} is handed off: {:?}", handoff.notes);
        }
    }
}

/// #186: for one project state, either `check` reports what lint reports or the hand-off keeps the
/// id with lint, never neither; and `check` never reports what lint does not. Each row is a small
/// project changed in one way, with what real lint (`lintDebug`, AGP 9.3.2) reports in it; the
/// rows with the class present (or declared where lint sees it) are their controls. `check` runs
/// as with a model and no `--classpath`: the model's classpath is attached after the checks are
/// configured, as `greenlight check` does.
#[test]
fn missing_class_is_reported_or_left_with_lint_never_neither() {
    use greenlight::model::SourceDir;
    let base = temp_dir("missing-class-matrix-libs");
    let boot = base.join("android.jar");
    std::fs::write(&boot, jar(&[("java/lang/Object.class", class_file("java/lang/Object", None, &[])), ("android/view/View.class", class_file("android/view/View", Some("java/lang/Object"), &[])), ("android/widget/TextView.class", class_file("android/widget/TextView", Some("android/view/View"), &[]))])).unwrap();
    let appcompat = base.join("appcompat.jar");
    let menu = ("androidx/appcompat/widget/ActionMenuView$LayoutParams", "androidx/appcompat/widget/ActionMenuView", "LayoutParams");
    std::fs::write(
        &appcompat,
        jar(&[
            ("androidx/appcompat/widget/AppCompatTextView.class", class_file("androidx/appcompat/widget/AppCompatTextView", Some("android/widget/TextView"), &[])),
            ("androidx/appcompat/widget/ActionMenuView.class", class_file("androidx/appcompat/widget/ActionMenuView", Some("android/view/View"), &[menu])),
            // Its supertypes end at a root of the jar's own: `java.lang.Object` is Kotlin's `Any`,
            // which this classpath has no standard library for.
            ("androidx/appcompat/widget/ActionMenuView$LayoutParams.class", class_file(menu.0, Some("androidx/appcompat/Root"), &[menu])),
            ("androidx/appcompat/Root.class", class_file("androidx/appcompat/Root", None, &[])),
        ]),
    )
    .unwrap();
    let layout = |tag: &str| format!("<{tag} xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\" />\n");
    const NESTED: &str = "<view xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    class=\"androidx.appcompat.widget.ActionMenuView.LayoutParams\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\" />\n";
    const TWO_NESTED: &str = "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\">\n    <view class=\"androidx.appcompat.widget.ActionMenuView.LayoutParams\"\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n    <view class=\"com.example.app.Outer.InnerView\"\n        android:layout_width=\"match_parent\"\n        android:layout_height=\"wrap_content\" />\n</LinearLayout>\n";
    const MANIFEST: &str = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <application android:label=\"x\" />\n</manifest>\n";
    const VIEW: &str = "import android.content.Context\nimport android.util.AttributeSet\nimport android.view.View\n\nclass {} (context: Context, attrs: AttributeSet?) : View(context, attrs)\n";
    let view = |pkg: &str, name: &str| format!("package {pkg}\n\n{}", VIEW.replace("{} ", name));

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Row {
        Complete,
        NoModel,
        Incomplete,
        Stale,
        Java,
        JavaDeclares,
        OldModel,
        UnplacedProject,
        Generated,
        GeneratedDir,
        /// `release` has AppCompat, `debug` not.
        ReleaseHasIt,
        /// `debug` has AppCompat, `release` not.
        DebugHasIt,
        /// The model was made with `--build-type release`, AppCompat being `debugImplementation`.
        ReleaseModel,
        Placeholder,
        DebugSourceSet,
        /// `exclude` leaves out the Kotlin file that declares the view the layout names.
        Exclude,
        /// `[lint] exclude` does: it narrows what is reported, not what is read.
        LintExclude,
        /// The view is declared in `src/release` only, or (the control) in `src/debug`.
        VariantOnlyClass,
        /// A layout of `:b`, undecided (AIDL), names a nested AppCompat class only `:app` has.
        NestedUndecided,
        /// The same, `:b` decided.
        NestedDecided,
        /// The model was made with `--build-type release`, AppCompat being `debugImplementation`:
        /// the model's classpaths do not have it at all.
        ReleaseModelDebugLib,
        /// The view is in a package named `build` (`…/app/build/`), or that package has another.
        BuildPackage,
        /// The view's file is in a hidden directory, its package one the project reads.
        HiddenDir,
        /// An undecided module (AIDL) whose release variant alone has AppCompat and `Outer`, a
        /// layout naming a nested class of each.
        UndecidedReleaseOnly,
        /// A layout in `src/release`, which lintDebug does not check.
        ReleaseXml,
    }
    const MC: &str = "MissingClass";
    const INST: &str = "Instantiatable";
    const INNER: &str = "InnerclassSeparator";
    // (row, the class present, what lintDebug reports, what `check` reports, whether the hand-off
    // keeps the ids with lint).
    #[rustfmt::skip]
    let rows: &[(Row, bool, &[&str], &[&str], bool)] = &[
        (Row::Complete, false, &[MC], &[MC], false),
        (Row::Complete, true, &[], &[], false),
        (Row::NoModel, false, &[MC], &[], true),
        (Row::NoModel, true, &[], &[], true),
        (Row::Incomplete, false, &[MC], &[], true),
        (Row::Incomplete, true, &[], &[], true),
        (Row::Stale, false, &[MC], &[], true),
        (Row::Stale, true, &[], &[], true),
        // A `.java` file whose package (its `package` line) cannot hold the class: lint reports it
        // too; the hand-off keeps the checks of Kotlin sources with lint all the same.
        (Row::Java, false, &[MC], &[MC], true),
        (Row::Java, true, &[], &[], true),
        // One whose package can: undecided.
        (Row::JavaDeclares, false, &[], &[], true),
        (Row::OldModel, false, &[MC], &[], true),
        (Row::OldModel, true, &[], &[], true),
        (Row::UnplacedProject, false, &[MC], &[], true),
        (Row::UnplacedProject, true, &[], &[], true),
        (Row::Generated, false, &[MC], &[], true),
        (Row::Generated, true, &[], &[], true),
        (Row::GeneratedDir, false, &[MC], &[], true),
        (Row::ReleaseHasIt, false, &[MC], &[MC], false),
        (Row::DebugHasIt, true, &[], &[], false),
        (Row::ReleaseModel, true, &[], &[], true),
        (Row::Placeholder, false, &[MC], &[], true),
        (Row::Placeholder, true, &[], &[], true),
        (Row::DebugSourceSet, false, &[MC], &[MC], false),
        (Row::DebugSourceSet, true, &[], &[], false),
        (Row::Exclude, false, &[], &[], true),
        (Row::Exclude, true, &[], &[], false),
        (Row::LintExclude, true, &[], &[], false),
        (Row::VariantOnlyClass, false, &[MC], &[MC], false),
        (Row::VariantOnlyClass, true, &[], &[], false),
        (Row::NestedUndecided, false, &[MC], &[], true),
        (Row::NestedDecided, false, &[MC], &[MC], false),
        (Row::NestedDecided, true, &[INST, INNER], &[INST, INNER], false),
        (Row::ReleaseModelDebugLib, true, &[], &[], true),
        (Row::BuildPackage, false, &[MC], &[MC], false),
        (Row::BuildPackage, true, &[], &[], false),
        (Row::HiddenDir, true, &[], &[], true),
        (Row::UndecidedReleaseOnly, false, &[MC], &[], true),
        (Row::ReleaseXml, false, &[], &[], true),
    ];
    for (n, &(row, present, lint, reports, kept)) in rows.iter().enumerate() {
        let dir = temp_dir(&format!("missing-class-matrix-{n}"));
        let two = matches!(row, Row::NestedUndecided | Row::NestedDecided);
        write_file(&dir, "settings.gradle.kts", if two { "include(\":app\", \":b\")\n" } else { "include(\":app\")\n" });
        write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\nandroid { namespace = \"com.example.app\" }\n");
        write_file(&dir, "app/src/main/java/com/example/app/App.kt", "package com.example.app\n\nclass App\n");
        let manifest = if row == Row::Placeholder { MANIFEST.replace("android:label=\"x\"", "android:name=\"${appClass}\"") } else { MANIFEST.into() };
        write_file(&dir, "app/src/main/AndroidManifest.xml", &manifest);
        let (at, text) = match row {
            Row::DebugSourceSet => ("app/src/debug/res/layout/main.xml", layout("androidx.appcompat.widget.AppCompatTextView")),
            Row::Exclude | Row::LintExclude => ("app/src/main/res/layout/main.xml", layout("com.example.app.excluded.ExcludedView")),
            Row::VariantOnlyClass => ("app/src/main/res/layout/main.xml", layout(if present { "com.example.app.DebugView" } else { "com.example.app.ReleaseView" })),
            Row::NestedUndecided | Row::NestedDecided => ("b/src/main/res/layout/b.xml", NESTED.to_string()),
            Row::BuildPackage => ("app/src/main/res/layout/main.xml", layout("com.example.app.build.BuildView")),
            Row::HiddenDir => ("app/src/main/res/layout/main.xml", layout("com.example.app.HiddenView")),
            Row::UndecidedReleaseOnly => ("app/src/main/res/layout/main.xml", TWO_NESTED.to_string()),
            Row::ReleaseXml => ("app/src/release/res/layout/rel.xml", layout("com.example.app.RelGone")),
            _ => ("app/src/main/res/layout/main.xml", layout("androidx.appcompat.widget.AppCompatTextView")),
        };
        write_file(&dir, at, &text);
        match row {
            Row::Java => drop(write_file(&dir, "app/src/main/java/com/example/app/J.java", "package com.example.app;\nclass J {}\n")),
            Row::JavaDeclares => drop(write_file(&dir, "app/src/main/java/com/example/app/AppCompatTextView.java", "package androidx.appcompat.widget;\npublic class AppCompatTextView extends android.widget.TextView {}\n")),
            Row::Exclude | Row::LintExclude => drop(write_file(&dir, "app/src/main/java/com/example/app/excluded/ExcludedView.kt", &view("com.example.app.excluded", "ExcludedView"))),
            Row::VariantOnlyClass => {
                write_file(&dir, "app/src/release/java/com/example/app/ReleaseView.kt", &view("com.example.app", "ReleaseView"));
                write_file(&dir, "app/src/debug/java/com/example/app/DebugView.kt", &view("com.example.app", "DebugView"));
            }
            Row::NestedUndecided | Row::NestedDecided => {
                write_file(&dir, "b/build.gradle.kts", "plugins { id(\"com.android.library\") }\nandroid { namespace = \"com.example.b\" }\n");
                write_file(&dir, "b/src/main/AndroidManifest.xml", "<manifest />\n");
                write_file(&dir, "b/src/main/java/com/example/b/B.kt", "package com.example.b\n\nclass B\n");
            }
            Row::BuildPackage => drop(write_file(&dir, "app/src/main/java/com/example/app/build/BuildView.kt", &view("com.example.app.build", if present { "BuildView" } else { "OtherView" }))),
            Row::HiddenDir => drop(write_file(&dir, "app/src/main/java/com/example/app/.hidden/HiddenView.kt", &view("com.example.app", "HiddenView"))),
            Row::UndecidedReleaseOnly => drop(write_file(&dir, "app/src/release/java/com/example/app/Outer.kt", &format!("package com.example.app\n\n{}", VIEW.replace("class {} ", "class Outer {\n    class InnerView").replace(")\n", ")\n}\n")))),
            _ => {}
        }
        let dir = greenlight::paths::canonical(&dir).unwrap();
        let sd = |set: &str, kind: &str, path: &str| SourceDir { set: set.into(), kind: kind.into(), path: path.into() };
        let has_lib = (present && row != Row::ReleaseModelDebugLib) || matches!(row, Row::ReleaseHasIt | Row::NestedUndecided | Row::NestedDecided | Row::UndecidedReleaseOnly);
        let lib = has_lib.then(|| Artifact { coordinates: "androidx.appcompat:appcompat:1.7.1".into(), path: appcompat.clone() });
        let with = if present { vec![0] } else { Vec::new() };
        let (debug, release) = match row {
            Row::ReleaseHasIt | Row::UndecidedReleaseOnly => (Vec::new(), vec![0]),
            Row::ReleaseModelDebugLib => (Vec::new(), Vec::new()),
            Row::DebugHasIt => (vec![0], Vec::new()),
            _ => (with.clone(), with.clone()),
        };
        let mut app = Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            min_sdk: Some(21),
            boot: vec![boot.clone()],
            classpaths: vec![("debugCompileClasspath".into(), debug), ("releaseCompileClasspath".into(), release)],
            classpath_projects: vec![("debugCompileClasspath".into(), Vec::new()), ("releaseCompileClasspath".into(), Vec::new())],
            namespace: Some("com.example.app".into()),
            codegen: Some(Vec::new()),
            source_dirs: vec![
                sd("main", "manifest", "app/src/main/AndroidManifest.xml"),
                sd("main", "res", "app/src/main/res"),
                sd("main", "java", "app/src/main/java"),
                sd("debug", "res", "app/src/debug/res"),
                sd("debug", "java", "app/src/debug/java"),
                sd("release", "java", "app/src/release/java"),
                sd("release", "res", "app/src/release/res"),
            ],
            ..Module::default()
        };
        let mut modules = Vec::new();
        let mut failed = Vec::new();
        match row {
            Row::Incomplete => failed.push((":app debugCompileClasspath: com.example:gone:1.0".to_string(), "Could not resolve com.example:gone:1.0".to_string())),
            Row::OldModel => {
                app.classpath_projects.clear();
                app.namespace = None;
                app.codegen = None;
            }
            Row::UnplacedProject => app.classpath_projects[0].1.push(":gone".into()),
            Row::Generated => app.codegen = Some(vec!["ksp".into()]),
            Row::UndecidedReleaseOnly => app.codegen = Some(vec!["aidl".into()]),
            Row::GeneratedDir => app.source_dirs.push(sd("main", "kotlin", "app/build/generated/sqldelight/code/Db/main")),
            Row::ReleaseModel | Row::ReleaseModelDebugLib => {
                app.classpaths.retain(|(c, _)| c.starts_with("release"));
                app.classpath_projects.retain(|(c, _)| c.starts_with("release"));
            }
            Row::NestedUndecided | Row::NestedDecided => {
                // :app has AppCompat; :b has it only in the decided control.
                app.classpaths = vec![("debugCompileClasspath".into(), vec![0])];
                app.classpath_projects = vec![("debugCompileClasspath".into(), Vec::new())];
                modules.push(Module {
                    path: ":b".into(),
                    dir: "b".into(),
                    kind: Some("lib".into()),
                    min_sdk: Some(21),
                    boot: vec![boot.clone()],
                    classpaths: vec![("debugCompileClasspath".into(), if present { vec![0] } else { Vec::new() })],
                    classpath_projects: vec![("debugCompileClasspath".into(), Vec::new())],
                    namespace: Some("com.example.b".into()),
                    codegen: Some(if row == Row::NestedUndecided { vec!["aidl".into()] } else { Vec::new() }),
                    source_dirs: vec![sd("main", "manifest", "b/src/main/AndroidManifest.xml"), sd("main", "res", "b/src/main/res"), sd("main", "java", "b/src/main/java")],
                    ..Module::default()
                });
            }
            _ => {}
        }
        modules.insert(0, app);
        let model = Model { key: key::staleness_key(&dir), artifacts: lib.into_iter().collect(), modules, failed, ..Model::default() };
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.min_sdk = 21;
        cfg.min_sdk_known = true;
        cfg.only = vec![MC.into(), INST.into(), INNER.into()];
        match row {
            Row::Exclude if !present => cfg.exclude = vec!["**/excluded/**".into()],
            Row::LintExclude => cfg.lint_exclude = vec!["**/excluded/**".into()],
            _ => {}
        }
        if row != Row::NoModel {
            cfg.model = Some(Arc::new(model));
        }
        if row == Row::Stale {
            cfg.stale_modules = vec!["app".into()];
        }
        // The model's classpath, as `check` gives it with a model and no `--classpath`: before
        // the checks are configured (`model::attach_for_run`, #209).
        if row != Row::NoModel {
            cfg.classpath = std::iter::once(boot.clone()).chain(has_lib.then(|| appcompat.clone())).collect();
        }
        let engine = Engine::new(cfg);
        let r = engine.run();
        let mut found: Vec<(String, String)> = r.findings.iter().map(|f| (engine.metas[f.rule as usize].id.to_string(), format!("{}:{}:{} {}", r.files[f.file as usize].rel, f.line, f.col, f.msg))).collect();
        found.sort_by_key(|(id, _)| [MC, INST, INNER].iter().position(|x| x == id));
        let handoff = greenlight::lint_handoff::plan(&engine, &greenlight::lint_handoff::Options::default());
        let what = format!("{row:?}, present {present}: {found:?}, notes {:?}", handoff.notes);
        let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
        // The invariant: whatever lint reports, `check` reports or the hand-off leaves with lint;
        // and `check` reports nothing lint does not.
        for id in lint {
            assert!(ids.contains(id) || !handoff.ids.contains(id), "{id}: neither reported nor left with lint: {what}");
        }
        for id in &ids {
            assert!(lint.contains(id), "{id}: reported where lint does not: {what}");
        }
        for id in [MC, INST, INNER] {
            assert_eq!(!handoff.ids.contains(&id), kept, "{id} kept with lint: {what}");
        }
        assert_eq!(ids, reports, "{what}");
        if ids == [MC] {
            let name = text.split(['<', ' ', '"']).find(|s| s.contains(".") && !s.starts_with("http")).unwrap().trim_start_matches("class=");
            let name = if row == Row::NestedDecided { "androidx.appcompat.widget.ActionMenuView.LayoutParams" } else { name };
            let pos = if row == Row::NestedDecided { "2:12" } else { "1:1" };
            assert_eq!(found[0].1, format!("{at}:{pos} Class referenced in the layout file, `{name}`, was not found in the project or the libraries"), "{what}");
        }
        if row == Row::NestedDecided && present {
            let msgs: Vec<&str> = found.iter().map(|(_, m)| m.split_once(' ').unwrap().1).collect();
            assert_eq!(msgs, ["`LayoutParams` must extend android.view.View", "Use '$' instead of '.' for inner classes; replace \"androidx.appcompat.widget.ActionMenuView.LayoutParams\" with \"androidx.appcompat.widget.ActionMenuView$LayoutParams\""], "{what}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The entries of a stored (not deflated) archive whose local headers say their sizes.
fn stored_entries(zip: &[u8]) -> Vec<(String, &[u8])> {
    let u16_at = |i: usize| usize::from(u16::from_le_bytes([zip[i], zip[i + 1]]));
    let u32_at = |i: usize| u32::from_le_bytes([zip[i], zip[i + 1], zip[i + 2], zip[i + 3]]) as usize;
    let (mut at, mut out) = (0, Vec::new());
    while zip[at..].starts_with(b"PK\x03\x04") {
        assert_eq!(u16_at(at + 8), 0, "a deflated entry");
        let (size, name) = (u32_at(at + 18), at + 30);
        let data = name + u16_at(at + 26) + u16_at(at + 28);
        out.push((String::from_utf8(zip[name..name + u16_at(at + 26)].to_vec()).unwrap(), &zip[data..data + size]));
        at = data + size;
    }
    out
}

/// `tests/fixtures/lint-model/library_contents`: what lint finds in the AARs of a build
/// (`Aligned16KB`, `GlobalOptionInConsumerRules`), run through AGP 9.6.0-alpha02 (`expected.xml`).
/// `repo` holds the libraries, made for the cases; `model` is what `greenlight model` wrote of the
/// project, without the records that name the machine. The AARs are unpacked here as Gradle does. A
/// finding at a path in Gradle's cache (absolute) is lint's alone.
#[test]
fn the_contents_of_libraries_are_judged_as_agp_lint_does() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-model/library_contents");
    let base = temp_dir("library-contents");
    // Each case with the findings in the project's files that greenlight leaves to lint: a library
    // one variant alone has, or that is on the compile classpath alone; a declaration that has to be
    // evaluated, and those after it; what may be in a catalog's one finding.
    for (case, missed) in [
        ("declarations", vec![("forms/build.gradle.kts", 23), ("gaps/build.gradle.kts", 21), ("gaps/build.gradle.kts", 23), ("gaps/build.gradle.kts", 24)]),
        ("two-catalogs", vec![("gradle/libs.versions.toml", 2), ("gradle/more.versions.toml", 2)]),
        ("unread-entry", vec![("gradle/libs.versions.toml", 4), ("lib/build.gradle.kts", 21)]),
        ("catalog-order", vec![]),
        ("variants", vec![("flavors/build.gradle.kts", 25), ("gradle/libs.versions.toml", 4)]),
        ("versions", vec![("gradle/libs.versions.toml", 2), ("lib/build.gradle.kts", 26)]),
    ] {
        let fixture = fixtures.join(case);
        let dir = base.join(case);
        copy_dir(&fixture, &dir);
        let dir = greenlight::paths::canonical(&dir).unwrap();
        let unpacked = base.join(format!("{case}-aars"));
        let mut model = Model::parse(&std::fs::read_to_string(fixture.join("model")).unwrap()).unwrap();
        for a in &mut model.lib_manifests {
            let mut parts = a.coordinates.split(':');
            let (group, name, version) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
            let library = a.path.parent().unwrap().file_name().unwrap().to_owned();
            let aar = fixture.join("repo").join(group.replace('.', "/")).join(name).join(version).join(format!("{name}-{version}.aar"));
            if let Ok(zip) = std::fs::read(&aar) {
                for (entry, data) in stored_entries(&zip) {
                    let to = unpacked.join(&library).join(if entry == "classes.jar" { "jars/classes.jar" } else { &entry });
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    // On case-insensitive filesystems (macOS APFS, Windows NTFS), `c-order-1.0.aar`
                    // unpacks `libz.so` (aligned) then `libZ.so` (unaligned); removing the existing
                    // case-colliding file before writing preserves `libZ.so`'s exact case and bytes.
                    if to.exists() {
                        let _ = std::fs::remove_file(&to);
                    }
                    std::fs::write(to, data).unwrap();
                }
            }
            a.path = unpacked.join(&library).join("AndroidManifest.xml");
        }
        model.key = key::staleness_key(&dir);
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.only = vec!["Aligned16KB".into(), "GlobalOptionInConsumerRules".into()];
        cfg.model = Some(Arc::new(model));
        let r = Engine::new(cfg).run();
        let mut got: Vec<(String, u32, u32, String)> = r.findings.iter().map(|f| (r.files[f.file as usize].rel.clone(), f.line, f.col, f.msg.clone())).collect();
        got.sort();
        let mut want: Vec<(String, u32, u32, String)> = greenlight::oracle::read_lint(&fixture.join("expected.xml"), &dir, Some("")).unwrap().into_iter().map(|e| (e.file, e.line, e.col, e.msg)).filter(|(file, ..)| !Path::new(file).is_absolute() && !file.starts_with('/')).collect();
        want.sort();
        let (left, both): (Vec<_>, Vec<_>) = want.into_iter().partition(|w| !got.contains(w));
        assert_eq!(left.iter().map(|w| (w.0.as_str(), w.1)).collect::<Vec<_>>(), missed, "{case}: {left:?}");
        assert_eq!(got, both, "{case}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn kmp_expect_actual_resolves_without_unknown_collapse() {
    let dir = temp_dir("kmp-expect-actual");
    write_file(&dir, "settings.gradle.kts", "include(\":shared\", \":app\")\n");
    write_file(&dir, "shared/build.gradle.kts", "plugins { kotlin(\"multiplatform\") }\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    // Minimal kotlin.Deprecated stub so the test runs with zero external jars.
    write_file(
        &dir,
        "shared/src/commonMain/kotlin/kotlin/Deprecated.kt",
        "package kotlin\n\nenum class DeprecationLevel { WARNING, ERROR, HIDDEN }\nannotation class Deprecated(val message: String, val level: DeprecationLevel = DeprecationLevel.WARNING)\n",
    );
    write_file(
        &dir,
        "shared/src/commonMain/kotlin/p/Platform.kt",
        "package p\n\nclass OldResult {\n    @Deprecated(\"use newPing\")\n    fun ping() {}\n}\n\nexpect class Platform() {\n    fun result(): OldResult\n}\n\nexpect fun platformHelper(): Platform\n",
    );
    write_file(
        &dir,
        "shared/src/androidMain/kotlin/p/Platform.android.kt",
        "package p\n\nactual class Platform actual constructor() {\n    actual fun result(): OldResult = OldResult()\n}\n\nactual fun platformHelper(): Platform = Platform()\n",
    );
    write_file(
        &dir,
        "shared/src/iosMain/kotlin/p/Platform.ios.kt",
        "package p\n\nactual class Platform actual constructor() {\n    actual fun result(): OldResult = OldResult()\n}\n\nactual fun platformHelper(): Platform = Platform()\n",
    );
    write_file(
        &dir,
        "shared/src/commonMain/kotlin/p/CommonUse.kt",
        "package p\n\nfun useInCommon() { platformHelper().result().ping() }\n",
    );
    write_file(
        &dir,
        "app/src/main/kotlin/a/AppUse.kt",
        "package a\n\nimport p.platformHelper\n\nfun useInApp() { platformHelper().result().ping() }\n",
    );

    // Minimal empty zip archive on classpath so detekt's typed pass runs with zero external jars.
    let dummy_jar = dir.join("dummy.jar");
    let mut eocd = [0u8; 22];
    eocd[..4].copy_from_slice(b"PK\x05\x06");
    std::fs::write(&dummy_jar, eocd).unwrap();

    let mut cfg = Config::new(dir.clone());
    cfg.lint_enabled = false;
    cfg.ktlint_enabled = false;
    cfg.classpath.push(dummy_jar);
    cfg.only = vec!["Deprecation".into()];
    let run = Engine::new(cfg).run();
    let hits: Vec<(&str, u32)> = run.findings.iter().map(|f| (run.files[f.file as usize].rel.as_str(), f.line)).collect();
    // Both `commonMain` and cross-module `:app` resolve `Platform` and `platformHelper()` via
    // KMP `expect`/`actual` instead of collapsing to `Unknown`.
    assert!(hits.iter().any(|&(rel, _)| rel.ends_with("CommonUse.kt")), "expected Deprecation in CommonUse.kt, got {hits:?}");
    assert!(hits.iter().any(|&(rel, _)| rel.ends_with("AppUse.kt")), "expected Deprecation in AppUse.kt, got {hits:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multi_variant_scoping_defaults_to_debug_and_honors_selectors() {
    let dir = temp_dir("multi-variant-scoping");
    write_file(&dir, "settings.gradle.kts", "include(\":app\")\n");
    write_file(&dir, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    write_file(&dir, "app/src/main/AndroidManifest.xml", "<manifest package=\"com.example.app\" />\n");
    let bad_layout = concat!(
        "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n",
        "    android:layout_width=\"match_parent\"\n",
        "    android:layout_height=\"wrap_content\"\n",
        "    android:orientation=\"horizontal\">\n",
        "    <LinearLayout\n",
        "        android:layout_width=\"0dp\"\n",
        "        android:layout_height=\"wrap_content\"\n",
        "        android:layout_weight=\"1\" />\n",
        "</LinearLayout>\n",
    );
    write_file(&dir, "app/src/main/res/layout/main.xml", bad_layout);
    write_file(&dir, "app/src/debug/res/layout/dbg.xml", bad_layout);
    write_file(&dir, "app/src/release/res/layout/rel.xml", bad_layout);
    write_file(&dir, "app/src/free/res/layout/free.xml", bad_layout);
    write_file(&dir, "app/src/paid/res/layout/paid.xml", bad_layout);

    let model = Arc::new(Model {
        key: key::staleness_key(&dir),
        modules: vec![Module {
            path: ":app".into(),
            dir: "app".into(),
            kind: Some("app".into()),
            source_dirs: vec![
                SourceDir { set: "main".into(), kind: "res".into(), path: "app/src/main/res".into() },
                SourceDir { set: "debug".into(), kind: "res".into(), path: "app/src/debug/res".into() },
                SourceDir { set: "release".into(), kind: "res".into(), path: "app/src/release/res".into() },
                SourceDir { set: "free".into(), kind: "res".into(), path: "app/src/free/res".into() },
                SourceDir { set: "paid".into(), kind: "res".into(), path: "app/src/paid/res".into() },
            ],
            classpaths: vec![
                ("freeDebugCompileClasspath".into(), vec![]),
                ("paidDebugCompileClasspath".into(), vec![]),
                ("freeReleaseCompileClasspath".into(), vec![]),
                ("paidReleaseCompileClasspath".into(), vec![]),
            ],
            ..Module::default()
        }],
        ..Model::default()
    });

    let run_with = |variant: Option<&str>, build_type: Option<&str>| -> Vec<String> {
        let mut cfg = Config::new(dir.clone());
        cfg.detekt_enabled = false;
        cfg.ktlint_enabled = false;
        cfg.only = vec!["DisableBaselineAlignment".into()];
        cfg.model = Some(model.clone());
        cfg.variant = variant.map(str::to_string);
        cfg.build_type = build_type.map(str::to_string);
        let run = Engine::new(cfg).run();
        let mut files: Vec<String> = run.findings.iter().map(|f| run.files[f.file as usize].rel.clone()).collect();
        files.sort();
        files
    };

    // 1. Default run (no --variant / --build-type): checks debug variants, excludes `src/release`.
    let def = run_with(None, None);
    assert!(def.iter().any(|p| p.ends_with("main.xml")), "{def:?}");
    assert!(def.iter().any(|p| p.ends_with("dbg.xml")), "{def:?}");
    assert!(!def.iter().any(|p| p.ends_with("rel.xml")), "default debug run must exclude src/release: {def:?}");

    // 2. Explicit `--variant freeDebug`: excludes `src/paid` and `src/release`.
    let free_dbg = run_with(Some("freeDebug"), None);
    assert!(free_dbg.iter().any(|p| p.ends_with("free.xml")), "{free_dbg:?}");
    assert!(free_dbg.iter().any(|p| p.ends_with("dbg.xml")), "{free_dbg:?}");
    assert!(!free_dbg.iter().any(|p| p.ends_with("paid.xml")), "{free_dbg:?}");
    assert!(!free_dbg.iter().any(|p| p.ends_with("rel.xml")), "{free_dbg:?}");

    // 3. Explicit `--build-type release`: includes `src/release`, excludes `src/debug`.
    let rel = run_with(None, Some("release"));
    assert!(rel.iter().any(|p| p.ends_with("rel.xml")), "{rel:?}");
    assert!(!rel.iter().any(|p| p.ends_with("dbg.xml")), "{rel:?}");

    let _ = std::fs::remove_dir_all(&dir);
}
