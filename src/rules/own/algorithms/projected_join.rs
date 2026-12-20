//! `xs.map { f }.joinToString(…)`: a list of strings built only to be joined, where
//! `xs.joinToString(…) { f }` appends each projection directly (`joinTo` in the standard
//! library's `_Collections.kt`) and gives the same text.
//!
//! `joinToString`'s `transform` is not inline while `map`'s lambda is, so the rule is silent
//! where moving the lambda would not compile or would change what runs: a `suspend` or
//! `@Composable` call in it (and, where a call is not resolved, unless the code is provably
//! outside any suspend function and composition), a `return`, a `break` or `continue` out of it,
//! a local `var` of the function read in it (a non-inline lambda captures it in a `Ref`), an
//! enclosing `inline` function (its function parameters cannot go in a non-inline lambda), and
//! in composition a name that is not the lambda's own (a `@Composable` getter such as
//! `LocalX.current`). `joinToString` must pass no `transform`, `limit` or `truncated` (with
//! `limit` the fused form projects fewer elements), and its other arguments must have no effects
//! (they would run before the projections): literals, templates of such, constants, local `val`s,
//! parameters, `val` properties of this file without a getter. The projection's type must be a
//! `CharSequence` (the text is the same) or a final class that is none (`.toString()` is what
//! `joinTo` appends for it), not null. Not `CharSequence.map` (a `String` has no
//! `joinToString`), not `Map.map`.
//!
//! Deviation from the specification: an own rule has one fix class, so the cases the
//! specification makes `suggested` (a projection that needs `.toString()`, a callable reference)
//! are reported without an edit; the edit is offered only for a lambda whose projection is
//! exactly `String` (a mutable `CharSequence` such as a `StringBuilder` would be rendered right
//! after its projection instead of after all of them) and other arguments that are literals or `const`s (any other
//! argument is evaluated before the projections instead of after). It is withheld, too, where a
//! comment would be lost (also inside the argument list being rewritten), the chain mixes `.`
//! and `?.`, or a label names `map` or `joinToString`. The rule is silent unless `map` has a
//! receiver written out whose `joinToString` means only the standard library's function there
//! (`ask::binds_only_to`). An empty `()` of `joinToString` is replaced
//! by the lambda (`joinToString { … }`, not `joinToString() { … }`).

use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::{stub::flag, Local};

