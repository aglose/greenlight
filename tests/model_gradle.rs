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
/// included build `lib2` (which includes `lib` back), and a `buildSrc`.
fn composite(root: &Path) {
    write(
        root,
        "settings.gradle.kts",
        "pluginManagement {\n    includeBuild(\"build-logic\")\n}\nrootProject.name = \"composite\"\ninclude(\":app\")\nincludeBuild(\"lib\")\n",
    );
    write(root, "app/build.gradle.kts", "plugins { id(\"test.conventions\") }\ndependencies { implementation(\"com.example:core:1.0\") }\n");
    plugin_build(root, "build-logic", "test.conventions", "ConventionPlugin", Some("java-library"), Some(("../base-logic", "test.base")));
    plugin_build(root, "base-logic", "test.base", "BasePlugin", None, None);
    write(root, "lib/settings.gradle.kts", "pluginManagement { includeBuild(\"../build-logic\") }\nrootProject.name = \"lib\"\ninclude(\":core\")\nincludeBuild(\"../lib2\")\n");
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
        write(&root, "gradle.properties", &format!("org.gradle.configuration-cache=true\norg.gradle.configureondemand={cod}\n"));
        let mut cmd = Command::new(BIN);
        cmd.arg("model").arg(&root).arg("--gradlew").arg(&gradle).arg("--quiet");
        if let Some(flag) = cc {
            cmd.arg(flag);
        }
        let o = cmd.output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        let (modules, failed) = modules_and_failed(&root);
        let what = format!("configure-on-demand {cod}, {}", cc.unwrap_or("configuration cache"));
        assert_eq!(modules, want, "{what}\n{err}");
        // A JDK without jmods (JEP 493) has no java.base: that is not what this test is about.
        let failed: Vec<&String> = failed.iter().filter(|f| !f.starts_with("failed\tjava.base\t")).collect();
        assert!(failed.is_empty(), "{what}: {failed:?}\n{err}");
        assert!(!err.contains("greenlightModel"), "{what}\n{err}");
        // `:app` depends on the included builds' modules, as Gradle substituted them.
        let text = std::fs::read_to_string(root.join(".greenlight/model")).unwrap();
        assert!(text.contains("module\t:app\tapp\nproject-deps\t:lib2:util :lib:core\n"), "{what}\n{text}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
