//! `greenlight model` run against a real Gradle (#210). Gated on `GREENLIGHT_TEST_GRADLE`, the
//! path of a Gradle launcher (a `gradle` binary or a project's `gradlew`; `JAVA_HOME` as Gradle
//! wants it): without it the tests say so and pass. The projects need nothing from the network:
//! their plugins are `java-gradle-plugin` builds of their own and their modules have no external
//! dependencies.

use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

fn gradle() -> Option<PathBuf> {
    let g = std::env::var_os("GREENLIGHT_TEST_GRADLE").map(PathBuf::from).filter(|p| p.is_file());
    if g.is_none() {
        eprintln!("GREENLIGHT_TEST_GRADLE is not set to a Gradle launcher: skipping the real-Gradle model tests");
    }
    g
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A plugin build `dir` with one plugin, `id`, whose class applies `applies` (a core plugin id,
/// or nothing). `plugin_build`: the plugin build it gets its own plugin from, if any.
fn plugin_build(root: &Path, dir: &str, id: &str, class: &str, applies: Option<&str>, plugin_build: Option<(&str, &str)>) {
    let (include, apply) = match plugin_build {
        Some((inc, inc_id)) => (format!("pluginManagement {{ includeBuild(\"{inc}\") }}\n"), format!("    id(\"{inc_id}\")\n")),
        None => (String::new(), String::new()),
    };
    write(root, &format!("{dir}/settings.gradle.kts"), &format!("{include}rootProject.name = \"{dir}\"\n"));
    write(
        root,
        &format!("{dir}/build.gradle.kts"),
        &format!(
            "plugins {{\n    `java-gradle-plugin`\n{apply}}}\n\
             gradlePlugin {{ plugins {{ create(\"p\") {{ id = \"{id}\"; implementationClass = \"{class}\" }} }} }}\n"
        ),
    );
    let body = applies.map(|a| format!("p.getPluginManager().apply(\"{a}\");")).unwrap_or_default();
    write(
        root,
        &format!("{dir}/src/main/java/{class}.java"),
        &format!(
            "import org.gradle.api.Plugin;\nimport org.gradle.api.Project;\n\n\
             public class {class} implements Plugin<Project> {{\n    public void apply(Project p) {{ {body} }}\n}}\n"
        ),
    );
}

/// The root build `:app` with a plugin build of convention plugins (which has a plugin build of
/// its own), an ordinary included build `lib` whose `:core` `:app` depends on, `lib`'s own
/// included build `lib2` (which includes `lib` back), and a `buildSrc`. `lib`'s settings move its
/// root project out of the build's directory (`rootProject.projectDir`): the build is still where
/// its settings are, not where its root project is.
fn composite(root: &Path) {
    write(
        root,
        "settings.gradle.kts",
        "pluginManagement {\n    includeBuild(\"build-logic\")\n}\nrootProject.name = \"composite\"\ninclude(\":app\")\nincludeBuild(\"lib\")\n",
    );
    write(root, "app/build.gradle.kts", "plugins { id(\"test.conventions\") }\ndependencies { implementation(\"com.example:core:1.0\") }\n");
    plugin_build(root, "build-logic", "test.conventions", "ConventionPlugin", Some("java-library"), Some(("../base-logic", "test.base")));
    plugin_build(root, "base-logic", "test.base", "BasePlugin", None, None);
    write(
        root,
        "lib/settings.gradle.kts",
        "pluginManagement { includeBuild(\"../build-logic\") }\nrootProject.name = \"lib\"\n\
         rootProject.projectDir = file(\"rootdir\")\ninclude(\":core\")\nproject(\":core\").projectDir = file(\"core\")\n\
         includeBuild(\"../lib2\")\n",
    );
    write(root, "lib/rootdir/build.gradle.kts", "");
    write(
        root,
        "lib/core/build.gradle.kts",
        "plugins { id(\"test.conventions\") }\ngroup = \"com.example\"\nversion = \"1.0\"\ndependencies { api(\"com.example:util:1.0\") }\n",
    );
    write(root, "lib2/settings.gradle.kts", "pluginManagement { includeBuild(\"../build-logic\") }\nrootProject.name = \"lib2\"\ninclude(\":util\")\nincludeBuild(\"../lib\")\n");
    write(root, "lib2/util/build.gradle.kts", "plugins { id(\"test.conventions\") }\ngroup = \"com.example\"\nversion = \"1.0\"\n");
    write(root, "buildSrc/build.gradle.kts", "plugins { java }\n");
}

/// The `module` paths and `failed` records of ROOT's model.
fn modules_and_failed(root: &Path) -> (Vec<String>, Vec<String>) {
    let text = std::fs::read_to_string(root.join(".greenlight/model")).unwrap();
    let field = |l: &str| l.split('\t').nth(1).unwrap_or_default().to_string();
    let mut modules: Vec<String> = text.lines().filter(|l| l.starts_with("module\t")).map(field).collect();
    modules.sort();
    let failed = text.lines().filter(|l| l.starts_with("failed\t")).map(str::to_string).collect();
    (modules, failed)
}

/// #210: the projects of every included build are in the model, under configure-on-demand too,
/// and none is named as failed: a plugin build (`pluginManagement { includeBuild(...) }`) and the
/// plugin build it includes, an ordinary included build whose module the root build depends on,
/// and the included build that one includes (and which includes it back). `buildSrc`, whose task
/// nothing runs, is neither in the model nor said to be missing.
#[test]
fn model_of_a_composite_build_names_every_included_builds_projects() {
    let Some(gradle) = gradle() else { return };
    let root = std::env::temp_dir().join(format!("greenlight-model-gradle-composite-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    composite(&root);
    let want = [":app", ":base-logic", ":build-logic", ":lib2:util", ":lib:core"];
    for (cod, cc) in [("true", None), ("true", None), ("true", Some("--no-configuration-cache")), ("false", None), ("false", Some("--no-configuration-cache"))] {
        write_properties(&root, cod);
        let o = run_model(&root, &gradle, cc);
        let err = String::from_utf8_lossy(&o.stderr);
        let (modules, failed) = modules_and_failed(&root);
        let what = format!("configure-on-demand {cod}, {}", cc.unwrap_or("configuration cache"));
        assert_eq!(modules, want, "{what}\n{err}");
        assert_eq!(o.status.success(), failed.is_empty(), "{what}: {failed:?}\n{err}");
        // A JDK without jmods (JEP 493) has no java.base: that is not what this test is about.
        let failed: Vec<&String> = failed.iter().filter(|f| !f.starts_with("failed\tjava.base\t")).collect();
        assert!(failed.is_empty(), "{what}: {failed:?}\n{err}");
        assert!(!err.contains("greenlightModel"), "{what}\n{err}");
        // `:app` depends on the included builds' modules, as Gradle substituted them.
        let text = std::fs::read_to_string(root.join(".greenlight/model")).unwrap();
        assert!(text.contains("module\t:app\tapp\nproject-deps\t:lib2:util :lib:core\n"), "{what}\n{text}");
        // The plugin builds' modules say so (their classpath is not the app's), the others not.
        let plugins: Vec<&str> = text
            .split("\nmodule\t")
            .skip(1)
            .filter(|m| m.lines().skip(1).any(|l| l == "gradle-plugin"))
            .filter_map(|m| m.split('\t').next())
            .collect();
        assert_eq!(plugins, [":base-logic", ":build-logic"], "{what}\n{text}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The other side of #210: a project of an included build whose task does not run is still named
/// as failed, and `model` exits 1, rather than the model looking complete without it. `:lib:core`
/// is in the build whose root project is moved away (an included build that cannot be found by its
/// root project's directory is still expected), `:build-logic` in a plugin build. On a
/// configuration cache hit no build lists its projects, so only runs that configure are checked.
#[test]
fn model_of_a_composite_build_names_an_included_builds_task_that_did_not_run() {
    let Some(gradle) = gradle() else { return };
    let root = std::env::temp_dir().join(format!("greenlight-model-gradle-not-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    composite(&root);
    let off = "\ntasks.matching { it.name == \"greenlightModel\" }.configureEach { enabled = false }\n";
    for build_file in ["lib/core/build.gradle.kts", "build-logic/build.gradle.kts"] {
        let text = std::fs::read_to_string(root.join(build_file)).unwrap();
        write(&root, build_file, &format!("{text}{off}"));
    }
    for (cod, cc) in [("true", None), ("true", Some("--no-configuration-cache")), ("false", Some("--no-configuration-cache"))] {
        let _ = std::fs::remove_dir_all(root.join(".gradle/configuration-cache"));
        write_properties(&root, cod);
        let o = run_model(&root, &gradle, cc);
        let err = String::from_utf8_lossy(&o.stderr);
        let (modules, failed) = modules_and_failed(&root);
        let what = format!("configure-on-demand {cod}, {}", cc.unwrap_or("configuration cache"));
        assert_eq!(modules, [":app", ":base-logic", ":lib2:util"], "{what}\n{err}");
        let failed: Vec<&str> = failed.iter().filter(|f| !f.starts_with("failed\tjava.base\t")).filter_map(|f| f.split('\t').nth(1)).collect();
        assert_eq!(failed, [":build-logic greenlightModel", ":lib:core greenlightModel"], "{what}\n{err}");
        assert_eq!(o.status.code(), Some(1), "{what}\n{err}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// #220: a composite build with an intentionally missing transitive dependency in an included
/// library still writes usable module/classpath records for healthy modules, records the
/// unresolved dependency in `failed`, exits 1 from `model`, and is rejected with exit 2 by
/// `check --require-model`.
#[test]
fn model_of_a_composite_build_with_missing_transitive_dependency_isolates_failure() {
    let Some(gradle) = gradle() else { return };
    let root = std::env::temp_dir().join(format!("greenlight-model-gradle-missing-dep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    composite(&root);
    write(
        &root,
        "lib2/util/build.gradle.kts",
        "plugins { id(\"test.conventions\") }\ngroup = \"com.example\"\nversion = \"1.0\"\ndependencies { api(\"com.example:missing-transitive:9.9.9\") }\n",
    );
    write(&root, "app/src/main/kotlin/App.kt", "class App\n");
    write_properties(&root, "false");
    let o = run_model(&root, &gradle, Some("--no-configuration-cache"));
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{err}");
    let (modules, failed) = modules_and_failed(&root);
    assert_eq!(modules, [":app", ":base-logic", ":build-logic", ":lib2:util", ":lib:core"], "{err}");
    assert!(
        failed.iter().any(|f| f.contains("com.example:missing-transitive:9.9.9")),
        "missing transitive dep should be in failed: {failed:?}\n{err}"
    );
    let text = std::fs::read_to_string(root.join(".greenlight/model")).unwrap();
    assert!(text.contains("module\t:app\tapp\nproject-deps\t:lib2:util :lib:core\n"), "{text}");
    let check = Command::new(BIN).arg("check").arg(&root).arg("--require-model").output().unwrap();
    assert_eq!(check.status.code(), Some(2), "strict check must reject incomplete model:\n{}", String::from_utf8_lossy(&check.stderr));
    let _ = std::fs::remove_dir_all(&root);
}

/// For a JVM that lives for seconds: compile quickly, not well. It halves Gradle's CPU time here.
const JVM: &str = "-Xmx512m -XX:TieredStopAtLevel=1 -XX:+UseSerialGC";

/// ROOT's `gradle.properties`: the configuration cache on, configure-on-demand COD, and Isolated
/// Projects on, as Element X has them (`model` turns Isolated Projects off for its own run).
fn write_properties(root: &Path, cod: &str) {
    write(
        root,
        "gradle.properties",
        &format!("org.gradle.jvmargs={JVM}\norg.gradle.configuration-cache=true\norg.gradle.configureondemand={cod}\norg.gradle.unsafe.isolated-projects=true\n"),
    );
}

fn run_model(root: &Path, gradle: &Path, flag: Option<&str>) -> std::process::Output {
    let mut cmd = Command::new(BIN);
    cmd.arg("model").arg(root).arg("--gradlew").arg(gradle).arg("--quiet").env("GRADLE_OPTS", JVM);
    if let Some(flag) = flag {
        cmd.arg(flag);
    }
    cmd.output().unwrap()
}

/// Piggybacked model export (`-Dgreenlight.piggyback=true`) captures plain `compileJava` modules
/// (including Java-only library dependencies), works cleanly under Gradle Isolated Projects, and
/// ingests into a valid `.greenlight/model` via `greenlight model --ingest`.
#[test]
fn piggyback_export_captures_compile_java_and_isolated_projects() {
    let Some(gradle) = gradle() else { return };
    let root = std::env::temp_dir().join(format!("greenlight-model-gradle-piggyback-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "settings.gradle.kts", "rootProject.name = \"piggyback\"\ninclude(\":app\", \":lib\")\n");
    write(&root, "lib/build.gradle.kts", "plugins { `java-library` }\n");
    write(&root, "lib/src/main/java/com/example/Lib.java", "package com.example;\npublic class Lib {}\n");
    write(&root, "app/build.gradle.kts", "plugins { java }\ndependencies { implementation(project(\":lib\")) }\n");
    write(&root, "app/src/main/java/com/example/App.java", "package com.example;\npublic class App { Lib l; }\n");
    write(
        &root,
        "gradle.properties",
        &format!("org.gradle.jvmargs={JVM}\norg.gradle.configuration-cache=true\norg.gradle.unsafe.isolated-projects=true\n"),
    );

    // 1. Export the embedded init script via `greenlight model --print-init-script`.
    let init_out = Command::new(BIN).args(["model", "--print-init-script"]).output().unwrap();
    assert!(init_out.status.success(), "{}", String::from_utf8_lossy(&init_out.stderr));
    let init_path = root.join("greenlight.init.gradle");
    std::fs::write(&init_path, &init_out.stdout).unwrap();

    // 2. Run a normal `:app:compileJava` build with piggyback + Isolated Projects enabled.
    let build = Command::new(&gradle)
        .current_dir(&root)
        .env("GRADLE_OPTS", JVM)
        .args([
            "-I",
            init_path.to_str().unwrap(),
            "-Dgreenlight.piggyback=true",
            "-Dorg.gradle.unsafe.isolated-projects=true",
            ":app:compileJava",
        ])
        .output()
        .unwrap();
    let b_out = String::from_utf8_lossy(&build.stdout);
    let b_err = String::from_utf8_lossy(&build.stderr);
    assert!(build.status.success(), "piggyback build failed:\n{b_out}\n{b_err}");
    assert!(!b_out.contains("Isolated Projects problem") && !b_err.contains("Isolated Projects problem"), "IP violation:\n{b_out}\n{b_err}");

    // 3. Ingest `.greenlight/model.out` into `.greenlight/model`.
    let ingest = Command::new(BIN)
        .args(["model", "--ingest", root.join(".greenlight/model.out").to_str().unwrap(), root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(ingest.status.success(), "ingest failed: {}", String::from_utf8_lossy(&ingest.stderr));

    let (modules, failed) = modules_and_failed(&root);
    assert_eq!(modules, [":app", ":lib"], "both :app and Java-only :lib must be exported via piggyback");
    let failed: Vec<&String> = failed.iter().filter(|f| !f.starts_with("failed\tjava.base\t")).collect();
    assert!(failed.is_empty(), "unexpected failures: {failed:?}");
    let text = std::fs::read_to_string(root.join(".greenlight/model")).unwrap();
    assert!(text.contains("project-deps\t:lib"), "expected :app -> :lib dependency:\n{text}");

    // 4. Standalone `greenlight model --isolated-projects` also succeeds with Isolated Projects on.
    let ip_model = run_model(&root, &gradle, Some("--isolated-projects"));
    let ip_err = String::from_utf8_lossy(&ip_model.stderr);
    assert!(ip_model.status.success() || ip_err.contains("java.base"), "standalone --isolated-projects failed:\n{ip_err}");
    let (ip_mods, _) = modules_and_failed(&root);
    assert_eq!(ip_mods, [":app", ":lib"]);

    let _ = std::fs::remove_dir_all(&root);
}
