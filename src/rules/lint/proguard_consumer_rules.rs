//! lint's `ProguardConsumerRulesDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ProguardConsumerRulesDetector.kt`; the
//! options are sdk-common's `com/android/ide/common/r8/ConsumerRuleGlobalGuardian.kt`.
//! Issues:
//! - GlobalOptionInConsumerRules: Library has global options in consumer rules (gradle, version catalog)
//!
//! The rules are the `proguard.txt` of the AARs the build model names (AGP itself fails the build
//! for a global option in a module's own consumer rules); where lint reports each is
//! `dependency_detector`'s. A library no file of the project names is reported at that
//! `proguard.txt` in the Gradle cache, by lint only.

use super::dependency_detector::{self as deps, Contents};
use crate::rules::prelude::*;
use std::path::Path;

pub const IMPLEMENTED: bool = true;

pub static GLOBAL_OPTION: RuleMeta = RuleMeta {
    id: "GlobalOptionInConsumerRules",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&GLOBAL_OPTION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::File]
    }

    fn gradle_node(&self, f: &KtFile, _: u32, out: &mut Sink) {
        deps::note_declarations(f, out);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        deps::report(p, out, &GLOBAL_OPTION, known_safe, inspect);
    }
}

/// `isDependencyKnownSafe`.
fn known_safe(group: &str, name: &str, _version: &str) -> Option<bool> {
    let flagged = group == "com.google.android.fhir" && matches!(name, "engine" | "data-capture");
    Some(!flagged && deps::is_googles(group))
}

/// `isBannedOption`.
const BANNED: &[&str] = &[
    "addconfigurationdebugging",
    "allowaccessmodification",
    "applymapping",
    "basedirectory",
    "classobfuscationdictionary",
    "dontobfuscate",
    "dontoptimize",
    "dontrepackage",
    "dontshrink",
    "ignorewarnings",
    "include",
    "injars",
    "libraryjars",
    "obfuscationdictionary",
    "outjars",
    "overloadaggressively",
    "packageobfuscationdictionary",
    "printblastradius",
    "printconfiguration",
    "printmapping",
    "printseeds",
    "printusage",
    "processkotlinnullchecks",
    "renamesourcefileattribute",
];

/// `isBannedOptionWithoutPackageArg`.
const BANNED_WITHOUT_ARGUMENT: &[&str] = &["repackageclasses", "flattenpackagehierarchy"];

/// `getIncidentsFromAndroidLibrary`. lint makes a finding of every global option, but keeps one per
/// library: the last.
fn inspect(folder: &Path, coordinates: &str) -> Contents {
    let rules = folder.join("proguard.txt");
    if !rules.exists() {
        return Contents::Clean;
    }
    let Ok(text) = std::fs::read(&rules) else { return Contents::Unknown };
    // `File.forEachLine`: lines end at `\n`, `\r\n` or `\r`.
    let Some((option, bare)) = text.split(|&b| matches!(b, b'\n' | b'\r')).filter_map(global_option).last() else { return Contents::Clean };
    let library = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let without = if bare { " without an argument" } else { "" };
    Contents::Problem(format!(
        "The consumer keep rules at `{library}/proguard.txt` (from `{coordinates}`) contains a global option which should not be specified in library consumer rules{without}: -{option}"
    ))
}

/// `checkForBannedLine`: the global option a line gives, and whether it is one for want of an
/// argument. The line must match `\s*-([a-zA-Z0-9]+)(?:\s+([^#]*?))?\s*(?:#.*)?`.
fn global_option(line: &[u8]) -> Option<(&'static str, bool)> {
    // Java's `\s`.
    let space = |b: &u8| matches!(b, b' ' | b'\t' | 0x0b | 0x0c);
    let line = &line[line.iter().position(|b| !space(b))?..];
    let line = line.strip_prefix(b"-")?;
    let (name, rest) = line.split_at(line.iter().position(|b| !b.is_ascii_alphanumeric()).unwrap_or(line.len()));
    // After the name: white space and an argument, a comment, or nothing.
    if !rest.first().is_none_or(|b| space(b) || *b == b'#') {
        return None;
    }
    // `.` in the comment stops at the line ends Java knows besides the two that split the lines.
    let comment = rest.iter().position(|&b| b == b'#').unwrap_or(rest.len());
    let line_end = |w: &[u8]| w.starts_with(b"\xc2\x85") || w.starts_with(b"\xe2\x80\xa8") || w.starts_with(b"\xe2\x80\xa9");
    if (comment..rest.len()).any(|i| line_end(&rest[i..])) {
        return None;
    }
    let find = |list: &[&'static str]| list.iter().copied().find(|o| o.as_bytes() == name);
    if let Some(option) = find(BANNED) {
        return Some((option, false));
    }
    find(BANNED_WITHOUT_ARGUMENT).filter(|_| rest[..comment].iter().all(|b| space(b))).map(|option| (option, true))
}

#[cfg(test)]
mod tests {
    use super::global_option;

    #[test]
    fn global_options_of_a_line() {
        for (line, want) in [
            ("-dontshrink", Some(("dontshrink", false))),
            ("\t-dontshrink#x", Some(("dontshrink", false))),
            ("-include a#b", Some(("include", false))),
            ("-repackageclasses # all", Some(("repackageclasses", true))),
            ("-repackageclasses ''", None),
            ("-dontshrinking", None),
            ("-dont-shrink", None),
            ("- dontshrink", None),
            ("# -dontshrink", None),
            ("-dontwarn a -dontshrink", None),
            ("", None),
        ] {
            assert_eq!(global_option(line.as_bytes()), want, "{line:?}");
        }
    }
}
