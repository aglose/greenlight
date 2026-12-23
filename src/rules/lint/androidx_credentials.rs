//! Androidx credentials lint: the check that ships inside its AAR (1.7.0-alpha03,
//! `CredentialManagerIssueRegistry`).
//!
//! Source: androidx `credentials/credentials-lint` (`CredentialManagerMutableContextDetector`).
//! Issue:
//! - CredManMutableContext: a call of `getCredential`, `getCredentialAsync`, `createCredential` or
//!   `createCredentialAsync` that resolves to a member of `androidx.credentials.CredentialManager`
//!   itself, whose argument for the parameter `context` is of a class that is no
//!   `MutableContextWrapper`; at the argument.
//!
//! The class is the argument's by its type where it stands, smart casts applied. Where the argument
//! is a reference to a variable with an initializer (a local variable, a parameter with a default, a
//! property lint has as a field: `androidx_lifecycle_testing::is_field`), the initializer's type
//! comes first: `val context: Context = MutableContextWrapper(activity)` is right, and stays so when
//! another value is assigned later. What another variable was initialized with is not asked.
//!
//! The library's abstract methods have no parameter names in their class file, so lint finds no
//! `context` in a call of the two `Async` ones and never reports them.
//!
//! The detector of androidx's main branch leaves out backup agents and requests with restore
//! credentials only; no released lint.jar does (`upstream`).
//!
//! Where the type of the argument or of the initializer is not certain, nothing is reported: an
//! `if`, `when` or `try` (lint has the common superclass, or the type expected there), a type
//! parameter, and a value the code before it checks for a type that the resolver does not say it has
//! (`smart_casts`).

use super::androidx_lifecycle_testing::{hiding_names, is_field, is_surely_visited, joined, may_be_java, qualified, Access};
use super::androidx_navigation_compose::{callee_name_node, function};
use super::composable_state_flow_value::inherits;
use super::compose_coroutine_creation::may_name;
use super::smart_casts;
use super::types::{Callee, Typed};
use crate::java::{is_java_identifier_part, is_java_identifier_start};
use crate::rules::prelude::*;
use crate::sem::infer::{Cand, Qual, Val};
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, Local, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static CRED_MAN_MUTABLE_CONTEXT: RuleMeta = RuleMeta {
    id: "CredManMutableContext",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&CRED_MAN_MUTABLE_CONTEXT];

pub static UNPORTED: &[(&str, &str)] = &[];

const MANAGER: &str = "androidx.credentials.CredentialManager";
const CONTEXT: &str = "android.content.Context";
const MUTABLE: &str = "android.content.MutableContextWrapper";

/// A finding's message, unless a class it goes by is a Java one (`joined` names).
const FOUND: u16 = 1;

/// The detector's `getApplicableMethodNames()`.
const NAMES: &[&[u8]] = &[b"getCredential", b"getCredentialAsync", b"createCredential", b"createCredentialAsync"];

#[derive(Default)]
pub struct Check;

/// The index of the callee's parameter `context`, if it is a member of `CredentialManager` and
/// lint knows the parameter's name.
fn context_parameter(callee: &Callee) -> Option<usize> {
    let sig = &callee.sig;
    if sig.kind != SigKind::Fun || !sig.member || &*sig.owner != MANAGER || (sig.decl.is_none() && sig.name.ends_with("Async")) {
        return None;
    }
    sig.params.iter().position(|p| &*p.name == "context")
}

/// The argument for the `context` of every method the call may be of.
fn context_argument(cx: &mut Typed, call: u32) -> Option<u32> {
    let callees = cx.callees_rc(call).ok()?;
    let mut found = None;
    for callee in callees.iter() {
        let index = context_parameter(callee)?;
        // An overload without a parameter of an argument's name is not the one.
        let Some(arguments) = cx.arguments(call, callee) else { continue };
        let argument = arguments.into_iter().find(|&(_, i)| i == index)?.0;
        if found.is_some_and(|f| f != argument) {
            return None;
        }
        found = Some(argument);
    }
    found
}

