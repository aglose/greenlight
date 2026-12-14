//! detekt `ArrayPrimitive` (standard-library).
//!
//! detekt source: detekt-rules-standard-library/src/main/kotlin/dev/detekt/rules/standardlibrary/ArrayPrimitive.kt
//! Default options: none.
//!
//! A rule of the second pass. detekt reports two things:
//!
//! - in a callable declaration (a function, property, parameter or destructuring entry), every
//!   type reference inside its type or its receiver type, itself included, whose type is
//!   `kotlin.Array` of a primitive (`Array<Int>`, `Array<Int?>`, `Array<out Int>`, an alias of
//!   one). A function type's parameter is a declaration of its own, so `(Array<Int>) -> Unit`
//!   as a property's type is reported twice at the same place, as detekt does. A `vararg`
//!   parameter's own type reference has the parameter's type (`vararg a: Int?` is an
//!   `Array<out Int?>`; `vararg a: Int` an `IntArray`);
//! - a call named `arrayOf` or `emptyArray` (whatever function it resolves to) whose resolved
//!   result is an array of a primitive: `Array<Int>`, and `IntArray` too.
//!
//! Types written in the source are resolved by `cx.type_of_ref`; unknown is silence. For a call,
//! every candidate the resolver finds must give an array of a primitive. Where the result
//! depends on a type argument the call does not write, it is inferred here only in the cases
//! that are certain:
//!
//! - an expected type written as `Array<X>` (invariant): the type argument is `X`;
//! - no expected type at all (an untyped property's initializer, a function's expression body
//!   without a result type, a receiver, a statement): the arguments' common type, when every
//!   argument has the same primitive type or every argument is an integer literal (`null`
//!   arguments aside, which only make it nullable).
//!
//! Otherwise the call's type is the resolver's (`Sem::call_type`), which infers the type argument
//! from an expected type it can read (a parameter's, a projected one) and is unknown elsewhere
//! (a lambda's result, a branch of an `if`): misses, not extras.

use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::ty::{self, Null, Ty, Variance};
use crate::sem::{Sem, Sig};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "ArrayPrimitive",
    origin: Origin::Detekt,
    set: "standard-library",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MESSAGE: &str = "Using `Array<Primitive>` leads to implicit boxing and a performance hit.";

const PRIMITIVES: &[&str] = &["kotlin.Boolean", "kotlin.Char", "kotlin.Byte", "kotlin.Short", "kotlin.Int", "kotlin.Long", "kotlin.Float", "kotlin.Double"];

const PRIMITIVE_ARRAYS: &[&str] = &[
    "kotlin.BooleanArray",
    "kotlin.CharArray",
    "kotlin.ByteArray",
    "kotlin.ShortArray",
    "kotlin.IntArray",
    "kotlin.LongArray",
    "kotlin.FloatArray",
    "kotlin.DoubleArray",
];

#[derive(Default)]
pub struct Rule;

/// `KaType.isPrimitive`: one of the eight classes, nullable or not.
fn is_primitive(t: &Ty) -> bool {
    ty::fq_of(t).is_some_and(|fq| PRIMITIVES.contains(&fq))
}

/// `type.symbol?.classId == Array && type.arrayElementType?.isPrimitive == true`.
fn is_array_primitive_type(t: &Ty) -> bool {
    match t {
        Ty::Class { fq, args, .. } if &**fq == "kotlin.Array" => args.len() == 1 && args[0].variance != Variance::Star && is_primitive(&args[0].ty),
        _ => false,
    }
}

/// Whether `d` is a `vararg` parameter of a named function or of a constructor (on an anonymous
/// function's parameter the modifier does not make an array).
fn is_vararg(f: &KtFile, d: u32) -> bool {
    if f.tree.k(d) != K::ValueParameter || !f.has_modifier(d, crate::kotlin::Soft::Vararg) {
        return false;
    }
    let Some(owner) = f.tree.parent_of(d).and_then(|l| f.tree.parent_of(l)) else { return false };
    match f.tree.k(owner) {
        K::Fun => f.name_node(owner).is_some(),
        K::PrimaryConstructor | K::SecondaryConstructor => true,
        _ => false,
    }
}

