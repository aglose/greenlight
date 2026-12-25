//! androidx Compose runtime-retain lint's `RetainDetector`: the three issues about the types a
//! `retain` call keeps.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-retain-lint/src/main/java/androidx/compose/runtime/retain/lint/RetainDetector.kt
//! (as shipped in `androidx.compose.runtime:runtime-retain` 1.13.0's `lint.jar`).
//! Issues:
//! - RetainRememberObserver: the type of the call implements `RememberObserver` but not
//!   `RetainObserver` (kotlin-semantic)
//! - RetainLeaksContext: the type of the call, or of a key argument, is a `Context`, `View`,
//!   `Window`, `Resources`, `Fragment` or `Dialog`, or a known generic container of one
//!   (kotlin-semantic)
//! - RetainingDoNotRetainType: the type of the call, or of a key argument, its direct supertypes,
//!   or a known container's type arguments, carry `@DoNotRetain` (kotlin-semantic)
//!
//! The detector's fourth issue, RetainUnitType, is decided by syntax and lives in
//! `compose_runtime`.
//!
//! A call is one that resolves to `androidx.compose.runtime.retain.retain` (an aliased import
//! too); every finding is at the callee's name. What lint asks of the call's type
//! (`getExpressionType()`) is the type the resolver infers for the call; what it asks of each
//! value argument is that argument's type (smart casts applied). A type is described as
//! `PsiType.getCanonicalText()` writes a Kotlin type: builtins as their Java classes (boxed in
//! type arguments), a type argument of a declaration-site `out`/`in` parameter as `? extends`/
//! `? super` (even of a final class), `,` between arguments.
//!
//! Left to lint, as unknown (each a miss, never a guess):
//! - a type parameter (`retain { t }` with `t: T`, where lint goes by the bounds and writes
//!   `T`), a local or anonymous class (which lint writes as a supertype), a value class (which
//!   lint sees as the type it wraps), an array or function type inside a type it would have to
//!   write;
//! - a `retain` call whose type an expected type may decide: the last statement of a lambda
//!   whose result is `Unit` or not known (lint then sees `Unit`, measured: `forEach { retain {
//!   context } }` is not reported), a `return`ed call, a function body declared `Unit`, the
//!   last statement or the expression body of an anonymous function (measured: `fun() { retain
//!   { view } }` is not reported), the value assigned to a `Unit` (or unknown) variable;
//! - a `@DoNotRetain` explanation that is not a plain string literal (a constant, a
//!   concatenation, an escape), which lint evaluates.

use super::types::{LambdaResult, Typed};
use crate::classpath::{self as cp, AnnValue, Variance};
use crate::rules::android::imports;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, SigKind};

pub const IMPLEMENTED: bool = true;

