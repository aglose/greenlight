//! lint's `NotificationTrampolineDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/NotificationTrampolineDetector.kt`.
//! Issues:
//! - LaunchActivityFromNotification: Notification Launches Services or BroadcastReceivers (kotlin-semantic)
//! - NotificationTrampoline (UNPORTED): only for a receiver or service written in Java, see there.
//!
//! Reports `androidx.core.app.NotificationCompat.Builder.{setContentIntent, setFullScreenIntent}`
//! (not `addAction`) when passed a `PendingIntent.getBroadcast` or `PendingIntent.getService`,
//! unless lint finds the source of the receiver or service class its `Intent` names: it then looks
//! for the `startActivity` in that class and reports `NotificationTrampoline` or nothing. The
//! detector takes a Kotlin class for one without source (its light class's file is a
//! `PsiBinaryFile`), so a Kotlin receiver is reported here whatever it does, as a library's is. For
//! a class that greenlight cannot resolve, which may be a Java one, it says nothing.

use super::intent_null_action::method_of;
use super::types::Typed;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::ty::{self, Ty};
use crate::sem::{Local, SigKind};

pub const IMPLEMENTED: bool = true;

pub static LAUNCH_ACTIVITY_FROM_NOTIFICATION: RuleMeta = RuleMeta {
    id: "LaunchActivityFromNotification",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&LAUNCH_ACTIVITY_FROM_NOTIFICATION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[(
    "NotificationTrampoline",
    "needs the receiver or service in Java source, which greenlight does not parse: findClassFromLiteral drops a class whose containingFile is a PsiBinaryFile, which a Kotlin class's light class has too (measured with lint 9.6: a Kotlin receiver that starts an activity is a LaunchActivityFromNotification)",
)];

const BUILDER: &str = "androidx.core.app.NotificationCompat.Builder";
const PENDING_INTENT: &str = "android.app.PendingIntent";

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
        if !matches!(callee_name(f, call), Some(b"setContentIntent" | b"setFullScreenIntent")) {
            return;
        }
        let arg0 = cx.for_all_callees(call, |cx, callee| {
            if callee.sig.kind != SigKind::Fun || &*callee.sig.owner != BUILDER {
                return Some(None);
            }
            let args = cx.arguments(call, callee)?;
            Some(args.iter().find(|&&(_, i)| i == 0).map(|&(e, _)| e))
        });
        let Some(Some(pi_arg)) = arg0 else {
            return;
        };
        let Some((pi_call, class_name)) = find_pending_intent_call(cx, pi_arg, call) else {
            return;
        };
        if may_name_java_class(cx, pi_call) {
            return;
        }
        // Primary location is `getCallLocation(node, includeReceiver = false, includeArguments = true)`:
        // the call node itself (`setContentIntent(...)`), without the receiver chain.
        let msg = format!("Notifications should only launch a `{class_name}` from notification actions (`addAction`)");
        out.report(&LAUNCH_ACTIVITY_FROM_NOTIFICATION, call, f.span(call).0, msg);
    }
}

/// The kind of component (`TrampolineType.className`) a `PendingIntent` made by this method is for.
fn trampoline_type(f: &KtFile, call: u32) -> Option<&'static str> {
    match callee_name(f, call).filter(|_| f.tree.k(call) == K::Call)? {
        b"getBroadcast" => Some("BroadcastReceiver"),
        b"getService" => Some("Service"),
        _ => None,
    }
}

/// lint's `findPendingIntentConstruction`: the call that makes the `PendingIntent` `expr`, and the
/// kind of component it is for. A call must be `PendingIntent`'s own; of a variable's last
/// assignment before `end_at` lint asks only the method's name (`PendingIntentCompat.getService`
/// counts). A function of the project that returns one is followed only in Java source.
fn find_pending_intent_call(cx: &mut Typed, expr: u32, end_at: u32) -> Option<(u32, &'static str)> {
    let f = cx.f;
    let e = deparenthesize(f, expr);
    if f.tree.k(e) == K::NameRef {
        let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else {
            return None;
        };
        let made = unwrap_selector(f, find_last_assignment(cx, decl, f.text(e), end_at)?);
        return trampoline_type(f, made).map(|t| (made, t));
    }
    let call = match f.tree.k(e) {
        K::Call => e,
        K::DotQualified | K::SafeQualified => qualified_parts(f, e)?.1,
        _ => return None,
    };
    let class_name = trampoline_type(f, call)?;
    let ok = cx.for_all_callees(call, |_, callee| {
        Some(callee.sig.kind == SigKind::Fun && &*callee.sig.owner == PENDING_INTENT)
    });
    (ok == Some(true)).then_some((call, class_name))
}

