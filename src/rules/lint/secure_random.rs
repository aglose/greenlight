//! lint's `SecureRandomDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/SecureRandomDetector.kt`.
//! Issues:
//! - SecureRandom: Using a fixed seed with SecureRandom (kotlin-syntactic)
//!
//! lint visits calls of `setSeed` that resolve to a member of `java.security.SecureRandom` (or of
//! a subclass of `java.util.Random` whose receiver its `TypeEvaluator` finds to be a
//! `SecureRandom`), and reports the call, receiver included, when the first argument is a
//! constant (`ConstantEvaluator`), or else when it is a call of a method named
//! `currentTimeMillis` or `nanoTime`.
//!
//! Ported for Kotlin (greenlight does not parse Java). The receiver must be one whose type the source
//! spells out as `SecureRandom` (by import, or the qualified name):
//! - a constructor call `SecureRandom(…)`, or the static factories `SecureRandom.getInstance(…)`
//!   / `getInstanceStrong()`;
//! - a cast `(x as SecureRandom)`, or a name whose parameter, property or local variable declares
//!   that type, or declares no type and is initialized with one of the calls above.
//!
//! Constants greenlight evaluates: number literals, `+`/`-` before them, parentheses, `+ - *`
//! between them, and `byteArrayOf(…)` of those.
//!
//! Not decided (lint reports, greenlight does not): receivers whose type only resolution knows (a
//! declared `Random` holding a `SecureRandom`, a call's return type, an implicit `this` in a
//! subclass or a scope function such as `with(r) { setSeed(1) }`), and seeds held in constants
//! or local variables.

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_start, names_class, receiver, receiver_has_type, resolve};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static SECURE_RANDOM: RuleMeta = RuleMeta {
    id: "SecureRandom",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&SECURE_RANDOM];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const SECURE_RANDOM_CLASS: &str = "java.security.SecureRandom";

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
        Some(b"setSeed")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(recv) = receiver(f, n) else { return };
        let Some(arg) = value_args(f, n).next().and_then(|a| arg_expression(f, a)) else { return };
        if !is_secure_random(f, recv) {
            return;
        }
        // `skipParenthesizedExprDown`.
        let seed = skip_parens(f, arg);
        let msg = if is_constant_number(f, seed) {
            "Do not call `setSeed()` on a `SecureRandom` with a fixed seed: it is not secure. Use `getSeed()`."
        } else if matches!(called_name(f, seed), Some(b"currentTimeMillis" | b"nanoTime")) {
            "It is dangerous to seed `SecureRandom` with the current time because that value is more predictable to an attacker than the default seed"
        } else {
            return;
        };
        for _ in 0..uast_visits(f, n) {
            out.report(&SECURE_RANDOM, n, call_start(f, n), msg);
        }
    }
}

/// Whether the receiver of `setSeed` is a `SecureRandom` by what the source writes.
fn is_secure_random(f: &KtFile, recv: u32) -> bool {
    if receiver_has_type(f, recv, SECURE_RANDOM_CLASS) {
        return true;
    }
    let r = skip_parens(f, recv);
    if f.tree.k(r) == K::NameRef {
        // A variable with no declared type takes its initializer's.
        return resolve(f, r).is_some_and(|d| {
            f.tree.k(d) == K::Property && crate::rules::psi::declared_type(f, d).is_none() && initializer(f, d).is_some_and(|i| creates_secure_random(f, skip_parens(f, i)))
        });
    }
    creates_secure_random(f, r)
}

/// `SecureRandom(…)`, `java.security.SecureRandom(…)`, `SecureRandom.getInstance(…)`,
/// `SecureRandom.getInstanceStrong()`.
fn creates_secure_random(f: &KtFile, e: u32) -> bool {
    match f.tree.k(e) {
        K::Call => callee_name(f, e).is_some_and(|c| refers_to(f, c, SECURE_RANDOM_CLASS)),
        K::DotQualified => {
            let Some((r, s)) = qualified_parts(f, e) else { return false };
            if f.tree.k(s) != K::Call {
                return false;
            }
            match callee_name(f, s) {
                Some(b"SecureRandom") => f.text(r) == b"java.security",
                Some(b"getInstance" | b"getInstanceStrong") => names_class(f, r, SECURE_RANDOM_CLASS),
                _ => false,
            }
        }
        _ => false,
    }
}

/// The name of the method a call expression (`f()`, `a.b.f()`) calls.
fn called_name<'a>(f: &KtFile<'a>, e: u32) -> Option<&'a [u8]> {
    match f.tree.k(e) {
        K::Call => callee_name(f, e),
        K::DotQualified => {
            let (_, s) = qualified_parts(f, e)?;
            if f.tree.k(s) == K::Call {
                callee_name(f, s)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// UAST's `skipParenthesizedExprDown`: parentheses only.
pub(super) fn skip_parens(f: &KtFile, mut n: u32) -> u32 {
    while f.tree.k(n) == K::Parenthesized {
        match f.tree.last_child(n) {
            Some(c) => n = c,
            None => break,
        }
    }
    n
}

/// Whether lint's `ConstantEvaluator` gives a value for a number expression, as far as greenlight
/// decides it: number literals, a sign before one, parentheses, `+ - *` between them, and
/// `byteArrayOf(…)` of such (an array of known elements; lint matches the function by name).
fn is_constant_number(f: &KtFile, e: u32) -> bool {
    match f.tree.k(e) {
        K::IntConst => true,
        K::Parenthesized => f.tree.last_child(e).is_some_and(|c| is_constant_number(f, c)),
        K::Prefix => matches!(f.op_kind(e), T::Minus | T::Plus) && f.tree.last_child(e).is_some_and(|c| is_constant_number(f, c)),
        K::Binary => {
            matches!(f.op_kind(e), T::Plus | T::Minus | T::Mul)
                && f.tree.first_child(e).is_some_and(|c| is_constant_number(f, c))
                && f.tree.last_child(e).is_some_and(|c| is_constant_number(f, c))
        }
        K::Call => {
            callee_name(f, e) == Some(b"byteArrayOf")
                && f.tree.child(e, K::LambdaArgument).is_none()
                && value_args(f, e).all(|a| f.own_token(a, T::Mul).is_none() && arg_expression(f, a).is_some_and(|x| is_constant_number(f, x)))
        }
        _ => false,
    }
}
