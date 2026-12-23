//! Androidx navigation-compose lint: the checks that ship inside navigation-compose's AAR
//! (2.10.2, `NavigationComposeIssueRegistry`).
//!
//! Source: androidx `navigation/navigation-compose-lint`
//! (`ComposableDestinationInComposeScopeDetector`, `UnrememberedGetBackStackEntryDetector`).
//! Issues:
//! - ComposableDestinationInComposeScope, ComposableNavGraphInComposeScope: a call named
//!   `composable` or `navigation` that resolves to a function of package
//!   `androidx.navigation.compose`, in composition (`composable::in_composition`);
//! - UnrememberedGetBackStackEntry: a call named `getBackStackEntry` that resolves to a function
//!   of package `androidx.navigation`, in composition, or in a lambda passed to Compose's
//!   `remember` when none of that call's arguments is a `NavBackStackEntry` (in a composable or
//!   not).
//!
//! The registry's WrongStartDestinationType, MissingSerializableAnnotation and
//! MissingKeepAnnotation are `androidx_navigation`'s.
//!
//! The package is the one of the file that declares the function (`isInPackageName`), so a member
//! of a class counts, and so do the project's own functions in one of the two packages. Each
//! finding is at the callee's name.
//!
//! An argument of `remember` is a `NavBackStackEntry` by its type where it stands, smart casts
//! applied, nullable or not; not by a supertype (`LifecycleOwner`) or a type parameter's bound. A
//! spread array is none. Where an argument's type is not known, nothing is reported; nor where the
//! code before the call checks for a type by which the call may be of another function, or an
//! argument may be an entry (`smart_casts`).
//!
//! The first detector goes by the method's JVM name: a project's own `composable` that has another
//! (`@JvmName`, an `internal` member) is a `navigation` to it. Such a function is left to lint.
//!
//! The lint.jars of navigation-compose 2.9 and before end the walk up at every lambda, passed to an
//! inline function or not. Whether a library function takes a composable lambda they read from its
//! Kotlin metadata: not at all for an inline `composable<T>`, nor where the metadata is newer than
//! the lint.jar knows. Where the library is not known to be 2.10's, a call whose answer depends on
//! either is left to lint. The first of them (2.4) take any `remember` for a right one and have
//! another message: before 2.7, no `getBackStackEntry` is reported.

use super::androidx_navigation::package_of_owner;
use super::composable::{boundary, Boundary};
use super::composable_state_flow_value::inherits;
use super::compose_coroutine_creation::may_name;
use super::smart_casts;
use super::types::{Callee, Origin as AnnotationOrigin, Typed};
use crate::rules::prelude::*;
use crate::sem::solve::Value;
use crate::sem::stub::flag;
use crate::sem::ty::{self, Null, Ty};
use crate::sem::SigKind;

pub const IMPLEMENTED: bool = true;

pub static COMPOSABLE_DESTINATION_IN_COMPOSE_SCOPE: RuleMeta = RuleMeta {
    id: "ComposableDestinationInComposeScope",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static COMPOSABLE_NAV_GRAPH_IN_COMPOSE_SCOPE: RuleMeta = RuleMeta {
    id: "ComposableNavGraphInComposeScope",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static UNREMEMBERED_GET_BACK_STACK_ENTRY: RuleMeta = RuleMeta {
    id: "UnrememberedGetBackStackEntry",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&COMPOSABLE_DESTINATION_IN_COMPOSE_SCOPE, &COMPOSABLE_NAV_GRAPH_IN_COMPOSE_SCOPE, &UNREMEMBERED_GET_BACK_STACK_ENTRY];

pub static UNPORTED: &[(&str, &str)] = &[];

const COMPOSE_PACKAGE: &str = "androidx.navigation.compose";
const NAVIGATION_PACKAGE: &str = "androidx.navigation";
const RUNTIME_PACKAGE: &str = "androidx.compose.runtime";
const NAV_BACK_STACK_ENTRY: &str = "androidx.navigation.NavBackStackEntry";
/// Classes navigation-compose has from a version on.
const SINCE_2_7: &str = "androidx.navigation.compose.ComposeNavGraphNavigator";
const SINCE_2_10: &str = "androidx.navigation.compose.DefaultNavTransitions";

/// The two detectors' `getApplicableMethodNames()`.
const NAMES: &[&[u8]] = &[b"composable", b"navigation", b"getBackStackEntry"];

#[derive(Default)]
pub struct Check;

/// The name a call's callee is written with.
pub(super) fn callee_name_node(f: &KtFile, call: u32) -> Option<u32> {
    f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)
}

/// Whether lint visits a call: UAST has no element for the guard of a `when` branch (`is A if …`),
/// nor for the callee of a call where that is more than a name (`….getBackStackEntry("a")()`).
pub(super) fn is_visited(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    let mut cur = call;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::WhenGuard => return false,
            K::Call if tree.first_child(p) == Some(cur) => return false,
            _ => cur = p,
        }
    }
    true
}

