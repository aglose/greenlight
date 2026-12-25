//! androidx Compose runtime lint's `MutableCollectionMutableStateDetector`.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint/MutableCollectionMutableStateDetector.kt
//! Issues:
//! - MutableCollectionMutableState: Creating a MutableState object with a mutable collection type
//!   (kotlin-semantic)
//!
//! A call of the runtime's `mutableStateOf` whose `T` (the type argument of the call's type
//! `MutableState<T>`, as the compiler infers it, expected type included) is a mutable
//! collection: the class, or failing that its supertypes, checked in lint's order: a Guava
//! `com.google.common.collect.Immutable…` (no), `kotlin.collections.MutableCollection` /
//! `MutableMap` (yes), `kotlin.collections.Collection` / `Map` (no), `java.util.Collection` /
//! `Map` (yes). Java's collections are read as Kotlin's mutable ones, as lint's
//! `lowerBoundIfFlexible` does. Reported at the callee's name.
//!
//! `T` is known when the resolver infers it (a type argument written at the call, a value
//! whose type is known with no expected type or a written one), and when nothing outside the
//! call constrains it (`compose_runtime::unconstrained`: a statement, a receiver, the
//! initializer or delegate of a property without a written type, the result of `remember { }`
//! and the like, the expression body of a getter without a written type), or only bounds it from
//! above: the delegate of a `val` with a written type (only `getValue` constrains `T`), or a
//! written expected type `Any` or `State<X>` (`out`). The compiler then picks the value's type
//! (measured: `val s: State<List<Int>> = mutableStateOf(mutableListOf())` is reported, a `var`
//! delegate with a written type is not). The place is looked for through parentheses, `!!` and
//! the lambda of `remember { }` and the like (`val s: Any = remember { mutableStateOf(…) }`), and
//! the value decides only when the call has no other argument than a `policy` that leaves `T` free
//! (`neverEqualPolicy()`); a policy the resolver cannot type may bind it.
//!
//! Not reported (lint does report them; unknown is silent):
//! - a call whose result is cast (`mutableStateOf(…) as State<List<Int>>`), in an elvis or a
//!   branch of `if` / `when` with an expected type, returned from a block body, an inline
//!   lambda's or a `() -> Unit` lambda's last statement, the delegate of a `var` with a written
//!   mutable type, or with a policy whose type is unknown;
//! - a `T` that is a type parameter bounded by a mutable collection (`fun <T : MutableList<Int>>
//!   f(x: T) = mutableStateOf(x)`): lint reads the bound among the supertypes;
//! - a call whose `T` a generic callee's parameter, or a lambda's result, decides
//!   (`takesAny(mutableStateOf(…))`, `run { mutableStateOf(…) }`, `list.map { mutableStateOf(…) }`,
//!   `val l = { mutableStateOf(…) }`, `by lazy { mutableStateOf(…) }`, a lambda whose function type
//!   is written) where the resolver cannot tell.

use super::compose_runtime::{call_expression, lambda_result_of, unconstrained};
use super::types::{LambdaResult, Typed};
use crate::classpath::Variance;
use crate::rules::prelude::*;
use crate::sem::ty::{self, Ty};

pub const IMPLEMENTED: bool = true;

pub static MUTABLE_COLLECTION_MUTABLE_STATE: RuleMeta = RuleMeta {
    id: "MutableCollectionMutableState",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&MUTABLE_COLLECTION_MUTABLE_STATE];

pub static UNPORTED: &[(&str, &str)] = &[];

const NAME: &[u8] = b"mutableStateOf";
const RUNTIME: &str = "androidx.compose.runtime";
const GUAVA_IMMUTABLE: &str = "com.google.common.collect.Immutable";
const KOTLIN_MUTABLE: &[&str] = &["kotlin.collections.MutableCollection", "kotlin.collections.MutableMap"];
const KOTLIN_READ_ONLY: &[&str] = &["kotlin.collections.Collection", "kotlin.collections.Map"];
const JAVA_MUTABLE: &[&str] = &["java.util.Collection", "java.util.Map"];

#[derive(Default)]
pub struct Check;

