//! `SimilarGradleDependency` on the version catalogs: reported only where lint reads them, in the
//! run of the project `isDesignatedGradleRootHolder` picks when that is an Android module (lint's
//! parity is `tests/fixtures/lint/gradle/similar_deps*`).

use greenlight::config::Config;
use greenlight::engine::Engine;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenlight-similar-deps-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

const CATALOG: &str = "[libraries]\na = \"g:n:1\"\nb = { module = \"g:n\", version = \"2\" }\n";

/// The findings (file, line, column) of a project whose `app` module applies `app_plugin`, with
/// the root's script applying the Android plugin `apply false` (not an Android module itself).
fn findings(tag: &str, app_plugin: &str) -> Vec<(String, u32, u32)> {
    findings_with(tag, app_plugin, "include(\":app\")\n")
}

fn findings_with(tag: &str, app_plugin: &str, settings: &str) -> Vec<(String, u32, u32)> {
    let dir = temp_dir(tag);
    write(&dir, "settings.gradle.kts", settings);
    write(&dir, "core/build.gradle.kts", "plugins { `java-library` }\n");
    write(&dir, "build.gradle.kts", "plugins {\n    kotlin(\"jvm\") version \"2.0.0\" apply false\n}\n");
    write(&dir, "app/build.gradle.kts", &format!("plugins {{ id(\"{app_plugin}\") }}\n"));
    write(&dir, "gradle/libs.versions.toml", CATALOG);
    // Not a catalog lint reads: below `gradle/`, and an included build's.
    write(&dir, "gradle/more/x.versions.toml", CATALOG);
    write(&dir, "build-logic/gradle/libs.versions.toml", CATALOG);
    let mut cfg = Config::new(dir.clone());
    cfg.detekt_enabled = false;
    cfg.only = vec!["SimilarGradleDependency".into()];
    let run = Engine::new(cfg).run();
    let mut got: Vec<(String, u32, u32)> = run.findings.iter().map(|f| (run.files[f.file as usize].rel.clone(), f.line, f.col)).collect();
    got.sort();
    std::fs::remove_dir_all(&dir).unwrap();
    got
}

#[test]
fn the_catalog_is_checked_in_a_build_with_an_android_module() {
    let catalog = "gradle/libs.versions.toml".to_string();
    assert_eq!(findings("android", "com.android.application"), [(catalog.clone(), 2, 5), (catalog, 3, 6)]);
}

#[test]
fn a_build_without_an_android_module_is_not_lints() {
    assert_eq!(findings("jvm", "org.jetbrains.kotlin.jvm"), []);
}

#[test]
fn the_first_included_project_reads_the_catalog() {
    // `:core` (a JVM module) is lint's root holder: no Android run reads the catalog.
    assert_eq!(findings_with("first-jvm", "com.android.application", "include(\":core\", \":app\")\n"), []);
    let catalog = "gradle/libs.versions.toml".to_string();
    assert_eq!(findings_with("first-app", "com.android.application", "include(\":app\", \":core\")\n"), [(catalog.clone(), 2, 5), (catalog, 3, 6)]);
}