/// What a call's result says: an array of a primitive, something else, or not known.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ans {
    Yes,
    No,
    Unknown,
}

/// `returnType.arrayElementType?.isPrimitive == true`, for a resolved result type. `Err` holds
/// the name of a type parameter of the function itself that decides it.
fn result_answer(ret: &Ty, own: &[Box<str>]) -> Result<Ans, Box<str>> {
    let Ty::Class { fq, args, .. } = ret else { return Ok(Ans::Unknown) };
    if PRIMITIVE_ARRAYS.contains(&&**fq) {
        return Ok(Ans::Yes);
    }
    if &**fq != "kotlin.Array" {
        // A class that is not an array, or an unsigned array: no element type that is primitive.
        return Ok(Ans::No);
    }
    let [arg] = args.as_slice() else { return Ok(Ans::Unknown) };
    if arg.variance == Variance::Star {
        return Ok(Ans::No);
    }
    match &arg.ty {
        Ty::Class { .. } => Ok(if is_primitive(&arg.ty) { Ans::Yes } else { Ans::No }),
        Ty::Param { name, .. } if own.iter().any(|t| **t == **name) => Err((**name).into()),
        // A type parameter of a class or function around: never a primitive.
        Ty::Param { .. } => Ok(Ans::No),
        Ty::Unknown => Ok(Ans::Unknown),
    }
}

/// Whether the function has the shape of `arrayOf` (`<T> (vararg T): Array<T>`) or of
/// `emptyArray` (`<T> (): Array<T>`), so that its type argument is inferred as theirs is.
fn factory_shape(sig: &Sig, t: &str) -> bool {
    if sig.tparams.len() != 1 {
        return false;
    }
    match sig.params.as_slice() {
        [] => true,
        [p] => p.vararg && matches!(&p.ty, Ty::Param { name, .. } if &**name == t),
        _ => false,
    }
}

/// The expected type of the expression `x`, as far as it decides an array factory's type
/// argument: `Ok(None)` when there is none, `Ok(Some(X))` when it is `Array<X>` written as such,
/// `Err(())` when it is something else or not known.
fn expected(cx: &mut Sem, x: u32) -> Result<Option<Ty>, ()> {
    let f = cx.f;
    let Some(p) = f.tree.parent_of(x) else { return Err(()) };
    let declared = |cx: &mut Sem, tr: Option<u32>| -> Result<Option<Ty>, ()> {
        match tr {
            None => Ok(None),
            Some(tr) => written_array_arg(cx, tr).map(Some).ok_or(()),
        }
    };
    match f.tree.k(p) {
        K::Property => {
            if psi::initializer(f, p) != Some(x) {
                return Err(());
            }
            let (_, tr) = crate::sem::stub::receiver_and_type(f, p);
            declared(cx, tr)
        }
        K::Fun => {
            if psi::body_expression(f, p) != Some(x) || psi::body_block(f, p).is_some() {
                return Err(());
            }
            declared(cx, fun_result_type(f, p))
        }
        K::ValueParameter => {
            let tr = f.tree.child(p, K::TypeReference).ok_or(())?;
            declared(cx, Some(tr))
        }
        K::Return => {
            // `return x` (no label): the result type of the function it returns from.
            if f.tree.child(p, K::LabelQualifier).is_some() {
                return Err(());
            }
            let fun = f.tree.ancestor(p, &[K::Fun, K::PropertyAccessor]).ok_or(())?;
            if f.tree.k(fun) != K::Fun {
                return Err(());
            }
            let tr = fun_result_type(f, fun).ok_or(())?;
            declared(cx, Some(tr))
        }
        // The receiver of `x.f()`.
        K::DotQualified | K::SafeQualified if f.tree.first_child(p) == Some(x) => Ok(None),
        K::Block => {
            let Some(owner) = f.tree.parent_of(p) else { return Err(()) };
            let last = f.tree.last_child(p) == Some(x);
            match f.tree.k(owner) {
                // A statement of a function's block body, or of an initializer.
                K::Fun | K::ClassInitializer => Ok(None),
                // A statement before the last one of a lambda.
                K::FunctionLiteral if !last => Ok(None),
                _ => Err(()),
            }
        }
        _ => Err(()),
    }
}

