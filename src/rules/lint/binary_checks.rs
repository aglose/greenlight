//! lint's `CordovaVersionDetector`, plus audited status of `#19` bytecode/library checks
//! (`InvalidPackageDetector`, `SecureRandomGeneratorDetector`).
//!
//! Source: lint-checks
//! - `com/android/tools/lint/checks/CordovaVersionDetector.java` (`VulnerableCordovaVersion`)
//! - `com/android/tools/lint/checks/InvalidPackageDetector.java` (`InvalidPackage`, kept in `inventory::NOT_PORTED`)
//! - `com/android/tools/lint/checks/SecureRandomGeneratorDetector.java` (`TrulyRandom`, kept in `inventory::NOT_PORTED`)
//!
//! Issues:
//! - VulnerableCordovaVersion: Vulnerable Cordova Version (opt-in, `default_active: false`)
//!
//! `CordovaVersionDetector` inspects:
//! 1. `cordova.js*` files under the project's `assets` folders (`afterCheckRootProject`), looking
//!    for `var (PLATFORM_VERSION_BUILD_LABEL|CORDOVA_JS_BUILD_LABEL) = '(\d+\.\d+\.\d+)[^']*';.*`
//!    and reporting `You are using a vulnerable version of Cordova: <version>` at the file when
//!    the parsed `major.minor.patch` is below `6.1.2`.
//! 2. Compiled `.class` files (`org/apache/cordova/Device` and `org/apache/cordova/CordovaWebView`).
//!
//! In greenlight, direct children of `assets/` (or `src/<set>/assets/`) are discovered as
//! `FileKind::Blob`, so `assets/cordova.js*` and `src/main/assets/cordova.js*` are checked here.
//! Nested `assets/<subdir>/cordova.js*` paths (beyond depth 1 in `engine::blob_folder`) and
//! compiled `.class` files are not discovered by the engine and are conservatively omitted.
//!
//! Audited `#19` bytecode/library checks kept in `src/rules/inventory.rs` `NOT_PORTED`, measured with
//! a `gradle lint` run (lint's command line has no compiled classes and reports neither):
//! - `InvalidPackage` (`InvalidPackageDetector`): `Scope.JAVA_LIBRARY_SCOPE`, off by default. lint
//!   reports it at the library's `.jar`, never in a source file.
//! - `TrulyRandom` (`SecureRandomGeneratorDetector`): `Scope.CLASS_FILE_SCOPE`, on by default. lint
//!   reports it at the source line a compiled class's debug information gives.

use crate::engine::FileKind;
use crate::rules::prelude::*;
use std::collections::HashSet;

pub const IMPLEMENTED: bool = true;

pub static VULNERABLE_CORDOVA_VERSION: RuleMeta = RuleMeta {
    id: "VulnerableCordovaVersion",
    origin: Origin::Lint,
    set: "Security",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&VULNERABLE_CORDOVA_VERSION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const FIRST_NON_VULNERABLE: (u64, u64, u64) = (6, 1, 2);

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        if !out.is_enabled(&VULNERABLE_CORDOVA_VERSION) {
            return;
        }
        let mut candidates: Vec<u32> = Vec::new();
        for (i, sf) in p.files.iter().enumerate() {
            let idx = i as u32;
            if sf.kind != FileKind::Blob || p.in_test_sources(idx) {
                continue;
            }
            let name = sf.rel.rsplit('/').next().unwrap_or("");
            if !name.starts_with("cordova.js") {
                continue;
            }
            if crate::engine::blob_folder(&sf.rel, name) == Some((true, 1)) {
                candidates.push(idx);
            }
        }
        if candidates.is_empty() {
            return;
        }
        candidates.sort_by_key(|&idx| (p.module(idx), p.lint_rank(idx)));
        let versions = p.read_files(&candidates, |_, bytes| bytes.and_then(|b| extract_cordova_version(&String::from_utf8_lossy(b))));
        // `CordovaVersionDetector` stops on the first `cordova.js*` per asset folder (`TERMINATE`)
        // and stops checking asset folders once a module has found a version.
        let mut seen_folders: HashSet<&str> = HashSet::new();
        let mut done_modules: HashSet<u32> = HashSet::new();
        for (idx, parsed) in candidates.into_iter().zip(versions) {
            let module = p.module(idx);
            if done_modules.contains(&module) {
                continue;
            }
            let folder = p.path(idx).rsplit_once('/').map_or("", |(d, _)| d);
            if !seen_folders.insert(folder) {
                continue;
            }
            if let Some((ver, str_ver)) = parsed {
                done_modules.insert(module);
                if ver < FIRST_NON_VULNERABLE {
                    out.report_file(&VULNERABLE_CORDOVA_VERSION, idx, format!("You are using a vulnerable version of Cordova: {str_ver}"));
                }
            }
        }
    }
}

