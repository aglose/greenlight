//! androidx Compose runtime lint's `ProduceStateDetector`.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint/ProduceStateDetector.kt
//! Issues:
//! - ProduceStateDoesNotAssignValue: produceState calls should assign `value` inside the
//!   producer lambda (kotlin-semantic)
//!
//! A call that resolves to a top-level `produceState` of `androidx.compose.runtime` (by name, an
//! aliased import, or qualified with the package), reported at the callee's name when nothing in
//! the expression passed for its `producer` parameter (all of it: nested lambdas, local
//! functions, anonymous objects) does one of:
//!
//! - `++`/`--` (prefix or postfix) on an operand whose right-most name is `value` (by name only:
//!   a local `var value` counts too);
//! - `=`, `+=`, … to a target whose right-most name is `value` and that resolves to a property of
//!   a class that is or inherits from `MutableState` (not a local, a top-level property, or the
//!   `value` of a class that is a `State` only);
//! - call a declaration one of whose parameters, an extension receiver included, has a type that
//!   is or inherits from `ProduceStateScope` (a type parameter by its bounds), or is exactly
//!   `MutableState` (nullable or not; not a subtype such as `SnapshotMutableState`, nor a
//!   `vararg`). Calling a value of function type is `FunctionN.invoke`, whose parameters are
//!   generic. Operators (`a[b]`, `a + b`, `a in b`, `-a`, `a += b`), infix calls and the
//!   `componentN` calls of a destructuring declaration are not calls to lint and are not looked
//!   at; an `invoke` operator call (`h(this)`) is.
//!
//! A `value` qualified with a package is a top-level property; with a project `object`, that
//! object's. A call to a function with context receivers (parameters to lint, not to
//! greenlight's signature) is not known.
//!
//! Unknown is silent: a call that does not resolve (lint skips the calls it cannot resolve, and
//! reports), a parameter type that is not known, a `value` target whose declaration is not
//! known, leave the `produceState` call unreported. Known gaps (lint reports, greenlight does not):
//! a supertype constructor call (`object : Base() {}`, a local class's `: Base()`) and
//! constructor delegation, whose constructors greenlight does not resolve; calls of a lambda's
//! value such as `this()`, and other calls the resolver does not name.

use super::composable_state_flow_value::inherits;
use super::types::Typed;
use crate::rules::android::imports;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, Mem, Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static PRODUCE_STATE_DOES_NOT_ASSIGN_VALUE: RuleMeta = RuleMeta {
    id: "ProduceStateDoesNotAssignValue",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&PRODUCE_STATE_DOES_NOT_ASSIGN_VALUE];

pub static UNPORTED: &[(&str, &str)] = &[];

const RUNTIME: &str = "androidx.compose.runtime";
const PRODUCE_STATE: &[u8] = b"produceState";
const PRODUCE_STATE_FQ: &[u8] = b"androidx.compose.runtime.produceState";
const MUTABLE_STATE: &str = "androidx.compose.runtime.MutableState";
const PRODUCE_STATE_SCOPE: &str = "androidx.compose.runtime.ProduceStateScope";
const MESSAGE: &str = "produceState calls should assign `value` inside the producer lambda";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        let f = cx.f;
        // Every way of calling it names it in the file: the call, its import, or its alias's.
        if !out.is_enabled(&PRODUCE_STATE_DOES_NOT_ASSIGN_VALUE) || !f.src.windows(PRODUCE_STATE.len()).any(|w| w == PRODUCE_STATE) {
            return;
        }
        let mut names: Vec<&[u8]> = vec![PRODUCE_STATE];
        for i in imports(f) {
            if let Some(alias) = i.alias.filter(|_| i.path == PRODUCE_STATE_FQ) {
                if !names.contains(&alias) {
                    names.push(alias);
                }
            }
        }
        let calls: Vec<u32> = f.tree.descendants(0).filter(|&n| f.tree.k(n) == K::Call && psi::callee_name(f, n).is_some_and(|c| names.contains(&c))).collect();
        for call in calls {
            check_call(cx, call, out);
        }
    }
}

fn check_call(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(callee) = f.tree.first_child(call) else { return };
    // The expression passed for `producer`, the same for every declaration the call can mean.
    // The resolver's candidates can include an overload the arguments do not fit: a
    // `produceState` with a parameter no argument is passed for (`produceState(0, { })` is not
    // `produceState(initialValue, key1, producer)`) is not the one called.
    let Ok(callees) = cx.callees(call) else { return };
    let mut producer: Option<Option<u32>> = None;
    for c in &callees {
        let sig = &c.sig;
        let x = if sig.kind != SigKind::Fun || sig.member || &*sig.owner != RUNTIME || &*sig.name != "produceState" {
            None
        } else {
            let Some(args) = cx.arguments(call, c) else { return };
            let fits = sig.params.iter().enumerate().all(|(i, p)| p.vararg || p.has_default || args.iter().any(|&(_, j)| j == i));
            if !fits {
                continue;
            }
            args.iter().find(|&&(_, i)| sig.params.get(i).is_some_and(|p| &*p.name == "producer")).map(|&(e, _)| e)
        };
        match producer {
            None => producer = Some(x),
            Some(o) if o == x => {}
            Some(_) => return,
        }
    }
    let Some(Some(producer)) = producer else { return };
    if assigns(cx, producer) != Some(false) {
        return;
    }
    out.report(&PRODUCE_STATE_DOES_NOT_ASSIGN_VALUE, call, f.span(callee).0, MESSAGE);
}

