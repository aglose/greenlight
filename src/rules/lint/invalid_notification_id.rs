//! lint's `InvalidNotificationIdDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/InvalidNotificationIdDetector.kt`.
//! Issues:
//! - NotificationId0: Notification Id is 0 (kotlin-syntactic)
//!
//! lint visits every call of a method named `startForeground` that resolves to a member of
//! `android.app.Service` (`startForeground(int, Notification)` and `(int, Notification, int)`, both
//! final), evaluates its first argument with `ConstantEvaluator`, and reports an `Int` 0 at that
//! argument. Kotlin only (greenlight does not parse Java).
//!
//! Which method a call resolves to is a question about types; greenlight answers it only where the
//! source spells the receiver out:
//! - the call is unqualified, or on `this` / `super` (no label);
//! - going outwards from it, through blocks, expressions, properties and functions without an
//!   extension receiver, the first declaration that brings an implicit receiver is a class or an
//!   object (not an object literal) whose supertype list names `Service` (imported from
//!   `android.app`, or written `android.app.Service`), or an extension function on `Service`;
//! - the file declares no function named `startForeground` (which could be the one called).
//!
//! Anything else (a lambda or an object literal in between, whose receivers could have their own
//! `startForeground`; an inner class; a `Service` subclass from elsewhere as the supertype; an
//! explicit receiver other than `this`/`super`) is left out: those calls are not reported, though
//! lint may. The argument is evaluated where it is an `Int` literal expression: integer literals
//! that fit an `Int` (no `L`), parentheses, unary `+`/`-` and `+ - * / %`, in Java's 32-bit
//! arithmetic (lint's `ConstantEvaluator` also follows constants, local values, calls such as
//! `toInt()` and `if` branches, which need resolving: those are not reported).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static NOTIFICATION_ID0: RuleMeta = RuleMeta {
    id: "NotificationId0",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&NOTIFICATION_ID0];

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
        Some(b"startForeground")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        // `node.valueArguments.firstOrNull()`: the first argument as written, named or not.
        let Some(arg) = value_args(f, n).next() else { return };
        let Some(expr) = arg_expression(f, arg) else { return };
        if int_value(f, expr) != Some(0) || !is_service_call(f, n) {
            return;
        }
        out.report(&NOTIFICATION_ID0, expr, f.span(expr).0, "The notification id **cannot** be 0");
    }
}

/// Whether the call is `android.app.Service#startForeground`, as far as the source says (see the
/// header).
fn is_service_call(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    let mut n = call;
    if let Some(p) = tree.parent_of(call) {
        if matches!(tree.k(p), K::DotQualified | K::SafeQualified) {
            if tree.last_child(p) != Some(call) {
                return false; // the call is a receiver; it is still unqualified, but rare and odd
            }
            let Some(receiver) = tree.first_child(p) else { return false };
            if tree.k(p) != K::DotQualified || !matches!(tree.k(receiver), K::This | K::Super) || tree.first_child(receiver).is_some() {
                return false;
            }
            n = p;
        }
    }
    if (0..tree.kind.len() as u32).any(|d| tree.k(d) == K::Fun && f.name(d) == Some(b"startForeground")) {
        return false;
    }
    while let Some(p) = tree.parent_of(n) {
        match tree.k(p) {
            K::Class => return extends_service(f, p),
            K::ObjectDeclaration => {
                let literal = tree.parent_of(p).map(|g| tree.k(g)) == Some(K::ObjectLiteral);
                return !literal && extends_service(f, p);
            }
            K::Fun => {
                if let Some(t) = receiver_type(f, p) {
                    return is_service(f, f.text(t));
                }
            }
            K::Lambda | K::FunctionLiteral | K::ObjectLiteral | K::EnumEntry | K::File | K::SuperTypeList | K::PrimaryConstructor => return false,
            _ => {}
        }
        n = p;
    }
    false
}

fn extends_service(f: &KtFile, class: u32) -> bool {
    let tree = f.tree;
    let Some(list) = tree.child(class, K::SuperTypeList) else { return false };
    tree.children(list).any(|entry| {
        matches!(tree.k(entry), K::SuperTypeCallEntry | K::SuperTypeEntry)
            && tree.child(entry, K::TypeReference).is_some_and(|t| is_service(f, f.text(t)))
    })
}

fn is_service(f: &KtFile, text: &[u8]) -> bool {
    text == b"android.app.Service" || (text == b"Service" && refers_to(f, b"Service", "android.app.Service"))
}

/// The value of an `Int` literal expression, in Java's `int` arithmetic; `None` for anything else
/// (including a `Long` literal and division by zero).
fn int_value(f: &KtFile, n: u32) -> Option<i32> {
    let tree = f.tree;
    match tree.k(n) {
        K::IntConst => int_literal(f.text(n)),
        K::Parenthesized => int_value(f, tree.first_child(n)?),
        K::Prefix => {
            let v = int_value(f, tree.last_child(n)?)?;
            match f.op_kind(n) {
                T::Minus => Some(v.wrapping_neg()),
                T::Plus => Some(v),
                _ => None,
            }
        }
        K::Binary => {
            let a = int_value(f, tree.first_child(n)?)?;
            let b = int_value(f, tree.last_child(n)?)?;
            match f.op_kind(n) {
                T::Plus => Some(a.wrapping_add(b)),
                T::Minus => Some(a.wrapping_sub(b)),
                T::Mul => Some(a.wrapping_mul(b)),
                T::Div if b != 0 => Some(a.wrapping_div(b)),
                T::Perc if b != 0 => Some(a.wrapping_rem(b)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// An integer literal whose type is `Int`: decimal (no leading zero), `0x` or `0b`, with `_`, no
/// `L`/`u` suffix, and a value that fits an `Int` (a bigger one is a `Long`).
fn int_literal(text: &[u8]) -> Option<i32> {
    let (digits, radix) = match text {
        [b'0', b'x' | b'X', rest @ ..] => (rest, 16),
        [b'0', b'b' | b'B', rest @ ..] => (rest, 2),
        _ => (text, 10),
    };
    let mut v: u64 = 0;
    let mut any = false;
    for &b in digits {
        if b == b'_' {
            continue;
        }
        let d = (b as char).to_digit(radix)? as u64;
        v = v.checked_mul(radix as u64)?.checked_add(d)?;
        any = true;
    }
    // A decimal literal with a leading zero (`00`, `0_0`) is not an `Int` constant to lint.
    if radix == 10 && digits.first() == Some(&b'0') && digits.iter().filter(|&&b| b != b'_').count() > 1 {
        return None;
    }
    (any && v <= i32::MAX as u64).then_some(v as i32)
}
