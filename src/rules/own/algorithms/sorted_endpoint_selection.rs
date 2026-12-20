//! `xs.sortedBy { k }.first()` and the like: a whole sort (O(n log n), and a copy) to take one
//! end, where `minBy { k }` finds the same element in one pass.
//!
//! Only the pairs whose ties agree are reported (the standard library's sort is stable, and
//! `minBy`/`maxBy` keep the first of equal keys): `sortedBy`/`sortedByDescending` then
//! `first()`/`firstOrNull()`; `sorted()`/`sortedDescending()` then `first()`/`firstOrNull()` (not
//! of `Double` or `Float`: `min()` propagates NaN, a sort puts it last); `sorted()`/
//! `sortedDescending()` then `last()`/`lastOrNull()` of `Int`, `Long`, `Short`, `Byte`, `Char`,
//! `String` only (equal values are equal, but the stable sort ends on the last of them and
//! `max()`/`min()` keep the first: another boxed object, so these rows get no edit). The selector must be free of effects (it
//! runs about 2·n·log n times in a sort, n times in `minBy`): a property reference, or one
//! expression of the lambda's parameter, literals, property reads, `?:`, and operators on
//! primitives. Its type must be known and not null. Every declaration of both calls must be the
//! standard library's, and the replacement (of Kotlin 1.7 and later for `minBy`/`min`, which
//! return the element) must be on the classpath.
//!
//! Deviation from the specification: an own rule has one fix class, so the `first()`/`last()`
//! rows, whose fix the specification makes `suggested` (on an empty collection the exception's
//! message changes), are reported without an edit; the `OrNull` rows have the safe edit, the
//! natural-order ones only on the `first` rows and for primitives or `String`. It is withheld, too, where a comment would be lost, the chain mixes `.` and `?.`, the sort has an
//! implicit receiver, or the new name could mean anything but the standard library's function
//! there (`ask::binds_only_to`).

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "SortedEndpointSelection",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Sorting a collection to take its first element does O(n log n) work and copies it; `minBy`/`maxBy`/`min`/`max` find the same element in one pass.",
    rationale: "`sortedBy { }` copies the elements into an array and sorts it only for `first()` to read one end. The standard library's `minBy`/`maxBy` (`_Collections.kt`) keep the first element with the smallest/largest key, which is exactly what the stable sort puts first, so the result is the same element. Only the `first()` ends are equivalent: after a stable sort `last()` is the last of several tied elements, while `maxBy` returns the first.",
    how_to_fix: "Replace `sortedBy { k }.first()` with `minBy { k }`, `sortedByDescending { k }.first()` with `maxBy { k }`, `sorted().first()` with `min()`, `sortedDescending().first()` with `max()`, and the `firstOrNull()` forms with `minByOrNull`/`maxByOrNull`/`minOrNull`/`maxOrNull`. Keep the selector unchanged. If code depends on the empty-collection exception's message (\"List is empty.\"), keep the original or use the `OrNull` form with your own exception.",
    before: "data class Task(val title: String, val priority: Int)\n\nfun mostUrgent(tasks: List<Task>): Task? = tasks.sortedBy { it.priority }.firstOrNull()\n\nfun top(tasks: List<Task>): Task? = tasks.sortedByDescending { it.priority }.firstOrNull()\n",
    after: "data class Task(val title: String, val priority: Int)\n\nfun mostUrgent(tasks: List<Task>): Task? = tasks.minByOrNull { it.priority }\n\nfun top(tasks: List<Task>): Task? = tasks.maxByOrNull { it.priority }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The receivers of the standard library's sorts.
const SORT_RECEIVERS: &[&str] = &[
    "kotlin.collections.Iterable",
    "kotlin.sequences.Sequence",
    "kotlin.Array",
    "kotlin.ByteArray",
    "kotlin.CharArray",
    "kotlin.DoubleArray",
    "kotlin.FloatArray",
    "kotlin.IntArray",
    "kotlin.LongArray",
    "kotlin.ShortArray",
];

/// The receivers of the standard library's `first()`, `last()` and their `OrNull` forms that a
/// sort's result can meet.
const END_RECEIVERS: &[&str] = &["kotlin.collections.List", "kotlin.collections.Iterable", "kotlin.sequences.Sequence"];

/// Element types a sort and `min()`/`max()` order alike (NaN aside: no `Double`, no `Float`).
const NOT_FLOATING: &[&str] = &["kotlin.Double", "kotlin.Float", "java.lang.Double", "java.lang.Float"];

/// Element types whose equal values cannot be told apart: which of the tied ones `last()` takes
/// does not matter.
const VALUE_TYPES: &[&str] = &["kotlin.Int", "kotlin.Long", "kotlin.Short", "kotlin.Byte", "kotlin.Char", "kotlin.String"];