/// `RetainDetector.RetainRememberObserver`: `Category.CORRECTNESS`, `Severity.ERROR`.
pub static RETAIN_REMEMBER_OBSERVER: RuleMeta = RuleMeta {
    id: "RetainRememberObserver",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

/// `RetainDetector.RetainContextLeak`: `Category.CORRECTNESS`, `Severity.ERROR`.
pub static RETAIN_LEAKS_CONTEXT: RuleMeta = RuleMeta {
    id: "RetainLeaksContext",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

/// `RetainDetector.RetainMarkedType`: `Category.CORRECTNESS`, `Severity.ERROR`.
pub static RETAINING_DO_NOT_RETAIN_TYPE: RuleMeta = RuleMeta {
    id: "RetainingDoNotRetainType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&RETAIN_REMEMBER_OBSERVER, &RETAIN_LEAKS_CONTEXT, &RETAINING_DO_NOT_RETAIN_TYPE];

pub static UNPORTED: &[(&str, &str)] = &[];

const RETAIN: &str = "androidx.compose.runtime.retain.retain";
const RETAIN_PACKAGE: &str = "androidx.compose.runtime.retain";
const REMEMBER_OBSERVER: &str = "androidx.compose.runtime.RememberObserver";
const RETAIN_OBSERVER: &str = "androidx.compose.runtime.retain.RetainObserver";
const DO_NOT_RETAIN: &str = "androidx.compose.runtime.annotation.DoNotRetain";

/// `knownContextLeakSupertypeFqNames`.
const CONTEXT_LEAKS: &[&str] = &[
    "android.content.Context",
    "android.view.View",
    "android.view.Window",
    "android.content.res.Resources",
    "androidx.fragment.app.Fragment",
    "android.app.Fragment",
    "android.app.Dialog",
];

/// `knownGenericContainerTypeFqNames`.
const CONTAINERS: &[&str] = &[
    "kotlin.collections.Collection",
    "kotlin.collections.Map",
    "kotlin.Pair",
    "kotlin.Triple",
    "kotlin.Result",
    "java.util.Collection",
    "java.util.Map",
    "kotlinx.coroutines.flow.Flow",
    "kotlinx.collections.immutable.ImmutableCollection",
    "kotlinx.collections.immutable.ImmutableMap",
    "android.util.SparseArray",
    "androidx.collection.ArraySet",
    "androidx.collection.CircularArray",
    "androidx.collection.FloatObjectMap",
    "androidx.collection.ObjectFloatMap",
    "androidx.collection.IntObjectMap",
    "androidx.collection.ObjectIntMap",
    "androidx.collection.LongObjectMap",
    "androidx.collection.ObjectLongMap",
    "androidx.collection.ScatterMap",
    "androidx.collection.OrderedScatterSet",
    "androidx.collection.SparseArrayCompat",
    "androidx.collection.LruCache",
    "androidx.core.util.Pair",
    "androidx.lifecycle.LiveData",
    "com.google.common.base.Optional",
    "com.google.common.collect.Multimap",
    "com.google.common.collect.Table",
    "arrow.core.Option",
    "arrow.core.Either",
];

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
        // Cheap first: a file that never writes `retain` cannot call it (an alias is imported
        // by its path, which has the name).
        if !f.src.windows(6).any(|w| w == b"retain") {
            return;
        }
        let mut names: Vec<&[u8]> = vec![b"retain"];
        for i in imports(f) {
            if let Some(alias) = i.alias {
                if i.path == RETAIN.as_bytes() && !names.contains(&alias) {
                    names.push(alias);
                }
            }
        }
        let tree = f.tree;
        for call in tree.descendants(0) {
            if tree.k(call) != K::Call {
                continue;
            }
            let Some(callee) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else { continue };
            if !names.contains(&f.text(callee)) {
                continue;
            }
            visit(cx, call, f.span(callee).0, out);
        }
    }
}

fn visit(cx: &mut Typed, call: u32, at: u32, out: &mut Sink) {
    let f = cx.f;
    let is_retain = cx.for_all_callees(call, |_, c| Some(c.sig.kind == SigKind::Fun && !c.sig.member && c.sig.recv.is_none() && &*c.sig.name == "retain" && &*c.sig.owner == RETAIN_PACKAGE));
    if is_retain != Some(true) {
        return;
    }
    if type_is_inferred(cx, call, 0) {
        let mut t = cx.sem.type_of(call);
        if matches!(t, Ty::Unknown) {
            if let Some(alt) = anonymous_or_local_retain_type(cx, call) {
                t = alt;
            }
        }
        if matches!(t, Ty::Unknown) {
            // `val c: Context? = retain { null }`: when calculation is `null` (or returns via
            // `return@retain`), fall back to an explicit non-trivial expected type.
            if let Ok(Some(exp)) = cx.sem.expected_type(call) {
                if matches!(&exp, Ty::Class { fq, .. } if !matches!(&**fq, "kotlin.Any" | "kotlin.Unit" | "kotlin.Nothing")) {
                    t = exp;
                }
            }
        }
        if let Ty::Class { fq, .. } = &t {
            let fq = fq.clone();
            if out.is_enabled(&RETAIN_REMEMBER_OBSERVER) && !trivial(&fq) && known_class(cx, &fq) && inherits(cx, &fq, &[REMEMBER_OBSERVER]) == Some(true) && inherits(cx, &fq, &[RETAIN_OBSERVER]) == Some(false) {
                if let Some(text) = canonical(cx, &t) {
                    out.report(&RETAIN_REMEMBER_OBSERVER, call, at, &format!("Declared retained type `{text}` implements `RememberObserver` but not `RetainObserver`."));
                }
            }
        }
        if out.is_enabled(&RETAIN_LEAKS_CONTEXT) && leaks(cx, call, &t, 0) == Some(true) {
            if let Some(text) = canonical(cx, &t) {
                out.report(&RETAIN_LEAKS_CONTEXT, call, at, &format!("Retaining {text} will leak a Context reference."));
            }
        }
        if out.is_enabled(&RETAINING_DO_NOT_RETAIN_TYPE) {
            if let Some(Some(why)) = do_not_retain(cx, call, &t, 0) {
                if let Some(text) = canonical(cx, &t) {
                    out.report(&RETAINING_DO_NOT_RETAIN_TYPE, call, at, &format!("{text} is annotated as `@DoNotRetain`{}", reason(&why)));
                }
            }
        }
    }
    // The keys: every value argument (a lambda's type is a function type, which is neither).
    let args: Vec<u32> = psi::value_args(f, call).filter_map(|a| psi::arg_expression(f, a)).collect();
    for e in args {
        if f.tree.k(psi::deparenthesize(f, e)) == K::Lambda {
            continue;
        }
        let t = cx.sem.type_of(e);
        if out.is_enabled(&RETAIN_LEAKS_CONTEXT) && leaks(cx, call, &t, 0) == Some(true) {
            if let Some(text) = canonical(cx, &t) {
                out.report(&RETAIN_LEAKS_CONTEXT, call, at, &format!("Retaining a key of type {text} will leak a Context reference."));
            }
        }
        if out.is_enabled(&RETAINING_DO_NOT_RETAIN_TYPE) {
            if let Some(Some(why)) = do_not_retain(cx, call, &t, 0) {
                if let Some(text) = canonical(cx, &t) {
                    out.report(&RETAINING_DO_NOT_RETAIN_TYPE, call, at, &format!("Key type {text} is annotated as `@DoNotRetain`{}", reason(&why)));
                }
            }
        }
    }
}

fn reason(why: &str) -> String {
    if why.is_empty() {
        String::new()
    } else {
        format!(": {why}")
    }
}

/// Fallback for `retain { object : SingleSuper { ... } }` and `retain { class Local : SingleSuper; Local() }`
/// where Kotlin's anonymous/local class type is not in the file's top-level stub table, so its
/// single declared supertype is the effective retained type when it has no `@DoNotRetain` of its own.
fn anonymous_or_local_retain_type(cx: &mut Typed, call: u32) -> Option<Ty> {
    let f = cx.f;
    let tree = f.tree;
    // Find the calculation lambda argument (trailing lambda or last value argument).
    let lambda = tree
        .child(call, K::LambdaArgument)
        .and_then(|la| tree.first_child(la))
        .or_else(|| psi::value_args(f, call).last().and_then(|a| psi::arg_expression(f, a)))?;
    let lambda = psi::deparenthesize(f, lambda);
    if tree.k(lambda) != K::Lambda {
        return None;
    }
    let lit = tree.child(lambda, K::FunctionLiteral).unwrap_or(lambda);
    let block = tree.child(lit, K::Block)?;
    let last = statements(f, block).last()?;
    let last = psi::deparenthesize(f, last);
    // `retain { return@retain context }`: unwrap labeled return targeting `retain`.
    if tree.k(last) == K::Return {
        if let Some(lbl) = tree.child(last, K::LabelQualifier) {
            let label = f.text(lbl).strip_prefix(b"@").unwrap_or(f.text(lbl));
            if psi::callee_name(f, call) == Some(label) {
                if let Some(expr) = tree.children(last).find(|&c| tree.k(c) != K::LabelQualifier) {
                    let rt = cx.sem.type_of(expr);
                    if !matches!(rt, Ty::Unknown) {
                        return Some(rt);
                    }
                }
            }
        }
    }
    let decl = match tree.k(last) {
        K::ObjectLiteral => tree.child(last, K::ObjectDeclaration)?,
        K::Call => {
            let cname = callee_name(f, last)?;
            // Look for a local `class <cname>` declared in the same lambda block.
            statements(f, block).find(|&s| tree.k(s) == K::Class && f.name(s) == Some(cname))?
        }
        _ => return None,
    };
    let list = tree.child(decl, K::SuperTypeList)?;
    let mut entries = tree.children(list).filter(|&c| matches!(tree.k(c), K::SuperTypeCallEntry | K::SuperTypeEntry | K::DelegatedSuperTypeEntry));
    let (Some(only), None) = (entries.next(), entries.next()) else { return None };
    let tr = tree.descendants(only).find(|&d| tree.k(d) == K::TypeReference)?;
    let ty = cx.sem.type_of_ref(tr);
    matches!(ty, Ty::Class { .. }).then_some(ty)
}

/// Whether the type of the call at `e` is inferred from its calculation alone: no expected type
/// can make it `Unit` there. `false` where that is not known.
fn type_is_inferred(cx: &mut Typed, call: u32, depth: u32) -> bool {
    if depth > 8 {
        return false;
    }
    let f = cx.f;
    let tree = f.tree;
    let mut e = call;
    loop {
        let Some(p) = tree.parent_of(e) else { return true };
        match tree.k(p) {
            K::Parenthesized | K::Labeled | K::Annotated => e = p,
            K::DotQualified | K::SafeQualified if tree.last_child(p) == Some(e) => e = p,
            // A branch: its value is the `if`'s, `when`'s or `try`'s.
            K::Then | K::Else | K::WhenEntry | K::Try | K::Catch | K::Finally | K::Body | K::If | K::When => e = p,
            K::Return => {
                // Only inferred when returning from an enclosing function/getter whose declared
                // return type is non-Unit (and not a labeled return to a lambda).
                if f.text(p).starts_with(b"return@") {
                    return false;
                }
                let mut cur = tree.parent_of(p);
                while let Some(a) = cur {
                    match tree.k(a) {
                        K::Fun => {
                            return psi::return_type(f, a).is_some_and(|t| !may_be_unit(cx, t));
                        }
                        K::PropertyAccessor => {
                            return tree.parent_of(a).and_then(|prop| psi::declared_type(f, prop)).is_some_and(|t| !may_be_unit(cx, t));
                        }
                        _ => cur = tree.parent_of(a),
                    }
                }
                return false;
            }
            // `u = retain { … }`: the assigned variable's type is the expected one (measured: a
            // `Unit` one is not reported).
            K::Binary if f.op_kind(p) == T::Eq && tree.first_child(p) != Some(e) => {
                let Some(target) = tree.first_child(p) else { return false };
                return match cx.sem.type_of(target) {
                    Ty::Class { fq, .. } => &*fq != "kotlin.Unit",
                    Ty::Param { .. } => true,
                    Ty::Unknown => false,
                };
            }
            // `val u: Unit = retain { … }`: the declared type is the expected one.
            K::Property => {
                return match psi::declared_type(f, p) {
                    Some(t) => !may_be_unit(cx, t),
                    None => true,
                };
            }
            K::Fun | K::PropertyAccessor => {
                // An expression body: a declared `Unit` is an expected type.
                let declared = match tree.k(p) {
                    K::Fun => psi::return_type(f, p),
                    _ => tree.parent_of(p).and_then(|prop| psi::declared_type(f, prop)),
                };
                return match declared {
                    Some(t) => !may_be_unit(cx, t),
                    // Untyped getter (`get() = retain { ... }`) and named expression-body funs
                    // infer their type from the expression. For an anonymous `fun() = retain { ... }`,
                    // check if it initializes an untyped property or is passed to a generic parameter.
                    None if tree.k(p) == K::PropertyAccessor || f.name(p).is_some() => true,
                    None => untyped_expr_fn_context(cx, p, depth + 1),
                };
            }
            K::Block => {
                if tree.last_child(p) != Some(e) {
                    // A statement: its value is not used.
                    return true;
                }
                let Some(gp) = tree.parent_of(p) else { return true };
                match tree.k(gp) {
                    // An anonymous function's last statement is its result, as a lambda's is
                    // (measured: `fun() { retain { view } }` is not reported, with `: Unit` too);
                    // a named function's is a statement.
                    K::Fun if f.name(gp).is_none() => return false,
                    K::FunctionLiteral => {
                        let Some(lambda) = tree.parent_of(gp) else { return false };
                        return match cx.lambda_result(lambda) {
                            Some(LambdaResult::Value) => true,
                            Some(_) => false,
                            None => match passed_for_type_parameter(cx, lambda) {
                                Some(outer) => type_is_inferred(cx, outer, depth + 1),
                                None => untyped_lambda_initializer(f, lambda),
                            },
                        };
                    }
                    K::Then | K::Else | K::WhenEntry | K::Try | K::Catch | K::Finally | K::Body => e = gp,
                    _ => return true,
                }
            }
            _ => return true,
        }
    }
}

/// Whether a declared type may be `Unit` (or is not known).
fn may_be_unit(cx: &mut Typed, type_ref: u32) -> bool {
    match cx.sem.type_of_ref(type_ref) {
        Ty::Class { fq, .. } => &*fq == "kotlin.Unit",
        Ty::Param { .. } => false,
        Ty::Unknown => true,
    }
}

/// Whether `lambda` (through `@Composable` / parentheses) is the initializer of an untyped
/// property (`val e = { retain { view } }`, `val l1 = @Composable { retain { view } }`), where
/// no expected type constrains its return type to `Unit`.
fn untyped_lambda_initializer(f: &KtFile, mut e: u32) -> bool {
    let tree = f.tree;
    while let Some(p) = tree.parent_of(e).filter(|&p| matches!(tree.k(p), K::Annotated | K::Parenthesized | K::Labeled)) {
        e = p;
    }
    tree.parent_of(e).is_some_and(|p| tree.k(p) == K::Property && psi::declared_type(f, p).is_none())
}

/// Whether an anonymous expression-body function (`fun() = retain { view }`) stands in an
/// unconstrained context (untyped property initializer or generic parameter `T`).
fn untyped_expr_fn_context(cx: &mut Typed, fun_node: u32, depth: u32) -> bool {
    if depth > 8 {
        return false;
    }
    let f = cx.f;
    let tree = f.tree;
    let mut cur = fun_node;
    while let Some(p) = tree.parent_of(cur).filter(|&p| matches!(tree.k(p), K::Annotated | K::Parenthesized | K::Labeled)) {
        cur = p;
    }
    let Some(p) = tree.parent_of(cur) else { return false };
    match tree.k(p) {
        K::Property => psi::declared_type(f, p).is_none(),
        K::ValueArgument => {
            let Some(call) = tree.parent_of(p).and_then(|al| tree.parent_of(al)).filter(|&c| tree.k(c) == K::Call) else {
                return false;
            };
            cx.for_all_callees(call, |cx, callee| {
                let args = cx.arguments(call, callee)?;
                let (_, i) = args.iter().find(|(x, _)| *x == cur)?;
                Some(matches!(callee.sig.params.get(*i).map(|pr| &pr.ty), Some(Ty::Param { .. })))
            }) == Some(true)
        }
        _ => false,
    }
}

/// The call a lambda is passed to, when (for every declaration it can mean) the lambda's
/// parameter is a function type whose result is one of the function's own type parameters: the
/// lambda's result then is what the call's position makes of it.
fn passed_for_type_parameter(cx: &mut Typed, lambda: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    let mut e = lambda;
    let mut p = tree.parent_of(e)?;
    while matches!(tree.k(p), K::Labeled | K::Parenthesized | K::Annotated) {
        e = p;
        p = tree.parent_of(p)?;
    }
    let call = match tree.k(p) {
        K::LambdaArgument => tree.parent_of(p)?,
        K::ValueArgument => tree.parent_of(tree.parent_of(p)?)?,
        _ => return None,
    };
    if tree.k(call) != K::Call {
        return None;
    }
    let arg = if tree.k(p) == K::LambdaArgument { tree.first_child(p)? } else { psi::arg_expression(f, p)? };
    let _ = e;
    let generic = cx.for_all_callees(call, |cx, callee| {
        let args = cx.arguments(call, callee)?;
        let (_, i) = args.iter().find(|(x, _)| *x == arg)?;
        let Ty::Class { fq, args, suspend_fn: false, .. } = &callee.sig.params.get(*i)?.ty else { return Some(false) };
        if !fq.starts_with("kotlin.Function") {
            return Some(false);
        }
        Some(matches!(&args.last()?.ty, Ty::Param { name, .. } if callee.sig.tparams.iter().any(|t| **t == **name)))
    })?;
    generic.then_some(call)
}

/// Types lint never reports and that need no lookup: primitives (and their boxes), `String`,
/// `Any`, `Unit`, `Nothing`, arrays (not a `PsiClassType`), function types.
fn trivial(fq: &str) -> bool {
    matches!(
        fq,
        "kotlin.Any" | "kotlin.Unit" | "kotlin.Nothing" | "kotlin.String" | "kotlin.Boolean" | "kotlin.Byte" | "kotlin.Short" | "kotlin.Int" | "kotlin.Long" | "kotlin.Char" | "kotlin.Float" | "kotlin.Double" | "kotlin.Array"
    ) || (fq.starts_with("kotlin.") && fq.ends_with("Array") && !fq[7..].contains('.'))
        || is_function_type(fq)
}

fn is_function_type(fq: &str) -> bool {
    let n = fq.strip_prefix("kotlin.Function").or_else(|| fq.strip_prefix("kotlin.coroutines.SuspendFunction")).or_else(|| fq.strip_prefix("kotlin.jvm.functions.Function"));
    n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `fq` is a class lint sees under its own name: known, not a type alias, not a value
/// class (lint sees the type a value class wraps).
pub(super) fn known_class(cx: &mut Typed, fq: &str) -> bool {
    match cx.sem.class(fq) {
        Some(Cls::Proj(id)) => {
            let d = cx.sem.w.decl(id);
            d.kind != DeclKind::TypeAlias && d.flags & flag::VALUE == 0
        }
        Some(Cls::Lib(l)) => l.flags & cp::class_flags::VALUE == 0,
        None => false,
    }
}

/// Whether the class `fq` is one of `bases` or inherits from one (`InheritanceUtil.isInheritor`,
/// not strict); `None`: not known.
fn inherits(cx: &mut Typed, fq: &str, bases: &[&str]) -> Option<bool> {
    let lin = cx.sem.lin(fq);
    if lin.items.iter().any(|t| bases.iter().any(|b| ty::is_class(t, b))) {
        return Some(true);
    }
    lin.complete.then_some(false)
}

/// `isKnownContextLeakOrWrapper`; `None`: not known.
fn leaks(cx: &mut Typed, at: u32, t: &Ty, depth: u32) -> Option<bool> {
    if depth > 8 {
        return None;
    }
    if let Ty::Param { name, .. } = t {
        let bounds = cx.sem.type_param_bounds(at, name)?;
        let mut known = true;
        for b in &bounds {
            match leaks(cx, at, b, depth + 1) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => known = false,
            }
        }
        return known.then_some(false);
    }
    let Ty::Class { fq, args, .. } = t else { return None };
    if trivial(fq) {
        return Some(false);
    }
    if !known_class(cx, fq) {
        return None;
    }
    if inherits(cx, fq, CONTEXT_LEAKS)? {
        return Some(true);
    }
    if args.is_empty() || !inherits(cx, fq, CONTAINERS)? {
        return Some(false);
    }
    // `parameters.any { … }`: a wildcard by its bound (`*` has none).
    let mut known = true;
    for a in args {
        if a.variance == Variance::Star {
            continue;
        }
        match leaks(cx, at, &a.ty, depth + 1) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => known = false,
        }
    }
    known.then_some(false)
}

