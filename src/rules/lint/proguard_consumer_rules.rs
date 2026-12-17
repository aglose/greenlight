//! lint's `ProguardConsumerRulesDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ProguardConsumerRulesDetector.kt`.
//! Issues:
//! - GlobalOptionInConsumerRules: Library has global options in consumer rules (gradle)
//!
//! Not ported. The findings are about the consumer keep rules (`proguard.txt`) inside the
//! resolved AAR dependencies of the project (`LintModelAndroidLibrary.proguardRules`), files that are
//! not in the project's sources.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static ISSUES: &[&RuleMeta] = &[];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[
    (
        "GlobalOptionInConsumerRules",
        "reads the consumer keep rules (proguard.txt) inside the resolved external AAR dependencies, and under `./gradlew lint` reports most of them at that file in the Gradle transform cache (no line) or at a version catalog entry",
    ),
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }
}