/// Primitive types whose operators are members without effects.
const PRIMITIVES: &[&str] = &["kotlin.Int", "kotlin.Long", "kotlin.Short", "kotlin.Byte", "kotlin.Char", "kotlin.Double", "kotlin.Float", "kotlin.Boolean"];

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
        // `<sort(…)>.END()`, no arguments.
        let Some(end) = callee_name(f, n) else { return };
        if !matches!(end, b"first" | b"firstOrNull" | b"last" | b"lastOrNull") || arg_count(f, n) != 0 || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(recv) = tree.first_child(outer) else { return };
        let (sort, inner) = match tree.k(recv) {
            K::Call => (recv, None),
            K::DotQualified | K::SafeQualified => match tree.last_child(recv).filter(|&c| tree.k(c) == K::Call) {
                Some(c) => (c, Some(recv)),
                None => return,
            },
            _ => return,
        };
        let Some(sort_name) = callee_name(f, sort) else { return };
        let keyed = matches!(sort_name, b"sortedBy" | b"sortedByDescending");
        let or_null = end.ends_with(b"OrNull");
        let first = end.starts_with(b"first");
        let new = match (sort_name, first) {
            (b"sortedBy", true) => "minBy",
            (b"sortedByDescending", true) => "maxBy",
            (b"sorted", true) | (b"sortedDescending", false) => "min",
            (b"sortedDescending", true) | (b"sorted", false) => "max",
            _ => return,
        };
        let new = if or_null { format!("{new}OrNull") } else { new.to_string() };
        if tree.child(sort, K::TypeArgumentList).is_some() || arg_count(f, sort) != usize::from(keyed) {
            return;
        }
        // The selector: a property reference, or a lambda of one expression without effects. A
        // project property with a getter or a delegate of its own is still read once per element
        // by the scan, but in another order than by the sort: no edit (the advice still holds).
        let mut plain = true;
        let selector = if keyed {
            let Some(arg) = only_argument(f, sort).and_then(|a| unlabeled(f, a)) else { return };
            match tree.k(arg) {
                K::Lambda => {
                    let Some(e) = single_expression(f, arg) else { return };
                    let Some(param) = lambda_param(f, arg) else { return };
                    if !quiet(cx, e, param) {
                        return;
                    }
                    plain = !reads_written_getter(cx, e);
                    Some(e)
                }
                K::CallableRef => {
                    if !property_reference(cx, arg) {
                        return;
                    }
                    plain = !reads_written_getter(cx, arg);
                    None
                }
                _ => return,
            }
        } else {
            None
        };
        // Types: the standard library's sort and end.
        let end_name = std::str::from_utf8(end).unwrap_or_default();
        let sort_str = std::str::from_utf8(sort_name).unwrap_or_default();
        let stdlib = |c: &Callee, name: &str, receivers: &[&str]| ask::is_fun_in(c, name, ask::STDLIB_COLLECTIONS) && ask::receiver_class(c).is_some_and(|r| receivers.contains(&r));
        if ask::callees(cx, n, |_, c| Some(stdlib(c, end_name, END_RECEIVERS))) != Some(true) {
            return;
        }
        let Some(receiver) = ask::callees(cx, sort, |_, c| stdlib(c, sort_str, SORT_RECEIVERS).then(|| ask::receiver_class(c).map(String::from)).flatten()) else {
            return;
        };
        // Whether the comparisons are the standard library's own (a primitive's or a `String`'s
        // `compareTo`): elsewhere the sort and the scan call a class's `compareTo` in another
        // order, so the edit is left out (the advice still holds).
        let mut standard_order = true;
        if !keyed {
            let Some(element) = element_type(cx, sort) else { return };
            if NOT_FLOATING.contains(&element.as_str()) || (!first && !VALUE_TYPES.contains(&element.as_str())) {
                return;
            }
            // A `last` row (`sorted().last()`, `sortedDescending().last()`): of equal elements
            // the stable sort puts the last one there, while `max()`/`min()` keep the first
            // (`if (max < e) max = e`), another object for a boxed `Int` or a `String`. The
            // `first` rows take the first of the equal elements either way.
            standard_order = first && (PRIMITIVES.contains(&element.as_str()) || element == "kotlin.String");
        }
        // The key's type: known, not null, not a type parameter.
        if let Some(e) = selector {
            match ask::type_of(cx, e) {
                Some(Ty::Class { fq, null: ty::Null::NotNull, .. }) => standard_order = PRIMITIVES.contains(&&*fq) || &*fq == "kotlin.String",
                _ if primitive(cx, e) => {}
                _ => return,
            }
        } else if keyed {
            standard_order = reference_key_standard(cx, sort);
        }
        if !replacement_exists(cx, &new, &receiver, or_null) {
            return;
        }
        // The name the message gives must mean the standard library's function there: a receiver
        // written out, of a known type.
        let Some(inner) = inner else { return };
        let Some(recv_expr) = tree.first_child(inner) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv_expr) else { return };
        if ask::binds_only_to(cx, sort, &recv_ty, &new, ask::STDLIB_COLLECTIONS) != Some(true) {
            return;
        }
        let at = tree.first_child(sort).unwrap_or(sort);
        let message = if keyed {
            format!("Use `{new} {{ … }}` instead of sorting with `{sort_str} {{ … }}` to take `{end_name}()`")
        } else {
            format!("Use `{new}()` instead of sorting with `{sort_str}()` to take `{end_name}()`")
        };
        out.report(&META, sort, f.span(at).0, message);
        // The edit, for the `OrNull` rows only (the others change the exception's message), of
        // standard comparisons, the chain all `.` or all `?.` (`edit::rename_call` withholds it
        // where a label names the old or the new name).
        if !or_null || !standard_order || !plain || (tree.k(inner) == K::SafeQualified) != (tree.k(outer) == K::SafeQualified) {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, sort, &new), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}