/// A function's result type reference: the one after its parameters.
fn fun_result_type(f: &KtFile, fun: u32) -> Option<u32> {
    let params = f.tree.child(fun, K::ValueParameterList)?;
    f.tree.children(fun).find(|&c| c > params && f.tree.k(c) == K::TypeReference)
}

/// `X` of a type reference written `Array<X>` or `Array<X>?` that resolves to `kotlin.Array`,
/// with an invariant argument.
fn written_array_arg(cx: &mut Sem, tr: u32) -> Option<Ty> {
    let f = cx.f;
    let t = cx.type_of_ref(tr);
    let Ty::Class { fq, args, .. } = &t else { return None };
    if &**fq != "kotlin.Array" || args.len() != 1 {
        return None;
    }
    // The argument as written: no `in`, `out` or `*` (an alias hides how it is written).
    let user = (tr..f.tree.end[tr as usize]).find(|&n| f.tree.k(n) == K::UserType)?;
    let name = f.tree.children(user).filter(|&c| f.tree.k(c) == K::NameRef).last()?;
    if f.text(name) != b"Array" {
        return None;
    }
    let list = f.tree.child(user, K::TypeArgumentList)?;
    let mut projs = f.tree.children(list).filter(|&c| f.tree.k(c) == K::TypeProjection);
    let proj = projs.next()?;
    if projs.next().is_some() || f.tree.child(proj, K::TypeReference).is_none() || f.tree.child(proj, K::ModifierList).is_some() {
        return None;
    }
    match &args[0].ty {
        Ty::Unknown => None,
        a => Some(a.clone()),
    }
}

/// The type argument of an `arrayOf` call inferred from its arguments alone, when that is
/// certain to be a primitive: `Yes`, or `Unknown`.
fn from_arguments(cx: &mut Sem, call: u32) -> Ans {
    let f = cx.f;
    if f.tree.child(call, K::LambdaArgument).is_some() {
        return Ans::Unknown;
    }
    let mut prim: Option<String> = None;
    let mut all_int_literals = true;
    let mut any = false;
    for a in psi::value_args(f, call).collect::<Vec<_>>() {
        if psi::is_named_arg(f, a) || f.own_token(a, T::Mul).is_some() {
            return Ans::Unknown;
        }
        let Some(e) = psi::arg_expression(f, a) else { return Ans::Unknown };
        let e = psi::deparenthesize(f, e);
        // `null` makes the common type nullable, which is still primitive.
        if f.tree.k(e) == K::Null {
            continue;
        }
        any = true;
        if f.tree.k(e) == K::IntConst {
            let t = cx.type_of(e);
            if !(ty::is_class(&t, "kotlin.Int") || ty::is_class(&t, "kotlin.Long")) {
                return Ans::Unknown;
            }
            match &prim {
                None => prim = Some(ty::fq_of(&t).unwrap().to_string()),
                Some(p) if p == ty::fq_of(&t).unwrap() => {}
                // `1` and `2L` together are Longs.
                Some(_) => prim = Some(String::new()),
            }
            continue;
        }
        all_int_literals = false;
        let t = cx.type_of(e);
        let Some(fq) = ty::fq_of(&t).filter(|fq| PRIMITIVES.contains(fq)) else { return Ans::Unknown };
        match &prim {
            None => prim = Some(fq.to_string()),
            Some(p) if p == fq => {}
            _ => return Ans::Unknown,
        }
    }
    if any && (prim.as_deref().is_some_and(|p| !p.is_empty()) || all_int_literals) {
        Ans::Yes
    } else {
        Ans::Unknown
    }
}