/// Whether the call may be of a method the compiler makes for `: CredentialManager by manager`,
/// which is a member of the class that delegates.
fn may_be_delegated(cx: &mut Typed, call: u32) -> bool {
    let receivers = match cx.sem.call_receiver(call) {
        Some(receiver) => vec![cx.sem.type_of(receiver)],
        None => smart_casts::implicit_receivers(cx, call),
    };
    receivers.iter().filter_map(ty::fq_of).any(|fq| {
        let lin = cx.sem.lin(fq);
        lin.items.iter().filter_map(ty::fq_of).any(|c| matches!(cx.sem.class(c), Some(Cls::Proj(id)) if cx.sem.w.decl(id).flags & flag::DELEGATES != 0))
    })
}

/// What `UVariable.uastInitializer` is of the variable a reference resolves to.
enum Initializer {
    /// The reference is not of a variable, or of one without an initializer.
    None,
    Is(u32),
    Unknown,
}

/// The initializer of a property, or the default value of a parameter.
fn initializer_of(f: &KtFile, node: u32) -> Initializer {
    let value = match f.tree.k(node) {
        K::Property => initializer(f, node),
        K::ValueParameter if f.own_token(node, T::Eq).is_some() => f.tree.last_child(node),
        _ => None,
    };
    value.map_or(Initializer::None, Initializer::Is)
}

/// The default value of the parameter a constructor's `val` is, in another file.
fn constructor_default(cx: &Typed, sig: &Sig) -> Initializer {
    let without = sig.decl.is_some_and(|(file, decl)| {
        let decls = &cx.sem.w.files[file as usize].decls;
        let class = decls.get(decls[decl as usize].parent as usize);
        let constructor = class.and_then(|c| c.children.iter().map(|&k| &decls[k as usize]).find(|d| d.kind == DeclKind::Ctor));
        constructor.is_some_and(|c| c.params.iter().any(|p| p.name == sig.name && !p.has_default))
    });
    if without {
        Initializer::None
    } else {
        Initializer::Unknown
    }
}

fn initializer_of_property(cx: &mut Typed, sig: &Sig) -> Initializer {
    let node = cx.sem.node_of_sig(sig);
    // A constructor's `val` is the parameter.
    if sig.flags & flag::CTOR_PROP != 0 {
        return match node {
            Some(n) => initializer_of(cx.f, n),
            None => constructor_default(cx, sig),
        };
    }
    match (is_field(cx, sig, Access::Read), node) {
        (Some(false), _) => Initializer::None,
        (Some(true), Some(n)) => initializer_of(cx.f, n),
        (Some(true), None) if sig.decl.is_none() => Initializer::None,
        _ => Initializer::Unknown,
    }
}

/// The initializer of the variable an argument refers to. `x!!`, `(x)` and `this` are no references
/// to UAST; an annotation leaves no element of its own.
fn referenced_initializer(cx: &mut Typed, arg: u32) -> Initializer {
    let f = cx.f;
    let tree = f.tree;
    let of_sigs = |cx: &mut Typed, sigs: &[std::sync::Arc<Sig>]| match sigs {
        [sig, ..] if sig.member || sigs.len() == 1 => initializer_of_property(cx, sig),
        _ => Initializer::Unknown,
    };
    match tree.k(arg) {
        K::Annotated => tree.last_child(arg).map_or(Initializer::Unknown, |e| referenced_initializer(cx, e)),
        K::NameRef => match cx.sem.resolve_value(arg, f.text(arg)) {
            Val::Local(Local::Var(n) | Local::CtorParam(n)) => initializer_of(f, n),
            Val::Local(Local::It(_)) | Val::Classifier(_) => Initializer::None,
            Val::Member(m) => initializer_of_property(cx, &m.sig),
            Val::Top(sigs) => of_sigs(cx, &sigs),
            _ if cx.sem.implicit_java_accessor(arg, false).is_some() => Initializer::None,
            _ => Initializer::Unknown,
        },
        K::DotQualified | K::SafeQualified => {
            let Some((receiver, selector)) = qualified_parts(f, arg) else { return Initializer::Unknown };
            if tree.k(selector) != K::NameRef || cx.getter(selector).is_some() {
                return Initializer::None;
            }
            // `a.b.App`, an object.
            if matches!(cx.sem.qualifier(arg), Qual::Class(_)) {
                return Initializer::None;
            }
            match cx.sem.selector_props(receiver, selector) {
                Ok(sigs) if !sigs.is_empty() => of_sigs(cx, &sigs),
                _ => Initializer::Unknown,
            }
        }
        _ => Initializer::None,
    }
}