/// lint's `isMutableCollection` for the class `fq`: `None` when its supertypes are not all known.
fn is_mutable_collection(cx: &mut Typed, fq: &str) -> Option<bool> {
    // `this` first, then the supertypes, each in the same order.
    let own = |q: &str| -> Option<bool> {
        if q.starts_with(GUAVA_IMMUTABLE) {
            Some(false)
        } else if KOTLIN_MUTABLE.contains(&q) {
            Some(true)
        } else if KOTLIN_READ_ONLY.contains(&q) {
            Some(false)
        } else if JAVA_MUTABLE.contains(&q) {
            Some(true)
        } else {
            None
        }
    };
    if let Some(b) = own(fq) {
        return Some(b);
    }
    let lin = cx.sem.lin(fq);
    if !lin.complete {
        return None;
    }
    let supers: Vec<&str> = lin.items.iter().filter_map(ty::fq_of).collect();
    if supers.iter().any(|q| q.starts_with(GUAVA_IMMUTABLE)) {
        return Some(false);
    }
    if supers.iter().any(|q| KOTLIN_MUTABLE.contains(q)) {
        return Some(true);
    }
    if supers.iter().any(|q| KOTLIN_READ_ONLY.contains(q)) {
        return Some(false);
    }
    Some(supers.iter().any(|q| JAVA_MUTABLE.contains(q)))
}

/// The expression of the `value` argument (the first positional one, or the one so named), when
/// the call's other argument, if any, leaves `T` to it: a `policy` that is a call of a function
/// whose result `SnapshotMutationPolicy<X>` its own type parameter `X` is free in
/// (`neverEqualPolicy()`, `structuralEqualityPolicy()`). Any other policy may bind `T` where the
/// resolver could not tell (measured: `mutableStateOf(mutableListOf(1), ps.first())` with
/// `ps: List<SnapshotMutationPolicy<List<Int>>>` is not reported).
fn value_arg(cx: &mut Typed, call: u32) -> Option<u32> {
    let f = cx.f;
    if f.tree.child(call, K::LambdaArgument).is_some() {
        return None;
    }
    let mut named = false;
    let mut value = None;
    for (i, a) in value_args(f, call).enumerate() {
        let is_value = match f.tree.child(a, K::ValueArgumentName) {
            Some(n) => {
                named = true;
                f.text(n) == b"value"
            }
            // A positional argument after a named one: its place is not its index.
            None if named => return None,
            None => i == 0,
        };
        let e = arg_expression(f, a)?;
        if is_value {
            value = Some(e);
        } else if !free_policy(cx, e) {
            return None;
        }
    }
    value
}

/// Whether the expression is a call, without type or value arguments, of a function whose
/// result is `SnapshotMutationPolicy<X>` for its own (and only) type parameter `X`.
fn free_policy(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let call = match f.tree.k(e) {
        K::Call => e,
        K::DotQualified => match qualified_parts(f, e) {
            Some((_, s)) if f.tree.k(s) == K::Call => s,
            _ => return false,
        },
        _ => return false,
    };
    if f.tree.child(call, K::TypeArgumentList).is_some() || f.tree.child(call, K::LambdaArgument).is_some() || value_args(f, call).next().is_some() {
        return false;
    }
    let Ok(cands) = cx.sem.call_cands(call) else { return false };
    !cands.is_empty()
        && cands.iter().all(|c| {
            let [tp] = &c.sig.tparams[..] else { return false };
            match &c.sig.ret {
                Ty::Class { fq, args, .. } if &**fq == "androidx.compose.runtime.SnapshotMutationPolicy" => {
                    matches!(&args[..], [a] if matches!(&a.ty, Ty::Param { name, .. } if **name == **tp))
                }
                _ => false,
            }
        })
}