/// Whether the producer may assign `value` or hand its scope (or a `MutableState`) to a call:
/// `Some(false)` only when it certainly does neither.
fn assigns(cx: &mut Typed, producer: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let nodes = std::iter::once(producer).chain(tree.descendants(producer));
    // What syntax decides first: `value++`, and the constructs greenlight does not resolve.
    for n in nodes.clone() {
        match tree.k(n) {
            K::Prefix | K::Postfix if matches!(f.op_text(n), b"++" | b"--") => {
                let operand = tree.children(n).find(|&c| tree.k(c) != K::OperationRef)?;
                if right_most_name(f, operand).is_some_and(|r| f.text(r) == b"value") {
                    return Some(true);
                }
            }
            K::SuperTypeCallEntry => {
                if supertype_call_may_take_scope(cx, n)? {
                    return Some(true);
                }
            }
            K::ConstructorDelegationCall => return None,
            _ => {}
        }
    }
    for n in nodes.clone() {
        if tree.k(n) == K::Binary && crate::sem::solve::is_assignment(f.op_kind(n)) {
            let left = tree.first_child(n)?;
            let Some(r) = right_most_name(f, left) else { continue };
            if f.text(r) == b"value" && sets_mutable_state(cx, r)? {
                return Some(true);
            }
        }
    }
    for n in nodes {
        if tree.k(n) == K::Call && !is_type_receiver(f, n) && call_takes_scope(cx, n)? {
            return Some(true);
        }
    }
    Some(false)
}

/// `Foo<Int>` in `Foo<Int>::bar`: a type, which the parser reads as a call without arguments.
fn is_type_receiver(f: &KtFile, call: u32) -> bool {
    f.tree.parent_of(call).is_some_and(|p| f.tree.k(p) == K::CallableRef)
        && !f.tree.children(call).any(|c| matches!(f.tree.k(c), K::ValueArgumentList | K::LambdaArgument))
}

/// UAST's right-most `USimpleNameReferenceExpression` of an expression: itself, or the
/// selector's of a qualified one.
fn right_most_name(f: &KtFile, mut e: u32) -> Option<u32> {
    loop {
        match f.tree.k(e) {
            K::NameRef => return Some(e),
            K::DotQualified | K::SafeQualified => e = f.tree.last_child(e)?,
            _ => return None,
        }
    }
}

/// Whether the target `value` of an assignment is a property of a class that inherits from
/// `MutableState`. `None`: not known.
fn sets_mutable_state(cx: &mut Typed, n: u32) -> Option<bool> {
    let tree = cx.f.tree;
    let parent = tree.parent_of(n)?;
    let mems: Vec<Mem> = match tree.k(parent) {
        K::DotQualified | K::SafeQualified if tree.last_child(parent) == Some(n) => {
            let recv = tree.first_child(parent).filter(|&r| r != n)?;
            let t = match cx.sem.qualifier(recv) {
                Qual::Value => cx.sem.type_of(recv),
                // `pkg.value`: a top-level property.
                Qual::Package(_) => return Some(false),
                // `Obj.value`, of a project `object`.
                Qual::Class(c) => match cx.sem.class(&c)? {
                    Cls::Proj(id) if cx.sem.w.decl(id).kind == DeclKind::Object => ty::cls(&c),
                    _ => return None,
                },
                Qual::Unknown(_) => return None,
            };
            let Ty::Class { fq, .. } = &t else { return None };
            let fq = fq.clone();
            let (mems, complete) = cx.sem.members(&t, "value");
            if !complete {
                return None;
            }
            let mems: Vec<Mem> = mems.into_iter().filter(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0).collect();
            if mems.is_empty() {
                // An extension property, in a file's class: a member it would be, on a
                // `MutableState`.
                return (inherits(cx, &fq, MUTABLE_STATE)? == false).then_some(false);
            }
            mems
        }
        K::DotQualified | K::SafeQualified => return None,
        _ => match cx.sem.resolve_value(n, b"value") {
            Val::Member(m) if m.sig.kind == SigKind::Prop && m.sig.recv.is_none() => vec![m],
            // A local variable or parameter; a top-level property, in its file's class.
            Val::Local(_) | Val::Top(_) => return Some(false),
            _ => return None,
        },
    };
    let mut out = None;
    for m in mems {
        let sig = &m.sig;
        if !sig.member {
            return None;
        }
        // A constructor's `val` resolves to the parameter in lint: not decided here.
        if sig.decl.is_some_and(|id| cx.sem.w.decl(id).flags & flag::CTOR_PROP != 0) {
            return None;
        }
        let owner = sig.owner.clone();
        let b = inherits(cx, &owner, MUTABLE_STATE)?;
        match out {
            None => out = Some(b),
            Some(o) if o == b => {}
            Some(_) => return None,
        }
    }
    out
}