/// Match `CordovaVersionDetector$JsVersionLineProcessor`:
/// `var\s*(PLATFORM_VERSION_BUILD_LABEL|CORDOVA_JS_BUILD_LABEL)\s*=\s*'(\d+\.\d+\.\d+)[^']*';.*`
fn extract_cordova_version(text: &str) -> Option<((u64, u64, u64), String)> {
    for raw_line in text.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        for line in line.split('\r') {
            if !line.contains("PLATFORM_VERSION_BUILD_LABEL") && !line.contains("CORDOVA_JS_BUILD_LABEL") {
                continue;
            }
            if let Some(parsed) = parse_js_version_line(line) {
                return Some(parsed);
            }
        }
    }
    None
}

fn parse_js_version_line(line: &str) -> Option<((u64, u64, u64), String)> {
    let rest = line.strip_prefix("var")?;
    let rest = skip_ascii_ws(rest);
    let rest = rest.strip_prefix("PLATFORM_VERSION_BUILD_LABEL").or_else(|| rest.strip_prefix("CORDOVA_JS_BUILD_LABEL"))?;
    let rest = skip_ascii_ws(rest).strip_prefix('=')?;
    let rest = skip_ascii_ws(rest).strip_prefix('\'')?;
    let mut parts = [0u64; 3];
    let mut pos = 0usize;
    let bytes = rest.as_bytes();
    for (idx, slot) in parts.iter_mut().enumerate() {
        let start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == start {
            return None;
        }
        *slot = rest[start..pos].parse().ok()?;
        if idx < 2 {
            if bytes.get(pos) != Some(&b'.') {
                return None;
            }
            pos += 1;
        }
    }
    let ver_str = rest[..pos].to_string();
    let tail = &rest[pos..];
    let quote = tail.find('\'')?;
    if !tail[quote + 1..].starts_with(';') {
        return None;
    }
    Some(((parts[0], parts[1], parts[2]), ver_str))
}

fn skip_ascii_ws(s: &str) -> &str {
    // Java `\s` is `[ \t\n\x0B\f\r]`.
    s.trim_start_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cordova_js_version_lines() {
        assert_eq!(extract_cordova_version("var PLATFORM_VERSION_BUILD_LABEL = '3.6.4';"), Some(((3, 6, 4), "3.6.4".into())));
        assert_eq!(extract_cordova_version("var CORDOVA_JS_BUILD_LABEL='5.1.0-dev'; // ok"), Some(((5, 1, 0), "5.1.0".into())));
        assert_eq!(extract_cordova_version("var PLATFORM_VERSION_BUILD_LABEL = '6.1.2';"), Some(((6, 1, 2), "6.1.2".into())));
        assert_eq!(extract_cordova_version("var PLATFORM_VERSION_BUILD_LABEL = '6.1';"), None);
        assert_eq!(extract_cordova_version("  var PLATFORM_VERSION_BUILD_LABEL = '3.6.4';"), None);
        assert_eq!(extract_cordova_version("var PLATFORM_VERSION_BUILD_LABEL = '3.6.4'"), None);
    }
}
