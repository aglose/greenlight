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
use crate::rules::android::imports;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::ty::{self, Ty};
use crate::sem::{Local, SigKind, name_b};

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
        if !matches!(callee_name(f, call).map(name_b), Some(b"setContentIntent" | b"setFullScreenIntent")) {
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
/// assignment before `end_at`, or a private property's initializer, lint asks only the method's
/// name (`PendingIntentCompat.getService` counts). A function of the project that returns one is
/// followed only in Java source.
fn find_pending_intent_call(cx: &mut Typed, expr: u32, end_at: u32) -> Option<(u32, &'static str)> {
    let f = cx.f;
    let e = skip_parens(f, expr);
    let name = unwrap_selector(f, e);
    if f.tree.k(name) == K::NameRef {
        let decl = variable(cx, e)?;
        let set_to = if is_member_property(f, decl) { psi::initializer(f, decl) } else { find_last_assignment(cx, decl, f.text(name), end_at) };
        let made = unwrap_selector(f, set_to?);
        return trampoline_type(f, made).map(|t| (made, t));
    }
    let call = match f.tree.k(e) {
        K::Call => e,
        K::DotQualified => qualified_parts(f, e)?.1,
        _ => return None,
    };
    let class_name = trampoline_type(f, call)?;
    let ok = cx.for_all_callees(call, |_, callee| {
        Some(callee.sig.kind == SigKind::Fun && &*callee.sig.owner == PENDING_INTENT)
    });
    (ok == Some(true)).then_some((call, class_name))
}

/// The variable lint resolves `e` (`x` or `a.x`) to: a local variable, a parameter (also one that
/// `val` makes a property of the class) or the field of a private property without accessors. Any
/// other property is its getter, a method.
fn variable(cx: &mut Typed, e: u32) -> Option<u32> {
    let f = cx.f;
    let sig = match f.tree.k(e) {
        K::NameRef => match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(n) | Local::CtorParam(n)) => return Some(n),
            Val::NodeMember(n) => return has_field(f, n).then_some(n),
            Val::Member(m) => m.sig,
            Val::Top(sigs) if sigs.len() == 1 => sigs[0].clone(),
            _ => return None,
        },
        K::DotQualified => {
            let (recv, sel) = qualified_parts(f, e)?;
            let sigs = cx.sem.selector_props(recv, sel).ok()?;
            let [sig] = &sigs[..] else { return None };
            sig.clone()
        }
        _ => return None,
    };
    let id = sig.decl.filter(|id| cx.sem.w.file_index(cx.sem.fs.file) == Some(id.0))?;
    let node = cx.sem.w.decl(id).node;
    has_field(f, node).then_some(node)
}

/// Whether lint resolves a read of this property to a variable, and not to its getter.
fn has_field(f: &KtFile, prop: u32) -> bool {
    f.tree.k(prop) == K::ValueParameter
        || f.tree.k(prop) == K::Property && f.has_modifier(prop, Soft::Private) && f.tree.child(prop, K::PropertyAccessor).is_none()
}

fn is_member_property(f: &KtFile, decl: u32) -> bool {
    f.tree.k(decl) == K::Property && f.tree.parent_of(decl).is_some_and(|p| matches!(f.tree.k(p), K::ClassBody | K::File))
}

/// Whether the `Intent` that `pi_call` is given may name a class lint has the source of: a Java
/// class of the project, which is a class literal that greenlight cannot resolve. As lint's
/// `findIntentConstruction`, it follows a variable to the call it is set to, but to any it is ever
/// set to and not only the last one before `pi_call`. lint reads the third argument of whatever
/// method has four, an extension's receiver being the first and a `suspend` function's continuation
/// the last: of a method that is not `PendingIntent`'s own, any argument may be the `Intent`.
fn may_name_java_class(cx: &mut Typed, pi_call: u32) -> bool {
    let f = cx.f;
    let args = cx.for_all_callees(pi_call, |cx, callee| {
        let own = &*callee.sig.owner == PENDING_INTENT;
        let args = cx.arguments(pi_call, callee)?;
        Some(args.into_iter().filter(|&(_, i)| !own || i == 2).map(|(e, _)| e).collect::<Vec<_>>())
    });
    let Some(args) = args else { return true };
    args.into_iter().any(|arg| {
        let arg = skip_parens(f, arg);
        if f.tree.k(unwrap_selector(f, arg)) != K::NameRef {
            // A call and the like is no variable: lint looks no further.
            return false;
        }
        let Some(values) = values_of(cx, arg) else { return true };
        values.into_iter().any(|v| {
            let made = unwrap_selector(f, v);
            f.tree.k(made) == K::Call && psi::value_args(f, made).any(|a| f.tree.last_child(a).is_some_and(|e| is_unresolved_literal(cx, e)))
        })
    })
}

/// What the variable `e` (`x` or `a.x`) is ever set to: a local variable's initializer and every
/// assignment of it, a parameter's default value, a property's initializer unless lint resolves
/// the property to its getter. `None`: not known.
fn values_of(cx: &mut Typed, e: u32) -> Option<Vec<u32>> {
    let f = cx.f;
    let props = if f.tree.k(e) == K::NameRef {
        match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(decl) | Local::CtorParam(decl)) => return Some(local_values(f, decl, f.text(e))),
            Val::Local(Local::Field) => return None,
            Val::Local(_) => return Some(Vec::new()),
            Val::NodeMember(n) => return Some(field_value(f, n).into_iter().collect()),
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
        values.extend(field_value(f, cx.sem.w.decl(id).node));
    }
    Some(values)
}