/// `findDoNotRetainAnnotation`: the explanation of the `@DoNotRetain` on the class, else on the
/// first of its direct supertypes that has one, else on a known container's first type argument
/// that has one. `Some(None)`: none; `None`: not known.
fn do_not_retain(cx: &mut Typed, at: u32, t: &Ty, depth: u32) -> Option<Option<String>> {
    if depth > 8 {
        return None;
    }
    if let Ty::Param { name, .. } = t {
        let bounds = cx.sem.type_param_bounds(at, name)?;
        for b in &bounds {
            if let Some(why) = do_not_retain(cx, at, b, depth + 1)? {
                return Some(Some(why));
            }
        }
        return Some(None);
    }
    let Ty::Class { fq, args, .. } = t else { return None };
    if trivial(fq) {
        return Some(None);
    }
    if !known_class(cx, fq) {
        return None;
    }
    if let Some(why) = own_do_not_retain(cx, fq)? {
        return Some(Some(why));
    }
    // `PsiType.superTypes`: the superclass, then the interfaces.
    let supers = direct_supers(cx, fq)?;
    for s in supers {
        let Ty::Class { fq: sfq, .. } = &s else { return None };
        if let Some(why) = own_do_not_retain(cx, sfq)? {
            return Some(Some(why));
        }
    }
    if args.is_empty() || !inherits(cx, fq, CONTAINERS)? {
        return Some(None);
    }
    for a in args {
        if a.variance == Variance::Star {
            continue;
        }
        if let Some(why) = do_not_retain(cx, at, &a.ty, depth + 1)? {
            return Some(Some(why));
        }
    }
    Some(None)
}

