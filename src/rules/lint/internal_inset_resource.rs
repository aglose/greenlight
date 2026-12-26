//! lint's `InternalInsetResourceDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/InternalInsetResourceDetector.kt`.
//! Issues:
//! - InternalInsetResource: Using internal inset dimension resource (kotlin-syntactic)
//!
//! Ported for Kotlin (greenlight does not parse Java). lint reports a call of
//! `android.content.res.Resources#getIdentifier` with three arguments whose constant values are
//! one of the six status/navigation bar dimensions, `"dimen"` and `"android"`, at the call with
//! its receiver.
//!
//! Which `getIdentifier` it is takes the receiver's type. greenlight decides where the source writes
//! it: a name (parameter, property, local variable) declared `Resources`, a cast, `x!!` / `x?.`,
//! `Resources.getSystem()`, or `x.resources` / `x.getResources()` where `x` is declared as
//! `Context`, `ContextWrapper`, `Application` or an `Activity` / `Service` class (whose
//! `getResources()` returns `Resources`).
//!
//! The arguments are evaluated as lint's `ConstantEvaluator` does, for what greenlight can follow:
//! string literals (escapes, `${…}` templates of constants), `+` between strings, and
//! names that resolve in this file to a `const val` or to a `val` (local, member or top-level)
//! with a constant initializer.
//!
//! Not decided (lint reports, greenlight does not): an implicit receiver (`resources` in an
//! `Activity`, `with(res) { … }`), receivers whose type is inferred, constants declared in
//! another file or reached through a qualifier (`Names.N`), `$name` templates (the tree's
//! `ShortTemplateEntry` has no name reference to resolve), local `var`s (lint follows their last
//! assignment), parameters' default values, and the calls such as `toString()` the evaluator
//! folds.

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::binder_get_calling_in_main_thread::{ACTIVITIES, SERVICES};
use crate::rules::lint::hardware_id::{call_args, call_start, names_class, receiver, receiver_has_type, resolve};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static INTERNAL_INSET_RESOURCE: RuleMeta = RuleMeta {
    id: "InternalInsetResource",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INTERNAL_INSET_RESOURCE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const RESOURCES: &str = "android.content.res.Resources";

const INSETS: &[&str] = &[
    "status_bar_height",
    "status_bar_height_portrait",
    "status_bar_height_landscape",
    "navigation_bar_height",
    "navigation_bar_height_landscape",
    "navigation_bar_width",
];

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
        Some(b"getIdentifier")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(recv) = receiver(f, n) else { return };
        let args = call_args(f, n);
        if args.len() != 3 {
            return;
        }
        let Some(name) = eval_string(f, args[0], 0) else { return };
        if !INSETS.contains(&name.as_str()) {
            return;
        }
        if eval_string(f, args[1], 0).as_deref() != Some("dimen") || eval_string(f, args[2], 0).as_deref() != Some("android") {
            return;
        }
        if !is_resources(f, recv) {
            return;
        }
        let msg = format!("Using internal inset dimension resource `{name}` is not supported");
        let at = call_start(f, n);
        for _ in 1..uast_visits(f, n) {
            out.report(&INTERNAL_INSET_RESOURCE, n, at, msg.clone());
        }
        out.report(&INTERNAL_INSET_RESOURCE, n, at, msg);
    }
}

/// Whether the receiver's type is `Resources`, as the source says.
fn is_resources(f: &KtFile, recv: u32) -> bool {
    if receiver_has_type(f, recv, RESOURCES) {
        return true;
    }
    let r = deparenthesize(f, recv);
    if f.tree.k(r) != K::DotQualified {
        return false;
    }
    let (q, s) = qualified_parts(f, r).unwrap();
    match f.tree.k(s) {
        // `Resources.getSystem()`.
        K::Call if callee_name(f, s) == Some(b"getSystem") => call_args(f, s).is_empty() && names_class(f, q, RESOURCES),
        // `context.getResources()`.
        K::Call if callee_name(f, s) == Some(b"getResources") => call_args(f, s).is_empty() && is_context(f, q),
        // `context.resources`.
        K::NameRef if f.text(s) == b"resources" => is_context(f, q),
        _ => false,
    }
}

fn is_context(f: &KtFile, e: u32) -> bool {
    ["android.content.Context", "android.content.ContextWrapper", "android.app.Application"]
        .iter()
        .chain(ACTIVITIES)
        .chain(SERVICES)
        .any(|fq| receiver_has_type(f, e, fq))
}

/// `ConstantEvaluator.evaluateString`, for what the source spells out in this file.
fn eval_string(f: &KtFile, e: u32, depth: u32) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::StringTemplate => {
            let mut s = String::new();
            for c in f.tree.children(e) {
                match f.tree.k(c) {
                    K::LiteralStringEntry => s.push_str(std::str::from_utf8(f.text(c)).ok()?),
                    K::EscapeStringEntry => s.push(unescape(f.text(c))?),
                    K::LongTemplateEntry => s.push_str(&eval_string(f, f.tree.first_child(c)?, depth + 1)?),
                    _ => return None,
                }
            }
            Some(s)
        }
        K::Binary if f.op_kind(e) == T::Plus => {
            let mut s = eval_string(f, f.tree.first_child(e)?, depth + 1)?;
            s.push_str(&eval_string(f, f.tree.last_child(e)?, depth + 1)?);
            Some(s)
        }
        K::NameRef => eval_name(f, e, depth),
        _ => None,
    }
}

/// The constant a simple name stands for: a `const val`, or a `val` with a constant initializer,
/// declared in this file.
fn eval_name(f: &KtFile, name_ref: u32, depth: u32) -> Option<String> {
    let d = resolve(f, name_ref)?;
    if f.tree.k(d) != K::Property || f.own_token(d, T::Val).is_none() {
        return None;
    }
    eval_string(f, initializer(f, d)?, depth + 1)
}

fn unescape(t: &[u8]) -> Option<char> {
    match t {
        b"\\t" => Some('\t'),
        b"\\b" => Some('\u{8}'),
        b"\\n" => Some('\n'),
        b"\\r" => Some('\r'),
        b"\\'" => Some('\''),
        b"\\\"" => Some('"'),
        b"\\\\" => Some('\\'),
        b"\\$" => Some('$'),
        _ if t.len() == 6 && t.starts_with(b"\\u") => char::from_u32(u32::from_str_radix(std::str::from_utf8(&t[2..]).ok()?, 16).ok()?),
        _ => None,
    }
}