/// The type of the property a Java getter is: what the project's override of it returns, where
/// there is one.
fn getter_type(cx: &mut Typed, getter: &Cand) -> Ty {
    let members = getter.recv.as_ref().map(|r| cx.sem.members(r, &getter.sig.name).0).unwrap_or_default();
    let read = members.iter().find(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty()).filter(|m| m.sig.decl.is_some());
    read.map_or_else(|| ty::subst(&getter.sig.ret, &getter.env), |m| ty::subst(&m.sig.ret, &m.env))
}

/// Whether lint finds a class by its qualified name: not one with a space or the like in it, nor one
/// with a `$` inside, which stands before a nested class (``class `Main Test` : Activity()``).
fn is_found(fq: &str) -> bool {
    fq.split('.').all(|name| name.chars().next().is_some_and(is_java_identifier_start) && name.chars().all(|c| is_java_identifier_part(c) && c != '$'))
}

/// Whether a call's type may be an error to the compiler where it is one of its type parameters:
/// an argument has no type, as `fr: Fragment` with two star imports that have a `Fragment`
/// (`with(fr) { activity }`).
fn may_be_error(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let generic = cx.sem.call_cands_rc(call).is_ok_and(|c| c.iter().any(|c| matches!(c.sig.ret, Ty::Param { .. })));
    let arguments = value_args(f, call).filter_map(|a| arg_expression(f, a)).filter(|&a| !matches!(f.tree.k(a), K::Lambda | K::Fun | K::CallableRef));
    generic && arguments.into_iter().any(|a| cx.sem.type_of(a) == Ty::Unknown)
}

/// The class of an expression's type: its qualified name (`null` for an object expression's, as in
/// the message), and whether it is a `MutableContextWrapper`. `None`: not certain.
fn class_of(cx: &mut Typed, e: u32) -> Option<(String, bool)> {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    match tree.k(e) {
        K::ObjectLiteral => {
            let object = tree.child(e, K::ObjectDeclaration)?;
            let (supers, complete) = cx.sem.node_supers(object);
            let mut mutable = false;
            for fq in supers.iter().filter_map(ty::fq_of) {
                mutable |= inherits(cx, fq, MUTABLE)?;
            }
            return complete.then(|| ("null".to_string(), mutable));
        }
        K::NameRef | K::This | K::DotQualified | K::SafeQualified | K::Call | K::ArrayAccess | K::BinaryWithType => {}
        K::Postfix if f.op_kind(e) == T::ExclExcl => {}
        _ => return None,
    }
    if tree.descendants(e).chain([e]).any(|n| tree.k(n) == K::Call && may_be_error(cx, n)) {
        return None;
    }
    // `applicationContext` and `context!!`, the getter of a `this`.
    let name = if tree.k(e) == K::Postfix { deparenthesize(f, tree.first_child(e)?) } else { e };
    let getter = if tree.k(name) == K::NameRef { cx.sem.implicit_java_accessor(name, false) } else { None };
    let declared = match getter {
        Some(getter) => getter_type(cx, &getter),
        None => cx.sem.type_of(e),
    };
    let t = match cx.sem.flow_type(e).ty {
        Ty::Unknown => declared.clone(),
        t => t,
    };
    let Ty::Class { fq, .. } = &t else { return None };
    // What the expression asks inside counts too (`run { if (q == null) q!! else … }`), but for a
    // cast that nothing comes after (`(activity as Host).context`).
    let parts = [K::Lambda, K::ValueArgument, K::Binary, K::If, K::When, K::Try, K::ArrayAccess];
    let end = if tree.descendants(e).any(|n| parts.contains(&tree.k(n))) { tree.end[e as usize] - 1 } else { e };
    let before = smart_casts::checked(cx, end);
    let aliased = smart_casts::may_be_aliased(f, e);
    for c in &before {
        // Said of another value, or no news. The compiler goes by a cast that cannot succeed too.
        let same = aliased || ty::fq_of(&declared).is_some() && ty::fq_of(&declared) == ty::fq_of(&c.value);
        let news = smart_casts::overlap(cx, &declared, &c.value) && (same || smart_casts::overlap(cx, &declared, &c.ty));
        if news && ty::fq_of(&c.ty).is_none_or(|checked| inherits(cx, fq, checked) != Some(true)) {
            return None;
        }
    }
    let news = smart_casts::may_be_retyped(cx, end, Some(e), &before) || smart_casts::may_be_assigned(cx, end, e) || smart_casts::may_be_null(cx, end, e);
    if news || !is_found(fq) || inherits(cx, fq, CONTEXT) != Some(true) {
        return None;
    }
    let mutable = inherits(cx, fq, MUTABLE)?;
    Some((fq.to_string(), mutable))
}

