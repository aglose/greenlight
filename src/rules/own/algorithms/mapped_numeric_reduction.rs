//! `xs.map { f }.sum()` (or `.max()`, `.min()`, `.maxOrNull()`, `.minOrNull()`): a list built
//! only to be folded once, where `sumOf { f }` (`maxOf`, `minOf`, `maxOfOrNull`, `minOfOrNull`)
//! folds in the same pass, with the same result, the same order of `f` calls and the same
//! exceptions (the standard library's `_Collections.kt`).
//!
//! Reports only where every declaration both calls can mean is the standard library's, `map`
//! has one argument (a lambda or a callable reference) and no type arguments, and the element
//! type of `map`'s result is known and not null: `Int`, `Long` or `Double` for `sum` (no `sumOf`
//! for `Float`, `Short`, `Byte`); those, `Short`, `Byte`, `Char`, `Float` or `String` for the
//! others. A lambda whose result is an integer literal (`map { 1 }`) is silent (`sumOf { 1 }`
//! is chosen only by `@OverloadResolutionByLambdaReturnType`, a warning under K1), and so is an
//! identity `map { it }` (detekt's `RedundantHigherOrderMapUsage`). A `Map` receiver has no
//! `sumOf`: `map { … }.sum()` on one says `entries.sumOf { … }`.
//!
//! Deviation from the specification: an own rule has one fix class, so the cases the
//! specification makes `suggested` (a callable reference, `Map` with `sum`) are reported without
//! an edit, and every edit offered is safe. The edit is withheld, too, where a comment would be
//! lost, the lambda names its label (`return@map`), the chain mixes `.` and `?.`, `map` has an
//! implicit receiver, or the new name could mean anything but the standard library's function
//! there (a member, or another extension in scope: `ask::binds_only_to`).

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "MappedNumericReduction",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`map { }` followed by `sum()`/`max()`/`min()` builds a throwaway list (or, on a sequence, adds a step); fold with `sumOf`/`maxOf`/`minOf` instead.",
    rationale: "On a collection or an array, `map` allocates an `ArrayList` holding every projected (boxed) value only for `sum()` or `max()` to read it once; on a `Sequence` it adds a lazy step (a `TransformingSequence`) that every value is pulled through. In the Kotlin standard library (`_Collections.kt`, `_Sequences.kt`), `sumOf`, `maxOf` and `minOf` run the same loop over the selector's values, so the result, the order of selector calls and the empty-input behaviour are unchanged, without the list or the extra step.",
    how_to_fix: "Rename the `map` call to `sumOf` (for `sum()`), `maxOf`/`minOf` (for `max()`/`min()`) or `maxOfOrNull`/`minOfOrNull` (for the `OrNull` forms), keep its lambda or reference as it is, and delete the following `.sum()`/`.max()`/… call. If the lambda contains `return@map`, rename that label to the new function name. For a `Map` receiver and `sum()`, write `entries.sumOf { … }`.",
    before: "data class Item(val name: String, val price: Int)\n\nfun total(items: List<Item>): Int = items.map { it.price }.sum()\n\nfun longestName(items: List<Item>): Int = items.map { it.name.length }.max()\n",
    after: "data class Item(val name: String, val price: Int)\n\nfun total(items: List<Item>): Int = items.sumOf { it.price }\n\nfun longestName(items: List<Item>): Int = items.maxOf { it.name.length }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The packages of the standard library's `map` and of its replacements.
const PACKAGES: &[&str] = &["kotlin.collections", "kotlin.sequences", "kotlin.text"];

/// The receivers of the standard library's `map`.
const MAP_RECEIVERS: &[&str] = &[
    "kotlin.collections.Iterable",
    "kotlin.collections.Map",
    "kotlin.sequences.Sequence",
    "kotlin.CharSequence",
    "kotlin.Array",
    "kotlin.BooleanArray",
    "kotlin.ByteArray",
    "kotlin.CharArray",
    "kotlin.DoubleArray",
    "kotlin.FloatArray",
    "kotlin.IntArray",
    "kotlin.LongArray",
    "kotlin.ShortArray",
];

