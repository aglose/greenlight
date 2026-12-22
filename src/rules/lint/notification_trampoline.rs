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

use super::intent_null_action::{has_hidden_constructor, is_annotated, is_hidden, is_in_multifile_facade, is_value_class, is_visited, method_of};
use super::types::Typed;
use crate::rules::android::imports;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::solve::is_assignment;
use crate::sem::stub::{DeclKind, Hint};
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
const PENDING_INTENT_COMPAT: &str = "androidx.core.app.PendingIntentCompat";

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
        if !is_visited(f, call) || may_name_java_class(cx, pi_call) {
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
            Val::Local(Local::Var(n)) => return Some(n),
            Val::Local(Local::CtorParam(n)) | Val::NodeMember(n) => return has_field(f, n).then_some(n),
            Val::Member(m) => m.sig,
            Val::Top(sigs) if sigs.len() == 1 => sigs[0].clone(),
            _ => return None,
        },
        K::DotQualified | K::SafeQualified => {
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

/// Whether lint resolves a read of this property to a variable, and not to its getter or to
/// nothing, as where the light class has no such field or constructor.
fn has_field(f: &KtFile, prop: u32) -> bool {
    if is_hidden(f, prop) {
        return false;
    }
    if f.tree.k(prop) == K::ValueParameter {
        return class_of_parameter(f, prop).is_none_or(|c| !has_hidden_constructor(f, c) && (!is_value_class(f, c) || f.has_modifier(prop, Soft::Private)));
    }
    f.tree.k(prop) == K::Property
        && f.has_modifier(prop, Soft::Private)
        && f.tree.child(prop, K::PropertyAccessor).is_none()
        && !is_annotated(f, prop, b"JvmSynthetic")
        && !is_in_multifile_facade(f, prop)
}

/// The class whose primary constructor has the parameter `decl`.
fn class_of_parameter(f: &KtFile, decl: u32) -> Option<u32> {
    let ctor = f.tree.parent_of(decl).filter(|_| f.tree.k(decl) == K::ValueParameter).and_then(|l| f.tree.parent_of(l))?;
    f.tree.parent_of(ctor).filter(|_| f.tree.k(ctor) == K::PrimaryConstructor)
}

/// The assignments to a `var` of a class's primary constructor in the class's `init` blocks: the
/// constructor's body to lint, where the parameter is a variable as any other.
fn init_assignments(f: &KtFile, param: u32) -> Vec<u32> {
    let Some(body) = class_of_parameter(f, param).and_then(|c| f.tree.child(c, K::ClassBody)) else { return Vec::new() };
    let Some(name) = f.name(param).map(name_b) else { return Vec::new() };
    f.tree
        .children(body)
        .filter(|&i| f.tree.k(i) == K::ClassInitializer)
        .flat_map(|i| f.tree.descendants(i))
        .filter(|&x| f.tree.k(x) == K::Binary && is_assignment(f.op_kind(x)))
        .filter(|&x| f.tree.first_child(x).is_some_and(|l| name_b(f.text(unwrap_selector(f, l))) == name))
        .collect()
}

fn is_member_property(f: &KtFile, decl: u32) -> bool {
    f.tree.k(decl) == K::Property && f.tree.parent_of(decl).is_some_and(|p| matches!(f.tree.k(p), K::ClassBody | K::File))
}

/// Whether the `Intent` that `pi_call` is given may name a class lint has the source of: a Java
/// class of the project, which is a class literal that greenlight cannot resolve. As lint's
/// `findIntentConstruction`, it follows a variable to the call it is set to, but to any it is ever
/// set to and not only the last one before `pi_call`. lint reads the third argument of whatever
/// method has four, an extension's receiver being the first and a `suspend` function's continuation
/// the last: of a method that is not `PendingIntent`'s own, any argument may be the `Intent`. Those
/// of `PendingIntentCompat` have five.
fn may_name_java_class(cx: &mut Typed, pi_call: u32) -> bool {
    let f = cx.f;
    let args = cx.for_all_callees(pi_call, |cx, callee| {
        if &*callee.sig.owner == PENDING_INTENT_COMPAT && callee.sig.params.len() == 5 {
            return Some(Vec::new());
        }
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
            // `object : Intent(ctx, X::class.java) {}` is a call to lint, of the superclass's constructor.
            let made = match unwrap_selector(f, v) {
                o if f.tree.k(o) == K::ObjectLiteral => supertype_call(f, o),
                c if f.tree.k(c) == K::Call => Some(c),
                _ => None,
            };
            made.is_some_and(|c| psi::value_args(f, c).any(|a| f.tree.last_child(a).is_some_and(|e| is_unresolved_literal(cx, e))))
        })
    })
}

fn supertype_call(f: &KtFile, object: u32) -> Option<u32> {
    let supertypes = f.tree.child(f.tree.child(object, K::ObjectDeclaration)?, K::SuperTypeList)?;
    f.tree.child(supertypes, K::SuperTypeCallEntry)
}