/// `class_of` for an initializer, where `x ?: return` is of the type of `x`. `x!!` is of the type
/// the variable is declared with, by lint's answers; that is left alone.
fn class_of_initializer(cx: &mut Typed, e: u32) -> Option<(String, bool)> {
    let f = cx.f;
    let e = deparenthesize(f, e);
    if f.tree.k(e) == K::Postfix {
        return None;
    }
    if f.tree.k(e) == K::Binary && f.op_kind(e) == T::Elvis && matches!(f.tree.k(f.tree.last_child(e)?), K::Return | K::Throw | K::Break | K::Continue) {
        return class_of(cx, f.tree.first_child(e)?);
    }
    class_of(cx, e)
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
        if !may_name(cx.imports(), f.text(callee), NAMES) || !is_surely_visited(f, call) || cx.sem.class(MANAGER).is_none() {
            return;
        }
        if function(cx, call).is_none() || may_be_delegated(cx, call) {
            return;
        }
        let Some(argument) = context_argument(cx, call) else { return };
        let class = match referenced_initializer(cx, argument) {
            Initializer::Is(e) if f.tree.k(deparenthesize(f, e)) != K::Null => class_of_initializer(cx, e),
            Initializer::Unknown => None,
            _ => class_of(cx, argument),
        };
        if let Some((fq, false)) = class {
            let name = fq.rsplit('.').next().unwrap_or(&fq);
            // An annotation on the argument is not in lint's location.
            let argument = std::iter::successors(Some(argument), |&a| f.tree.last_child(a).filter(|_| f.tree.k(a) == K::Annotated)).last().unwrap_or(argument);
            let message = format!("Use a `MutableContextWrapper` instead of a raw `{name}` for credential operations to properly handle activity configuration changes.");
            let mut names = hiding_names(cx);
            // The superclasses' too, in the files that may name them.
            let lin = cx.sem.lin(&fq);
            for (package, class) in lin.items.iter().filter_map(ty::fq_of).filter_map(|c| c.rsplit_once('.')) {
                let naming = cx.sem.w.files.iter().filter(|f| f.imports.iter().any(|i| i.star && &*i.path == package));
                names.extend(naming.map(|f| qualified(&f.package, class)));
            }
            out.fact(FOUND, call, f.span(argument).0, message.as_bytes(), &joined(names), b"", 0);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        for found in p.own(FOUND) {
            if !may_be_java(p, p.s(found.b)) {
                out.report(&CRED_MAN_MUTABLE_CONTEXT, found, String::from_utf8_lossy(p.s(found.a)));
            }
        }
    }
}
