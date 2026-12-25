//! lint's `PendingIntentMutableFlagDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PendingIntentMutableFlagDetector.kt`.
//! Issues:
//! - UnspecifiedImmutableFlag: Missing PendingIntent mutability flag (kotlin-syntactic)
//!
//! lint takes calls of `getActivity`, `getActivities`, `getBroadcast` and `getService` that
//! resolve to `android.app.PendingIntent`'s, evaluates the flags argument (the fourth) to an `Int`
//! constant, and reports it, at the argument, when it has none of `FLAG_IMMUTABLE`,
//! `FLAG_MUTABLE`, `FLAG_UPDATE_CURRENT`.
//!
//! These are static methods, so the call says which class it is on: `PendingIntent.getActivity`
//! (`PendingIntent` imported), `android.app.PendingIntent.getActivity`, or an imported method
//! (`import android.app.PendingIntent.getBroadcast`).
//!
//! greenlight evaluates the flags exactly for: `Int` literals (decimal, hex, binary; a `Long` is not
//! an `Int` and is not reported, as for lint), unary minus, parentheses, `or`, `and`, `xor`,
//! `shl`, `shr`, `ushr`, `+`, `-`, `*`, `.inv()`, `PendingIntent`'s `FLAG_` constants (qualified
//! or imported), and names resolved in this file to a `val` (see `power_manager::resolve_value`).
//! Anything else (other classes' constants such as `Intent.FLAG_…`, `0L.toInt()`, members of
//! other files) is not evaluated, so not reported: a known gap.
//!
//! lint drops the finding when the module's `targetSdkVersion` is below 23 and lowers it to a
//! warning below 31 (`filterIncident`). greenlight uses `cfg.target_sdk()` (which falls back to
//! `minSdkVersion` when no target is declared) and sets per-finding `Severity::Warning` when
//! `targetSdkVersion < 31`.
//!
//! Java sources are not parsed by greenlight; this port is for Kotlin.

use crate::rules::lint::power_manager::resolve_value;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static UNSPECIFIED_IMMUTABLE_FLAG: RuleMeta = RuleMeta {
    id: "UnspecifiedImmutableFlag",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&UNSPECIFIED_IMMUTABLE_FLAG];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const PENDING_INTENT: &str = "android.app.PendingIntent";

/// `PendingIntent`'s int constants (android.jar, API 35).
const FLAGS: &[(&[u8], i32)] = &[
    (b"FLAG_ALLOW_UNSAFE_IMPLICIT_INTENT", 16777216),
    (b"FLAG_CANCEL_CURRENT", 268435456),
    (b"FLAG_IMMUTABLE", 67108864),
    (b"FLAG_MUTABLE", 33554432),
    (b"FLAG_NO_CREATE", 536870912),
    (b"FLAG_ONE_SHOT", 1073741824),
    (b"FLAG_UPDATE_CURRENT", 134217728),
];

/// FLAG_IMMUTABLE | FLAG_MUTABLE | FLAG_UPDATE_CURRENT.
const FLAG_MASK: i32 = (1 << 26) | (1 << 25) | (1 << 27);

pub struct Check {
    /// What greenlight takes for the target SDK level: the minimum it is told.
    target_sdk: u32,
}

impl Default for Check {
    fn default() -> Check {
        let mut c = Check { target_sdk: 1 };
        c.configure(&RuleConfig::empty());
        c
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.target_sdk = cfg.target_sdk().unwrap_or(1);
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let Some(name) = callee_name(f, n) else { return };
        if !matches!(name, b"getActivity" | b"getActivities" | b"getBroadcast" | b"getService") {
            return;
        }
        if self.target_sdk < 23 {
            return;
        }
        let Some(flags) = value_args(f, n).nth(3).and_then(|a| arg_expression(f, a)) else { return };
        if !on_pending_intent(f, n, name) {
            return;
        }
        let Some(v) = eval(f, flags, 0) else { return };
        if v & FLAG_MASK == 0 {
            let sev = (self.target_sdk < 31).then_some(Severity::Warning);
            out.report_with(&UNSPECIFIED_IMMUTABLE_FLAG, n, f.span(flags).0, sev, "Missing `PendingIntent` mutability flag");
        }
    }
}