pub static META: RuleMeta = RuleMeta {
    id: "ProjectedJoin",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`map { }` before `joinToString()` builds a list of strings (on a `Sequence`, a lazy step) only to join them; give the projection to `joinToString` as its transform.",
    rationale: "`joinToString` takes a `transform` lambda and appends its result directly (`joinTo` in the standard library's `_Collections.kt` and `_Sequences.kt`). On a collection or an array, `xs.map { f(it) }.joinToString(\", \")` allocates and fills a list that `xs.joinToString(\", \") { f(it) }` never needs; on a `Sequence`, `map` adds a lazy step every element is pulled through. The text produced is the same for a `String` projection; only the list or the extra step goes away.",
    how_to_fix: "Remove the `.map { … }` call and pass its lambda to `joinToString` as a trailing lambda, keeping the existing `separator`/`prefix`/`postfix` arguments. If the projection is not a `String`/`CharSequence` (an `Int`, an enum), add `.toString()` to the lambda's result. Do not do this when the lambda calls a `suspend` or `@Composable` function, uses `return`, `break` or `continue`, or when `joinToString` has a `limit` argument: `joinToString`'s transform is not inline and runs only for the first `limit` elements.",
    before: "data class User(val name: String, val id: Int)\n\nfun names(users: List<User>): String = users.map { it.name }.joinToString(\", \")\n\nfun upper(users: List<User>): String = users.map { it.name.uppercase() }.joinToString()\n",
    after: "data class User(val name: String, val id: Int)\n\nfun names(users: List<User>): String = users.joinToString(\", \") { it.name }\n\nfun upper(users: List<User>): String = users.joinToString { it.name.uppercase() }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The receivers of the standard library's `map` whose result has the same elements as the
/// receiver has a `joinToString` for.
const MAP_RECEIVERS: &[&str] = &[
    "kotlin.collections.Iterable",
    "kotlin.sequences.Sequence",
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

/// The standard library's packages whose inline functions run a lambda where it is written (a
/// lambda passed to one is in the same suspend and composition context).
const STDLIB: &[&str] = &["kotlin", "kotlin.collections", "kotlin.sequences", "kotlin.text", "kotlin.io"];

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
        // `<map(…)>.joinToString(…)`, no trailing lambda.
        if callee_name(f, n) != Some(b"joinToString") || tree.child(n, K::LambdaArgument).is_some() || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        let Some(list) = tree.child(n, K::ValueArgumentList) else { return };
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
        if lambda.is_some_and(|l| is_identity(f, l) || leaves(f, l)) {
            return;
        }
        if enclosing_fun(f, map).is_some_and(|g| f.has_modifier(g, Soft::Inline)) {
            return;
        }
        // Types: the standard library's `map` and `joinToString`.
        let stdlib = |c: &Callee, name: &str, receivers: Option<&[&str]>| ask::is_fun_in(c, name, ask::STDLIB_COLLECTIONS) && receivers.is_none_or(|rs| ask::receiver_class(c).is_some_and(|r| rs.contains(&r)));
        if ask::callees(cx, n, |_, c| Some(stdlib(c, "joinToString", None))) != Some(true) {
            return;
        }
        if ask::callees(cx, map, |_, c| Some(stdlib(c, "map", Some(MAP_RECEIVERS)))) != Some(true) {
            return;
        }
        for p in ["transform", "limit", "truncated"] {
            if ask::argument_for(cx, n, p) != Some(None) {
                return;
            }
        }
        let args: Vec<u32> = tree.children(list).filter(|&a| tree.k(a) == K::ValueArgument).collect();
        for a in args.iter().copied() {
            if f.text(a).starts_with(b"*") || !tree.last_child(a).is_some_and(|e| quiet_argument(cx, e)) {
                return;
            }
        }
        // The projection: a CharSequence, or a final class that is none.
        let Some(element) = element_type(cx, map) else { return };
        let char_sequence = match ask::is_subtype(cx, &element, "kotlin.CharSequence") {
            Some(true) => true,
            Some(false) if final_class(cx, &element) => false,
            _ => return,
        };
        if let Some(l) = lambda {
            if !lambda_moves(cx, map, l) {
                return;
            }
        }
        // The name the advice gives must mean the standard library's function on the receiver:
        // a receiver written out, of a known type.
        let Some(inner) = inner else { return };
        let Some(recv_expr) = tree.first_child(inner) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv_expr) else { return };
        if ask::binds_only_to(cx, n, &recv_ty, "joinToString", ask::STDLIB_COLLECTIONS) != Some(true) {
            return;
        }
        let at = tree.first_child(map).unwrap_or(map);
        out.report(&META, map, f.span(at).0, "Pass the projection to `joinToString { … }` instead of `map { … }` first");
        // The edit: a lambda giving exactly a `String` (a mutable `CharSequence` would be
        // rendered sooner), the chain all `.` or all `?.`, every other argument a literal or a
        // constant (anything else runs before the projections instead of after them), no label
        // naming `map` or `joinToString`.
        let (Some(l), true) = (lambda, char_sequence) else { return };
        if ty::fq_of(&element) != Some("kotlin.String") || (tree.k(inner) == K::SafeQualified) != (tree.k(outer) == K::SafeQualified) {
            return;
        }
        if !args.iter().all(|&a| tree.last_child(a).is_some_and(|e| literal_argument(cx, e))) || edit::names_label(f, l, &["map", "joinToString"]) {
            return;
        }
        // No comment in the argument list being rewritten.
        if !no_comment_between(f, tree.tok_start[list as usize]..tree.tok_end[list as usize]) {
            return;
        }
        // No comment between `map` and `joinToString` (the deletion checks its own span).
        let (m_end, j_start) = (tree.tok_end[map as usize], tree.tok_start[n as usize]);
        if !no_comment_between(f, m_end.saturating_sub(1)..j_start + 1) {
            return;
        }
        let Some(delete) = edit::delete_chained_call(f, map) else { return };
        let (ls, le) = f.span(unwrap_parens(f, arg).unwrap_or(l));
        let text = String::from_utf8_lossy(&f.src[ls as usize..le as usize]).into_owned();
        let (ps, pe) = f.span(list);
        let insert = if args.is_empty() { Edit { start: ps, end: pe, text: format!(" {text}") } } else { Edit { start: pe, end: pe, text: format!(" {text}") } };
        out.fix(delete);
        out.fix(insert);
    }
}