/// Whether `callee` takes the arguments of the call, going by their classes. `None`: not known.
pub(super) fn takes(cx: &mut Typed, call: u32, callee: &Callee) -> Option<bool> {
    let Some(args) = cx.arguments(call, callee) else { return Some(false) };
    let mut known = true;
    for (e, i) in args {
        let parameter = ty::subst(&callee.sig.params[i].ty, &callee.env);
        let lambda = matches!(cx.f.tree.k(deparenthesize(cx.f, e)), K::Lambda | K::Fun | K::CallableRef);
        let class = match &parameter {
            Ty::Class { fq, null: Null::Nullable, .. } if &**fq == "kotlin.Any" => continue,
            _ if lambda && ty::fn_parts(&parameter).is_some() => continue,
            Ty::Class { fq, .. } => Some(fq.to_string()),
            Ty::Param { .. } => None,
            Ty::Unknown => {
                known = false;
                continue;
            }
        };
        // `*values` is an array of what the parameter takes.
        if cx.f.tree.parent_of(e).is_some_and(|a| cx.f.tree.k(a) == K::ValueArgument && cx.f.own_token(a, T::Mul).is_some()) {
            known = false;
            continue;
        }
        let value = match (cx.sem.value_of(e), &parameter) {
            (Value::Ty(t), _) => ty::fq_of(&t).map(str::to_string),
            (Value::Ilt, _) => Some("kotlin.Int".to_string()),
            (Value::Null, Ty::Class { null: Null::Nullable, .. }) => continue,
            (Value::Null, Ty::Class { null: Null::NotNull, .. }) => return Some(false),
            _ => None,
        };
        match (value, class) {
            (None, _) => known = false,
            (Some(_), None) => {}
            (Some(value), Some(class)) => match inherits(cx, &value, &class) {
                Some(true) => {}
                Some(false) => return Some(false),
                None => known = false,
            },
        }
    }
    known.then_some(true)
}

/// Whether a project function's JVM name is not the one it is written with, or not known to be:
/// an `internal` member's is mangled, `@JvmName` gives another.
fn is_renamed(cx: &mut Typed, callee: &Callee) -> bool {
    if callee.sig.decl.is_none() {
        return false;
    }
    if callee.sig.member && callee.sig.flags & flag::INTERNAL != 0 {
        return true;
    }
    let Some(context) = cx.context(callee) else { return true };
    let Some(infos) = cx.relevant(&context, &["kotlin.jvm.JvmName"]) else { return true };
    infos.iter().any(|i| i.origin == AnnotationOrigin::Method && !i.inherited)
}

/// The function a call means: its name and the package it is declared in. `None`: not known, or
/// no function. Where the arguments fit no overload, or may fit none of several, lint may resolve
/// the call to nothing, or to a function of the same name from another scope (the oracle).
pub(super) fn function(cx: &mut Typed, call: u32) -> Option<(Box<str>, String)> {
    let callees = cx.callees_rc(call).ok()?;
    if smart_casts::may_rebind(cx, call) {
        return None;
    }
    let mut taken = false;
    for c in callees.iter() {
        match takes(cx, call, c) {
            Some(takes) => taken |= takes,
            None => taken |= callees.len() == 1,
        }
    }
    if !taken {
        return None;
    }
    cx.for_all_callees(call, |cx, c| {
        // No call sees a function `@Deprecated` at level `HIDDEN`.
        if c.sig.kind != SigKind::Fun || c.sig.flags & flag::HIDDEN != 0 {
            return None;
        }
        let package = if c.sig.member { package_of_owner(cx, &c.sig.owner) } else { c.sig.owner.to_string() };
        if package == COMPOSE_PACKAGE && is_renamed(cx, c) {
            return None;
        }
        Some((c.sig.name.clone(), package))
    })
}

/// The call a lambda is an argument of, as its UAST parent is: not through a label or
/// parentheses, but an annotation (`@Suppress("x") { … }`) leaves no element of its own.
fn call_of_argument(f: &KtFile, lambda: u32) -> Option<u32> {
    let tree = f.tree;
    let mut top = lambda;
    let mut parent = tree.parent_of(top)?;
    while tree.k(parent) == K::Annotated {
        top = parent;
        parent = tree.parent_of(top)?;
    }
    let call = match tree.k(parent) {
        K::LambdaArgument => tree.parent_of(parent)?,
        K::ValueArgument => tree.parent_of(tree.parent_of(parent)?)?,
        _ => return None,
    };
    (tree.k(call) == K::Call).then_some(call)
}

/// Whether a call is of a `remember` declared in Compose's runtime package. `None`: not known.
fn is_remember(cx: &mut Typed, call: u32) -> Option<bool> {
    let Some(callee) = callee_name_node(cx.f, call) else { return Some(false) };
    let text = cx.f.text(callee);
    if !may_name(cx.imports(), text, &[b"remember"]) {
        return Some(false);
    }
    let (name, package) = function(cx, call)?;
    Some(&*name == "remember" && package == RUNTIME_PACKAGE)
}

