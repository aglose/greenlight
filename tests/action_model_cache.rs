//! Run the composite action's actual key step against a local project, without GitHub or Gradle.
#![cfg(unix)]

use std::fs;
use std::process::Command;

#[test]
fn model_cache_separates_export_options_without_running_gradle() {
    let action = include_str!("../action.yml");
    let step = action
        .split_once("id: model-key\n")
        .unwrap()
        .1
        .split_once("    - name:")
        .unwrap()
        .0;
    let script = step.split_once("run: |\n").unwrap().1;
    let dir = std::env::temp_dir().join(format!("greenlight-action-key-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("build.gradle"), "plugins { id 'java' }\n").unwrap();
    let output = dir.join("output");
    let key = |args: &str| {
        fs::write(&output, "").unwrap();
        let status = Command::new("bash")
            .current_dir(&dir)
            .args(["-c", script])
            .env("GREENLIGHT", env!("CARGO_BIN_EXE_greenlight"))
            .env("GREENLIGHT_MODEL_ARGS", args)
            .env("GITHUB_OUTPUT", &output)
            .status()
            .unwrap();
        assert!(status.success());
        fs::read_to_string(&output).unwrap()
    };

    let debug = key("--variant debug");
    assert!(debug.starts_with("key="));
    fs::write(dir.join("Example.kt"), "class Example\n").unwrap();
    assert_eq!(debug, key("--variant debug"));
    assert_ne!(debug, key("--variant release"));
    assert_ne!(debug, key("--variant debug --no-tests"));
    assert_ne!(key(""), key("--no-tests"));
    let gradle = key("--variant debug -- -Pmode=private");
    assert!(gradle.starts_with("key=") && !gradle.contains("private"));
    assert_ne!(gradle, key("--variant debug -- -Pmode=public"));
    assert!(key("--variant $FLAVOR").is_empty());
    assert!(key("--variant $(touch executed)").is_empty());
    assert!(!dir.join("executed").exists());
    fs::write(dir.join("build.gradle"), "plugins { id 'java-library' }\n").unwrap();
    assert_ne!(debug, key("--variant debug"));
    fs::remove_dir_all(dir).unwrap();
}