/// The element type of `map`'s result (`R` of `List<R>` or `Sequence<R>`), when it is a class
/// type that is not null.
fn element_type(cx: &mut Typed, map: u32) -> Option<Ty> {
    let t = ask::type_of(cx, map)?;
    let Ty::Class { fq, args, .. } = &t else { return None };
    if !matches!(&**fq, "kotlin.collections.List" | "kotlin.sequences.Sequence") {
        return None;
    }
    let e = args.first()?.ty.clone();
    matches!(e, Ty::Class { null: ty::Null::NotNull, .. }).then_some(e)
}

/// Whether a type is a final class (not open, abstract, sealed, an interface or a type
/// parameter) whose supertypes are all known and none is `CharSequence`.
fn final_class(cx: &mut Typed, t: &Ty) -> bool {
    let Some(fq) = ty::fq_of(t) else { return false };
    let Some(supers) = ask::supertypes(cx, fq) else { return false };
    if supers.iter().any(|s| s == "kotlin.CharSequence" || s == "java.lang.CharSequence") {
        return false;
    }
    match cx.sem.class(fq) {
        Some(crate::sem::Cls::Lib(c)) => {
            use crate::classpath::{class_flags as cf, ClassKind};
            matches!(c.kind, ClassKind::Class | ClassKind::EnumClass | ClassKind::Object) && c.flags & (cf::OPEN | cf::ABSTRACT | cf::SEALED) == 0
        }
        Some(crate::sem::Cls::Proj(id)) => {
            use crate::sem::stub::DeclKind;
            let d = cx.sem.w.decl(id);
            matches!(d.kind, DeclKind::Class | DeclKind::EnumClass | DeclKind::Object) && d.flags & (flag::OPEN | flag::ABSTRACT | flag::SEALED | flag::EXPECT) == 0
        }
        None => false,
    }
}

/// Whether an argument of `joinToString` has no effects: a string or char literal, a template of
/// such entries, a constant, a local `val`, a parameter, or a `val` property of this file with
/// no getter or delegate.
fn quiet_argument(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(e) {
        K::CharConst => true,
        K::Parenthesized => tree.last_child(e).is_some_and(|x| quiet_argument(cx, x)),
        K::StringTemplate => tree.children(e).all(|c| match tree.k(c) {
            K::LiteralStringEntry | K::EscapeStringEntry => true,
            K::ShortTemplateEntry | K::LongTemplateEntry => tree.last_child(c).is_some_and(|x| quiet_argument(cx, x)),
            _ => false,
        }),
        K::NameRef => match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(d)) => match tree.k(d) {
                K::Property => f.own_token(d, T::Var).is_none() && tree.child(d, K::PropertyDelegate).is_none(),
                K::ValueParameter => true,
                _ => false,
            },
            Val::Top(sigs) => !sigs.is_empty() && sigs.iter().all(|s| quiet_property(cx, s)),
            Val::Member(m) => quiet_property(cx, &m.sig),
            _ => false,
        },
        _ => false,
    }
}