/// The expression whose place decides `T`: the call's, or what holds it through parentheses,
/// `!!` (the compiler's synthetic call passes the expected type on) and the lambda of a
/// `remember { }`, `retain { }` or `rememberSaveable { }` call whose result it is (the lambda's
/// result takes the call's expected type). Measured: `val s: Any = remember { mutableStateOf(…) }!!`
/// and `val s: List<Int> by remember { mutableStateOf(mutableListOf(1)) }` are reported.
fn outer(f: &KtFile, mut e: u32) -> u32 {
    loop {
        let Some(p) = f.tree.parent_of(e) else { return e };
        e = match f.tree.k(p) {
            K::Parenthesized => p,
            K::Postfix if f.op_kind(p) == T::ExclExcl => p,
            K::Then | K::Else | K::WhenEntry => {
                let Some(g) = f.tree.parent_of(p) else { return e };
                if matches!(f.tree.k(g), K::If | K::When) { g } else { return e }
            }
            K::Binary if f.op_kind(p) == T::Elvis && f.tree.last_child(p) == Some(e) => p,
            K::Return => {
                // `return@remember mutableStateOf(...)`: step out to the labeled enclosing call.
                let Some(lbl) = f.tree.child(p, K::LabelQualifier) else { return e };
                let label = f.text(lbl).strip_prefix(b"@").unwrap_or(f.text(lbl));
                if !matches!(label, b"remember" | b"retain" | b"rememberSaveable" | b"lazy" | b"run" | b"let" | b"with" | b"apply" | b"also") {
                    return e;
                }
                let mut cur = f.tree.parent_of(p);
                let mut found = None;
                while let Some(a) = cur {
                    if f.tree.k(a) == K::Call && callee_name(f, a) == Some(label) {
                        found = Some(a);
                        break;
                    }
                    cur = f.tree.parent_of(a);
                }
                match found {
                    Some(c) => c,
                    None => return e,
                }
            }
            K::Block if f.tree.last_child(p) == Some(e) && f.tree.parent_of(p).is_some_and(|g| f.tree.k(g) == K::FunctionLiteral) => match lambda_result_of(f, p) {
                Some(c) => c,
                None => return e,
            },
            _ => return e,
        };
    }
}

/// Whether the call's expression is the delegate of a `val` whose type is written, or a `var`
/// whose declared type is itself a mutable collection.
fn typed_delegate_ok(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let Some(d) = f.tree.parent_of(e).filter(|&d| f.tree.k(d) == K::PropertyDelegate) else { return false };
    let Some(prop) = f.tree.parent_of(d).filter(|&p| f.tree.k(p) == K::Property) else { return false };
    let Some(tr) = declared_type(f, prop) else { return false };
    if f.own_token(prop, T::Val).is_some() {
        return true;
    }
    if f.own_token(prop, T::Var).is_some() {
        let dt = cx.sem.type_of_ref(tr);
        if let Some(fq) = ty::fq_of(&dt) {
            let fq = fq.to_string();
            return is_mutable_collection(cx, &fq) == Some(true);
        }
    }
    false
}

/// Whether `e` is the last expression of a lambda whose expected result does not narrow `T`
/// (Unit, unconstrained untyped initializer, generic `lazy`/`map`/`run` lambda, or a function type
/// returning an upper-bound/mutable-collection type), a cast (`as` / `as?`), or a call argument
/// whose parameter does not narrow `T` (`Any`, `State<X>`, `MutableState<out X>`, or an
/// unconstrained type parameter).
fn unit_lambda_or_safe_cast(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(p) = tree.parent_of(e) else { return false };
    // In Kotlin, `expr as Type` / `expr as? Type` does not push an expected type into `expr`
    // (only when `expr`'s own type arguments are concrete, not unresolved `mutableListOf()`).
    if tree.k(p) == K::BinaryWithType && tree.first_child(p) == Some(e) {
        if let Some(call) = (tree.k(e) == K::Call).then_some(e) {
            if let Some(v) = value_arg(cx, call) {
                let vt = cx.sem.type_of(v);
                if matches!(&vt, Ty::Class { args, .. } if args.iter().all(|a| !matches!(a.ty, Ty::Unknown))) {
                    return true;
                }
            }
        }
        return false;
    }
    // Direct argument to a call whose parameter does not narrow `MutableState<T>` to a read-only
    // collection (e.g. `takesAny(mutableStateOf(...))`, `takeS(mutableStateOf(...))`).
    if tree.k(p) == K::ValueArgument {
        if let Some(call) = tree.parent_of(p).and_then(|al| tree.parent_of(al)).filter(|&c| tree.k(c) == K::Call) {
            if let Ok(callees) = cx.callees(call) {
                if !callees.is_empty()
                    && callees.iter().all(|c| {
                        let Some(args) = cx.arguments(call, c) else { return false };
                        let Some(&(_, idx)) = args.iter().find(|&&(ae, _)| ae == e) else { return false };
                        let Some(param) = c.sig.params.get(idx) else { return false };
                        param_preserves_mutable_state(cx, &param.ty, &c.sig)
                    })
                {
                    return true;
                }
            }
        }
    }
    if tree.k(p) == K::Block && tree.last_child(p) == Some(e) {
        if let Some(lit) = tree.parent_of(p).filter(|&g| tree.k(g) == K::FunctionLiteral) {
            if let Some(lam) = tree.parent_of(lit).filter(|&g| tree.k(g) == K::Lambda) {
                if cx.lambda_result(lam) == Some(LambdaResult::Unit) {
                    return true;
                }
                return lambda_preserves_mutable_state(cx, lam);
            }
        }
    }
    false
}

