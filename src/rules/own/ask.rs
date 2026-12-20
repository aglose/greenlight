//! What an own rule asks of the names and types (the second pass, `LintCheck::sem_node`), in one
//! place. Every answer is three-valued: `Some(true)`, `Some(false)`, or `None` for "not known"
//! (no library on the classpath, a call the resolver cannot pin down, overloads that disagree, a
//! type parameter). A rule reports only on a certain yes, so unknown is silent.
//!
//! - Calls: `callees` (what every declaration a call can mean agrees on), `calls_fun_in`,
//!   `constructs`, `receiver_class`.
//! - Types: `type_of`, `is_subtype`, `expr_is_subtype`, `supertypes`.
//! - Compose: `in_composition`.
//! - Arguments: `argument`, `argument_for` (by parameter name).
//! - Control: `in_loop` (runs once per iteration of a loop around it).

use crate::rules::lint::composable;
use crate::rules::lint::types::{Callee, Typed};
use crate::rules::prelude::*;
use crate::sem::ty::{self, Ty};
use crate::sem::SigKind;

/// The standard library's packages of collection, sequence and text functions.
pub const STDLIB_COLLECTIONS: &[&str] = &["kotlin.collections", "kotlin.sequences"];

/// What every declaration a call can mean answers: `ask` answers for one (`None`: not known), and
/// the answers must all be equal. `None` when the call is not resolved, when one answer is
/// unknown, or when they differ (overloads the resolver does not choose between).
pub fn callees<'s, 'a, X: PartialEq>(cx: &mut Typed<'s, 'a>, call: u32, ask: impl FnMut(&mut Typed<'s, 'a>, &Callee) -> Option<X>) -> Option<X> {
    cx.for_all_callees(call, ask)
}

/// Whether a declaration is the top-level or extension function `name` of one of `packages`
/// (not a member: `owner` is then a class).
pub fn is_fun_in(c: &Callee, name: &str, packages: &[&str]) -> bool {
    c.sig.kind == SigKind::Fun && !c.sig.member && &*c.sig.name == name && packages.contains(&&*c.sig.owner)
}

/// Whether every declaration a call can mean is the function `name` of one of `packages`
/// (`calls_fun_in(cx, call, "map", STDLIB_COLLECTIONS)`); `Some(false)`: none is.
pub fn calls_fun_in(cx: &mut Typed, call: u32, name: &str, packages: &[&str]) -> Option<bool> {
    callees(cx, call, |_, c| Some(is_fun_in(c, name, packages)))
}

/// Whether every declaration a call can mean is a constructor of class `fq` (`Regex("x")`).
pub fn constructs(cx: &mut Typed, call: u32, fq: &str) -> Option<bool> {
    callees(cx, call, |_, c| Some(c.sig.kind == SigKind::Ctor && &*c.sig.owner == fq))
}

/// The class of an extension's declared receiver: `kotlin.collections.Iterable` for
/// `Iterable<T>.map`. `None` for a declaration with no receiver, or a type parameter's.
pub fn receiver_class(c: &Callee) -> Option<&str> {
    c.sig.recv.as_ref().and_then(ty::fq_of)
}

/// The type of an expression; `None` when it is not known.
pub fn type_of(cx: &mut Typed, e: u32) -> Option<Ty> {
    match cx.sem.type_of(e) {
        Ty::Unknown => None,
        t => Some(t),
    }
}

/// Whether a type is class `fq` or a subtype of it, nullability aside. `None`: not known (a type
/// parameter, a class whose supertypes are not all known).
pub fn is_subtype(cx: &mut Typed, t: &Ty, fq: &str) -> Option<bool> {
    match cx.sem.as_super(t, fq) {
        Ok(Some(_)) => Some(true),
        Err(()) => Some(false),
        Ok(None) => None,
    }
}

/// Whether an expression's type is class `fq` or a subtype of it; `None`: not known.
pub fn expr_is_subtype(cx: &mut Typed, e: u32, fq: &str) -> Option<bool> {
    let t = type_of(cx, e)?;
    is_subtype(cx, &t, fq)
}

/// Every supertype of class `fq` (itself and `kotlin.Any` included), by qualified name; `None`
/// unless all of them are known.
pub fn supertypes(cx: &mut Typed, fq: &str) -> Option<Vec<String>> {
    let lin = cx.sem.lin(fq);
    lin.complete.then(|| lin.items.iter().filter_map(ty::fq_of).map(String::from).collect())
}

/// Whether node `n` runs in composition (inside a `@Composable` function or lambda, as androidx's
/// lint `isInvokedWithinComposable` answers); `Some(false)` inside `remember { }`. `None`: not
/// known.
pub fn in_composition(cx: &mut Typed, n: u32) -> Option<bool> {
    if !composable::may_be_in_composition(cx.f, n) {
        return Some(false);
    }
    composable::in_composition(cx, n)
}