/// Whether a selector reads a project property whose getter or delegate the project writes.
fn reads_written_getter(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    (e..tree.end[e as usize]).any(|x| {
        let (recv, sel) = match tree.k(x) {
            K::DotQualified | K::SafeQualified | K::CallableRef => (tree.first_child(x), tree.last_child(x)),
            _ => return false,
        };
        let (Some(recv), Some(sel)) = (recv, sel) else { return false };
        if tree.k(sel) != K::NameRef {
            return false;
        }
        let written = |p: &crate::sem::Sig| p.decl.is_some() && p.flags & (crate::sem::stub::flag::GETTER | crate::sem::stub::flag::DELEGATED) != 0;
        if tree.k(x) == K::CallableRef {
            let crate::sem::infer::Qual::Class(fq) = cx.sem.qualifier(recv) else { return true };
            let (members, _) = cx.sem.members(&ty::cls(&fq), std::str::from_utf8(f.text(sel)).unwrap_or_default());
            return members.iter().any(|m| written(&m.sig));
        }
        match cx.sem.selector_props(recv, sel) {
            Ok(props) => props.iter().any(|p| written(p)),
            Err(_) => true,
        }
    })
}

/// Whether the property a `sortedBy(X::p)` reference reads is of a primitive type or `String`.
fn reference_key_standard(cx: &mut Typed, sort: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(r) = only_argument(f, sort).and_then(|a| unlabeled(f, a)).filter(|&r| tree.k(r) == K::CallableRef) else { return false };
    let names: Vec<u32> = tree.children(r).collect();
    let [class, prop] = names[..] else { return false };
    let crate::sem::infer::Qual::Class(fq) = cx.sem.qualifier(class) else { return false };
    let (members, _) = cx.sem.members(&ty::cls(&fq), std::str::from_utf8(f.text(prop)).unwrap_or_default());
    !members.is_empty() && members.iter().all(|m| ty::fq_of(&m.sig.ret).is_some_and(|t| PRIMITIVES.contains(&t) || t == "kotlin.String"))
}

/// The element type of a sort's result (`T` of `List<T>` or `Sequence<T>`), when it is a class
/// type that is not null.
fn element_type(cx: &mut Typed, sort: u32) -> Option<String> {
    let t = ask::type_of(cx, sort)?;
    let Ty::Class { fq, args, .. } = &t else { return None };
    if !matches!(&**fq, "kotlin.collections.List" | "kotlin.sequences.Sequence") {
        return None;
    }
    match &args.first()?.ty {
        Ty::Class { fq, null: ty::Null::NotNull, .. } => Some(fq.to_string()),
        _ => None,
    }
}

/// Whether the standard library declares `new` for `receiver`; for `minBy`, `maxBy`, `min` and
/// `max`, the one of Kotlin 1.7 and later (not deprecated, returning the element, not `T?`).
fn replacement_exists(cx: &mut Typed, new: &str, receiver: &str, or_null: bool) -> bool {
    ask::STDLIB_COLLECTIONS.iter().any(|p| {
        cx.sem.w.cp.callables(p, new).iter().any(|c| {
            c.receiver.as_ref().and_then(ty::fq_of) == Some(receiver)
                && (or_null || (c.flags & crate::classpath::callable_flags::DEPRECATED == 0 && matches!(c.ret, Ty::Class { null: ty::Null::NotNull, .. } | Ty::Param { null: ty::Null::NotNull, .. })))
        })
    })
}