/// Whether a parameter type `pt` does not narrow `MutableState<MutableList<...>>` to a read-only
/// `MutableState<List<...>>`: `Any`, `State<X>`, `MutableState<out/star/MutableColl>`, or an
/// unconstrained/upper-bound type parameter of `sig`.
fn param_preserves_mutable_state(cx: &mut Typed, pt: &Ty, sig: &crate::sem::Sig) -> bool {
    if upper_bound_ty(cx, pt) {
        return true;
    }
    if let Ty::Class { fq, args, .. } = pt {
        if &**fq == "androidx.compose.runtime.MutableState" {
            if let [a] = args.as_slice() {
                if let Some(q) = ty::fq_of(&a.ty) {
                    let q = q.to_string();
                    if is_mutable_collection(cx, &q) == Some(true) {
                        return true;
                    }
                }
            }
        }
    }
    if let Ty::Param { name, .. } = pt {
        if sig.tparams.iter().any(|tp| **tp == **name) {
            let bounds: Vec<&Ty> = sig.bounds.iter().filter(|(n, _)| **n == **name).map(|(_, b)| b).collect();
            return bounds.is_empty() || bounds.iter().all(|b| upper_bound_ty(cx, b));
        }
    }
    false
}

/// Whether `lam`'s surrounding context leaves its return type unconstrained or bounded only by
/// types that preserve `MutableState<MutableCollection>`.
fn lambda_preserves_mutable_state(cx: &mut Typed, lam: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = lam;
    while let Some(p) = tree.parent_of(cur).filter(|&p| matches!(tree.k(p), K::Parenthesized | K::Annotated | K::Labeled)) {
        cur = p;
    }
    let Some(p) = tree.parent_of(cur) else { return false };
    match tree.k(p) {
        K::Property => match declared_type(f, p) {
            None => true,
            Some(tr) => {
                let dt = cx.sem.type_of_ref(tr);
                fn_ret_preserves_mutable_state(cx, &dt)
            }
        },
        K::Fun => match return_type(f, p) {
            None => true,
            Some(tr) => {
                let dt = cx.sem.type_of_ref(tr);
                fn_ret_preserves_mutable_state(cx, &dt)
            }
        },
        K::LambdaArgument | K::ValueArgument => {
            let call = if tree.k(p) == K::LambdaArgument {
                tree.parent_of(p)
            } else {
                tree.parent_of(p).and_then(|al| tree.parent_of(al))
            };
            let Some(call) = call.filter(|&c| tree.k(c) == K::Call) else { return false };
            // An explicit type argument on the enclosing call (e.g. `remember<MutableState<List<Int>>> { ... }`)
            // binds the lambda's expected return type directly.
            if tree.child(call, K::TypeArgumentList).is_some() {
                return false;
            }
            let call_expr = call_expression(f, call);
            let outer_e = outer(f, call_expr);
            let Ok(callees) = cx.callees(call) else { return false };
            if callees.is_empty() {
                return false;
            }
            // Check whether every callee takes the lambda as a function returning its own type
            // parameter `R` (e.g. `lazy { ... }`, `map { ... }`, `run { ... }`), and the outer call
            // does not constrain `R` to a read-only `MutableState<List<...>>`.
            let generic_ret = callees.iter().all(|c| {
                let Some(args) = cx.arguments(call, c) else { return false };
                let Some(&(_, idx)) = args.iter().find(|&&(ae, _)| ae == cur || ae == lam) else { return false };
                let Some(Ty::Class { fq, args: fn_args, .. }) = c.sig.params.get(idx).map(|pr| &pr.ty) else { return false };
                if !fq.starts_with("kotlin.Function") && !fq.starts_with("kotlin.coroutines.SuspendFunction") {
                    return false;
                }
                match fn_args.last().map(|a| &a.ty) {
                    Some(Ty::Param { name, .. }) if c.sig.tparams.iter().any(|tp| **tp == **name) => true,
                    Some(rt) => param_preserves_mutable_state(cx, rt, &c.sig),
                    None => false,
                }
            });
            if !generic_ret {
                return false;
            }
            if unconstrained(f, outer_e) || untyped_getter_body(f, outer_e) || upper_bound_only(cx, outer_e) {
                return true;
            }
            // `val q: MutableState<MutableMap<Int, Int>> by lazy { mutableStateOf(mutableMapOf()) }`
            // or `val b by lazy { mutableStateOf(...) }`:
            if let Some(d) = tree.parent_of(outer_e).filter(|&d| tree.k(d) == K::PropertyDelegate) {
                if let Some(prop) = tree.parent_of(d).filter(|&pr| tree.k(pr) == K::Property) {
                    return match declared_type(f, prop) {
                        None => true,
                        Some(tr) => {
                            let dt = cx.sem.type_of_ref(tr);
                            upper_bound_ty(cx, &dt) || matches!(&dt, Ty::Class { fq, args, .. } if &**fq == "androidx.compose.runtime.MutableState" && args.first().and_then(|a| ty::fq_of(&a.ty)).is_some_and(|q| { let q = q.to_string(); is_mutable_collection(cx, &q) == Some(true) }))
                        }
                    };
                }
            }
            false
        }
        _ => false,
    }
}