/// Whether a call resolves to a declaration with a parameter of type `ProduceStateScope` (or a
/// subtype) or `MutableState`. `None`: not known.
fn call_takes_scope(cx: &mut Typed, call: u32) -> Option<bool> {
    cx.for_all_callees(call, |cx, c| {
        let sig = c.sig.clone();
        // A value of function type called: `FunctionN.invoke(p1: P1, …)`.
        if sig.flags & flag::FN_INVOKE != 0 {
            return Some(false);
        }
        // Its context receivers are parameters to lint, and not among `params`.
        if sig.flags & flag::CONTEXT != 0 {
            return None;
        }
        match sig.kind {
            SigKind::Fun | SigKind::Ctor => {}
            SigKind::Prop => return None,
        }
        if let Some(recv) = &sig.recv {
            if param_takes_scope(cx, &sig, recv)? {
                return Some(true);
            }
        }
        let mut known = true;
        for p in sig.params.iter().filter(|p| !p.vararg) {
            match param_takes_scope(cx, &sig, &p.ty) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => known = false,
            }
        }
        known.then_some(false)
    })
}

/// lint's test on a parameter's type: `getTypeClass(type) == MutableState` or
/// `inheritsFrom(ProduceStateScope)`.
fn param_takes_scope(cx: &mut Typed, sig: &Sig, t: &Ty) -> Option<bool> {
    if ty::is_class(t, MUTABLE_STATE) {
        return Some(true);
    }
    is_scope(cx, sig, t, 0)
}

/// `InheritanceUtil.isInheritor(type, ProduceStateScope)`: a class that is or inherits from it,
/// a type parameter by its bounds.
fn is_scope(cx: &mut Typed, sig: &Sig, t: &Ty, depth: u8) -> Option<bool> {
    match t {
        Ty::Class { fq, .. } if ty::is_fn_class(fq) => Some(false),
        Ty::Class { fq, .. } => inherits(cx, &fq.clone(), PRODUCE_STATE_SCOPE),
        Ty::Param { name, .. } => {
            if depth > 4 {
                return None;
            }
            let bounds = bounds_of(cx, sig, name)?;
            let mut known = true;
            for b in &bounds {
                match is_scope(cx, sig, b, depth + 1) {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => known = false,
                }
            }
            known.then_some(false)
        }
        Ty::Unknown => None,
    }
}

/// The upper bounds of a type parameter a declaration's signature uses: its own, or its
/// class's. `None`: not known.
fn bounds_of(cx: &mut Typed, sig: &Sig, name: &str) -> Option<Vec<Ty>> {
    if sig.tparams.iter().any(|p| &**p == name) {
        return Some(sig.bounds.iter().filter(|(n, _)| &**n == name).map(|(_, b)| b.clone()).collect());
    }
    if !sig.member {
        return None;
    }
    let owner = sig.owner.clone();
    match cx.sem.class(&owner)? {
        Cls::Lib(l) => {
            let p = l.type_params.iter().find(|p| &*p.name == name)?;
            Some(p.bounds.clone())
        }
        Cls::Proj(id) => {
            let d = cx.sem.w.decl(id);
            if !d.type_params.iter().any(|p| &**p == name) {
                return None;
            }
            let raw: Vec<Box<str>> = d.type_param_bounds.iter().filter(|(n, _)| &**n == name).map(|(_, b)| b.clone()).collect();
            if raw.is_empty() {
                return Some(Vec::new());
            }
            let ctx = cx.sem.decl_ctx(id, false);
            Some(raw.iter().map(|b| cx.sem.resolve_text(b, &ctx)).collect())
        }
    }
}

/// Whether a `SuperTypeCallEntry` (`object : Plain() {}`, `class Local : PlainBase(1)`) may pass
/// `ProduceStateScope` / `MutableState` to its supertype constructor. `Some(false)` when every
/// constructor of the resolved supertype takes neither (or no arguments are passed and a no-arg
/// constructor exists with no scope parameter).
fn supertype_call_may_take_scope(cx: &mut Typed, entry: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let tr = tree.descendants(entry).find(|&d| tree.k(d) == K::TypeReference)?;
    let Ty::Class { fq, .. } = cx.sem.type_of_ref(tr) else { return None };
    let ctors = cx.sem.constructors(&fq);
    if ctors.is_empty() {
        // Project class with implicit no-arg constructor: check if it's a known project class with no params.
        return match cx.sem.class(&fq)? {
            Cls::Proj(id) => {
                let d = cx.sem.w.decl(id);
                if d.kind == DeclKind::Class && d.params.is_empty() {
                    Some(false)
                } else {
                    None
                }
            }
            Cls::Lib(_) => None,
        };
    }
    let mut known = true;
    for sig in ctors {
        if sig.flags & flag::CONTEXT != 0 {
            return None;
        }
        for p in sig.params.iter().filter(|p| !p.vararg) {
            match param_takes_scope(cx, &sig, &p.ty) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => known = false,
            }
        }
    }
    known.then_some(false)
}