/// Element types `sumOf` has an overload for (and whose `sum()` it equals).
const SUM_TYPES: &[&str] = &["kotlin.Int", "kotlin.Long", "kotlin.Double"];

/// Element types whose `compareTo` is pure and that `maxOf`/`minOf` take.
const ORDER_TYPES: &[&str] = &["kotlin.Int", "kotlin.Long", "kotlin.Short", "kotlin.Byte", "kotlin.Char", "kotlin.Double", "kotlin.Float", "kotlin.String"];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        // `<map(…)>.TERM()`, no arguments.
        let Some(term) = callee_name(f, n) else { return };
        let new = match term {
            b"sum" => "sumOf",
            b"max" => "maxOf",
            b"min" => "minOf",
            b"maxOrNull" => "maxOfOrNull",
            b"minOrNull" => "minOfOrNull",
            _ => return,
        };
        if arg_count(f, n) != 0 || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(recv) = tree.first_child(outer) else { return };
        let (map, inner) = match tree.k(recv) {
            K::Call => (recv, None),
            K::DotQualified | K::SafeQualified => match tree.last_child(recv).filter(|&c| tree.k(c) == K::Call) {
                Some(c) => (c, Some(recv)),
                None => return,
            },
            _ => return,
        };
        if callee_name(f, map) != Some(b"map") || arg_count(f, map) != 1 || tree.child(map, K::TypeArgumentList).is_some() {
            return;
        }
        let Some(arg) = only_argument(f, map) else { return };
        let lambda = unlabeled(f, arg).filter(|&l| tree.k(l) == K::Lambda);
        if lambda.is_none() && tree.k(arg) != K::CallableRef {
            return;
        }
        if let Some(l) = lambda {
            if is_identity(f, l) || int_literal_result(f, l) {
                return;
            }
        }
        // Types: the standard library's `map` and terminal.
        let term_name = std::str::from_utf8(term).unwrap_or_default();
        if ask::calls_fun_in(cx, n, term_name, ask::STDLIB_COLLECTIONS) != Some(true) {
            return;
        }
        let Some(receiver) = ask::callees(cx, map, |_, c| ask::is_fun_in(c, "map", PACKAGES).then(|| ask::receiver_class(c).map(String::from)).flatten()) else {
            return;
        };
        if !MAP_RECEIVERS.contains(&receiver.as_str()) {
            return;
        }
        let Some((list, element)) = element_type(cx, map) else { return };
        let types = if term == b"sum" { SUM_TYPES } else { ORDER_TYPES };
        if !types.contains(&element.as_str()) {
            return;
        }
        // `max()`/`min()` of Kotlin 1.7 and later, which return the element (not `T?`).
        if matches!(term, b"max" | b"min") && !returns_element(cx, term_name, list) {
            return;
        }
        let map_sum = receiver == "kotlin.collections.Map" && term == b"sum";
        if !map_sum && !replacement_exists(cx, new, &receiver) {
            return;
        }
        // The name the message gives must mean the standard library's function there (the
        // receiver's own, or a project's extension of that name, would be another call): a
        // receiver written out, of a known type.
        let Some(inner) = inner else { return };
        let Some(recv_expr) = tree.first_child(inner) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv_expr) else { return };
        let binds = if map_sum { entries_type(cx, &recv_ty).and_then(|t| ask::binds_only_to(cx, map, &t, "sumOf", PACKAGES)) } else { ask::binds_only_to(cx, map, &recv_ty, new, PACKAGES) };
        if binds != Some(true) {
            return;
        }
        let at = tree.first_child(map).unwrap_or(map);
        let shown = if map_sum { "entries.sumOf" } else { new };
        out.report(&META, map, f.span(at).0, format!("Use `{shown} {{ … }}` instead of `map {{ … }}.{term_name}()`"));
        // The edit: a lambda (not a reference), not `Map` with `sum`, the chain all `.` or all
        // `?.` (`edit::rename_call` withholds it where a label names `map` or the new name).
        if lambda.is_none() || map_sum || (tree.k(inner) == K::SafeQualified) != (tree.k(outer) == K::SafeQualified) {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, map, new), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}