fn fn_ret_preserves_mutable_state(cx: &mut Typed, t: &Ty) -> bool {
    let Ty::Class { fq, args, .. } = t else { return false };
    if !fq.starts_with("kotlin.Function") && !fq.starts_with("kotlin.coroutines.SuspendFunction") {
        return false;
    }
    let Some(ret) = args.last().map(|a| &a.ty) else { return false };
    if upper_bound_ty(cx, ret) {
        return true;
    }
    if let Ty::Class { fq: rfq, args: rargs, .. } = ret {
        if &**rfq == "androidx.compose.runtime.MutableState" {
            if let [a] = rargs.as_slice() {
                if let Some(q) = ty::fq_of(&a.ty) {
                    let q = q.to_string();
                    return is_mutable_collection(cx, &q) == Some(true);
                }
            }
        }
    }
    false
}

/// Whether a target type `t` only bounds `MutableState<T>` from above (leaving `T` to the value
/// argument): `Any`, `Serializable`, `State<X>`, `MutableState<*>`, `MutableState<out X>`, or
/// `MutableState<in M>` where `M` is already a mutable collection.
fn upper_bound_ty(cx: &mut Typed, t: &Ty) -> bool {
    let Ty::Class { fq, args, .. } = t else { return false };
    match &**fq {
        "kotlin.Any" | "java.io.Serializable" | "androidx.compose.runtime.State" => true,
        "androidx.compose.runtime.MutableState" => match args.as_slice() {
            [a] => match a.variance {
                Variance::Star | Variance::Out => true,
                Variance::In => ty::fq_of(&a.ty).is_some_and(|q| {
                    let q = q.to_string();
                    is_mutable_collection(cx, &q) == Some(true)
                }),
                Variance::Inv => false,
            },
            _ => false,
        },
        _ => false,
    }
}

/// Whether the call's expression is the expression body of a getter, neither it nor its
/// property having a written type: the getter's type is the call's.
fn untyped_getter_body(f: &KtFile, e: u32) -> bool {
    getter_body_of(f, e).is_some_and(|p| declared_type(f, p).is_none())
}

/// The property whose getter (without a type of its own) has the call's expression as its
/// expression body.
fn getter_body_of(f: &KtFile, e: u32) -> Option<u32> {
    let acc = f.tree.parent_of(e).filter(|&a| f.tree.k(a) == K::PropertyAccessor)?;
    if body_block(f, acc).is_some() || body_expression(f, acc) != Some(e) || f.tree.child(acc, K::TypeReference).is_some() {
        return None;
    }
    let at = match f.tree.child(acc, K::ModifierList) {
        Some(l) => f.tree.tok_end[l as usize],
        None => f.tree.tok_start[acc as usize],
    };
    if f.tok(at).soft() != Soft::Get {
        return None;
    }
    f.tree.parent_of(acc).filter(|&p| f.tree.k(p) == K::Property)
}

