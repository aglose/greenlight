//! lint's `InstantAppDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/InstantAppDetector.kt`.
//! Issues:
//! - InstantAppCall: Instant App call (kotlin-semantic)
//!
//! Reports every call of `com.google.android.gms.instantapps.InstantApps.showInstallPrompt`, under
//! its own name or an import's alias, unless the method itself is `@java.lang.Deprecated`, which
//! `play-services-instantapps` has been from 18.2.0 on: the versions before it are reported.

use super::intent_null_action::{is_visited, qualified_ctor_root};
use super::types::Typed;
use crate::rules::android::imports;
use crate::rules::prelude::*;
use crate::sem::name_b;

pub const IMPLEMENTED: bool = true;

pub static INSTANT_APP_CALL: RuleMeta = RuleMeta {
    id: "InstantAppCall",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INSTANT_APP_CALL];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const INSTANT_APPS: &str = "com.google.android.gms.instantapps.InstantApps";
const METHOD: &[u8] = b"showInstallPrompt";

const MSG: &str = "Instant Apps support will be removed by Google Play in December 2025";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(name) = callee_name(f, call).map(name_b) else { return };
        if name != METHOD && !imports(f).any(|i| i.alias == Some(name) && i.last() == METHOD) {
            return;
        }
        if f.tree.parent_of(call).is_some_and(|p| f.tree.k(p) == K::SafeQualified) {
            // `InstantApps?.showInstallPrompt(…)` does not compile, and lint resolves no call in it.
            return;
        }
        let reported = cx.for_all_callees(call, |cx, callee| {
            if &*callee.sig.owner != INSTANT_APPS {
                return Some(false);
            }
            Some(!cx.own_method_anns(&callee.sig)?.iter().any(|a| &*a.fq == "java.lang.Deprecated"))
        });
        if reported == Some(true) && is_visited(f, call) {
            out.report(&INSTANT_APP_CALL, call, f.span(qualified_ctor_root(f, call)).0, MSG);
        }
    }
}