/// The explanation of a `@DoNotRetain` on the class itself; `Some(None)`: there is none.
fn own_do_not_retain(cx: &mut Typed, fq: &str) -> Option<Option<String>> {
    if fq == "kotlin.Any" || fq == "java.lang.Object" {
        return Some(None);
    }
    let anns = cx.class_annotations(fq)?;
    let Some(ann) = anns.iter().find(|a| &*a.fq == DO_NOT_RETAIN) else { return Some(None) };
    match ann.value("explanation").or_else(|| ann.value("value")) {
        None => Some(Some(String::new())),
        Some(AnnValue::Str(s)) => Some(Some(s.to_string())),
        // An expression lint evaluates: not known here.
        Some(_) => None,
    }
}

/// The direct supertypes of a class, the superclass first; `None`: not known.
fn direct_supers(cx: &mut Typed, fq: &str) -> Option<Vec<Ty>> {
    let supers: Vec<Ty> = match cx.sem.class(fq)? {
        Cls::Proj(id) => {
            let texts = cx.sem.w.decl(id).supers.clone();
            let ctx = cx.sem.decl_ctx(id, false);
            texts.iter().map(|s| cx.sem.resolve_text(s, &ctx)).collect()
        }
        Cls::Lib(l) => l.supertypes.clone(),
    };
    let mut classes = Vec::new();
    let mut interfaces = Vec::new();
    for s in supers {
        let Ty::Class { fq: sfq, .. } = &s else { return None };
        let interface = match cx.sem.class(sfq)? {
            Cls::Proj(id) => cx.sem.w.decl(id).kind == DeclKind::Interface,
            Cls::Lib(l) => l.kind == cp::ClassKind::Interface,
        };
        if interface {
            interfaces.push(s);
        } else {
            classes.push(s);
        }
    }
    if classes.len() > 1 {
        return None;
    }
    classes.extend(interfaces);
    Some(classes)
}