/// The argument expression a call passes for the parameter named `name` of `callee`, as written
/// (a trailing lambda is the last parameter's): `Some(None)` when it passes none (the default).
/// `None`: `callee` has no such parameter, the arguments do not fit its parameters, or several go
/// to it (a `vararg`).
pub fn argument(cx: &Typed, call: u32, callee: &Callee, name: &str) -> Option<Option<u32>> {
    let index = callee.sig.params.iter().position(|p| &*p.name == name)?;
    let args = cx.arguments(call, callee)?;
    let mut given = args.iter().filter(|(_, p)| *p == index).map(|(e, _)| *e);
    let first = given.next();
    if given.next().is_some() {
        return None;
    }
    Some(first)
}

/// `argument` for every declaration the call can mean: the same answer from all of them.
pub fn argument_for(cx: &mut Typed, call: u32, name: &str) -> Option<Option<u32>> {
    callees(cx, call, |cx, c| argument(cx, call, c, name))
}

/// Standard library functions whose lambda runs for each element (or each time): a node in it
/// runs once per iteration.
const REPEATING: &[&str] = &[
    "all", "any", "associate", "associateBy", "associateByTo", "associateTo", "associateWith", "associateWithTo", "chunked", "count", "distinctBy", "dropLastWhile",
    "dropWhile", "filter", "filterIndexed", "filterIndexedTo", "filterKeys", "filterNot", "filterNotTo", "filterTo", "filterValues", "find", "findLast", "first",
    "firstNotNullOf", "firstNotNullOfOrNull", "firstOrNull", "flatMap", "flatMapIndexed", "flatMapTo", "fold", "foldIndexed", "foldRight", "foldRightIndexed", "forEach",
    "forEachIndexed", "generateSequence", "groupBy", "groupByTo", "indexOfFirst", "indexOfLast", "joinTo", "joinToString", "last", "lastOrNull", "map", "mapIndexed",
    "mapIndexedNotNull", "mapIndexedNotNullTo", "mapIndexedTo", "mapKeys", "mapNotNull", "mapNotNullTo", "mapTo", "mapValues", "maxBy", "maxByOrNull", "maxOf",
    "maxOfOrNull", "maxOfWith", "minBy", "minByOrNull", "minOf", "minOfOrNull", "minOfWith", "none", "onEach", "onEachIndexed", "partition", "reduce", "reduceIndexed",
    "reduceIndexedOrNull", "reduceOrNull", "removeAll", "repeat", "retainAll", "runningFold", "runningFoldIndexed", "runningReduce", "scan", "scanIndexed", "single",
    "singleOrNull", "sortBy", "sortByDescending", "sortedBy", "sortedByDescending", "sumBy", "sumOf", "takeLastWhile", "takeWhile", "windowed", "zip", "zipWithNext",
];

/// Standard library functions that run their lambda at most once, in place: a node in it runs as
/// often as the call does.
const IN_PLACE: &[&str] = &["also", "apply", "buildList", "buildMap", "buildSet", "buildString", "let", "run", "synchronized", "takeIf", "takeUnless", "use", "with"];

/// The standard library's packages those functions are in.
const STDLIB: &[&str] = &["kotlin", "kotlin.collections", "kotlin.sequences", "kotlin.text", "kotlin.io"];

/// Whether a declaration a lambda is passed to runs it once per element (`Some(true)`), at most
/// once in place (`Some(false)`), or is not known to do either.
fn runs_lambda_repeatedly(c: &Callee) -> Option<bool> {
    let sig = &c.sig;
    if sig.kind != SigKind::Fun {
        return None;
    }
    let name = &*sig.name;
    if !sig.member && STDLIB.contains(&&*sig.owner) {
        if REPEATING.binary_search(&name).is_ok() {
            return Some(true);
        }
        if IN_PLACE.binary_search(&name).is_ok() {
            return Some(false);
        }
        return None;
    }
    // Java's `Iterable.forEach` and `Map.forEach`, where the resolver sees the member.
    (sig.member && name == "forEach" && matches!(&*sig.owner, "java.lang.Iterable" | "java.util.Map")).then_some(true)
}

/// The call a lambda (or an anonymous function) is an argument of: `xs.forEach { … }`,
/// `xs.forEach(label@{ … })`, `run({ … })`. `None` for a lambda that is not one.
fn call_of_lambda(f: &KtFile, lambda: u32) -> Option<u32> {
    let tree = f.tree;
    let mut cur = lambda;
    let mut p = tree.parent_of(cur)?;
    while matches!(tree.k(p), K::Labeled | K::Annotated | K::Parenthesized) {
        cur = p;
        p = tree.parent_of(cur)?;
    }
    match tree.k(p) {
        K::LambdaArgument => tree.parent_of(p).filter(|&c| tree.k(c) == K::Call),
        K::ValueArgument => {
            let list = tree.parent_of(p).filter(|&l| tree.k(l) == K::ValueArgumentList)?;
            tree.parent_of(list).filter(|&c| tree.k(c) == K::Call)
        }
        _ => None,
    }
}