fn on_pending_intent(f: &KtFile, call: u32, name: &[u8]) -> bool {
    match f.tree.parent_of(call) {
        Some(p) if f.tree.k(p) == K::DotQualified && qualified_parts(f, p).map(|(_, s)| s) == Some(call) => {
            let Some((r, _)) = qualified_parts(f, p) else { return false };
            is_class(f, r)
        }
        Some(p) if f.tree.k(p) == K::SafeQualified && qualified_parts(f, p).map(|(_, s)| s) == Some(call) => false,
        _ => imported(f, name).is_some_and(|path| path.strip_prefix(PENDING_INTENT.as_bytes()).is_some_and(|rest| rest.len() == name.len() + 1 && rest[0] == b'.')),
    }
}

/// `PendingIntent` (imported) or `android.app.PendingIntent`.
fn is_class(f: &KtFile, r: u32) -> bool {
    match f.tree.k(r) {
        K::NameRef => f.text(r) == b"PendingIntent" && refers_to(f, b"PendingIntent", PENDING_INTENT),
        K::DotQualified => f.text(r) == PENDING_INTENT.as_bytes(),
        _ => false,
    }
}

/// The `Int` constant an expression evaluates to, for the subset greenlight evaluates exactly.
fn eval(f: &KtFile, e: u32, depth: u32) -> Option<i32> {
    if depth > 16 {
        return None;
    }
    match f.tree.k(e) {
        K::IntConst => int_literal(f.text(e)),
        K::Parenthesized => eval(f, f.tree.last_child(e)?, depth + 1),
        K::Prefix if f.op_kind(e) == T::Minus => Some(eval(f, f.tree.last_child(e)?, depth + 1)?.wrapping_neg()),
        K::Binary => {
            let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
            let (l, r) = (kids.next()?, kids.next()?);
            let op = f.op_text(e);
            let (a, b) = (eval(f, l, depth + 1)?, eval(f, r, depth + 1)?);
            Some(match op {
                b"or" => a | b,
                b"and" => a & b,
                b"xor" => a ^ b,
                b"shl" => a.wrapping_shl(b as u32),
                b"shr" => a.wrapping_shr(b as u32),
                b"ushr" => ((a as u32).wrapping_shr(b as u32)) as i32,
                b"+" => a.wrapping_add(b),
                b"-" => a.wrapping_sub(b),
                b"*" => a.wrapping_mul(b),
                _ => return None,
            })
        }
        K::DotQualified => {
            let (r, s) = qualified_parts(f, e)?;
            match f.tree.k(s) {
                // PendingIntent.FLAG_…
                K::NameRef if is_class(f, r) => flag(f.text(s)),
                // x.inv()
                K::Call if callee_name(f, s) == Some(b"inv") && value_args(f, s).next().is_none() => Some(!eval(f, r, depth + 1)?),
                _ => None,
            }
        }
        K::NameRef => {
            let name = f.text(e);
            if let Some(path) = imported(f, name) {
                let rest = path.strip_prefix(PENDING_INTENT.as_bytes())?.strip_prefix(b".")?;
                return if rest == name { flag(name) } else { None };
            }
            eval(f, resolve_value(f, e, name)?, depth + 1)
        }
        _ => None,
    }
}

fn flag(name: &[u8]) -> Option<i32> {
    FLAGS.iter().find(|(n, _)| *n == name).map(|&(_, v)| v)
}

/// A Kotlin `Int` literal's value; `None` for a `Long` (suffix `L`) or one out of range.
fn int_literal(t: &[u8]) -> Option<i32> {
    if t.last().is_some_and(|&c| c == b'L' || c == b'l' || c == b'u' || c == b'U') {
        return None;
    }
    let digits: Vec<u8> = t.iter().copied().filter(|&c| c != b'_').collect();
    let s = std::str::from_utf8(&digits).ok()?;
    let v = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()?
    } else if let Some(b) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()?
    } else {
        s.parse::<i64>().ok()?
    };
    // A hex or binary literal up to 0xFFFFFFFF is still an Int in Kotlin only up to i32::MAX.
    i32::try_from(v).ok()
}
