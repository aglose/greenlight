//! `greenlight init`: what it finds in a repository, the `greenlight.toml` it writes (which must
//! load), and that it never replaces one without `--force`.

use greenlight::config::{Config, DetektTypeResolution};
use greenlight::rules::detekt_versions::DetektVersion;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_greenlight");

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "").output().expect("run greenlight")
}

/// Run in `dir`: commands printed with a ROOT given relative to it are then the same everywhere.
fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(BIN).args(args).current_dir(dir).env_remove("GITHUB_ACTIONS").env("GREENLIGHT_CACHE_DIR", "").output().expect("run greenlight")
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-init-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    greenlight::paths::canonical(&dir).unwrap()
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// An Android repository with everything `init` looks for.
fn full_repo(tag: &str) -> PathBuf {
    let root = temp_dir(tag);
    write(&root, "settings.gradle.kts", "include(\":app\", \":core\")\n");
    write(&root, if cfg!(windows) { "gradlew.bat" } else { "gradlew" }, "#!/bin/sh\n");
    write(&root, "build.gradle.kts", "plugins { alias(libs.plugins.detekt) }\n\ndetekt {\n    buildUponDefaultConfig = true // as detekt recommends\n}\n");
    write(&root, "app/build.gradle.kts", "android {\n    defaultConfig {\n        minSdk = libs.versions.minSdk.get().toInt()\n        // minSdk = 19\n    }\n}\n");
    write(&root, "core/build.gradle.kts", "android { defaultConfig { minSdk = 26 } }\n");
    write(&root, "core/src/main/AndroidManifest.xml", "<manifest><uses-sdk android:minSdkVersion=\"21\"/></manifest>\n");
    write(&root, "core/src/main/kotlin/core/A.kt", "package core\n\nclass A\n");
    write(&root, "gradle/libs.versions.toml", "[versions]\ndetekt = \"2.0.0-alpha.5\"\nminSdk = \"24\"\n\n[plugins]\ndetekt = { id = \"dev.detekt\", version.ref = \"detekt\" }\n");
    write(&root, "config/detekt/detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    write(&root, "config/detekt/detekt-compose.yml", "Compose:\n  ModifierMissing:\n    active: true\n");
    write(&root, "tools/lint/lint.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<lint>\n    <issue id=\"Typos\" severity=\"ignore\" />\n</lint>\n");
    write(&root, "app/lint.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<lint>\n    <issue id=\"HardcodedText\" severity=\"error\" />\n</lint>\n");
    write(&root, ".editorconfig", "root = true\n\n[*.{kt,kts}]\nktlint_code_style = android_studio\n");
    write(&root, "config/detekt/baseline.xml", "<?xml version=\"1.0\" ?>\n<SmellBaseline>\n  <ManuallySuppressedIssues/>\n  <CurrentIssues/>\n</SmellBaseline>\n");
    write(&root, "app/lint-baseline.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<issues format=\"6\" by=\"lint 8.7.0\">\n</issues>\n");
    write(&root, "core/ktlint-baseline.xml", "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<baseline version=\"1.0\">\n</baseline>\n");
    root
}

#[test]
fn init_detects_what_the_repository_has_and_writes_a_file_that_loads() {
    let root = full_repo("full");
    let (parent, name) = (root.parent().unwrap(), root.file_name().unwrap().to_str().unwrap());
    let o = run_in(parent, &["init", name]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    for line in [
        "baseline = \"greenlight-baseline.txt\"\n",
        "config = \"config/detekt/detekt.yml\"\n",
        "# Also found: config/detekt/detekt-compose.yml.",
        "build-upon-default-config = true\n",
        "config-version = \"2.0.0-alpha.5\"\n",
        // A lint.xml in a module's directory is read anyway; one elsewhere is named.
        "# Found app/lint.xml, which, in a module's directory, is read for that module: no key needed.",
        "config = \"tools/lint/lint.xml\"\n",
        // The modules differ: 24 (the catalog, through app's script), 26, 21 (core's manifest).
        "#   24  app/build.gradle.kts\n",
        "#   26  core/build.gradle.kts\n",
        "#   21  core/src/main/AndroidManifest.xml\n",
        // None is written for every module; the lowest is suggested.
        "# min-sdk = 21\n",
        // detekt's Gradle plugin checks source sets, not build scripts.
        "# build.gradle.kts applies detekt's Gradle plugin",
        "include = [\"**/src/**\"]\n",
        // ktlint_* properties say ktlint runs.
        "[ktlint]\n# The build runs ktlint (.editorconfig sets ktlint_* properties)",
        "enabled = true\n",
    ] {
        assert!(toml.contains(line), "{line:?} not in\n{toml}");
    }
    assert!(!toml.contains("\nmin-sdk ="), "{toml}");
    // Comments are not read: `// minSdk = 19`.
    assert!(!toml.contains("19"), "{toml}");

    // The file loads, and says what it was written to say.
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert!(cfg.detekt_text.contains("MagicNumber"));
    assert_eq!(cfg.detekt_version, DetektVersion::Alpha5);
    assert!(cfg.detekt_defaults);
    assert!(!cfg.min_sdk_known);
    assert_eq!(cfg.detekt_include, ["**/src/**"]);
    assert!(cfg.ktlint_enabled);
    assert_eq!(cfg.lint_issues.len(), 1);
    assert_eq!(cfg.baseline, Some(root.join("greenlight-baseline.txt")));

    // What it found, and the commands to run next: the baselines' import first.
    let out = text(&o.stdout);
    assert!(out.contains("detekt configuration: config/detekt/detekt.yml"), "{out}");
    let import = format!("  greenlight baseline {name} --import app/lint-baseline.xml --import config/detekt/baseline.xml --import core/ktlint-baseline.xml\n");
    assert!(out.contains(&import), "{import:?} not in\n{out}");
    assert!(out.contains(&format!("  greenlight model {name}\n")), "{out}");
    assert!(out.contains(&format!("  greenlight check {name} --changed-since origin/main\n")), "{out}");

    // The import it prints runs, and `check` runs with the configuration.
    let o = run_in(parent, &["baseline", name, "--import", "app/lint-baseline.xml", "--import", "config/detekt/baseline.xml", "--import", "core/ktlint-baseline.xml"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    assert!(root.join("greenlight-baseline.txt").is_file());
    let o = run(&["check", s(&root)]);
    assert_eq!(code(&o), 0, "{}\n{}", text(&o.stdout), text(&o.stderr));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn init_never_overwrites_without_force() {
    let root = full_repo("force");
    write(&root, "greenlight.toml", "# mine\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 2);
    let err = text(&o.stderr);
    assert!(err.contains("greenlight.toml already exists") && err.contains("--force"), "{err}");
    assert_eq!(std::fs::read_to_string(root.join("greenlight.toml")).unwrap(), "# mine\n");

    let o = run(&["init", s(&root), "--force", "--quiet"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    assert!(o.stdout.is_empty());
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("config = \"config/detekt/detekt.yml\""), "{toml}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn init_in_a_bare_repository_writes_the_defaults_commented() {
    let root = temp_dir("bare");
    write(&root, "build.gradle.kts", "android {\n    defaultConfig {\n        minSdkVersion(23)\n    }\n}\n");
    write(&root, "src/main/kotlin/A.kt", "class A\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    for line in ["# config = \"config/detekt/detekt.yml\"", "# build-upon-default-config = false", "# No lint.xml found.", "min-sdk = 23\n", "# Nothing in the build runs ktlint", "# enabled = true", "# require-model = true"] {
        assert!(toml.contains(line), "{line:?} not in\n{toml}");
    }
    assert!(!toml.contains("config-version"), "{toml}");
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert!(!cfg.ktlint_enabled && cfg.detekt_text.is_empty() && cfg.lint_issues.is_empty());
    assert_eq!((cfg.min_sdk, cfg.min_sdk_known), (23, true));
    let out = text(&o.stdout);
    assert!(!out.contains("--import"), "{out}");
    // No Gradle wrapper: `greenlight model` would fail, so it is not offered as a next step.
    assert!(!out.contains("  greenlight model"), "{out}");
    assert!(out.contains("runs the Gradle wrapper, and\n  # there is no gradlew"), "{out}");
    let _ = std::fs::remove_dir_all(&root);

    // Not a directory: an error, and nothing written.
    let o = run(&["init", "/no/such/dir/anywhere"]);
    assert_eq!(code(&o), 2);
    assert!(text(&o.stderr).contains("not a directory"));
}

#[test]
fn the_compose_rules_release_is_written() {
    // Element X's catalog: `detekt_compose_rules = "0.6.10"`, the `io.nlopez.compose.rules:detekt` library.
    let root = temp_dir("compose-rules");
    write(&root, "settings.gradle.kts", "include(\":app\")\n");
    write(&root, "build.gradle.kts", "plugins { alias(libs.plugins.detekt) }\n");
    write(
        &root,
        "gradle/libs.versions.toml",
        "[versions]\ndetekt = \"2.0.0-alpha.7\"\ndetekt_compose_rules = \"0.6.2\"\n\n[libraries]\ndetekt_compose_rules = { module = \"io.nlopez.compose.rules:detekt\", version.ref = \"detekt_compose_rules\" }\n\n[plugins]\ndetekt = { id = \"dev.detekt\", version.ref = \"detekt\" }\n",
    );
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# The build adds compose-rules 0.6.2 to detekt (gradle/libs.versions.toml)") && toml.contains("\ncompose-rules-version = \"0.6.2\"\n"), "{toml}");
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert_eq!(cfg.compose_rules_version, Some(greenlight::config::ComposeRulesVersion(0, 6, 2)));

    // A coordinate in a build script, no catalog entry.
    std::fs::remove_file(root.join("gradle/libs.versions.toml")).unwrap();
    write(&root, "app/build.gradle.kts", "dependencies {\n    detektPlugins(\"io.nlopez.compose.rules:detekt:0.6.7\")\n}\n");
    let o = run(&["init", s(&root), "--force"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("(app/build.gradle.kts)") && toml.contains("\ncompose-rules-version = \"0.6.7\"\n"), "{toml}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_detekt_version_greenlight_does_not_follow_is_noted_not_written() {
    let root = temp_dir("old-detekt");
    write(&root, "settings.gradle", "include ':app'\n");
    write(&root, "build.gradle", "plugins {\n    id 'io.gitlab.arturbosch.detekt' version '1.22.0'\n}\n");
    write(&root, "detekt.yml", "style:\n  MaxLineLength:\n    maxLineLength: 140\n");
    write(&root, "lint.xml", "<lint/>\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("config = \"detekt.yml\"\n"), "{toml}");
    assert!(toml.contains("# The build uses detekt 1.22.0 (build.gradle)"), "{toml}");
    assert!(!toml.contains("config-version ="), "{toml}");
    // No script sets buildUponDefaultConfig: detekt's default, false, not greenlight's.
    assert!(toml.contains("No build script sets buildUponDefaultConfig") && toml.contains("\nbuild-upon-default-config = false\n"), "{toml}");
    // The root's script is Groovy, which greenlight does not read for lint: the root's lint.xml is named.
    assert!(toml.contains("# Found lint.xml, which greenlight would not read without a key:\n# the modules whose scripts are Groovy (build.gradle) do not read it"), "{toml}");
    assert!(toml.contains("\nconfig = \"lint.xml\"\n"), "{toml}");
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert!(!cfg.detekt_defaults);

    // A convention plugin that sets it (Element X's `extensions.configure<DetektExtension>`).
    write(&root, "plugins/src/main/kotlin/extension/CommonConventions.kt", "fun Project.configureQuality() {\n    extensions.configure<DetektExtension> {\n        // not false\n        buildUponDefaultConfig = true\n    }\n}\n");
    write(&root, "settings.gradle", "pluginManagement {\n    includeBuild(\"plugins\")\n}\ninclude ':app'\n");
    let o = run(&["init", s(&root), "--force"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# plugins/src/main/kotlin/extension/CommonConventions.kt sets buildUponDefaultConfig = true:\n") && toml.contains("\nbuild-upon-default-config = true\n"), "{toml}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_convention_plugins_settings_are_read() {
    // Element X's layout: an included build of convention plugins applies detekt and ktlint to the
    // modules, excludes vendored files from them, and states minSdk; it checks nothing of its own.
    let root = temp_dir("conventions");
    // (A settings script that names the build logic and mentions detekt does not run detekt on it.)
    write(&root, "settings.gradle.kts", "pluginManagement {\n    includeBuild(\"plugins\")\n}\nrootProject.name = \"detekt-sample\"\ninclude(\":lib\")\n");
    write(&root, "plugins/settings.gradle.kts", "rootProject.name = \"plugins\"\n");
    write(&root, "plugins/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\ndependencies {\n    implementation(libs.plugins.detekt.asDependency())\n}\n");
    write(&root, "plugins/src/main/kotlin/app.common.gradle.kts", "plugins {\n    id(\"dev.detekt\")\n    id(\"org.jlleitschuh.gradle.ktlint\")\n}\nconfigureQuality()\n");
    write(&root, "plugins/src/main/kotlin/Quality.kt", "fun Project.configureQuality() {\n    tasks.withType<Detekt>().configureEach {\n        exclude(\"org/vendored/**\")\n    }\n    extensions.configure<KtlintExtension> {\n        filter {\n            exclude { it.file.path.contains(\"generated\") }\n            exclude(\"**/Vendored.kt\")\n        }\n    }\n}\n\nprivate const val MIN_SDK_FOSS = 24\nprivate const val MIN_SDK_ENTERPRISE = 33\nfun minSdk(enterprise: Boolean) = if (enterprise) MIN_SDK_ENTERPRISE else MIN_SDK_FOSS\n\nfun  unchecked() {}\n");
    // A test fixture of the plugins says otherwise: not read.
    write(&root, "plugins/src/functionalTest/kotlin/QualityTest.kt", "val fixture = \"\"\"\ndetekt { buildUponDefaultConfig = true }\nandroid { defaultConfig { minSdk = 21 } }\n\"\"\"\n");
    write(&root, ".editorconfig", "[*.{kt,kts}]\nktlint_code_style = ktlint_official\n");
    write(&root, "lib/build.gradle.kts", "plugins {\n    id(\"app.common\")\n}\n");
    write(&root, "lib/src/main/kotlin/org/vendored/Vendored.kt", "package org.vendored\n\nfun  vendored() {}\n");
    write(&root, "lib/src/main/kotlin/app/Own.kt", "package app\n\nfun  own() {}\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    for line in [
        "# plugins holds the build's own logic (convention plugins), whose build runs none of detekt, lint\n# and ktlint: not checked.\nexclude = [\"plugins/**\"]\n",
        "# plugins/src/main/kotlin/app.common.gradle.kts applies detekt's Gradle plugin",
        "\ninclude = [\"**/src/**\"]\n# plugins/src/main/kotlin/Quality.kt excludes these from detekt (Gradle matches them in each source directory):\nexclude = [\"**/src/*/{kotlin,java}/org/vendored/**\"]\n",
        "# plugins/src/main/kotlin/Quality.kt excludes these from ktlint (Gradle matches them in each source directory):\nexclude = [\"**/src/*/{kotlin,java}/**/Vendored.kt\"]\n",
        "the build logic sets it (plugins/src/main/kotlin/Quality.kt, choosing among 24, 33 (a build option; the lowest is the default build's in most builds)):\nmin-sdk = 24\n",
    ] {
        assert!(toml.contains(line), "{line:?} not in\n{toml}");
    }
    assert!(!toml.contains("build-upon-default-config = true"), "{toml}");
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert_eq!(cfg.ktlint_exclude, ["**/src/*/{kotlin,java}/**/Vendored.kt"]);
    // detekt's EmptyFunctionBlock and ktlint's no-multi-spaces: only on the module's own file.
    let o = run(&["check", s(&root), "--no-baseline"]);
    let out = text(&o.stdout);
    assert!(out.contains("lib/src/main/kotlin/app/Own.kt") && out.contains("[EmptyFunctionBlock]") && out.contains("[standard:no-multi-spaces]"), "{out}");
    assert!(!out.contains("Vendored.kt") && !out.contains("plugins/"), "{out}");

    // spotless at the root over every Kotlin file reaches the build logic: it stays checked.
    write(&root, "build.gradle.kts", "plugins { id(\"com.diffplug.spotless\") }\nspotless { kotlin { target(\"**/*.kt\"); ktlint() } }\n");
    let o = run(&["init", s(&root), "--force"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(!toml.contains("exclude = [\"plugins/**\"]"), "{toml}");
    let _ = std::fs::remove_dir_all(&root);

    // alkaa's: `apply<DetektPlugin>()` in a precompiled convention, which names the configuration
    // from the root.
    let root = temp_dir("conventions-alkaa");
    write(&root, "settings.gradle.kts", "includeBuild(\"plugins\")\ninclude(\":lib\")\n");
    write(&root, "plugins/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\ndependencies {\n    implementation(libs.detekt)\n}\n");
    write(&root, "plugins/src/main/java/quality/detekt.gradle.kts", "apply<DetektPlugin>()\n\nconfigure<DetektExtension> {\n    config.setFrom(\"$rootDir/config/filters/detekt.yml\")\n}\n");
    write(&root, "config/filters/detekt.yml", "naming:\n  FunctionNaming:\n    ignoreAnnotated: [ 'Composable' ]\n");
    write(&root, "lib/build.gradle.kts", "plugins {\n    id(\"quality.detekt\")\n}\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    for line in ["passes config/filters/detekt.yml to detekt", "\nconfig = \"config/filters/detekt.yml\"\n", "plugins/src/main/java/quality/detekt.gradle.kts applies detekt's Gradle plugin", "\nexclude = [\"plugins/**\"]\n"] {
        assert!(toml.contains(line), "{line:?} not in\n{toml}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn convention_plugins_that_differ_per_module_are_written_as_lint_modules() {
    // Two convention plugins: the app's (a precompiled script plugin) states minSdk 26 and turns
    // a lint issue off; the libraries' (a binary plugin registered in build-logic) states 21.
    let root = temp_dir("lint-modules");
    write(&root, "settings.gradle.kts", "pluginManagement {\n    includeBuild(\"build-logic\")\n}\ninclude(\":app\", \":core:ui\", \":core:data\")\n");
    write(
        &root,
        "build-logic/build.gradle.kts",
        "plugins {\n    `kotlin-dsl`\n}\ngradlePlugin {\n    plugins {\n        register(\"androidLibrary\") {\n            id = \"company.android.library\"\n            implementationClass = \"AndroidLibraryConventionPlugin\"\n        }\n    }\n}\n",
    );
    write(&root, "build-logic/src/main/kotlin/company.android.app.gradle.kts", "plugins { id(\"com.android.application\") }\nandroid {\n    defaultConfig { minSdk = 26 }\n    lint {\n        disable += \"GradleDependency\"\n    }\n}\n");
    write(
        &root,
        "build-logic/src/main/kotlin/AndroidLibraryConventionPlugin.kt",
        "class AndroidLibraryConventionPlugin : Plugin<Project> {\n    override fun apply(target: Project) {\n        target.extensions.configure<LibraryExtension> {\n            defaultConfig { minSdk = 21 }\n        }\n    }\n}\n",
    );
    write(&root, "app/build.gradle.kts", "plugins {\n    id(\"company.android.app\")\n}\n");
    write(&root, "core/ui/build.gradle.kts", "plugins {\n    id(\"company.android.library\")\n}\n");
    write(&root, "core/data/build.gradle.kts", "plugins {\n    id(\"company.android.library\")\n}\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    for line in [
        "[[lint.modules]]\n# app/build.gradle.kts applies build-logic/src/main/kotlin/company.android.app.gradle.kts\npath = \"app\"\nmin-sdk = 26\ndisable = [\"GradleDependency\"]\n",
        "[[lint.modules]]\n# core/data/build.gradle.kts applies build-logic/src/main/kotlin/AndroidLibraryConventionPlugin.kt\npath = \"core/data\"\nmin-sdk = 21\n",
        "path = \"core/ui\"\nmin-sdk = 21\n",
    ] {
        assert!(toml.contains(line), "{line:?} not in\n{toml}");
    }
    // Not flattened to one value for every module.
    let lint = &toml[toml.find("\n[lint]\n").unwrap()..toml.find("[[lint.modules]]").unwrap()];
    assert!(!lint.contains("\nmin-sdk =") && !lint.contains("\ndisable ="), "{lint}");
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert!(!cfg.min_sdk_known);
    assert_eq!(cfg.lint_module("app").and_then(|m| m.min_sdk), Some(26));
    assert_eq!(cfg.lint_module("core/ui").and_then(|m| m.min_sdk), Some(21));
    assert_eq!(cfg.lint_module("app").map(|m| m.opts.disable.clone()), Some(vec!["GradleDependency".to_string()]));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_convention_plugins_settings_init_cannot_be_sure_of_are_commented_out() {
    // nowinandroid's layout: binary convention plugins, registered in build-logic's own
    // `gradlePlugin { plugins { … } }` (which applies nothing to build-logic itself). One applies
    // detekt; another, for some modules only, excludes a directory in its `override fun apply`.
    // Its minSdk is a constant of another file, and a test plugin sets another level.
    let root = temp_dir("conventions-binary");
    write(&root, "settings.gradle.kts", "pluginManagement {\n    includeBuild(\"build-logic\")\n}\ninclude(\":lib\", \":legacy\")\n");
    write(&root, "build-logic/settings.gradle.kts", "include(\":convention\")\n");
    write(&root, "build-logic/convention/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\ndependencies {\n    compileOnly(libs.android.gradlePlugin)\n}\ngradlePlugin {\n    plugins {\n        register(\"androidLibrary\") {\n            id = \"app.android.library\"\n            implementationClass = \"AndroidLibraryConventionPlugin\"\n        }\n    }\n}\n");
    write(&root, "build-logic/convention/src/main/kotlin/DetektConventionPlugin.kt", "class DetektConventionPlugin : Plugin<Project> {\n    override fun apply(target: Project) {\n        with(target) {\n            pluginManager.apply(\"io.gitlab.arturbosch.detekt\")\n        }\n    }\n}\n");
    write(&root, "build-logic/convention/src/main/kotlin/LegacyConventionPlugin.kt", "class LegacyConventionPlugin : Plugin<Project> {\n    override fun apply(target: Project) {\n        target.tasks.withType<Detekt>().configureEach { exclude(\"**/ui/**\") }\n    }\n}\n");
    write(&root, "build-logic/convention/src/main/kotlin/Config.kt", "object Config {\n    const val MIN_SDK = 21\n}\n");
    write(&root, "build-logic/convention/src/main/kotlin/KotlinAndroid.kt", "fun configureKotlinAndroid(ext: CommonExtension) {\n    ext.defaultConfig { minSdk = Config.MIN_SDK }\n}\n");
    write(&root, "build-logic/convention/src/main/kotlin/AndroidTestConventionPlugin.kt", "fun configureTest(ext: CommonExtension) {\n    ext.defaultConfig { minSdk = 28 }\n}\n");
    write(&root, "lib/build.gradle.kts", "plugins {\n    id(\"app.detekt\")\n}\n");
    write(&root, "legacy/build.gradle.kts", "plugins {\n    id(\"app.detekt\")\n    id(\"app.legacy\")\n}\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    for line in [
        "\nexclude = [\"build-logic/**\"]\n",
        "# build-logic/convention/src/main/kotlin/LegacyConventionPlugin.kt excludes these from detekt for some modules",
        "\n# exclude = [\"**/src/*/{kotlin,java}/**/ui/**\"]\n",
        "the build logic sets different levels for\n# different modules (build-logic/convention/src/main/kotlin/AndroidTestConventionPlugin.kt, build-logic/convention/src/main/kotlin/KotlinAndroid.kt: 21, 28)",
    ] {
        assert!(toml.contains(line), "{line:?} not in\n{toml}");
    }
    assert!(!toml.contains("\nexclude = [\"**/src/*/{kotlin,java}/**/ui/**\"]") && !toml.contains("\nmin-sdk ="), "{toml}");
    let _ = std::fs::remove_dir_all(&root);

    // Two conventions apply detekt, one with an exclude: not every module's.
    let root = temp_dir("conventions-two");
    write(&root, "settings.gradle.kts", "includeBuild(\"build-logic\")\ninclude(\":a\", \":b\")\n");
    write(&root, "build-logic/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\n");
    write(&root, "build-logic/src/main/kotlin/acme.android-library.gradle.kts", "plugins {\n    id(\"io.gitlab.arturbosch.detekt\")\n}\n");
    write(&root, "build-logic/src/main/kotlin/acme.jvm-library.gradle.kts", "plugins {\n    id(\"io.gitlab.arturbosch.detekt\")\n}\ntasks.withType<Detekt>().configureEach {\n    exclude(\"**/generated/**\")\n}\n");
    write(&root, "a/build.gradle.kts", "plugins {\n    id(\"acme.android-library\")\n}\n");
    write(&root, "b/build.gradle.kts", "plugins {\n    id(\"acme.jvm-library\")\n}\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("\n# exclude = [\"**/src/*/{kotlin,java}/**/generated/**\"]\n"), "{toml}");
    assert!(!toml.contains("\nexclude = [\"**/src/*/{kotlin,java}/**/generated/**\"]"), "{toml}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A layout with a hardcoded text, which lint's HardcodedText reports unless a lint.xml ignores it.
fn hardcoded_text_app(root: &Path, script: &str, script_text: &str) {
    write(root, "settings.gradle", "include ':app'\n");
    write(root, script, script_text);
    write(
        root,
        "app/src/main/res/layout/a.xml",
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\" android:layout_width=\"match_parent\" android:layout_height=\"match_parent\">\n    <TextView android:layout_width=\"wrap_content\" android:layout_height=\"wrap_content\" android:text=\"Hello\" />\n</LinearLayout>\n",
    );
}

const IGNORE_HARDCODED_TEXT: &str = "<lint>\n    <issue id=\"HardcodedText\" severity=\"ignore\" />\n</lint>\n";

#[test]
fn a_lint_xml_of_a_groovy_build_is_named_since_its_scripts_are_not_read() {
    let groovy = "plugins { id 'com.android.application' }\nandroid { namespace 'a.b' }\n";
    let named = "plugins { id 'com.android.application' }\nandroid {\n    namespace 'a.b'\n    lintOptions { lintConfig file('../tools/lint/lint.xml') }\n}\n";
    for (tag, script, script_text, xml) in [
        ("groovy-module", "app/build.gradle", groovy, "app/lint.xml"),
        ("groovy-root", "app/build.gradle", groovy, "lint.xml"),
        ("groovy-named", "app/build.gradle", named, "tools/lint/lint.xml"),
    ] {
        let root = temp_dir(tag);
        hardcoded_text_app(&root, script, script_text);
        write(&root, xml, IGNORE_HARDCODED_TEXT);
        let o = run(&["init", s(&root), "--quiet"]);
        assert_eq!(code(&o), 0, "{tag}: {}", text(&o.stderr));
        let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
        assert!(toml.contains(&format!("\nconfig = \"{xml}\"\n")), "{tag}:\n{toml}");
        assert!(toml.contains("Groovy") && toml.contains("which greenlight would not read without a key"), "{tag}:\n{toml}");
        // What lint ignores is not reported.
        let o = run(&["check", s(&root), "--no-baseline"]);
        assert_eq!(code(&o), 0, "{tag}: {}\n{}", text(&o.stdout), text(&o.stderr));
        let _ = std::fs::remove_dir_all(&root);
    }
    // The same in a Kotlin script build: read without a key.
    let root = temp_dir("kts-module");
    hardcoded_text_app(&root, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\nandroid { namespace = \"a.b\" }\n");
    write(&root, "app/lint.xml", IGNORE_HARDCODED_TEXT);
    let o = run(&["init", s(&root), "--quiet"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# Found app/lint.xml, which, in a module's directory, is read for that module: no key needed."), "{toml}");
    assert!(!toml.contains("\nconfig = \"app/lint.xml\""), "{toml}");
    let o = run(&["check", s(&root), "--no-baseline"]);
    assert_eq!(code(&o), 0, "{}\n{}", text(&o.stdout), text(&o.stderr));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_detekt_configuration_without_build_upon_default_config_runs_only_its_rules() {
    let root = temp_dir("build-upon");
    write(&root, "settings.gradle.kts", "include(\":app\")\n");
    write(&root, "build.gradle.kts", "plugins { id(\"io.gitlab.arturbosch.detekt\") version \"1.23.7\" }\n");
    write(&root, "config/detekt/detekt.yml", "style:\n  MagicNumber:\n    active: true\n");
    // A package that does not match its directory: InvalidPackageDeclaration, which is on by
    // default in detekt, but not in this configuration without buildUponDefaultConfig.
    write(&root, "app/src/main/kotlin/A.kt", "package somewhere.else\n\nclass A\n");
    let o = run(&["init", s(&root), "--quiet"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("\nbuild-upon-default-config = false\n"), "{toml}");
    let o = run(&["check", s(&root), "--no-baseline"]);
    assert_eq!(code(&o), 0, "{}\n{}", text(&o.stdout), text(&o.stderr));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_detekt_configuration_a_script_names_is_used() {
    let root = temp_dir("named-detekt");
    write(&root, "settings.gradle", "include ':app'\n");
    write(&root, "build.gradle", "plugins { id 'io.gitlab.arturbosch.detekt' version '1.23.7' }\n\ndetekt {\n    config.setFrom(files(\"$rootDir/quality/detekt-config.yml\"))\n    baseline = file(\"$rootDir/quality/detekt-baseline.xml\")\n}\n");
    write(&root, "quality/detekt-config.yml", "style:\n  MagicNumber:\n    active: false\n");
    write(&root, "quality/detekt-baseline.xml", "<?xml version=\"1.0\" ?>\n<SmellBaseline>\n  <ManuallySuppressedIssues/>\n  <CurrentIssues/>\n</SmellBaseline>\n");
    write(&root, "app/src/main/kotlin/A.kt", "fun f() = 42 * 7\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# build.gradle passes quality/detekt-config.yml to detekt"), "{toml}");
    assert!(toml.contains("\nconfig = \"quality/detekt-config.yml\"\n"), "{toml}");
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert!(cfg.detekt_text.contains("MagicNumber"));
    let o = run(&["check", s(&root), "--no-baseline"]);
    assert_eq!(code(&o), 0, "{}\n{}", text(&o.stdout), text(&o.stderr));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ktlint_is_on_only_where_the_build_runs_it() {
    let source = "import a.*\n\nclass A\n";
    // An .editorconfig alone (for the IDE) does not turn it on.
    let root = temp_dir("ktlint-editorconfig");
    write(&root, "settings.gradle.kts", "include(\":app\")\n");
    write(&root, "app/build.gradle.kts", "plugins { id(\"io.gitlab.arturbosch.detekt\") }\n");
    write(&root, ".editorconfig", "root = true\n\n[*]\nindent_size = 4\n");
    write(&root, "app/src/main/kotlin/A.kt", source);
    assert_eq!(code(&run(&["init", s(&root), "--quiet"])), 0);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# Found .editorconfig, but nothing in the build runs ktlint") && toml.contains("\n# enabled = true\n"), "{toml}");
    assert!(!Config::load(root.clone(), &root.join("greenlight.toml")).unwrap().ktlint_enabled);
    let o = run(&["check", s(&root), "--no-baseline"]);
    assert!(!text(&o.stdout).contains("standard:"), "{}", text(&o.stdout));
    let _ = std::fs::remove_dir_all(&root);

    // Applied in some modules only (the root's `apply false` does not count): listed, not on.
    let root = temp_dir("ktlint-some");
    write(&root, "settings.gradle.kts", "include(\":app\", \":shared\")\n");
    write(&root, "gradle/libs.versions.toml", "[plugins]\nktlint = { id = \"org.jlleitschuh.gradle.ktlint\", version = \"12.1.0\" }\n");
    write(&root, "build.gradle.kts", "plugins {\n    alias(libs.plugins.ktlint) apply false\n}\n");
    write(&root, "shared/build.gradle.kts", "plugins {\n    alias(libs.plugins.ktlint)\n}\n");
    write(&root, "app/build.gradle.kts", "plugins { id(\"com.android.application\") }\n");
    assert_eq!(code(&run(&["init", s(&root), "--quiet"])), 0);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# Only some modules run ktlint (their build scripts apply a ktlint, kotlinter or spotless ktlint plugin): shared."), "{toml}");
    assert!(!Config::load(root.clone(), &root.join("greenlight.toml")).unwrap().ktlint_enabled);

    // Applied to every module from the root: on.
    write(&root, "build.gradle.kts", "plugins {\n    alias(libs.plugins.ktlint) apply false\n}\n\nallprojects {\n    apply(plugin = \"org.jlleitschuh.gradle.ktlint\")\n}\n");
    assert_eq!(code(&run(&["init", s(&root), "--quiet", "--force"])), 0);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# The build runs ktlint (build.gradle.kts applies it to every module)") && toml.contains("\nenabled = true\n"), "{toml}");
    assert!(Config::load(root.clone(), &root.join("greenlight.toml")).unwrap().ktlint_enabled);

    // Only named in the catalog (a convention plugin may apply it): off, and said.
    write(&root, "build.gradle.kts", "");
    write(&root, "shared/build.gradle.kts", "");
    assert_eq!(code(&run(&["init", s(&root), "--quiet", "--force"])), 0);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# gradle/libs.versions.toml has a ktlint plugin, but no module's build script here applies it"), "{toml}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn modules_of_different_min_sdks_get_no_global_one() {
    let root = temp_dir("min-sdks");
    write(&root, "settings.gradle.kts", "include(\":app\", \":wear\")\n");
    write(&root, "app/build.gradle.kts", "android { defaultConfig { minSdk = rootProject.extra[\"appMinSdk\"] as Int } }\n");
    write(&root, "app/src/main/AndroidManifest.xml", "<manifest><uses-sdk android:minSdkVersion=\"21\"/></manifest>\n");
    write(&root, "wear/build.gradle.kts", "android { defaultConfig { minSdk = 30 } }\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("#   30  wear/build.gradle.kts\n#   21  app/src/main/AndroidManifest.xml\n"), "{toml}");
    assert!(toml.contains("\n# min-sdk = 21\n") && !toml.contains("\nmin-sdk ="), "{toml}");
    assert!(!Config::load(root.clone(), &root.join("greenlight.toml")).unwrap().min_sdk_known);
    assert!(text(&o.stdout).contains("minSdk: the modules differ; none written"), "{}", text(&o.stdout));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_existing_greenlight_baseline_is_kept() {
    let root = temp_dir("keep-baseline");
    write(&root, "build.gradle.kts", "");
    write(&root, "config/greenlight/baseline.txt", "# greenlight baseline v1\n");
    // Found by its header.
    assert_eq!(code(&run(&["init", s(&root), "--quiet"])), 0);
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# Found config/greenlight/baseline.txt, a greenlight baseline.\nbaseline = \"config/greenlight/baseline.txt\"\n"), "{toml}");
    // The one a replaced greenlight.toml named, wherever it is.
    write(&root, ".greenlight-baseline/b.txt", "# greenlight baseline v1\n");
    write(&root, "greenlight.toml", "baseline = \".greenlight-baseline/b.txt\"\n");
    let o = run(&["init", s(&root), "--force"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("\nbaseline = \".greenlight-baseline/b.txt\"\n"), "{toml}");
    assert!(text(&o.stdout).contains("baseline: .greenlight-baseline/b.txt (kept from the greenlight.toml replaced)"), "{}", text(&o.stdout));
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert_eq!(cfg.baseline, Some(root.join(".greenlight-baseline/b.txt")));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn init_takes_only_its_own_options() {
    let root = temp_dir("options");
    let o = run_in(&root, &["init", "--root", "../elsewhere"]);
    assert_eq!(code(&o), 2);
    assert!(text(&o.stderr).contains("init takes ROOT, --force and --quiet, not `--root` (give the directory as ROOT"), "{}", text(&o.stderr));
    let o = run_in(&root, &["init", "--config", "x.toml"]);
    assert_eq!(code(&o), 2);
    assert!(!root.join("greenlight.toml").exists());
    // `--force` is init's alone.
    for cmd in ["check", "baseline", "fix"] {
        let o = run_in(&root, &[cmd, "--force"]);
        assert_eq!(code(&o), 2, "{cmd}");
        assert!(text(&o.stderr).contains(&format!("`--force` is an option of `init`, not of `{cmd}`")), "{}", text(&o.stderr));
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A build that runs detekt, with a function `LongParameterList` reports only with type resolution.
fn detekt_repo(tag: &str) -> PathBuf {
    let root = temp_dir(tag);
    write(&root, "settings.gradle.kts", "include(\":app\")\n");
    write(&root, "app/build.gradle.kts", "plugins { id(\"dev.detekt\") version \"2.0.0-alpha.7\" }\n\ndetekt { buildUponDefaultConfig = true }\n");
    write(&root, "app/src/main/kotlin/app/A.kt", "package app\n\nfun many(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int): Int = a + b + c + d + e + f + g\n");
    root
}

#[test]
fn detekt_runs_without_type_resolution_unless_something_runs_a_source_sets_task() {
    // Nothing runs detektMain: `./gradlew detekt` skips the rules that need type resolution, and
    // so does the file written.
    let root = detekt_repo("plain-detekt");
    // Named only in comments, and as one of the plugin's other tasks: not run.
    write(&root, ".github/workflows/ci.yml", "jobs:\n  check:\n    steps:\n      # not detektMain: it compiles everything\n      - run: ./gradlew detekt detektBaselineMain # detektTest later\n");
    write(&root, "build.gradle.kts", "// tasks.named(\"check\") { dependsOn(\"detektMain\") }\ntasks.named(\"detektMain\") { enabled = false }\n");
    // A label, an apostrophe before a comment, 1.23's non-JVM KMP task, 2.0's source-set task.
    write(&root, ".github/workflows/kmp.yml", "name: detektMain is too slow\njobs:\n  k:\n    steps:\n      - name: Run detekt's checks # detektMain later\n        run: ./gradlew detektMetadataMain detektCommonMainSourceSet\n");
    // Documentation, an echo, an excluded task, a block comment: none of them runs one.
    write(&root, ".github/PULL_REQUEST_TEMPLATE.md", "- [ ] I ran `./gradlew detektMain` locally\n");
    write(&root, "scripts/check.sh", "#!/bin/sh\n./gradlew detekt -x detektMain || { echo \"try ./gradlew detektMain\"; exit 1; }\n");
    write(&root, "core/build.gradle.kts", "/*\ntasks.named(\"check\") {\n    dependsOn(\"detektMain\")\n}\n*/\ntasks.withType<Detekt>().configureEach { exclude(\"**/libraries/**\") }\n");
    // An issue form, help text, a bare reference before another task's classpath, baseline tasks.
    write(&root, ".github/ISSUE_TEMPLATE/bug.yml", "body:\n  - type: textarea\n    attributes:\n      placeholder: |\n        run ./gradlew detektMain on :core\n");
    write(&root, ".githooks/pre-commit", "#!/bin/sh\n./gradlew detekt || {\n  cat <<MSG\nFor the type-resolved rules, run ./gradlew detektMain\nMSG\n  exit 1\n}\n");
    write(&root, "lib/build.gradle", "check.dependsOn tasks.detekt\ntasks.register('runTool', JavaExec) {\n    classpath = sourceSets.main.runtimeClasspath\n}\ntasks.register('baselines') { dependsOn(tasks.withType(DetektCreateBaselineTask)) }\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("\ntype-resolution = \"off\"\n"), "{toml}");
    assert!(text(&o.stdout).contains("detekt type resolution: off"), "{}", text(&o.stdout));
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert_eq!(cfg.detekt_type_resolution, DetektTypeResolution::Off);
    let o = run(&["check", s(&root), "--no-baseline"]);
    assert_eq!(code(&o), 0, "{}\n{}", text(&o.stdout), text(&o.stderr));
    let _ = std::fs::remove_dir_all(&root);

    // CI runs a source set's task: detekt runs them, and so does greenlight.
    let root = detekt_repo("typed-detekt");
    write(&root, ".github/workflows/ci.yml", "jobs:\n  check:\n    steps:\n      - run: ./gradlew :app:detektMain --continue\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml.contains("# .github/workflows/ci.yml runs :app:detektMain, which runs detekt with type resolution"), "{toml}");
    assert!(!toml.contains("\ntype-resolution ="), "{toml}");
    assert!(text(&o.stdout).contains("detekt type resolution: on (.github/workflows/ci.yml runs"), "{}", text(&o.stdout));
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert_eq!(cfg.detekt_type_resolution, DetektTypeResolution::Full);
    let o = run(&["check", s(&root), "--no-baseline"]);
    assert_eq!(code(&o), 1, "{}\n{}", text(&o.stdout), text(&o.stderr));
    assert!(text(&o.stdout).contains("[LongParameterList]"), "{}", text(&o.stdout));
    let _ = std::fs::remove_dir_all(&root);

    // Wherever it is run from: a script, a git hook, a composite action, a convention plugin that
    // has `check` depend on it, or a Detekt task the build gives a classpath.
    for (tag, file, content, said) in [
        ("typed-script", "scripts/verify.sh", "#!/bin/sh\n./gradlew detektDebugUnitTest\n", "# scripts/verify.sh runs detektDebugUnitTest,"),
        ("typed-hook", ".githooks/pre-push", "#!/bin/sh\nexec ./gradlew detektMainJvm\n", "# .githooks/pre-push runs detektMainJvm,"),
        ("typed-action", ".github/actions/lint/action.yml", "runs:\n  using: composite\n  steps:\n    - run: ./gradlew detektMain\n      shell: bash\n", "# .github/actions/lint/action.yml runs detektMain,"),
        ("typed-logic", "build-logic/convention/src/main/kotlin/Detekt.kt", "fun Project.detekt() {\n    tasks.named(\"check\") { dependsOn(\"detektMain\") }\n}\n", "# build-logic/convention/src/main/kotlin/Detekt.kt makes a task depend on detektMain,"),
        ("typed-classpath", "build.gradle.kts", "tasks.withType<Detekt>().configureEach {\n    libraries.setFrom(configurations.getByName(\"compileClasspath\"))\n}\n", "# build.gradle.kts gives every Detekt task a classpath,"),
        ("typed-jenkins", "Jenkinsfile.pr", "pipeline { stages { stage('x') { steps { sh 'curl -s https://example.com/ping; ./gradlew detektMain' } } } }\n", "# Jenkinsfile.pr runs detektMain,"),
        ("typed-gitlab", ".gitlab-ci.yml", "include:\n  - local: ci/quality.yml\n", "# ci/quality.yml runs detektMain,"),
        ("typed-matrix", ".github/workflows/ci.yml", "jobs:\n  c:\n    strategy:\n      matrix:\n        include:\n          - name: detektMain\n    steps:\n      - run: ./gradlew ${{ matrix.name }}\n", "# .github/workflows/ci.yml runs detektMain,"),
        ("typed-deep-logic", "build-logic/convention/src/main/kotlin/com/google/samples/apps/nowinandroid/Detekt.kt", "internal fun Project.detekt() {\n    tasks.named(\"check\") { dependsOn(tasks.detektMain) }\n}\n", "makes a task depend on detektMain,"),
        ("typed-named", ".github/workflows/ci.yml", "jobs:\n  c:\n    steps:\n      - run: ./gradlew detektMain\n", "# .github/workflows/ci.yml runs detektMain,"),
        ("typed-npm", "package.json", "{\n  \"description\": \"x\",\n  \"scripts\": { \"lint:kotlin\": \"./gradlew detektMain\" }\n}\n", "# package.json runs detektMain,"),
        ("typed-gitlab-flow", ".gitlab-ci.yml", "include: [ci/quality.yml]\n", "# ci/quality.yml runs detektMain,"),
        ("typed-cli", ".github/workflows/ci.yml", "jobs:\n  c:\n    steps:\n      - run: java -jar detekt-cli-1.23.8-all.jar --input src --classpath \"$(cat cp.txt)\"\n", "# .github/workflows/ci.yml runs detekt's command line with a classpath,"),
        ("typed-matrix-key", ".github/workflows/ci.yml", "jobs:\n  c:\n    strategy:\n      matrix:\n        check: [{ name: detektMain }]\n    steps:\n      - run: ./gradlew ${{ matrix.check.name }}\n", "# .github/workflows/ci.yml runs detektMain,"),
        ("typed-output", ".github/workflows/ci.yml", "jobs:\n  c:\n    steps:\n      - id: a\n        run: echo \"tasks=$(ls | sed 's/$/:detektMain/')\" >> \"$GITHUB_OUTPUT\"\n      - run: ./gradlew ${{ steps.a.outputs.tasks }}\n", "# .github/workflows/ci.yml runs :detektMain,"),
    ] {
        let root = detekt_repo(tag);
        write(&root, file, content);
        // The file GitLab includes; a plugin task configured without a classpath keeps its own.
        write(&root, "ci/quality.yml", "quality:\n  script:\n    - ./gradlew detektMain\n");
        write(&root, "core/build.gradle.kts", "tasks.named<Detekt>(\"detektMain\") { exclude(\"**/generated/**\") }\n");
        let o = run(&["init", s(&root), "--quiet"]);
        assert_eq!(code(&o), 0, "{}", text(&o.stderr));
        let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
        assert!(toml.contains(said) && !toml.contains("\ntype-resolution ="), "{said:?} not in\n{toml}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// `greenlight init` over a repository of `files` (path, text): the greenlight.toml it writes.
fn init_of(tag: &str, files: &[(&str, &str)]) -> String {
    let root = temp_dir(tag);
    for (rel, content) in files {
        write(&root, rel, content);
    }
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    toml
}

#[test]
fn what_init_cannot_tell_holds_for_every_module_is_not_written_as_a_key() {
    let settings = ("settings.gradle.kts", "pluginManagement {\n    includeBuild(\"build-logic\")\n}\ninclude(\":app\", \":lib\")\n");
    let logic = ("build-logic/convention/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\n");
    let app = ("app/build.gradle.kts", "plugins {\n    id(\"app.android\")\n}\n");
    let lib = ("lib/build.gradle.kts", "plugins {\n    id(\"app.jvm\")\n}\n");
    let generated_active = "\nexclude = [\"**/src/*/{kotlin,java}/**/generated/**\"]";
    // One file applies detekt in two functions, and only one of them calls the helper that excludes.
    let toml = init_of("unsure-helper", &[settings, logic, app, lib, (
        "build-logic/convention/src/main/kotlin/Detekt.kt",
        "fun Project.configureDetektAndroid() {\n    pluginManager.apply(\"io.gitlab.arturbosch.detekt\")\n    excludeGenerated()\n}\nfun Project.configureDetektJvm() {\n    pluginManager.apply(\"io.gitlab.arturbosch.detekt\")\n}\nprivate fun Project.excludeGenerated() {\n    tasks.withType<Detekt>().configureEach { exclude(\"**/generated/**\") }\n}\n",
    )]);
    assert!(!toml.contains(generated_active) && toml.contains("\n# exclude = [\"**/src/*/{kotlin,java}/**/generated/**\"]"), "{toml}");
    // Another convention applies detekt through a catalog lookup init does not read.
    let toml = init_of("unsure-lookup", &[settings, logic, app, lib,
        ("build-logic/convention/src/main/kotlin/AndroidConventionPlugin.kt", "class AndroidConventionPlugin : Plugin<Project> {\n    override fun apply(target: Project) {\n        target.pluginManager.apply(\"io.gitlab.arturbosch.detekt\")\n        target.tasks.withType<Detekt>().configureEach { exclude(\"**/generated/**\") }\n    }\n}\n"),
        ("build-logic/convention/src/main/kotlin/JvmConventionPlugin.kt", "class JvmConventionPlugin : Plugin<Project> {\n    override fun apply(target: Project) {\n        target.pluginManager.apply(libs.findPlugin(\"detekt\").get().get().pluginId)\n    }\n}\n"),
    ]);
    assert!(!toml.contains(generated_active), "{toml}");
    // Some subprojects; a guard before the exclude; one in a comment.
    for (tag, script) in [
        ("unsure-minus", "configure(subprojects - project(\":app\")) {\n    apply(plugin = \"io.gitlab.arturbosch.detekt\")\n    tasks.withType<Detekt>().configureEach { exclude(\"**/generated/**\") }\n}\n"),
        ("unsure-guard", "subprojects {\n    apply(plugin = \"io.gitlab.arturbosch.detekt\")\n    tasks.withType<Detekt>().configureEach {\n        if (!name.contains(\"Main\")) return@configureEach\n        exclude(\"**/generated/**\")\n    }\n}\n"),
        ("unsure-comment", "subprojects {\n    apply(plugin = \"io.gitlab.arturbosch.detekt\")\n    tasks.withType<Detekt>().configureEach {\n        jvmTarget = \"17\"\n        /* exclude(\"**/generated/**\") */\n    }\n}\n"),
    ] {
        let toml = init_of(tag, &[("settings.gradle.kts", "include(\":app\")\n"), ("build.gradle.kts", script)]);
        assert!(!toml.contains("\nexclude = [\"*/**/src/*/{kotlin,java}/**/generated/**\"]"), "{tag}: {toml}");
    }
    // A module's own minSdk, a constant of the build logic, differs from the convention's.
    let toml = init_of("unsure-min-sdk", &[settings, logic,
        ("build-logic/convention/src/main/kotlin/AndroidConfig.kt", "object AndroidConfig {\n    const val MIN_SDK = 23\n    const val WEAR_MIN_SDK = 26\n}\n"),
        ("build-logic/convention/src/main/kotlin/KotlinAndroid.kt", "fun configure(ext: CommonExtension) {\n    ext.defaultConfig { minSdk = AndroidConfig.MIN_SDK }\n}\n"),
        app, ("lib/build.gradle.kts", "plugins {\n    id(\"app.android\")\n}\nandroid { defaultConfig { minSdk = AndroidConfig.WEAR_MIN_SDK } }\n"),
    ]);
    assert!(!toml.contains("\nmin-sdk ="), "{toml}");
    // The build logic is checked: by a convention the root applies (spotless over every Kotlin
    // file), by a detekt task given it by name, by a script it applies.
    let root_convention = init_of("checked-root-convention", &[settings, app,
        ("build-logic/convention/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\ngradlePlugin {\n    plugins {\n        register(\"root\") {\n            id = \"app.root\"\n            implementationClass = \"RootConventionPlugin\"\n        }\n    }\n}\n"),
        ("build-logic/convention/src/main/kotlin/RootConventionPlugin.kt", "class RootConventionPlugin : Plugin<Project> {\n    override fun apply(target: Project) {\n        target.pluginManager.apply(\"com.diffplug.spotless\")\n        target.extensions.configure<SpotlessExtension> { kotlin { target(\"**/*.kt\"); ktlint() } }\n    }\n}\n"),
        ("build.gradle.kts", "plugins {\n    id(\"app.root\")\n}\n"),
    ]);
    let named = init_of("checked-named", &[("settings.gradle", "include ':app'\n"),
        ("build.gradle", "apply plugin: 'io.gitlab.arturbosch.detekt'\ndetekt {\n    input = files(\"$projectDir/app\", \"$projectDir/buildSrc\")\n}\n"),
        ("buildSrc/build.gradle", "plugins {\n    id 'org.gradle.kotlin.kotlin-dsl' version '2.4.1'\n}\n"), ("buildSrc/src/main/kotlin/Deps.kt", "object Deps\n"),
    ]);
    let applied = init_of("checked-apply-from", &[("settings.gradle", "include ':app'\n"),
        ("buildSrc/build.gradle", "plugins {\n    id 'org.jetbrains.kotlin.jvm' version '1.9.0'\n}\napply from: \"../gradle/ktlint.gradle\"\n"), ("buildSrc/src/main/kotlin/Deps.kt", "object Deps\n"),
    ]);
    for toml in [root_convention, named, applied] {
        assert!(!toml.contains("\nexclude = [\"build-logic/**\"]") && !toml.contains("\nexclude = [\"buildSrc/**\"]"), "{toml}");
    }
}

#[test]
fn multi_composite_init_emits_build_scripts_set_and_ignored_build_types() {
    let mono = temp_dir("multi-composite");
    // Shared sibling convention plugin build outside the composite root.
    write(&mono, "shared-plugins/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\n");
    write(
        &mono,
        "shared-plugins/src/main/kotlin/LinterPlugin.kt",
        r#"import io.gitlab.arturbosch.detekt.Detekt
import io.gitlab.arturbosch.detekt.extensions.DetektExtension
import org.gradle.api.Plugin
import org.gradle.api.Project

class LinterPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("io.gitlab.arturbosch.detekt")
        target.extensions.configure(DetektExtension::class.java) {
            buildUponDefaultConfig = true
            config.setFrom(target.files("$rootDir/detekt.yml"))
            ignoredBuildTypes = listOf("release", "benchmark")
        }
        target.tasks.withType(Detekt::class.java).configureEach {
            exclude("**/generated/**")
        }
        target.tasks.register("detektBuildScripts", Detekt::class.java) {
            setSource(target.files(target.projectDir))
            include("*.gradle.kts")
            config.setFrom(target.files("$rootDir/detekt-kts.yml"))
            buildUponDefaultConfig = false
        }
        target.tasks.named("check") {
            dependsOn("detektDebug")
        }
    }
}
"#,
    );

    // Sibling composite referencing `../shared-plugins`.
    let comp = mono.join("composite-a");
    write(&comp, "settings.gradle.kts", "pluginManagement {\n    includeBuild(\"../shared-plugins\")\n}\ninclude(\":app\")\n");
    write(&comp, "app/build.gradle.kts", "plugins {\n    id(\"my.linter\")\n}\n");
    write(&comp, "detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    write(&comp, "detekt-kts.yml", "empty-blocks:\n  EmptyFunctionBlock:\n    active: true\n");

    let o = run(&["init", s(&comp)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(comp.join("greenlight.toml")).unwrap();
    assert!(toml.contains("config = \"detekt.yml\"\n"), "main detekt config missing:\n{toml}");
    assert!(!toml.contains("# Also found: detekt-kts.yml"), "set config should not repeat in Also found:\n{toml}");
    assert!(toml.contains("**/src/*/{kotlin,java}/**/generated/**"), "convention exclude missing:\n{toml}");
    assert!(toml.contains("**/src/release/**"), "ignoredBuildTypes release exclude missing:\n{toml}");
    assert!(toml.contains("**/src/*Release/**"), "ignoredBuildTypes *Release exclude missing:\n{toml}");
    assert!(toml.contains("**/src/benchmark/**"), "ignoredBuildTypes benchmark exclude missing:\n{toml}");
    assert!(toml.contains("[[detekt.sets]]\ninclude = [\"**/*.gradle.kts\"]\nconfig = \"detekt-kts.yml\"\nbuild-upon-default-config = false\n"), "detektBuildScripts set missing:\n{toml}");
    assert!(!toml.contains("type-resolution = \"off\""), "detektDebug should enable type resolution:\n{toml}");
    assert!(!toml.contains("../shared-plugins/**"), "external plugin dir must not be excluded:\n{toml}");

    // Verify generated TOML loads cleanly and populates detekt_sets & detekt_exclude.
    let cfg = Config::load(comp.clone(), &comp.join("greenlight.toml")).unwrap();
    assert_eq!(cfg.detekt_sets.len(), 1);
    assert_eq!(cfg.detekt_sets[0].include, vec!["**/*.gradle.kts"]);
    assert_eq!(cfg.detekt_sets[0].defaults, Some(false));
    assert!(cfg.detekt_exclude.iter().any(|g| g == "**/src/release/**"), "{:?}", cfg.detekt_exclude);
    assert!(cfg.detekt_exclude.iter().any(|g| g == "**/src/benchmark/**"), "{:?}", cfg.detekt_exclude);
    assert!(cfg.detekt_exclude.iter().any(|g| g == "**/src/*/{kotlin,java}/**/generated/**"), "{:?}", cfg.detekt_exclude);

    // Disabled detektBuildScripts should not emit [[detekt.sets]].
    write(
        &mono,
        "shared-plugins/src/main/kotlin/LinterPlugin.kt",
        r#"class LinterPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("io.gitlab.arturbosch.detekt")
        target.tasks.register("detektBuildScripts", Detekt::class.java) {
            enabled = false
            config.setFrom(target.files("$rootDir/detekt-kts.yml"))
        }
    }
}
"#,
    );
    let o2 = run(&["init", s(&comp), "--force"]);
    assert_eq!(code(&o2), 0, "{}", text(&o2.stderr));
    let toml2 = std::fs::read_to_string(comp.join("greenlight.toml")).unwrap();
    assert!(!toml2.contains("\n[[detekt.sets]]\n"), "disabled detektBuildScripts must not emit set:\n{toml2}");
    assert!(toml2.contains("config = \"detekt.yml\"\n"), "main config must remain detekt.yml:\n{toml2}");
    let _ = std::fs::remove_dir_all(&mono);
}

#[test]
fn init_resolves_root_dir_parent_include_build_computed_detekt_configs_and_convention_lint() {
    let mono = temp_dir("monorepo-parent-expr");
    // Monorepo git root with shared CI workflow and root-level detekt configs.
    std::fs::create_dir_all(mono.join(".git")).unwrap();
    write(
        &mono,
        ".github/workflows/ci.yml",
        "jobs:\n  detekt:\n    steps:\n      - run: ./gradlew detektDebug ktlintCheck\n",
    );
    write(&mono, "detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    write(&mono, "detekt-kts.yml", "empty-blocks:\n  EmptyFunctionBlock:\n    active: true\n");
    write(&mono, ".editorconfig", "root = true\n\n[*.{kt,kts}]\nktlint_code_style = android_studio\n");

    // Sibling convention plugin build referenced via `${rootDir.parent}/gradle-utilities`.
    write(&mono, "gradle-utilities/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\n");
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/LinterPlugin.kt",
        r#"import io.gitlab.arturbosch.detekt.Detekt
import io.gitlab.arturbosch.detekt.extensions.DetektExtension
import org.gradle.api.Plugin
import org.gradle.api.Project

private val DISABLED_LINT_CHECKS = setOf("GradleDependency", "OldTargetApi")

class LinterPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("io.gitlab.arturbosch.detekt")
        val detektConfig = target.rootDir.resolve("../detekt.yml")
        target.extensions.configure(DetektExtension::class.java) {
            buildUponDefaultConfig = true
            config.setFrom(detektConfig)
        }
        target.tasks.withType(Detekt::class.java).configureEach {
            exclude("**/generated/**")
        }
        target.tasks.register("detektBuildScripts", Detekt::class.java) {
            setSource(target.files(target.projectDir))
            include("*.gradle.kts")
            config.setFrom(target.rootDir.resolve("../detekt-kts.yml"))
        }
        target.android {
            lint {
                warningsAsErrors = true
                ignoreTestSources = true
                disable += DISABLED_LINT_CHECKS
                if (target.name == "special") {
                    error += "ConvertToWebp"
                }
            }
        }
    }
}
"#,
    );

    // Composite project inside the monorepo.
    let comp = mono.join("composite-b");
    write(
        &comp,
        "settings.gradle.kts",
        "pluginManagement {\n    includeBuild(\"${rootDir.parent}/gradle-utilities\")\n}\ninclude(\":app\")\n",
    );
    write(&comp, "app/build.gradle.kts", "plugins {\n    id(\"company.linter\")\n}\n");

    let o = run(&["init", s(&comp)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(comp.join("greenlight.toml")).unwrap();

    assert!(toml.contains("config = \"../detekt.yml\"\n"), "expected parent detekt.yml:\n{toml}");
    assert!(toml.contains("[[detekt.sets]]\ninclude = [\"**/*.gradle.kts\"]\nconfig = \"../detekt-kts.yml\"\n"), "expected parent detekt-kts.yml set:\n{toml}");
    assert!(toml.contains("**/src/*/{kotlin,java}/**/generated/**"), "expected convention exclude:\n{toml}");
    assert!(!toml.contains("type-resolution = \"off\""), "expected type resolution from ../.github/workflows/ci.yml:\n{toml}");
    assert!(toml.contains("warnings-as-errors = true\n"), "expected convention warnings-as-errors:\n{toml}");
    assert!(toml.contains("ignore-test-sources = true\n"), "expected convention ignore-test-sources:\n{toml}");
    assert!(toml.contains("disable = [\"GradleDependency\", \"OldTargetApi\"]\n"), "expected convention lint disables:\n{toml}");
    assert!(!toml.contains("ConvertToWebp"), "conditional lint error must not be emitted:\n{toml}");
    assert!(toml.contains("(../.editorconfig sets ktlint_* properties)") && toml.contains("\n[ktlint]\n") && toml.contains("\nenabled = true\n"), "expected parent .editorconfig to enable ktlint:\n{toml}");

    // Verify generated TOML loads cleanly via Config::load.
    let cfg = Config::load(comp.clone(), &comp.join("greenlight.toml")).unwrap();
    assert!(cfg.detekt_text.contains("MagicNumber"));
    assert_eq!(cfg.detekt_sets.len(), 1);
    assert_eq!(cfg.detekt_sets[0].include, vec!["**/*.gradle.kts"]);
    assert_eq!(cfg.lint_opts.warnings_as_errors, Some(true));
    assert_eq!(cfg.lint_opts.ignore_test_sources, Some(true));
    assert_eq!(cfg.lint_disable, vec!["GradleDependency", "OldTargetApi"]);
    assert!(cfg.ktlint_enabled);
    let _ = std::fs::remove_dir_all(&mono);
}

#[test]
fn init_specializes_per_composite_when_shared_catalog_excludes_and_build_scripts_scope() {
    let mono = temp_dir("monorepo-composite-spec");
    std::fs::create_dir_all(mono.join(".git")).unwrap();
    write(
        &mono,
        ".github/workflows/ci.yml",
        "jobs:\n  detekt:\n    steps:\n      - run: ./gradlew detektDebug ktlintCheck\n",
    );
    write(
        &mono,
        "gradle/libs.versions.toml",
        "[versions]\ndetekt = \"2.0.0-alpha.5\"\nminSdk = \"28\"\n\n[libraries]\ndetekt-gradle-plugin = { module = \"dev.detekt:detekt-gradle-plugin\", version.ref = \"detekt\" }\n",
    );
    write(&mono, "detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    write(&mono, "detekt-a.yml", "complexity:\n  LongMethod:\n    active: false\n");
    write(&mono, "detekt-b.yml", "style:\n  WildcardImport:\n    active: false\n");
    write(&mono, "detekt-kts.yml", "empty-blocks:\n  EmptyFunctionBlock:\n    active: true\n");

    // Shared convention build with per-composite `when`, `buildUponDefaultConfig.set(true)`,
    // constant-list excludes in a helper function, Android `withPlugin` `ignoredBuildTypes`,
    // per-composite `ConvertToWebp`, per-composite `minSdk`, and subproject `buildFile` kts task.
    write(&mono, "gradle-utilities/build.gradle.kts", "plugins {\n    `kotlin-dsl`\n}\n");
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/Constants.kt",
        r#"internal val DETEKT_EXCLUDES = listOf(
    "**/apollo/**",
    "**/kotshi/**",
)
internal val IGNORED_TYPES = listOf("release", "benchmark")
"#,
    );
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/LinterPlugin.kt",
        r#"import dev.detekt.gradle.Detekt
import dev.detekt.gradle.extensions.DetektExtension
import org.gradle.api.Plugin
import org.gradle.api.Project

class LinterPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.configureDetekt()
        target.configureLint()
    }

    private fun Project.configureDetekt() {
        pluginManager.apply("dev.detekt")
        // Registered BEFORE main DetektExtension with buildUponDefaultConfig = false:
        tasks.register("detektBuildScripts", Detekt::class.java) {
            setSource(files(project.buildFile))
            config.setFrom(rootDir.resolve("../detekt-kts.yml"))
            buildUponDefaultConfig.set(false)
        }
        val cfgA = rootDir.resolve("../detekt-a.yml")
        val cfgB = rootDir.resolve("../detekt-b.yml")
        val overlay = when (rootProject.name) {
            "comp-a" -> cfgA
            "comp-b" -> cfgB
            else -> null
        }
        extensions.configure(DetektExtension::class.java) {
            buildUponDefaultConfig.set(
                true
            )
            config.setFrom(listOfNotNull(rootDir.resolve("../detekt.yml"), overlay))
        }
        pluginManager.withPlugin("com.android.base") {
            extensions.configure(DetektExtension::class.java) {
                ignoredBuildTypes.set(IGNORED_TYPES)
            }
        }
        tasks.withType(Detekt::class.java).configureEach {
            exclude(DETEKT_EXCLUDES)
        }
    }

    private fun Project.configureLint() {
        android {
            lint {
                warningsAsErrors = true
                if (rootProject.name == "comp-a") {
                    error += "ConvertToWebp"
                } else {
                    informational += "ConvertToWebp"
                }
            }
        }
    }
}
"#,
    );
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/CommonAndroidPlugin.kt",
        r#"import org.gradle.api.Plugin
import org.gradle.api.Project

class CommonAndroidPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        // Scope `.apply { }` mentioning detekt must NOT disable detekt excludes via `elsewhere`.
        val detektHelper = Any().apply { toString() }
        target.android {
            defaultConfig {
                minSdk = target.rootProject.extra["minSdk"] as Int
            }
        }
    }
}
"#,
    );

    // Composite A (`comp-a`, minSdk 25 in settings) and Composite B (`comp-b`, minSdk 24 in settings).
    let comp_a = mono.join("comp-a");
    write(
        &comp_a,
        "settings.gradle.kts",
        "rootProject.name = \"comp-a\"\nextra[\"minSdk\"] = 25\npluginManagement {\n    includeBuild(\"${rootDir.parent}/gradle-utilities\")\n}\ninclude(\":app\")\n",
    );
    write(
        &comp_a,
        "build.gradle.kts",
        "plugins {\n    id(\"com.android.application\") apply false\n}\n",
    );
    write(&comp_a, "app/build.gradle.kts", "plugins {\n    id(\"company.linter\")\n}\n");

    let comp_b = mono.join("comp-b");
    write(
        &comp_b,
        "settings.gradle.kts",
        "rootProject.name = \"comp-b\"\nandroidSettings {\n    minSdk = 24\n}\npluginManagement {\n    includeBuild(\"${rootDir.parent}/gradle-utilities\")\n}\ninclude(\":app\")\n",
    );
    write(
        &comp_b,
        "build.gradle.kts",
        "plugins {\n    id(\"com.android.application\") apply false\n}\n",
    );
    write(&comp_b, "app/build.gradle.kts", "plugins {\n    id(\"company.linter\")\n}\n");

    // Check Composite A.
    let oa = run(&["init", s(&comp_a)]);
    assert_eq!(code(&oa), 0, "{}", text(&oa.stderr));
    let toml_a = std::fs::read_to_string(comp_a.join("greenlight.toml")).unwrap();
    assert!(toml_a.contains("config = [\"../detekt.yml\", \"../detekt-a.yml\"]\n"), "comp-a should get only ../detekt-a.yml:\n{toml_a}");
    assert!(!toml_a.contains("detekt-b.yml"), "comp-a must NOT include detekt-b.yml:\n{toml_a}");
    assert!(toml_a.contains("build-upon-default-config = true\n"), "main buildUponDefaultConfig.set(true) must win:\n{toml_a}");
    assert!(toml_a.contains("config-version = \"2.0.0-alpha.5\"\n"), "shared catalog config-version missing:\n{toml_a}");
    assert!(toml_a.contains("\nexclude = ["), "active detekt exclude missing:\n{toml_a}");
    assert!(toml_a.contains("**/src/*/{kotlin,java}/**/apollo/**"), "apollo exclude missing:\n{toml_a}");
    assert!(toml_a.contains("**/src/*/{kotlin,java}/**/kotshi/**"), "kotshi exclude missing:\n{toml_a}");
    assert!(toml_a.contains("**/src/release/**"), "ignoredBuildTypes release missing:\n{toml_a}");
    assert!(toml_a.contains("**/src/benchmark/**"), "ignoredBuildTypes benchmark missing:\n{toml_a}");
    assert!(!toml_a.contains("# exclude = [<the above>"), "ignoredBuildTypes must be active, not commented out:\n{toml_a}");
    assert!(
        toml_a.contains("[[detekt.sets]]\ninclude = [\"*/**/build.gradle.kts\"]\nconfig = \"../detekt-kts.yml\"\nbuild-upon-default-config = false\n"),
        "detektBuildScripts should scope to subproject build.gradle.kts only:\n{toml_a}"
    );
    assert!(toml_a.contains("min-sdk = 25\n"), "comp-a min-sdk 25 from settings.gradle.kts missing:\n{toml_a}");
    assert!(toml_a.contains("error = [\"ConvertToWebp\"]\n"), "comp-a ConvertToWebp error missing:\n{toml_a}");
    assert!(!toml_a.contains("informational = [\"ConvertToWebp\"]"), "comp-a must NOT get informational ConvertToWebp:\n{toml_a}");

    // Check Composite B.
    let ob = run(&["init", s(&comp_b)]);
    assert_eq!(code(&ob), 0, "{}", text(&ob.stderr));
    let toml_b = std::fs::read_to_string(comp_b.join("greenlight.toml")).unwrap();
    assert!(toml_b.contains("config = [\"../detekt.yml\", \"../detekt-b.yml\"]\n"), "comp-b should get only ../detekt-b.yml:\n{toml_b}");
    assert!(!toml_b.contains("detekt-a.yml"), "comp-b must NOT include detekt-a.yml:\n{toml_b}");
    assert!(toml_b.contains("min-sdk = 24\n"), "comp-b min-sdk 24 from settings.gradle.kts missing:\n{toml_b}");
    assert!(toml_b.contains("informational = [\"ConvertToWebp\"]\n"), "comp-b ConvertToWebp informational missing:\n{toml_b}");
    assert!(!toml_b.contains("error = [\"ConvertToWebp\"]"), "comp-b must NOT get error ConvertToWebp:\n{toml_b}");

    // Verify both load cleanly.
    let cfg_a = Config::load(comp_a.clone(), &comp_a.join("greenlight.toml")).unwrap();
    assert!(cfg_a.detekt_defaults);
    assert_eq!(cfg_a.detekt_sets[0].include, vec!["*/**/build.gradle.kts"]);
    assert_eq!(cfg_a.detekt_sets[0].defaults, Some(false));
    assert_eq!(cfg_a.min_sdk, 25);
    assert!(cfg_a.detekt_exclude.iter().any(|g| g == "**/src/release/**"), "{:?}", cfg_a.detekt_exclude);
    assert!(cfg_a.detekt_exclude.iter().any(|g| g == "**/src/*/{kotlin,java}/**/apollo/**"), "{:?}", cfg_a.detekt_exclude);
    let cfg_b = Config::load(comp_b.clone(), &comp_b.join("greenlight.toml")).unwrap();
    assert_eq!(cfg_b.min_sdk, 24);
    let _ = std::fs::remove_dir_all(&mono);
}


#[test]
fn convention_builds_own_detekt_settings_test_sets_and_helper_lists() {
    // An included build of convention plugins whose own script runs detekt on the plugins' sources
    // with buildUponDefaultConfig = false; the convention plugin it makes sets true for the modules,
    // turns plain `detekt` off (CI runs `detektMain`/`detektDebug`), excludes a helper list one item
    // at a time, and disables a lint issue in a helper function outside any `lint { }` block.
    let root = temp_dir("conv-self");
    write(&root, "settings.gradle.kts", "pluginManagement {\n    includeBuild(\"build-logic\")\n}\ninclude(\":app\", \":benchmark\")\n");
    write(&root, "detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    write(&root, "detekt-kts.yml", "style:\n  MaxLineLength:\n    active: false\n");
    write(&root, "gradle/libs.versions.toml", "[versions]\ndetekt = \"1.23.7\"\n[plugins]\ndetekt = { id = \"io.gitlab.arturbosch.detekt\", version.ref = \"detekt\" }\n");
    write(&root, "build-logic/settings.gradle.kts", "rootProject.name = \"build-logic\"\n");
    write(
        &root,
        "build-logic/build.gradle.kts",
        "plugins {\n    `kotlin-dsl`\n    alias(libs.plugins.detekt)\n}\ndetekt {\n    buildUponDefaultConfig = false\n    config.setFrom(\"../detekt.yml\")\n}\n",
    );
    write(
        &root,
        "build-logic/src/main/kotlin/Quality.kt",
        r#"class QualityPlugin : Plugin<Project> {
    override fun apply(target: Project) = with(target) {
        pluginManager.apply("io.gitlab.arturbosch.detekt")
        extensions.configure<DetektExtension> {
            buildUponDefaultConfig = true
            config.setFrom("$rootDir/detekt.yml")
        }
        val exclusions = listOf("**/generated/**", "**/di/**")
        tasks.withType<Detekt>().configureEach {
            exclusions.forEach(this::exclude)
        }
        tasks.named("detekt") { enabled = false }
        tasks.register<Detekt>("detektBuildScripts") {
            setSource(files("build.gradle.kts"))
            config.setFrom("$rootDir/detekt-kts.yml")
        }
    }
}

fun Project.kotlinParcelize() {
    pluginManager.apply("kotlin-parcelize")
    android {
        lint.disable += "ParcelCreator"
    }
}
"#,
    );
    write(&root, ".github/workflows/ci.yml", "jobs:\n  check:\n    steps:\n      - run: ./gradlew detektMain detektDebug\n");
    write(&root, "app/build.gradle.kts", "plugins {\n    id(\"company.quality\")\n    id(\"com.android.application\")\n}\nandroid {\n    sourceSets {\n        getByName(\"main\") { assets.srcDir(\"custom-assets\") }\n    }\n}\n");
    write(&root, "benchmark/build.gradle.kts", "plugins {\n    id(\"company.quality\")\n    id(\"com.android.test\")\n}\n");
    let o = run(&["init", s(&root)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    // The modules' setting, not the plugin build's own.
    assert!(toml.contains("# build-logic/src/main/kotlin/Quality.kt sets buildUponDefaultConfig = true:\n") && toml.contains("\nbuild-upon-default-config = true\n"), "{toml}");
    // A standalone registered Detekt task does not build upon the default configuration.
    assert!(toml.contains("[[detekt.sets]]\ninclude = [\"*/**/build.gradle.kts\"]\nconfig = \"detekt-kts.yml\"\nbuild-upon-default-config = false\n"), "{toml}");
    for glob in ["**/src/*/{kotlin,java}/**/generated/**", "**/src/*/{kotlin,java}/**/di/**", "**/src/test*/**", "**/src/androidTest*/**", "**/src/*Test/**", "benchmark/**"] {
        let active = toml.lines().any(|l| l.starts_with("exclude = [") && l.contains(&format!("\"{glob}\"")));
        assert!(active, "{glob} not actively excluded in\n{toml}");
    }
    assert!(toml.contains("\"ParcelCreator\""), "{toml}");
    let cfg = Config::load(root.clone(), &root.join("greenlight.toml")).unwrap();
    assert!(cfg.detekt_defaults);

    // Same for detekt 2.0.0-alpha.5: registered detektBuildScripts still gets build-upon-default-config = false.
    write(&root, "gradle/libs.versions.toml", "[versions]\ndetekt = \"2.0.0-alpha.5\"\n[plugins]\ndetekt = { id = \"dev.detekt\", version.ref = \"detekt\" }\n");
    let o = run(&["init", s(&root), "--force"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml2 = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(toml2.contains("[[detekt.sets]]\ninclude = [\"*/**/build.gradle.kts\"]\nconfig = \"detekt-kts.yml\"\nbuild-upon-default-config = false\n"), "{toml2}");

    // A CI that also runs the test sets' tasks: the test sets and com.android.test stay checked.
    write(&root, ".github/workflows/ci.yml", "jobs:\n  check:\n    steps:\n      - run: ./gradlew detektMain detektTest\n");
    let o = run(&["init", s(&root), "--force"]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(root.join("greenlight.toml")).unwrap();
    assert!(!toml.contains("**/src/test*/**") && !toml.contains("benchmark/**"), "{toml}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A module is a `com.android.test` one when it applies a convention plugin that applies that
/// plugin, by the id the plugin build registers the class under: in an included build outside the
/// root, among other plugins' registrations, the id written out or read from the catalog. A
/// convention plugin that only reacts to `com.android.test` makes no module one.
#[test]
fn modules_a_convention_plugin_makes_com_android_test_are_left_out_of_detekt() {
    let mono = temp_dir("conv-android-test");
    std::fs::create_dir_all(mono.join(".git")).unwrap();
    write(&mono, ".github/workflows/ci.yml", "jobs:\n  detekt:\n    steps:\n      - run: ./gradlew detektDebug detektMain\n");
    write(
        &mono,
        "gradle/libs.versions.toml",
        "[versions]\ndetekt = \"2.0.0-alpha.5\"\n\n[plugins]\ncompany-android-test = { id = \"company.android.test\" }\ncompany-android-benchmark = { id = \"company.android.benchmark\" }\n",
    );
    write(&mono, "detekt.yml", "style:\n  MagicNumber:\n    active: false\n");
    write(
        &mono,
        "gradle-utilities/build.gradle.kts",
        r#"plugins {
    `kotlin-dsl`
}
gradlePlugin {
    plugins {
        register("linter") {
            id = "company.linter"
            implementationClass = "LinterPlugin"
        }
        register("androidLibrary") {
            id = "company.android.library"
            implementationClass = "com.company.AndroidLibraryPlugin"
        }
        register("androidTest") {
            id = "company.android.test"
            implementationClass = "com.company.AndroidTestPlugin"
        }
        register("benchmark") {
            id = libs.plugins.company.android.benchmark.get().pluginId
            implementationClass = "BenchmarkPlugin"
        }
        register("anyKind") {
            id = "company.android.any"
            implementationClass = "AnyKindPlugin"
        }
    }
}
"#,
    );
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/LinterPlugin.kt",
        r#"import dev.detekt.gradle.extensions.DetektExtension
import org.gradle.api.Plugin
import org.gradle.api.Project

class LinterPlugin : Plugin<Project> {
    override fun apply(target: Project) = with(target) {
        pluginManager.apply("dev.detekt")
        extensions.configure(DetektExtension::class.java) {
            config.setFrom(rootDir.resolve("../detekt.yml"))
        }
        tasks.named("detekt") { enabled = false }
        // A reaction, not an application: the modules this plugin is applied to are not test modules.
        pluginManager.withPlugin("com.android.test") {
            logger.info("a test module")
        }
    }
}
"#,
    );
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/com/company/AndroidLibraryPlugin.kt",
        "package com.company\n\nclass AndroidLibraryPlugin : Plugin<Project> {\n    override fun apply(target: Project) = with(target) {\n        pluginManager.apply(\"com.android.library\")\n        pluginManager.apply(\"company.linter\")\n    }\n}\n",
    );
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/com/company/AndroidTestPlugin.kt",
        "package com.company\n\nclass AndroidTestPlugin : Plugin<Project> {\n    override fun apply(target: Project) = with(target) {\n        pluginManager.apply(\"com.android.test\")\n        pluginManager.apply(\"company.linter\")\n    }\n}\n",
    );
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/BenchmarkPlugin.kt",
        "import com.android.build.gradle.TestPlugin\n\nclass BenchmarkPlugin : Plugin<Project> {\n    override fun apply(target: Project) = with(target) {\n        apply<TestPlugin>()\n        pluginManager.apply(\"company.linter\")\n    }\n}\n",
    );
    // One plugin for every kind of module: its id does not say which modules are test modules.
    write(
        &mono,
        "gradle-utilities/src/main/kotlin/AnyKindPlugin.kt",
        "class AnyKindPlugin : Plugin<Project> {\n    override fun apply(target: Project) = with(target) {\n        when (kind) {\n            Kind.LIBRARY -> pluginManager.apply(\"com.android.library\")\n            Kind.TEST -> pluginManager.apply(\"com.android.test\")\n        }\n        pluginManager.apply(\"company.linter\")\n    }\n}\n",
    );
    let comp = mono.join("comp");
    write(
        &comp,
        "settings.gradle.kts",
        "rootProject.name = \"comp\"\npluginManagement {\n    includeBuild(\"../gradle-utilities\")\n}\ndependencyResolutionManagement {\n    versionCatalogs {\n        create(\"libs\") {\n            from(files(\"../gradle/libs.versions.toml\"))\n        }\n    }\n}\ninclude(\":app\", \":lib\", \":e2e\", \":macro\", \":bench\", \":any\")\n",
    );
    write(&comp, "build.gradle.kts", "plugins {\n    id(\"com.android.application\") apply false\n}\n");
    write(&comp, "app/build.gradle.kts", "plugins {\n    id(\"com.android.application\")\n    id(\"company.linter\")\n}\n");
    write(&comp, "lib/build.gradle.kts", "plugins {\n    id(\"company.android.library\")\n}\n");
    write(&comp, "e2e/build.gradle.kts", "plugins {\n    id(\"company.android.test\")\n}\n");
    write(&comp, "macro/build.gradle.kts", "plugins {\n    alias(libs.plugins.company.android.test)\n}\n");
    write(&comp, "bench/build.gradle.kts", "plugins {\n    id(\"company.android.benchmark\")\n}\n");
    write(&comp, "any/build.gradle.kts", "plugins {\n    id(\"company.android.any\")\n}\n");

    let o = run(&["init", s(&comp)]);
    assert_eq!(code(&o), 0, "{}", text(&o.stderr));
    let toml = std::fs::read_to_string(comp.join("greenlight.toml")).unwrap();
    let active = |glob: &str| toml.lines().any(|l| l.starts_with("exclude = [") && l.contains(&format!("\"{glob}\"")));
    for glob in ["e2e/**", "macro/**", "bench/**", "**/src/test*/**"] {
        assert!(active(glob), "{glob} not actively excluded in\n{toml}");
    }
    for glob in ["app/**", "lib/**", "any/**"] {
        assert!(!toml.contains(&format!("\"{glob}\"")), "{glob} must stay checked:\n{toml}");
    }
    let _ = std::fs::remove_dir_all(&mono);
}
