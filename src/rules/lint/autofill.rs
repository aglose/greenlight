//! lint's `AutofillDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/AutofillDetector.java`.
//! Issues:
//! - Autofill: Use Autofill (xml-local)
//!
//! The check applies when the module's `targetSdkVersion` is at least 26 (falling back to
//! `minSdkVersion` when no target is declared, matching `Project.getTargetSdkVersion`).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static AUTOFILL: RuleMeta = RuleMeta {
    id: "Autofill",
    origin: Origin::Lint,
    set: "Usability",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&AUTOFILL];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

pub struct Check {
    target_sdk: u32,
}

impl Default for Check {
    fn default() -> Check {
        Check { target_sdk: 1 }
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.target_sdk = cfg.target_sdk().unwrap_or(1);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        if self.target_sdk >= 26 {
            &[XmlKind::Layout]
        } else {
            &[]
        }
    }

    fn elements(&self) -> &'static [&'static str] {
        &["EditText"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        use super::hardcoded_values::attr_text;
        if f.android(e, b"autofillHints").is_some() {
            return;
        }
        let importance = |el: u32| f.android_str(el, b"importantForAutofill").map(attr_text).filter(|v| !v.is_empty());
        let mut decided = false;
        if let Some(v) = importance(e) {
            match &v[..] {
                // Explicitly not important for autofill.
                b"no" | b"noExcludeDescendants" => return,
                // Explicitly important: this overrides whatever an ancestor says about its
                // descendants.
                b"yes" | b"yesExcludeDescendants" => decided = true,
                _ => {}
            }
        }
        if !decided {
            // The first ancestor that says anything about autofill decides for its descendants.
            let mut p = f.parent(e);
            while let Some(el) = p {
                if let Some(v) = importance(el) {
                    if matches!(&v[..], b"noExcludeDescendants" | b"yesExcludeDescendants") {
                        return;
                    }
                    break;
                }
                p = f.parent(el);
            }
        }
        out.report(&AUTOFILL, e, f.elem(e).name_start, "Missing `autofillHints` attribute");
    }
}