/// Whether a type written where the call stands leaves `T` to the value: `Any`, `Serializable`,
/// `State<X>`, `MutableState<out X>`, or `MutableState<*>` (including assignment targets and
/// explicit `return` inside a function/getter).
fn upper_bound_only(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if let Some(p) = tree.parent_of(e) {
        // `as1 = mutableStateOf(...)` where `as1: State<List<Int>>`.
        if tree.k(p) == K::Binary && f.op_kind(p) == T::Eq && tree.first_child(p) != Some(e) {
            if let Some(lhs) = tree.first_child(p) {
                let lt = cx.sem.type_of(lhs);
                return upper_bound_ty(cx, &lt);
            }
        }
        // `return mutableStateOf(...)` inside a getter or function with upper-bound return type.
        if tree.k(p) == K::Return && tree.child(p, K::LabelQualifier).is_none() {
            if let Some(owner) = tree.ancestor(p, &[K::Fun, K::PropertyAccessor]) {
                let tr = match tree.k(owner) {
                    K::Fun => return_type(f, owner),
                    K::PropertyAccessor => tree.parent_of(owner).and_then(|prop| declared_type(f, prop)),
                    _ => None,
                };
                if let Some(tr) = tr {
                    let rt = cx.sem.type_of_ref(tr);
                    return upper_bound_ty(cx, &rt);
                }
            }
        }
    }
    let t = match getter_body_of(f, e).and_then(|p| declared_type(f, p)) {
        // A getter's body: its property's type.
        Some(tr) => cx.sem.type_of_ref(tr),
        None => match cx.sem.expected_type(e) {
            Ok(Some(t)) => t,
            _ => return false,
        },
    };
    upper_bound_ty(cx, &t)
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
        let Some(name) = callee_name(f, call) else { return };
        if name != NAME && !cx.imported(name).is_some_and(|p| p.ends_with(b".mutableStateOf")) {
            return;
        }
        let Ok(cands) = cx.sem.call_cands(call) else { return };
        if cands.is_empty() || !cands.iter().all(|c| !c.sig.member && &*c.sig.name == "mutableStateOf" && &*c.sig.owner == RUNTIME && c.sig.tparams.len() == 1) {
            return;
        }
        // `T` as every candidate binds it.
        let mut t: Option<Ty> = None;
        for c in cands.iter() {
            let env = cx.sem.infer_env(call, c, true);
            let tp = &c.sig.tparams[0];
            let Some((_, bound)) = env.iter().find(|(n, _)| **n == **tp) else {
                t = None;
                break;
            };
            match &t {
                None => t = Some(bound.clone()),
                Some(o) if o == bound => {}
                Some(_) => return,
            }
        }
        let t = match t {
            Some(t) => t,
            None => {
                if f.tree.child(call, K::TypeArgumentList).is_some() {
                    return;
                }
                let e = outer(f, call_expression(f, call));
                if !(unconstrained(f, e) || typed_delegate_ok(cx, e) || untyped_getter_body(f, e) || upper_bound_only(cx, e) || unit_lambda_or_safe_cast(cx, e)) {
                    return;
                }
                let Some(v) = value_arg(cx, call) else { return };
                cx.sem.type_of(v)
            }
        };
        let mutable = match &t {
            Ty::Param { name, .. } => cx.sem.type_param_bounds(call, name).is_some_and(|bounds| {
                bounds.iter().any(|b| {
                    ty::fq_of(b).is_some_and(|fq| {
                        let fq = fq.to_string();
                        is_mutable_collection(cx, &fq) == Some(true)
                    })
                })
            }),
            _ => {
                let Some(fq) = ty::fq_of(&t) else { return };
                let fq = fq.to_string();
                is_mutable_collection(cx, &fq) == Some(true)
            }
        };
        if !mutable {
            return;
        }
        let at = f.tree.first_child(call).map_or_else(|| f.span(call).0, |c| f.span(c).0);
        out.report(&MUTABLE_COLLECTION_MUTABLE_STATE, call, at, "Creating a MutableState object with a mutable collection type");
    }
}