/// The type of a `Map`'s `entries` (`Set<Map.Entry<K, V>>`), from the member.
fn entries_type(cx: &mut Typed, map: &Ty) -> Option<Ty> {
    let t = ty::with_null(map.clone(), ty::Null::NotNull);
    let (members, complete) = cx.sem.members(&t, "entries");
    let [m] = &members[..] else { return None };
    (complete && m.sig.kind == SigKind::Prop).then(|| ty::subst(&m.sig.ret, &m.env))
}

/// The class of `map`'s result (`List` or `Sequence`) and its element type (`R` of `List<R>`),
/// when that is a class type that is not null.
fn element_type(cx: &mut Typed, map: u32) -> Option<(&'static str, String)> {
    let t = ask::type_of(cx, map)?;
    let Ty::Class { fq, args, .. } = &t else { return None };
    let list = match &**fq {
        "kotlin.collections.List" => "kotlin.collections.List",
        "kotlin.sequences.Sequence" => "kotlin.sequences.Sequence",
        _ => return None,
    };
    match &args.first()?.ty {
        Ty::Class { fq, null: ty::Null::NotNull, .. } => Some((list, fq.to_string())),
        _ => None,
    }
}

/// Whether the standard library on the classpath has the `max()`/`min()` of Kotlin 1.7 and later
/// for `list` (`Iterable` or `Sequence`): not deprecated, returning the element, not `T?` as
/// those of 1.4 to 1.6 did. The resolver does not choose among the overloads; this is what the
/// call can mean.
fn returns_element(cx: &mut Typed, term: &str, list: &str) -> bool {
    let (pkg, recv) = if list == "kotlin.sequences.Sequence" { ("kotlin.sequences", "kotlin.sequences.Sequence") } else { ("kotlin.collections", "kotlin.collections.Iterable") };
    cx.sem.w.cp.callables(pkg, term).iter().any(|c| {
        c.params.is_empty()
            && c.receiver.as_ref().and_then(ty::fq_of) == Some(recv)
            && c.flags & crate::classpath::callable_flags::DEPRECATED == 0
            && matches!(c.ret, Ty::Class { null: ty::Null::NotNull, .. } | Ty::Param { null: ty::Null::NotNull, .. })
    })
}

/// Whether the standard library declares `new` with a receiver of class `receiver`.
fn replacement_exists(cx: &mut Typed, new: &str, receiver: &str) -> bool {
    PACKAGES.iter().any(|p| cx.sem.w.cp.callables(p, new).iter().any(|c| c.receiver.as_ref().and_then(ty::fq_of) == Some(receiver)))
}

/// How many arguments a call passes: value arguments and a trailing lambda.
fn arg_count(f: &KtFile, call: u32) -> usize {
    f.tree
        .children(call)
        .map(|c| match f.tree.k(c) {
            K::ValueArgumentList => f.tree.children(c).filter(|&a| f.tree.k(a) == K::ValueArgument).count(),
            K::LambdaArgument => 1,
            _ => 0,
        })
        .sum()
}

/// The expression of a call's only argument (a value argument, unnamed, or a trailing lambda).
fn only_argument(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    if let Some(l) = tree.child(call, K::LambdaArgument) {
        return tree.last_child(l);
    }
    let a = value_args(f, call).next()?;
    if tree.child(a, K::ValueArgumentName).is_some() || f.text(a).starts_with(b"*") {
        return None;
    }
    tree.last_child(a)
}