/// Whether `X::p` is a reference to a property (not suspend) of a class, whose type is known and
/// not null.
fn property_reference(cx: &mut Typed, r: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let names: Vec<u32> = tree.children(r).collect();
    let [class, prop] = names[..] else { return false };
    if tree.k(class) != K::NameRef || tree.k(prop) != K::NameRef {
        return false;
    }
    let crate::sem::infer::Qual::Class(fq) = cx.sem.qualifier(class) else { return false };
    let t = ty::cls(&fq);
    let (members, complete) = cx.sem.members(&t, std::str::from_utf8(f.text(prop)).unwrap_or_default());
    complete && !members.is_empty() && members.iter().all(|m| m.sig.kind == SigKind::Prop && m.sig.flags & crate::sem::stub::flag::SUSPEND == 0 && matches!(m.sig.ret, Ty::Class { null: ty::Null::NotNull, .. }))
}

/// Whether an expression has no effects and calls nothing: the lambda's parameter, literals,
/// property reads, `?:`, parentheses, and the operators `+ - * !` and comparisons on primitives.
fn quiet(cx: &mut Typed, e: u32, param: &[u8]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(e) {
        K::IntConst | K::FloatConst | K::CharConst | K::BoolConst | K::Null => true,
        K::StringTemplate => tree.children(e).all(|c| matches!(tree.k(c), K::LiteralStringEntry | K::EscapeStringEntry)),
        K::NameRef => ident(f, e) == param,
        K::Parenthesized => tree.last_child(e).is_some_and(|x| quiet(cx, x, param)),
        K::DotQualified | K::SafeQualified => {
            let (Some(recv), Some(sel)) = (tree.first_child(e), tree.last_child(e)) else { return false };
            if tree.k(sel) != K::NameRef || !quiet(cx, recv, param) {
                return false;
            }
            match cx.sem.selector_props(recv, sel) {
                Ok(props) => !props.is_empty() && props.iter().all(|p| p.kind == SigKind::Prop && p.flags & crate::sem::stub::flag::SUSPEND == 0),
                Err(_) => false,
            }
        }
        K::Prefix => {
            let Some(op) = tree.child(e, K::OperationRef) else { return false };
            let Some(x) = tree.last_child(e) else { return false };
            matches!(ident(f, op), b"-" | b"+" | b"!") && quiet(cx, x, param) && primitive(cx, x)
        }
        K::Binary => {
            let Some(op) = tree.child(e, K::OperationRef) else { return false };
            let operands: Vec<u32> = tree.children(e).filter(|&c| tree.k(c) != K::OperationRef).collect();
            if operands.len() != 2 || !operands.iter().all(|&x| quiet(cx, x, param)) {
                return false;
            }
            match f.text(op) {
                b"?:" => true,
                b"+" | b"-" | b"*" | b"<" | b">" | b"<=" | b">=" | b"==" | b"!=" | b"&&" | b"||" => operands.iter().all(|&x| primitive(cx, x)),
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether an expression's type is a primitive (not null), whose operators are members without
/// effects.
/// The resolver does not type every operator: a unary operator or arithmetic of primitives is
/// one, as the operands say.
fn primitive(cx: &mut Typed, e: u32) -> bool {
    if ask::type_of(cx, e).is_some_and(|t| matches!(&t, Ty::Class { fq, null: ty::Null::NotNull, .. } if PRIMITIVES.contains(&&**fq))) {
        return true;
    }
    let f = cx.f;
    let tree = f.tree;
    let op = tree.child(e, K::OperationRef).map(|o| f.text(o));
    match tree.k(e) {
        K::Parenthesized => tree.last_child(e).is_some_and(|x| primitive(cx, x)),
        K::Prefix => matches!(op, Some(b"-" | b"+" | b"!")) && tree.last_child(e).is_some_and(|x| primitive(cx, x)),
        K::Binary if matches!(op, Some(b"+" | b"-" | b"*" | b"<" | b">" | b"<=" | b">=" | b"==" | b"!=" | b"&&" | b"||")) => {
            let operands: Vec<u32> = tree.children(e).filter(|&c| tree.k(c) != K::OperationRef).collect();
            operands.len() == 2 && operands.iter().all(|&x| primitive(cx, x))
        }
        _ => false,
    }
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

/// A lambda's body when it is one expression.
fn single_expression(f: &KtFile, lambda: u32) -> Option<u32> {
    let lit = f.tree.child(lambda, K::FunctionLiteral)?;
    let block = f.tree.child(lit, K::Block)?;
    let mut statements = f.tree.children(block);
    let e = statements.next()?;
    statements.next().is_none().then_some(e)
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
            if ps.next().is_some() || tree.child(p, K::DestructuringDeclaration).is_some() {
                return None;
            }
            f.name(p)
        }
    }
}
