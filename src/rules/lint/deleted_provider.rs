//! lint's `DeletedProviderDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/DeletedProviderDetector.kt`.
//! Issues:
//! - DeletedProvider: Using Deleted Provider (kotlin-syntactic)
//!
//! lint visits calls of `getInstance` that resolve to a member of `javax.crypto.Cipher` or
//! `java.security.SecureRandom` (static factories), and with exactly two arguments reports the
//! second, as written (parentheses included), when its `ConstantEvaluator` value is `"Crypto"`.
//!
//! Ported for Kotlin (greenlight does not parse Java). The receiver names the class by the file's
//! imports (an alias included) or by its qualified name; Kotlin cannot reach a Java static
//! through an instance, so that is every way to call it except a statically imported bare
//! `getInstance(…)`, which a member of an enclosing class could shadow: not reported (gap).
//! Constants: string literals (escapes and nested `${"…"}` included), parentheses and `+`
//! between strings. lint's evaluator also follows constants and local variables: not reported
//! here (gap, never a wrong finding).

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_args, const_string, names_class, receiver};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static DELETED_PROVIDER: RuleMeta = RuleMeta {
    id: "DeletedProvider",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&DELETED_PROVIDER];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"getInstance")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(recv) = receiver(f, n) else { return };
        let args = call_args(f, n);
        if args.len() != 2 {
            return;
        }
        let provider = args[1];
        if const_string(f, provider).as_deref() != Some("Crypto") {
            return;
        }
        if !(names_class(f, recv, "javax.crypto.Cipher") || names_class(f, recv, "java.security.SecureRandom")) {
            return;
        }
        for _ in 0..uast_visits(f, n) {
            out.report(
                &DELETED_PROVIDER,
                provider,
                f.span(provider).0,
                "The Crypto provider has been deleted in Android P (and was deprecated in Android N), so the code will crash",
            );
        }
    }
}