/// Whether the call's result is an array of a primitive.
fn call_answer(cx: &mut Sem, call: u32) -> Ans {
    let f = cx.f;
    let Ok(cands) = cx.call_cands(call) else { return Ans::Unknown };
    if cands.is_empty() {
        return Ans::Unknown;
    }
    let written = f.tree.child(call, K::TypeArgumentList).is_some();
    let mut out: Option<Ans> = None;
    for c in &cands {
        let ret = ty::subst(&c.sig.ret, &c.env);
        let own: Vec<Box<str>> = c.sig.tparams.iter().filter(|t| !c.env.iter().any(|(n, _)| **n == ***t)).cloned().collect();
        let a = match result_answer(&ret, &own) {
            Ok(a) => a,
            Err(t) if !written && factory_shape(&c.sig, &t) => infer(cx, call, !c.sig.params.is_empty()),
            Err(_) => Ans::Unknown,
        };
        match out {
            None => out = Some(a),
            Some(o) if o == a => {}
            Some(_) => return Ans::Unknown,
        }
    }
    match out {
        // What the resolver infers of the call's type arguments (from an expected type the
        // cases above do not read, among others).
        Some(Ans::Unknown) => result_answer(&cx.call_type(call), &[]).unwrap_or(Ans::Unknown),
        o => o.unwrap_or(Ans::Unknown),
    }
}

/// The type argument of a factory call that does not write it.
fn infer(cx: &mut Sem, call: u32, takes_elements: bool) -> Ans {
    let f = cx.f;
    // `kotlin.arrayOf(…)`: the whole qualified expression is what stands in its place.
    let mut x = call;
    if let Some(p) = f.tree.parent_of(call) {
        if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.first_child(p) != Some(call) {
            x = p;
        }
    }
    match expected(cx, x) {
        Ok(Some(t)) => match t {
            Ty::Class { .. } => {
                if is_primitive(&t) {
                    Ans::Yes
                } else {
                    Ans::No
                }
            }
            Ty::Param { .. } => Ans::No,
            Ty::Unknown => Ans::Unknown,
        },
        Ok(None) if takes_elements => from_arguments(cx, call),
        _ => Ans::Unknown,
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun, K::Property, K::ValueParameter, K::DestructuringEntry, K::Call]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        if f.tree.k(n) == K::Call {
            let Some(callee) = f.tree.first_child(n).filter(|&c| f.tree.k(c) == K::NameRef) else { return };
            if !matches!(f.text(callee), b"arrayOf" | b"emptyArray") {
                return;
            }
            if call_answer(cx, n) == Ans::Yes {
                out.node(f, n, MESSAGE);
            }
            return;
        }
        let vararg = is_vararg(f, n);
        let max_refs = match f.tree.k(n) {
            K::Fun | K::Property => usize::MAX,
            K::ValueParameter | K::DestructuringEntry => 1,
            _ => 0,
        };
        if max_refs == 0 {
            return;
        }
        let mut seen = 0usize;
        for tr in f.tree.children(n) {
            if f.tree.k(tr) != K::TypeReference {
                continue;
            }
            seen += 1;
            let end = f.tree.end[tr as usize];
            for r in tr..end {
                if f.tree.k(r) != K::TypeReference {
                    continue;
                }
                // A function type `(A) -> B` or `((A) -> B)?` is never `kotlin.Array` or a primitive.
                let inner = f.tree.child(r, K::NullableType).unwrap_or(r);
                if f.tree.child(inner, K::UserType).is_none() {
                    continue;
                }
                let is_vararg_top = vararg && r == tr;
                if is_vararg_top && inner == r {
                    // Non-nullable vararg parameter: only nullable primitives (`vararg a: Int?`) match,
                    // unless it's a typealias to a nullable primitive (check only if non-primitive name).
                    let ut = f.tree.child(r, K::UserType).unwrap();
                    if f.tree.child(ut, K::UserType).is_none()
                        && f.tree.child(ut, K::TypeArgumentList).is_none()
                        && matches!(
                            f.text(ut),
                            b"Int" | b"Long" | b"Boolean" | b"Float" | b"Double" | b"Byte" | b"Short" | b"Char" | b"String" | b"Unit" | b"Any"
                        )
                    {
                        continue;
                    }
                }
                let t = cx.type_of_ref(r);
                // A vararg parameter's own type reference has the parameter's type: `IntArray`
                // for `Int`, `Array<out E>` for any other `E`, so a primitive only when nullable.
                let hit = if is_vararg_top {
                    is_primitive(&t) && matches!(t, Ty::Class { null: Null::Nullable, .. })
                } else {
                    is_array_primitive_type(&t)
                };
                if hit {
                    out.node(f, r, MESSAGE);
                }
            }
            if seen >= max_refs {
                break;
            }
        }
    }
}