/// Whether an argument of `remember` is a `NavBackStackEntry` by its type. `None`: not known.
fn is_entry(cx: &mut Typed, arg: u32) -> Option<bool> {
    let f = cx.f;
    // `*keys` is the array.
    if f.own_token(arg, T::Mul).is_some() {
        return Some(false);
    }
    let e = arg_expression(f, arg)?;
    if matches!(f.tree.k(deparenthesize(f, e)), K::Lambda | K::Fun | K::CallableRef | K::ClassLiteral) {
        return Some(false);
    }
    // The type where it stands, or the declared one where no smart cast can make an entry of it.
    let (t, flow) = match cx.sem.flow_type(e).ty {
        Ty::Unknown => (cx.sem.type_of(e), false),
        t => (t, true),
    };
    let fq = ty::fq_of(&t)?.to_string();
    if fq == NAV_BACK_STACK_ENTRY {
        return Some(true);
    }
    (inherits(cx, NAV_BACK_STACK_ENTRY, &fq) == Some(false) || (flow && !may_be_smart_cast(cx, e, &t))).then_some(false)
}

/// Whether the code before `e`, declared a `declared`, checks for a type by which it may be an
/// entry, in a way the flow may not follow (`(e is NavBackStackEntry).not()`, `if (this@Screen is
/// Impl)` and then `owner`).
fn may_be_smart_cast(cx: &mut Typed, e: u32, declared: &Ty) -> bool {
    let checked = smart_casts::checked(cx, e);
    let entry = |t: &Ty| ty::fq_of(t).is_none_or(|fq| fq == NAV_BACK_STACK_ENTRY);
    checked.iter().any(|c| entry(&c.ty) && smart_casts::overlap(cx, declared, &c.value)) || smart_casts::may_be_retyped(cx, e, Some(e), &checked)
}

/// `isNotRememberedWithKeys(NavBackStackEntry)` for a call whose walk up ends at `boundary`.
/// `None`: not known.
fn is_not_remembered_with_entry(cx: &mut Typed, boundary: Boundary) -> Option<bool> {
    let Boundary { composable, lambda, .. } = boundary;
    let f = cx.f;
    let Some(remember) = lambda.and_then(|l| call_of_argument(f, l)) else { return Some(composable) };
    if !is_remember(cx, remember)? {
        return Some(composable);
    }
    let mut known = true;
    for arg in value_args(f, remember) {
        match is_entry(cx, arg) {
            Some(true) => return Some(false),
            Some(false) => {}
            None => known = false,
        }
    }
    known.then_some(true)
}

/// Whether the walk up ends at `boundary`, composable or not, in 2.10's lint.jar and may not in an
/// older one.
fn needs_2_10(cx: &mut Typed, boundary: Boundary) -> bool {
    let f = cx.f;
    let sure = |c: &Callee| c.sig.decl.is_some() || (&*c.sig.owner == COMPOSE_PACKAGE && c.sig.flags & flag::INLINE == 0);
    let argument = |cx: &mut Typed, call| cx.for_all_callees(call, |_, c| Some(sure(c))) != Some(true);
    boundary.inlined || (boundary.composable && boundary.lambda.and_then(|l| call_of_argument(f, l)).is_some_and(|call| argument(cx, call)))
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(callee) = callee_name_node(f, call) else { return };
        if !may_name(cx.imports(), f.text(callee), NAMES) || !is_visited(f, call) {
            return;
        }
        let Some((name, package)) = function(cx, call) else { return };
        let (issue, message) = match (&*name, &*package) {
            ("composable", COMPOSE_PACKAGE) => (&COMPOSABLE_DESTINATION_IN_COMPOSE_SCOPE, "Using composable inside of a compose scope"),
            ("navigation", COMPOSE_PACKAGE) => (&COMPOSABLE_NAV_GRAPH_IN_COMPOSE_SCOPE, "Using navigation inside of a compose scope"),
            ("getBackStackEntry", NAVIGATION_PACKAGE) => {
                (&UNREMEMBERED_GET_BACK_STACK_ENTRY, "Calling getBackStackEntry during composition without using `remember` with a NavBackStackEntry key")
            }
            _ => return,
        };
        if package == NAVIGATION_PACKAGE && cx.sem.class(SINCE_2_7).is_none() {
            return;
        }
        let Some(boundary) = boundary(cx, call) else { return };
        let reported = if package == COMPOSE_PACKAGE { Some(boundary.composable) } else { is_not_remembered_with_entry(cx, boundary) };
        if reported == Some(true) && (cx.sem.class(SINCE_2_10).is_some() || !needs_2_10(cx, boundary)) {
            out.report(issue, call, f.span(callee).0, message);
        }
    }
}