/// Whether an argument of `joinToString` is a literal: a string without templates, a char, a
/// number, or a `const` property.
fn literal_argument(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(e) {
        K::CharConst | K::IntConst => true,
        K::Parenthesized => tree.last_child(e).is_some_and(|x| literal_argument(cx, x)),
        K::StringTemplate => tree.children(e).all(|c| matches!(tree.k(c), K::LiteralStringEntry | K::EscapeStringEntry)),
        K::NameRef => match cx.sem.resolve_value(e, f.text(e)) {
            Val::Top(sigs) => !sigs.is_empty() && sigs.iter().all(|s| s.kind == SigKind::Prop && s.flags & flag::CONST != 0),
            Val::Member(m) => m.sig.kind == SigKind::Prop && m.sig.flags & flag::CONST != 0,
            _ => false,
        },
        _ => false,
    }
}

fn quiet_property(cx: &mut Typed, s: &Sig) -> bool {
    s.kind == SigKind::Prop && (s.flags & flag::CONST != 0 || (s.flags & (flag::VAR | flag::GETTER | flag::DELEGATED) == 0 && cx.sem.node_of_sig(s).is_some()))
}

/// Whether `map`'s lambda can become `joinToString`'s transform, which is not inline: no
/// `suspend` or `@Composable` call (and no unresolved one, unless the code is outside any
/// suspend function and composition), no local `var` of the function around read in it, and,
/// in composition, no name but its own.
fn lambda_moves(cx: &mut Typed, map: u32, lambda: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let (start, end) = (lambda, tree.end[lambda as usize]);
    let mut unknown_call = false;
    let mut outer_name = false;
    for x in start..end {
        match tree.k(x) {
            K::Call => match ask::callees(cx, x, |cx, c| Some(c.sig.flags & flag::SUSPEND != 0 || crate::rules::lint::composable::callee_is_composable(cx, c)?)) {
                Some(false) => {}
                Some(true) => return false,
                None => unknown_call = true,
            },
            K::NameRef if is_value_name(f, x) => match cx.sem.resolve_value(x, f.text(x)) {
                Val::Local(Local::Var(d)) if !(start..end).contains(&d) => {
                    if tree.k(d) == K::Property && f.own_token(d, T::Var).is_some() {
                        return false;
                    }
                    outer_name = true;
                }
                Val::Local(Local::Var(_) | Local::It(_)) => {}
                _ => outer_name = true,
            },
            _ => {}
        }
    }
    if unknown_call || outer_name {
        let out = outside_suspend_and_composition(cx, map);
        if unknown_call && !out {
            return false;
        }
        if outer_name && !out && ask::in_composition(cx, map) != Some(false) {
            return false;
        }
    }
    true
}

/// Whether a `NameRef` is read as a value: not a call's callee, not the selector of a qualified
/// expression, not in a type, a label or an argument's name.
fn is_value_name(f: &KtFile, x: u32) -> bool {
    let tree = f.tree;
    let Some(p) = tree.parent_of(x) else { return false };
    match tree.k(p) {
        K::Call => tree.first_child(p) != Some(x),
        K::DotQualified | K::SafeQualified => tree.first_child(p) == Some(x),
        K::UserType | K::ValueArgumentName | K::LabelQualifier | K::CallableRef => false,
        _ => true,
    }
}