/// Whether the `Intent` that `pi_call` is given may name a class lint has the source of: a Java
/// class of the project, which is a class literal that greenlight cannot resolve. As lint's
/// `findIntentConstruction`, it follows a variable to the call it is set to, but to any it is ever
/// set to and not only the last one before `pi_call`.
fn may_name_java_class(cx: &mut Typed, pi_call: u32) -> bool {
    let f = cx.f;
    let intent_arg = cx.for_all_callees(pi_call, |cx, callee| {
        let args = cx.arguments(pi_call, callee)?;
        Some(args.iter().find(|&&(_, i)| i == 2).map(|&(e, _)| e))
    });
    let Some(intent_arg) = intent_arg else { return true };
    let Some(intent_arg) = intent_arg else { return false };
    let intent_arg = deparenthesize(f, intent_arg);
    if f.tree.k(unwrap_selector(f, intent_arg)) != K::NameRef {
        // A call and the like is no variable: lint looks no further.
        return false;
    }
    let Some(values) = values_of(cx, intent_arg) else { return true };
    values.into_iter().any(|v| {
        let made = unwrap_selector(f, v);
        f.tree.k(made) == K::Call && psi::value_args(f, made).any(|a| f.tree.last_child(a).is_some_and(|e| is_unresolved_literal(cx, e)))
    })
}

/// What the variable `e` (`x` or `a.x`) is ever set to: a local variable's initializer and every
/// assignment of it, a parameter's default value, a property's initializer. `None`: not known.
fn values_of(cx: &mut Typed, e: u32) -> Option<Vec<u32>> {
    let f = cx.f;
    let props = if f.tree.k(e) == K::NameRef {
        match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(decl) | Local::CtorParam(decl)) => return Some(local_values(f, decl, f.text(e))),
            Val::Local(_) => return Some(Vec::new()),
            Val::NodeMember(n) => return Some(psi::initializer(f, n).into_iter().collect()),
            Val::Member(m) => vec![m.sig],
            Val::Top(sigs) => sigs,
            // `intent` in an `Activity`: a method to lint, not a variable.
            _ => return cx.sem.implicit_java_accessor(e, false).map(|_| Vec::new()),
        }
    } else {
        let (recv, sel) = qualified_parts(f, e)?;
        match cx.sem.selector_props(recv, sel) {
            Ok(sigs) if !sigs.is_empty() => sigs,
            _ => return cx.getter(sel).map(|_| Vec::new()),
        }
    };
    let mut values = Vec::new();
    for sig in props {
        let Some(id) = sig.decl else { continue };
        if cx.sem.w.file_index(cx.sem.fs.file) != Some(id.0) {
            return None;
        }
        values.extend(psi::initializer(f, cx.sem.w.decl(id).node));
    }
    Some(values)
}

fn local_values(f: &KtFile, decl: u32, name: &[u8]) -> Vec<u32> {
    let mut values: Vec<u32> = psi::initializer(f, decl).into_iter().collect();
    let Some(scope) = f.tree.parent_of(decl) else { return values };
    for x in f.tree.end[decl as usize]..f.tree.end[scope as usize] {
        if f.tree.k(x) == K::Binary && f.op_kind(x) == T::Eq && f.tree.first_child(x).is_some_and(|l| f.tree.k(l) == K::NameRef && f.text(l) == name) {
            values.extend(f.tree.last_child(x));
        }
    }
    values
}

/// Whether `expr` is a class literal (`X::class`, `X::class.java`) whose class is not known to be
/// a Kotlin class of the project, a library's or a type parameter.
fn is_unresolved_literal(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let mut e = deparenthesize(f, expr);
    while f.tree.k(e) == K::DotQualified {
        let Some((r, _)) = qualified_parts(f, e) else { return true };
        e = deparenthesize(f, r);
    }
    if f.tree.k(e) != K::ClassLiteral {
        return false;
    }
    let Some(target) = f.tree.first_child(e) else { return true };
    let ctx = cx.sem.node_ctx(e);
    match cx.sem.resolve_text(f.text_str(target).trim(), &ctx) {
        Ty::Param { .. } => false,
        t => !ty::fq_of(&t).is_some_and(|fq| cx.sem.class(fq).is_some()),
    }
}

fn unwrap_selector(f: &KtFile, mut e: u32) -> u32 {
    loop {
        e = deparenthesize(f, e);
        if matches!(f.tree.k(e), K::DotQualified | K::SafeQualified) {
            if let Some(sel) = f.tree.last_child(e) {
                e = sel;
                continue;
            }
        }
        return e;
    }
}

/// lint's `UastLintUtils.findLastAssignment` of a local variable or parameter: its initializer, or
/// the last assignment of it in the method around `end_at` that is before `end_at`. `None` outside
/// a method, as in a property's initializer.
fn find_last_assignment(cx: &mut Typed, decl: u32, name: &[u8], end_at: u32) -> Option<u32> {
    let f = cx.f;
    let method = method_of(f, end_at)?;
    let mut last = psi::initializer(f, decl);
    if decl > method {
        for x in f.tree.end[decl as usize]..end_at {
            if f.tree.k(x) != K::Binary || f.op_kind(x) != T::Eq || f.tree.end[x as usize] > end_at {
                continue;
            }
            let Some(lhs) = f.tree.first_child(x).filter(|&l| f.tree.k(l) == K::NameRef && f.text(l) == name) else {
                continue;
            };
            if matches!(cx.sem.resolve_value(lhs, name), Val::Local(Local::Var(d)) if d == decl) {
                last = f.tree.last_child(x);
            }
        }
    }
    last
}