/// The Java class lint sees for a Kotlin builtin.
pub(super) fn java_name(fq: &str) -> Option<&str> {
    Some(match fq {
        "kotlin.Any" => "java.lang.Object",
        "kotlin.String" => "java.lang.String",
        "kotlin.CharSequence" => "java.lang.CharSequence",
        "kotlin.Number" => "java.lang.Number",
        "kotlin.Comparable" => "java.lang.Comparable",
        "kotlin.Throwable" => "java.lang.Throwable",
        "kotlin.Enum" => "java.lang.Enum",
        "kotlin.Boolean" => "java.lang.Boolean",
        "kotlin.Byte" => "java.lang.Byte",
        "kotlin.Short" => "java.lang.Short",
        "kotlin.Int" => "java.lang.Integer",
        "kotlin.Long" => "java.lang.Long",
        "kotlin.Char" => "java.lang.Character",
        "kotlin.Float" => "java.lang.Float",
        "kotlin.Double" => "java.lang.Double",
        "kotlin.collections.List" | "kotlin.collections.MutableList" => "java.util.List",
        "kotlin.collections.Set" | "kotlin.collections.MutableSet" => "java.util.Set",
        "kotlin.collections.Map" | "kotlin.collections.MutableMap" => "java.util.Map",
        "kotlin.collections.Collection" | "kotlin.collections.MutableCollection" => "java.util.Collection",
        "kotlin.collections.Iterable" | "kotlin.collections.MutableIterable" => "java.lang.Iterable",
        "kotlin.collections.Iterator" | "kotlin.collections.MutableIterator" => "java.util.Iterator",
        "kotlin.collections.Map.Entry" | "kotlin.collections.MutableMap.MutableEntry" => "java.util.Map.Entry",
        _ => return None,
    })
}

