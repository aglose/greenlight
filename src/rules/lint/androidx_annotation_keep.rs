//! `androidx.annotation.keep:keep-android`: the checks that ship inside the library's AAR (its
//! `lint.jar`).
//!
//! Source: androidx `annotation/keep/lint` (`KeepRuleDetector`), checked against keep-android
//! 1.0.0-alpha01's `lint.jar`.
//! Issues:
//! - ReflectionWithoutKeepAnnotations: Missing Reflection Annotation (kotlin-semantic)
//!
//! A later version of lint's own detector, which `keep_rule` has both of. The library's other issue,
//! MissingKeepAnnotationPlugin, is of build scripts: `androidx_keep_plugin`.

use super::keep_rule::{self, Version};
use super::types::Typed;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static REFLECTION_WITHOUT_KEEP_ANNOTATIONS: RuleMeta = RuleMeta {
    id: "ReflectionWithoutKeepAnnotations",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&REFLECTION_WITHOUT_KEEP_ANNOTATIONS];

/// Issues of this library that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        keep_rule::check_file(cx, Version::Library, &REFLECTION_WITHOUT_KEEP_ANNOTATIONS, out);
    }
}