/// What the variable `e` (`x` or `a.x`) is ever set to: a local variable's initializer and every
/// assignment of it, a parameter's default value (and what an `init` block sets it to), a
/// property's initializer unless lint resolves the property to its getter. `None`: not known.
fn values_of(cx: &mut Typed, e: u32) -> Option<Vec<u32>> {
    let f = cx.f;
    let props = if f.tree.k(e) == K::NameRef {
        match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(decl)) => return Some(local_values(f, decl, f.text(e))),
            Val::Local(Local::CtorParam(decl)) => return Some(field_values(f, decl)),
            Val::Local(Local::Field) => return None,
            Val::Local(_) => return Some(Vec::new()),
            Val::NodeMember(n) => return Some(field_values(f, n)),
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
        values.extend(field_values(f, cx.sem.w.decl(id).node));
    }
    Some(values)
}

/// What a property is set to, if lint may read it: an annotation may be `@JvmField`.
fn field_values(f: &KtFile, prop: u32) -> Vec<u32> {
    if !has_field(f, prop) && f.annotations(prop).next().is_none() {
        return Vec::new();
    }
    let assigned = init_assignments(f, prop).into_iter().filter_map(|x| f.tree.last_child(x));
    psi::initializer(f, prop).into_iter().chain(assigned).collect()
}

fn local_values(f: &KtFile, decl: u32, name: &[u8]) -> Vec<u32> {
    let mut values: Vec<u32> = psi::initializer(f, decl).into_iter().collect();
    let around = f.tree.parent_of(decl).filter(|&p| f.tree.k(p) != K::DestructuringDeclaration);
    let Some(scope) = around.or_else(|| f.tree.parent_of(f.tree.parent_of(decl)?)) else { return values };
    for x in f.tree.end[decl as usize]..f.tree.end[scope as usize] {
        if assigned_to(f, x, name).is_some() {
            values.extend(f.tree.last_child(x));
        }
    }
    values
}

/// The variable `name` on the left of the assignment `x` (of any operator). UAST has no node for
/// an annotation, but for parentheses and for a label: with those lint sees no variable there.
fn assigned_to(f: &KtFile, x: u32, name: &[u8]) -> Option<u32> {
    if f.tree.k(x) != K::Binary || !is_assignment(f.op_kind(x)) {
        return None;
    }
    let mut left = f.tree.first_child(x)?;
    while f.tree.k(left) == K::Annotated {
        left = f.tree.last_child(left)?;
    }
    (f.tree.k(left) == K::NameRef && name_b(f.text(left)) == name_b(name)).then_some(left)
}

/// Whether `expr` is a class literal (`X::class`, `X::class.java`) whose class is not known to be
/// a Kotlin class of the project, a library's or a type parameter.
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
        t => !ty::fq_of(&t).is_some_and(|fq| cx.sem.class(fq).is_some() && is_certain_name(cx, e, name, fq)),
    }
}

/// Whether `name`, written at `at`, means the class `fq` also if the file's package has Java
/// classes, which greenlight does not see and which hide what a star import or a default one
/// gives: an import, the package itself, a class around `at` or the whole name gives it.
fn is_certain_name(cx: &mut Typed, at: u32, name: &str, fq: &str) -> bool {
    let f = cx.f;
    let first = name.split('.').next().unwrap_or(name).trim().trim_matches('`');
    let explicit = imported(f, first.as_bytes()).map(String::from_utf8_lossy);
    let path = explicit.as_deref().map_or_else(|| in_package(&String::from_utf8_lossy(package_name(f)), first), str::to_string);
    if let Some(id) = cx.sem.classifier(&path) {
        // What a typealias stands for may be such a name again.
        let decl = cx.sem.w.decl(id);
        let package = &cx.sem.w.files[id.0 as usize].package;
        return decl.kind != DeclKind::TypeAlias || matches!(&decl.ret, Hint::Text(t) if **t == *fq || in_package(package, t) == fq);
    }
    if name == fq || explicit.is_some() {
        return true;
    }
    let ctx = cx.sem.node_ctx(at);
    let found = cx.sem.resolve_text(first, &ctx);
    let outer = ty::fq_of(&found).and_then(|fq| fq.strip_suffix(first)?.strip_suffix('.'));
    outer.is_some_and(|o| cx.sem.class(o).is_some() && !imports(f).any(|i| i.star && i.path == o.as_bytes()))
}

fn in_package(package: &str, name: &str) -> String {
    if package.is_empty() { name.to_string() } else { format!("{package}.{name}") }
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
/// source's: around a `do … while` (its condition first) and in the methods of a local class. Nor
/// is a constructor's parameter followed that an `init` block sets before.
fn find_last_assignment(cx: &mut Typed, decl: u32, name: &[u8], end_at: u32) -> Option<u32> {
    let f = cx.f;
    let method = method_of(f, end_at)?;
    if f.tree.k(method) == K::ClassInitializer && init_assignments(f, decl).into_iter().any(|x| x < end_at) {
        return None;
    }
    let mut last = psi::initializer(f, decl);
    if decl > method {
        let mut last_end = 0;
        for x in f.tree.end[decl as usize]..f.tree.end[method as usize] {
            if x < end_at && f.tree.end[x as usize] > end_at {
                continue;
            }
            let Some(lhs) = assigned_to(f, x, name) else {
                continue;
            };
            if !matches!(cx.sem.resolve_value(lhs, f.text(lhs)), Val::Local(Local::Var(d)) if d == decl) {
                continue;
            }
            if (x < end_at && (method_of(f, x) != Some(method) || !is_visited(f, x))) || in_do_while_with(f, x, end_at) {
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