/// `PsiType.getCanonicalText()` of a Kotlin type as UAST gives it; `None` where that is not
/// known.
fn canonical(cx: &mut Typed, t: &Ty) -> Option<String> {
    let mut out = String::new();
    write_canonical(cx, t, &mut out, 0)?;
    Some(out)
}

fn write_canonical(cx: &mut Typed, t: &Ty, out: &mut String, depth: u32) -> Option<()> {
    if depth > 8 {
        return None;
    }
    if let Ty::Param { name, .. } = t {
        out.push_str(name);
        return Some(());
    }
    let Ty::Class { fq, args, .. } = t else { return None };
    if matches!(&**fq, "kotlin.Unit" | "kotlin.Nothing") || is_function_type(fq) || (fq.starts_with("kotlin.") && fq.ends_with("Array")) {
        return None;
    }
    let cls = cx.sem.class(fq)?;
    let variances: Vec<Variance> = match &cls {
        Cls::Proj(id) => {
            let d = cx.sem.w.decl(*id);
            if d.kind == DeclKind::TypeAlias || d.flags & flag::VALUE != 0 || d.type_param_variance.len() != d.type_params.len() {
                return None;
            }
            d.type_param_variance.clone()
        }
        Cls::Lib(l) => {
            if l.flags & cp::class_flags::VALUE != 0 {
                return None;
            }
            l.type_params.iter().map(|p| p.variance).collect()
        }
    };
    let name = match java_name(fq) {
        Some(j) => j,
        None => {
            // Another builtin has no Java class this knows.
            if matches!(&cls, Cls::Lib(l) if l.origin == cp::Origin::Builtin) {
                return None;
            }
            fq
        }
    };
    out.push_str(name);
    if args.is_empty() {
        return Some(());
    }
    if args.len() != variances.len() {
        return None;
    }
    out.push('<');
    for (i, (a, v)) in args.iter().zip(&variances).enumerate() {
        if i > 0 {
            out.push(',');
        }
        let variance = match (a.variance, v) {
            (Variance::Star, _) => {
                out.push('?');
                continue;
            }
            (Variance::Inv, v) => *v,
            (u, Variance::Inv) => u,
            (u, v) if u == *v => u,
            // `List<in T>` of an `out` parameter is `*` to the compiler: not known here.
            _ => return None,
        };
        match variance {
            Variance::Out => out.push_str("? extends "),
            Variance::In => out.push_str("? super "),
            _ => {}
        }
        match &a.ty {
            Ty::Param { name, .. } => out.push_str(name),
            other => write_canonical(cx, other, out, depth + 1)?,
        }
    }
    out.push('>');
    Some(())
}
