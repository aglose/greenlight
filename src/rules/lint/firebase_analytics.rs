//! lint's `FirebaseAnalyticsDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/FirebaseAnalyticsDetector.java`.
//! Issues:
//! - InvalidAnalyticsName: Invalid Analytics Name (kotlin-syntactic)
//!
//! Ported for Kotlin (greenlight does not parse Java). lint checks calls that resolve to
//! `FirebaseAnalytics.logEvent(name, bundle)`; greenlight takes those whose receiver the source
//! shows to be a `FirebaseAnalytics`: a cast to it, a parameter, property or local variable
//! declared with that type, or `FirebaseAnalytics.getInstance(…)`. The event name must be a
//! string the source spells out (literals, `+`, templates of literals): lint also evaluates
//! constants (`FirebaseAnalytics.Event.LOGIN`, a `const val`), whose values greenlight does not
//! know, so it checks neither the name nor the bundle then.
//!
//! The bundle: a reference to a `Bundle` whose `putString` / `putLong` / `putDouble` calls in the
//! same function have constant keys; lint also follows a local variable initialized by a call
//! into the function called and its last returned reference: greenlight does so for a function of
//! this file with that name (the only one), not for one elsewhere.

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_args, call_start, const_string, is_extension, names_class, receiver, receiver_has_type, resolve, surrounding_method};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static INVALID_ANALYTICS_NAME: RuleMeta = RuleMeta {
    id: "InvalidAnalyticsName",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INVALID_ANALYTICS_NAME];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const FIREBASE_ANALYTICS: &str = "com.google.firebase.analytics.FirebaseAnalytics";
const EVENT_NAME_MAX_LENGTH: usize = 40;
const EVENT_PARAM_NAME_MAX_LENGTH: usize = 40;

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
        Some(b"logEvent")
    }

    fn node(&self, f: &KtFile, call: u32, out: &mut Sink) {
        if callee_name(f, call) != self.call_name() {
            return;
        }
        let Some(recv) = receiver(f, call) else { return };
        if !is_firebase_analytics(f, recv) {
            return;
        }
        let args = call_args(f, call);
        if args.len() != 2 {
            return;
        }
        let Some(value) = const_string(f, args[0]) else { return };
        let times = uast_visits(f, call);
        let at = call_start(f, call);
        if let Some(error) = event_name_error(&value) {
            for _ in 0..times {
                out.report(&INVALID_ANALYTICS_NAME, call, at, error.clone());
            }
        }
        let second = deparenthesize(f, args[1]);
        // A call (`Bundle()`, `bundleOf(…)`) makes no modifications lint looks for.
        if !matches!(f.tree.k(second), K::NameRef | K::DotQualified | K::SafeQualified) {
            return;
        }
        let mut keys = Vec::new();
        find_modifications(f, second, &mut keys, 0);
        for key in keys {
            if param_name_invalid(&key) {
                for _ in 0..times {
                    out.report(&INVALID_ANALYTICS_NAME, call, at, "Bundle with invalid Analytics event parameters passed to `logEvent`");
                }
            }
        }
    }
}

fn is_firebase_analytics(f: &KtFile, recv: u32) -> bool {
    if receiver_has_type(f, recv, FIREBASE_ANALYTICS) {
        return true;
    }
    // `FirebaseAnalytics.getInstance(context)` returns one.
    let r = deparenthesize(f, recv);
    if f.tree.k(r) != K::DotQualified {
        return false;
    }
    let Some((class, sel)) = qualified_parts(f, r) else { return false };
    f.tree.k(sel) == K::Call && callee_name(f, sel) == Some(b"getInstance") && names_class(f, class, FIREBASE_ANALYTICS)
}

/// `BundleModificationFinder.find`: the constant keys put into the bundle the reference names,
/// in the function around it.
fn find_modifications(f: &KtFile, reference: u32, keys: &mut Vec<String>, depth: u32) {
    if depth > 8 {
        return;
    }
    let Some(method) = surrounding_method(f, reference) else { return };
    let text = f.text(reference);
    let ref_decl = (f.tree.k(reference) == K::NameRef).then(|| resolve(f, reference)).flatten();
    for n in f.tree.descendants(method) {
        match f.tree.k(n) {
            // A local variable of that name initialized by a call: what the called function
            // returns.
            K::Property if is_local(f, n) && f.name(n) == Some(text) && ref_decl.is_none_or(|d| d == n) => {
                let Some(init) = initializer(f, n) else { continue };
                let init = deparenthesize(f, init);
                let callee = match f.tree.k(init) {
                    K::Call => Some(init),
                    K::DotQualified | K::SafeQualified => {
                        let (r, s) = qualified_parts(f, init).unwrap();
                        (f.tree.k(r) == K::This && f.tree.k(s) == K::Call).then_some(s)
                    }
                    _ => None,
                };
                let Some(fun) = callee.and_then(|c| function_here(f, c)) else { continue };
                if let Some(ret) = last_returned_reference(f, fun) {
                    find_modifications(f, ret, keys, depth + 1);
                }
            }
            K::Call => {
                if !matches!(callee_name(f, n), Some(b"putString" | b"putLong" | b"putDouble")) {
                    continue;
                }
                let Some(r) = receiver(f, n) else { continue };
                let r = deparenthesize(f, r);
                if f.text(r) != text {
                    continue;
                }
                if let Some(rd) = ref_decl {
                    if f.tree.k(r) == K::NameRef && resolve(f, r) != Some(rd) {
                        continue;
                    }
                }
                let args = call_args(f, n);
                if args.len() != 2 {
                    continue;
                }
                if let Some(key) = args.first().and_then(|&a| const_string(f, a)) {
                    keys.push(key);
                }
            }
            _ => {}
        }
    }
}