/// Whether a declaration that ends the walk (a function, an accessor, a class) is itself inside
/// code (a block, a lambda, an object expression): a local function or class, whose code may run
/// any number of times per iteration of a loop around it.
fn declared_in_code(f: &KtFile, decl: u32) -> bool {
    let tree = f.tree;
    let mut cur = decl;
    while let Some(p) = tree.parent_of(cur) {
        if matches!(tree.k(p), K::Block | K::Lambda | K::ObjectLiteral | K::Body) {
            return true;
        }
        cur = p;
    }
    false
}

/// Whether node `n` runs once per iteration of a loop around it, in the same function: in the
/// body of a `for`, `while` or `do`/`while` (or the condition of a `while`, which runs as often),
/// or in a lambda passed to a standard library function that calls it for each element
/// (`forEach`, `map`, `filter`, `repeat`, … resolved to `kotlin.*`). A lambda passed to `let`,
/// `run`, `apply`, `use`, … runs in place: the walk goes on above it.
///
/// `Some(false)`: not in a loop of its function (a `for`'s range runs once, so it is not). `None`:
/// not known: a lambda passed to another function, or not resolved, or kept for later (it may be
/// called any number of times), and code in a local function or class.
pub fn in_loop(cx: &mut Typed, n: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Body | K::Condition => {
                if tree.parent_of(p).is_some_and(|l| match tree.k(l) {
                    K::For => tree.k(p) == K::Body,
                    K::While | K::DoWhile => true,
                    _ => false,
                }) {
                    return Some(true);
                }
            }
            K::Lambda => {
                let call = call_of_lambda(f, p)?;
                if callees(cx, call, |_, c| runs_lambda_repeatedly(c))? {
                    return Some(true);
                }
                // Runs in place: the call's own place decides.
                cur = call;
                continue;
            }
            K::Fun if f.name(p).is_none() => {
                let call = call_of_lambda(f, p)?;
                if callees(cx, call, |_, c| runs_lambda_repeatedly(c))? {
                    return Some(true);
                }
                cur = call;
                continue;
            }
            K::Property if tree.parent_of(p).is_some_and(|q| matches!(tree.k(q), K::File | K::ClassBody)) => {
                return if declared_in_code(f, p) { None } else { Some(false) };
            }
            K::Fun | K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor | K::Class | K::ObjectDeclaration | K::EnumEntry | K::ObjectLiteral => {
                return if declared_in_code(f, p) { None } else { Some(false) };
            }
            K::File => return Some(false),
            _ => {}
        }
        cur = p;
    }
    Some(false)
}

/// `callees` over the declarations the call can mean that `fits` keeps: an overload the call
/// is known not to mean (its arguments do not fit, `arguments_fit`, or an argument's type rules it
/// out) is left out before the others must agree. `None` when no declaration is kept.
pub fn callees_where<'s, 'a, X: PartialEq>(
    cx: &mut Typed<'s, 'a>,
    call: u32,
    mut fits: impl FnMut(&mut Typed<'s, 'a>, &Callee) -> bool,
    mut ask: impl FnMut(&mut Typed<'s, 'a>, &Callee) -> Option<X>,
) -> Option<X> {
    let all = cx.callees_rc(call).ok()?;
    let mut out: Option<X> = None;
    for c in all.iter() {
        if !fits(cx, c) {
            continue;
        }
        let x = ask(cx, c)?;
        match &out {
            None => out = Some(x),
            Some(o) if *o == x => {}
            Some(_) => return None,
        }
    }
    out
}

/// Whether a call's arguments fit a declaration's parameters (`Typed::arguments`): not too many,
/// every name one of its parameters. `false` is certain: the call cannot mean that declaration.
pub fn arguments_fit(cx: &Typed, call: u32, callee: &Callee) -> bool {
    cx.arguments(call, callee).is_some()
}

/// `arguments_fit`, and no argument's known type is certainly not of its parameter's class: an
/// `items(list)` cannot mean `items(count: Int, …)`. Literals (which may take a numeric type),
/// lambdas, callable references, `vararg`s, type parameters and unknown types do not rule a
/// declaration out.
pub fn argument_types_fit(cx: &mut Typed, call: u32, callee: &Callee) -> bool {
    let Some(args) = cx.arguments(call, callee) else { return false };
    let f = cx.f;
    for (e, i) in args {
        let Some(p) = callee.sig.params.get(i) else { continue };
        let e = deparenthesize(f, e);
        if p.vararg || matches!(f.tree.k(e), K::Lambda | K::CallableRef | K::Labeled | K::IntConst | K::FloatConst | K::CharConst | K::Null) {
            continue;
        }
        let Some(fq) = ty::fq_of(&p.ty) else { continue };
        if fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines.SuspendFunction") {
            continue;
        }
        let Some(t) = type_of(cx, e) else { continue };
        if is_subtype(cx, &t, fq) == Some(false) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_are_sorted_for_binary_search() {
        assert!(REPEATING.windows(2).all(|w| w[0] < w[1]), "REPEATING");
        assert!(IN_PLACE.windows(2).all(|w| w[0] < w[1]), "IN_PLACE");
        assert!(!REPEATING.iter().any(|r| IN_PLACE.contains(r)));
    }
}