/// Whether `map` is provably outside any suspend function and composition: in a named function
/// that is neither `suspend` nor `@Composable` (or a property's initializer), not in
/// composition, and every lambda in between passed to an inline function of the standard
/// library (which runs it in place).
fn outside_suspend_and_composition(cx: &mut Typed, map: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if ask::in_composition(cx, map) != Some(false) {
        return false;
    }
    let mut cur = map;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Lambda => {
                let Some(call) = call_of_lambda(f, p) else { return false };
                let inline_stdlib = ask::callees(cx, call, |_, c| Some(c.sig.kind == SigKind::Fun && !c.sig.member && STDLIB.contains(&&*c.sig.owner) && c.sig.flags & flag::INLINE != 0 && c.sig.flags & flag::INLINE_MIXED == 0));
                if inline_stdlib != Some(true) {
                    return false;
                }
                cur = call;
                continue;
            }
            K::Fun => {
                return f.name(p).is_some() && !f.has_modifier(p, Soft::Suspend) && !crate::rules::lint::composable::has_composable_annotation(f, p);
            }
            K::Property if tree.parent_of(p).is_some_and(|q| matches!(tree.k(q), K::File | K::ClassBody)) => return true,
            K::PropertyAccessor | K::ObjectLiteral | K::ClassInitializer | K::SecondaryConstructor | K::Class | K::File => return false,
            _ => {}
        }
        cur = p;
    }
    false
}

/// The call a lambda is an argument of (`xs.forEach { … }`, `run({ … })`).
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

/// Whether a lambda has a `return` (any: an unlabelled one leaves the function, a labelled one
/// may name `map` or a lambda around), or a `break`/`continue` not inside a loop of its own.
fn leaves(f: &KtFile, lambda: u32) -> bool {
    let tree = f.tree;
    (lambda..tree.end[lambda as usize]).any(|x| match tree.k(x) {
        K::Return => true,
        K::Break | K::Continue => {
            if tree.child(x, K::LabelQualifier).is_some() {
                return true;
            }
            let mut cur = x;
            while let Some(p) = tree.parent_of(cur) {
                if p == lambda || matches!(tree.k(p), K::Lambda | K::Fun) {
                    return true;
                }
                if matches!(tree.k(p), K::For | K::While | K::DoWhile) {
                    return false;
                }
                cur = p;
            }
            true
        }
        _ => false,
    })
}

/// The nearest named function around a node.
fn enclosing_fun(f: &KtFile, n: u32) -> Option<u32> {
    let mut cur = n;
    while let Some(p) = f.tree.parent_of(cur) {
        if f.tree.k(p) == K::Fun && f.name(p).is_some() {
            return Some(p);
        }
        cur = p;
    }
    None
}

/// Whether the bytes between consecutive tokens of `range` (token indices) are white space only.
fn no_comment_between(f: &KtFile, range: std::ops::Range<u32>) -> bool {
    let toks = f.toks();
    let (s, e) = (range.start as usize, (range.end as usize).min(toks.len()));
    e <= s + 1 || toks[s..e].windows(2).all(|w| f.src[w[0].end as usize..w[1].start as usize].iter().all(|b| b.is_ascii_whitespace()))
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

/// The argument under its parentheses only (a label stays with the lambda it names).
fn unwrap_parens(f: &KtFile, mut e: u32) -> Option<u32> {
    while f.tree.k(e) == K::Parenthesized {
        e = f.tree.last_child(e)?;
    }
    Some(e)
}

/// Whether a lambda's result is its own parameter (`map { it }`).
fn is_identity(f: &KtFile, lambda: u32) -> bool {
    let tree = f.tree;
    let Some(lit) = tree.child(lambda, K::FunctionLiteral) else { return false };
    let Some(block) = tree.child(lit, K::Block) else { return false };
    let param: &[u8] = match tree.child(lit, K::ValueParameterList) {
        None => b"it",
        Some(list) => {
            let ps: Vec<u32> = tree.children(list).filter(|&p| tree.k(p) == K::ValueParameter).collect();
            match ps[..] {
                [p] => match f.name(p) {
                    Some(n) => n,
                    None => return false,
                },
                _ => return false,
            }
        }
    };
    tree.last_child(block).is_some_and(|e| tree.k(e) == K::NameRef && ident(f, e) == param)
}