/// The lambda under its labels and parentheses (`label@{ … }`).
fn unlabeled(f: &KtFile, mut e: u32) -> Option<u32> {
    let tree = f.tree;
    while matches!(tree.k(e), K::Labeled | K::Parenthesized | K::Annotated) {
        e = tree.last_child(e)?;
    }
    Some(e)
}

/// The statements of a lambda's body.
fn lambda_block(f: &KtFile, lambda: u32) -> Option<u32> {
    let lit = f.tree.child(lambda, K::FunctionLiteral)?;
    f.tree.child(lit, K::Block)
}

/// The name of a lambda's only parameter: `it`, or the one it declares.
fn lambda_param<'a>(f: &KtFile<'a>, lambda: u32) -> Option<&'a [u8]> {
    let tree = f.tree;
    let lit = tree.child(lambda, K::FunctionLiteral)?;
    match tree.child(lit, K::ValueParameterList) {
        None => Some(b"it"),
        Some(list) => {
            let mut ps = tree.children(list).filter(|&p| tree.k(p) == K::ValueParameter);
            let p = ps.next()?;
            if ps.next().is_some() {
                return None;
            }
            f.name(p)
        }
    }
}

/// Whether a lambda's result is its own parameter (`map { it }`).
fn is_identity(f: &KtFile, lambda: u32) -> bool {
    let (Some(block), Some(param)) = (lambda_block(f, lambda), lambda_param(f, lambda)) else { return false };
    f.tree.last_child(block).is_some_and(|e| f.tree.k(e) == K::NameRef && ident(f, e) == param)
}

/// Whether one of a lambda's results (its last statement, through `if`, `when`, `try` and
/// parentheses, and the value of any `return@label`) is an integer literal or arithmetic of
/// integer literals only.
fn int_literal_result(f: &KtFile, lambda: u32) -> bool {
    let tree = f.tree;
    let Some(block) = lambda_block(f, lambda) else { return false };
    if tree.last_child(block).is_some_and(|e| result_is_int_literal(f, e)) {
        return true;
    }
    let (s, e) = (lambda, tree.end[lambda as usize]);
    (s..e).any(|r| tree.k(r) == K::Return && tree.child(r, K::LabelQualifier).is_some() && tree.last_child(r).is_some_and(|v| tree.k(v) != K::LabelQualifier && result_is_int_literal(f, v)))
}

fn result_is_int_literal(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::Block => tree.last_child(e).is_some_and(|x| result_is_int_literal(f, x)),
        K::Then | K::Else => tree.last_child(e).is_some_and(|x| result_is_int_literal(f, x)),
        K::If => tree.children(e).filter(|&c| matches!(tree.k(c), K::Then | K::Else)).any(|c| result_is_int_literal(f, c)),
        K::When => tree.children(e).filter(|&c| tree.k(c) == K::WhenEntry).any(|w| tree.last_child(w).is_some_and(|x| result_is_int_literal(f, x))),
        K::Try => tree.children(e).any(|c| match tree.k(c) {
            K::Block => result_is_int_literal(f, c),
            K::Catch => tree.last_child(c).is_some_and(|x| result_is_int_literal(f, x)),
            _ => false,
        }),
        _ => int_arithmetic(f, e),
    }
}

/// An integer literal, its negation, or arithmetic whose operands are all such.
fn int_arithmetic(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::IntConst => true,
        K::Parenthesized => tree.last_child(e).is_some_and(|x| int_arithmetic(f, x)),
        K::Prefix => tree.child(e, K::OperationRef).is_some_and(|o| matches!(ident(f, o), b"-" | b"+")) && tree.last_child(e).is_some_and(|x| int_arithmetic(f, x)),
        K::Binary => {
            let op = tree.child(e, K::OperationRef).map(|o| f.text(o));
            matches!(op, Some(b"+" | b"-" | b"*" | b"/" | b"%")) && tree.children(e).filter(|&c| tree.k(c) != K::OperationRef).all(|x| int_arithmetic(f, x))
        }
        _ => false,
    }
}