/// A property's initializer, if lint may read it: an annotation may be `@JvmField`.
fn field_value(f: &KtFile, prop: u32) -> Option<u32> {
    psi::initializer(f, prop).filter(|_| has_field(f, prop) || f.annotations(prop).next().is_some())
}

fn local_values(f: &KtFile, decl: u32, name: &[u8]) -> Vec<u32> {
    let mut values: Vec<u32> = psi::initializer(f, decl).into_iter().collect();
    let Some(scope) = f.tree.parent_of(decl) else { return values };
    for x in f.tree.end[decl as usize]..f.tree.end[scope as usize] {
        if f.tree.k(x) == K::Binary && f.op_kind(x) == T::Eq && f.tree.first_child(x).is_some_and(|l| f.tree.k(l) == K::NameRef && name_b(f.text(l)) == name_b(name)) {
            values.extend(f.tree.last_child(x));
        }
    }
    values
}

/// Whether `expr` is a class literal (`X::class`, `X::class.java`) whose class is not known to be
/// a Kotlin class of the project, a library's or a type parameter. One found through a star import
/// is not known: a Java class of the file's package, which greenlight does not see, hides it.
fn is_unresolved_literal(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let mut e = skip_parens(f, expr);
    while f.tree.k(e) == K::DotQualified {
        let Some((r, _)) = qualified_parts(f, e) else { return true };
        e = skip_parens(f, r);
    }
    if f.tree.k(e) != K::ClassLiteral {
        return false;
    }
    let Some(target) = f.tree.first_child(e) else { return true };
    let name = f.text_str(target).trim();
    let ctx = cx.sem.node_ctx(e);
    match cx.sem.resolve_text(name, &ctx) {
        Ty::Param { .. } => false,
        t => !ty::fq_of(&t).is_some_and(|fq| cx.sem.class(fq).is_some() && !is_star_imported(f, name, fq)),
    }
}

/// Whether `name`, written here for the class `fq`, may mean it only through a star import.
fn is_star_imported(f: &KtFile, name: &str, fq: &str) -> bool {
    let first = name_b(name.split('.').next().unwrap_or(name).trim().as_bytes());
    let is_in = |scope: &[u8]| {
        let rest = fq.as_bytes().strip_prefix(scope).and_then(|r| r.strip_prefix(b"."));
        rest.is_some_and(|r| r.split(|&b| b == b'.').next() == Some(first))
    };
    imported(f, first).is_none() && !is_in(package_name(f)) && imports(f).any(|i| i.star && is_in(i.path))
}

/// UAST's `skipParenthesizedExprDown`: parentheses, and annotations, which are no expressions there.
/// A label is one, and what it labels is not looked at.
fn skip_parens(f: &KtFile, mut e: u32) -> u32 {
    while matches!(f.tree.k(e), K::Parenthesized | K::Annotated) {
        match f.tree.last_child(e) {
            Some(c) => e = c,
            None => break,
        }
    }
    e
}

fn unwrap_selector(f: &KtFile, mut e: u32) -> u32 {
    loop {
        e = skip_parens(f, e);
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
/// the last assignment of it in the method around `end_at` that is visited before `end_at`. `None`
/// outside a method, as in a property's initializer, and where the order lint visits in is not the
/// source's: around a `do … while` (its condition first) and in the methods of a local class.
fn find_last_assignment(cx: &mut Typed, decl: u32, name: &[u8], end_at: u32) -> Option<u32> {
    let f = cx.f;
    let method = method_of(f, end_at)?;
    let mut last = psi::initializer(f, decl);
    if decl > method {
        let mut last_end = 0;
        for x in f.tree.end[decl as usize]..f.tree.end[method as usize] {
            if f.tree.k(x) != K::Binary || f.op_kind(x) != T::Eq || (x < end_at && f.tree.end[x as usize] > end_at) {
                continue;
            }
            let Some(lhs) = f.tree.first_child(x).filter(|&l| f.tree.k(l) == K::NameRef && name_b(f.text(l)) == name_b(name)) else {
                continue;
            };
            if !matches!(cx.sem.resolve_value(lhs, f.text(lhs)), Val::Local(Local::Var(d)) if d == decl) {
                continue;
            }
            if (x < end_at && method_of(f, x) != Some(method)) || in_do_while_with(f, x, end_at) {
                return None;
            }
            // An assignment is visited after what it holds.
            if x < end_at && f.tree.end[x as usize] > last_end {
                last = f.tree.last_child(x);
                last_end = f.tree.end[x as usize];
            }
        }
    }
    last
}

/// Whether one of the two nodes is in the condition of a `do … while` and the other in its body.
fn in_do_while_with(f: &KtFile, a: u32, b: u32) -> bool {
    let (first, second) = (a.min(b), a.max(b));
    std::iter::successors(f.tree.parent_of(first), |&n| f.tree.parent_of(n))
        .find(|&n| f.tree.end[n as usize] > second)
        .is_some_and(|n| f.tree.k(n) == K::DoWhile)
}