fn initializer(f: &KtFile, prop: u32) -> Option<u32> {
    let name = f.name_node(prop)?;
    f.tree.children(prop).skip_while(|&c| c != name).skip(1).find(|&c| !matches!(f.tree.k(c), K::TypeReference | K::TypeConstraintList | K::PropertyDelegate | K::PropertyAccessor))
}

/// The function of this file a call resolves to, when the file has exactly one function of that
/// name and it is not an extension.
fn function_here(f: &KtFile, call: u32) -> Option<u32> {
    let name = callee_name(f, call)?;
    let mut found = None;
    for d in 0..f.tree.len() {
        if f.tree.k(d) == K::Fun && f.name(d) == Some(name) {
            if found.is_some() {
                return None;
            }
            found = Some(d);
        }
    }
    found.filter(|&d| !is_extension(f, d) && !is_local(f, d))
}

/// `ReturnReferenceExpressionFinder`: the last returned expression of the function, in UAST's
/// visiting order, that is a reference. Kotlin UAST makes an expression body and the last
/// expression of each lambda implicit returns.
fn last_returned_reference(f: &KtFile, fun: u32) -> Option<u32> {
    let mut last = None;
    let mut consider = |e: u32| {
        let e = deparenthesize(f, e);
        if matches!(f.tree.k(e), K::NameRef | K::DotQualified | K::SafeQualified) {
            last = Some(e);
        }
    };
    // An expression body comes first in visiting order: it is the outermost return.
    if f.own_token(fun, T::Eq).is_some() {
        if let Some(body) = f.tree.last_child(fun) {
            consider(body);
        }
    }
    for n in f.tree.descendants(fun) {
        match f.tree.k(n) {
            K::Return => {
                if let Some(e) = f.tree.children(n).find(|&c| f.tree.k(c) != K::LabelQualifier) {
                    consider(e);
                }
            }
            K::Block if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::FunctionLiteral) => {
                if let Some(e) = f.tree.last_child(n) {
                    if !matches!(f.tree.k(e), K::Property | K::Fun | K::Class | K::ObjectDeclaration | K::DestructuringDeclaration | K::TypeAlias) {
                        consider(e);
                    }
                }
            }
            _ => {}
        }
    }
    last
}

/// UTF-16 units, as Java's `String.length()` and `charAt` see the name.
fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn unit_is(u: u16, test: fn(char) -> bool) -> bool {
    char::from_u32(u as u32).is_some_and(test)
}

fn event_name_error(name: &str) -> Option<String> {
    let u = units(name);
    if u.len() > EVENT_NAME_MAX_LENGTH {
        return Some(format!("Analytics event name must be less than {EVENT_NAME_MAX_LENGTH} characters (found {})", u.len()));
    }
    if u.is_empty() {
        return Some("Analytics event name cannot be empty".to_string());
    }
    if !unit_is(u[0], java::is_alphabetic) {
        return Some(format!("Analytics event name must start with an alphabetic character (found {name})"));
    }
    if u.iter().any(|&c| !unit_is(c, java::is_letter_or_digit) && c != b'_' as u16) {
        return Some(format!("Analytics event name must only consist of letters, numbers and underscores (found {name})"));
    }
    if name.starts_with("firebase_") {
        return Some("Analytics event name should not start with `firebase_`".to_string());
    }
    if is_reserved_event_name(name) {
        return Some(format!("`{name}` is a reserved Analytics event name and cannot be used"));
    }
    None
}

/// Whether `getErrorForEventParameterName` finds fault with a bundle key (its message is only a
/// secondary location's).
fn param_name_invalid(name: &str) -> bool {
    let u = units(name);
    u.len() > EVENT_PARAM_NAME_MAX_LENGTH
        || u.is_empty()
        || !unit_is(u[0], java::is_alphabetic)
        || u.iter().any(|&c| !unit_is(c, java::is_letter_or_digit) && c != b'_' as u16)
        || name.starts_with("firebase_")
}

fn is_reserved_event_name(name: &str) -> bool {
    matches!(
        name,
        "app_clear_data"
            | "app_uninstall"
            | "app_update"
            | "error"
            | "first_open"
            | "in_app_purchase"
            | "notification_dismiss"
            | "notification_foreground"
            | "notification_open"
            | "notification_receive"
            | "os_update"
            | "session_start"
            | "user_engagement"
    )
}
