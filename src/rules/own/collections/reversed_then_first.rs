//! `list.reversed().firstOrNull { p }`: `reversed()` copies the whole list to search it from the
//! end, where `list.lastOrNull { p }` searches the list itself from the end (a list iterator from
//! `size` down): the same elements tested in the same order, the same one found, no copy. Also
//! `reversed().firstOrNull()` → `lastOrNull()`, `reversed().first()` → `last()` (both throw
//! "List is empty."), `reversed().find { p }` → `findLast { p }`; `reversed().first { p }` is
//! reported without an edit (`last { p }` throws with another message).
//!
//! Reports only where every declaration `reversed` can mean is the standard library's
//! `Iterable<T>.reversed()` (not JDK 21's member), its receiver is a `kotlin.collections.List` (an
//! `Iterable`'s `lastOrNull { }` walks everything forward), and every declaration of the search is
//! the standard library's. With a predicate the copy is a snapshot and the list is not: reported
//! only where the predicate cannot change the list (it reads the lambda's parameter, literals,
//! properties with no getter or delegate of final project classes, through `!`, `&&`, `||`, `is`,
//! `== null`) or nothing else can reach the list (`reversed_traversal_copy::unreachable_list`).
//!
//! The fix deletes `.reversed()` and renames the search, where the new name at that call means
//! only the standard library's (`ask::renamed_call_means`), the lambda is a literal that names no
//! label, and no comment is in the way. Specification: `research/specs/collections/ReversedThenFirst.md`.

use crate::rules::own::collections::reversed_traversal_copy::unreachable_list;
use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::{flag, DeclKind};
use crate::sem::{Cls, Local};

pub static META: RuleMeta = RuleMeta {
    id: "ReversedThenFirst",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`reversed().firstOrNull { }` copies the list to search it backwards; `lastOrNull { }` searches it in place.",
    rationale: "`reversed()` builds a new list with every element before the search starts. `lastOrNull`, `last` and `findLast` on a `List` walk it from the end with a list iterator: the same elements are tested in the same order and the same one is found, with no copy (standard library `_Collections.kt`).",
    how_to_fix: "Delete `.reversed()` and rename `firstOrNull` to `lastOrNull`, `first` to `last`, `find` to `findLast`. For `first { }` → `last { }` the exception thrown when nothing matches has another message.",
    before: "fun newest(xs: List<String?>): String? = xs.reversed().firstOrNull { it != null }\n",
    after: "fun newest(xs: List<String?>): String? = xs.lastOrNull { it != null }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const COLLECTIONS: &[&str] = &["kotlin.collections"];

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
        if callee_name(f, n) != Some(b"reversed") || tree.children(n).any(|c| matches!(tree.k(c), K::LambdaArgument | K::TypeArgumentList) || (tree.k(c) == K::ValueArgumentList && tree.first_child(c).is_some())) {
            return;
        }
        // `x.reversed()` (or `?.`), the receiver of the search, through the same operator.
        let Some(q) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else { return };
        let Some(x) = tree.first_child(q).filter(|&x| x != n) else { return };
        let Some(outer) = tree.parent_of(q).filter(|&p| tree.k(p) == tree.k(q) && tree.first_child(p) == Some(q)) else { return };
        let Some(search) = tree.last_child(outer).filter(|&c| c != q && tree.k(c) == K::Call) else { return };
        let lambda = match search_lambda(f, search) {
            Ok(l) => l,
            Err(()) => return,
        };
        let (old, new) = match (callee_name(f, search), lambda.is_some()) {
            (Some(b"firstOrNull"), _) => ("firstOrNull", "lastOrNull"),
            (Some(b"first"), _) => ("first", "last"),
            (Some(b"find"), true) => ("find", "findLast"),
            _ => return,
        };
        let reversed = |c: &Callee| ask::is_fun_in(c, "reversed", COLLECTIONS) && ask::receiver_class(c) == Some("kotlin.collections.Iterable");
        if ask::callees(cx, n, |_, c| Some(reversed(c))) != Some(true) {
            return;
        }
        if ask::expr_is_subtype(cx, x, "kotlin.collections.List") != Some(true) {
            return;
        }
        if ask::calls_fun_in(cx, search, old, COLLECTIONS) != Some(true) {
            return;
        }
        if let Some(l) = lambda {
            if !pure_predicate(cx, l) && unreachable_list(cx, x) != Some(true) {
                return;
            }
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, format!("`reversed().{old}` copies the list to search it from the end: use `{new}`"));
        // `first { p }` → `last { p }` throws with another message.
        if (old == "first" && lambda.is_some()) || tree.child(search, K::TypeArgumentList).is_some() || names_label(f, search, old.as_bytes()) {
            return;
        }
        // The new call's receiver is `x`: what `new` means on `x`'s type.
        let Some(t) = ask::type_of(cx, x) else { return };
        if ask::call_on_means(cx, search, &t, new, |s| s.kind == SigKind::Fun && !s.member && &*s.name == new && &*s.owner == "kotlin.collections") != Some(true) {
            return;
        }
        if let (Some(delete), Some(rename)) = (edit::delete_chained_call(f, n), edit::rename_call(f, search, new)) {
            out.fix(delete);
            out.fix(rename);
        }
    }
}

/// The predicate of a search call: `Ok(None)` for no argument, `Ok(Some(lambda))` for one lambda
/// literal (trailing or in parentheses, not labelled), `Err` for anything else.
fn search_lambda(f: &KtFile, call: u32) -> Result<Option<u32>, ()> {
    let tree = f.tree;
    let mut found = None;
    for c in tree.children(call) {
        let e = match tree.k(c) {
            K::ValueArgumentList => {
                let mut args = tree.children(c).filter(|&a| tree.k(a) == K::ValueArgument);
                match args.next() {
                    None => continue,
                    Some(a) if args.next().is_none() && tree.child(a, K::ValueArgumentName).is_none() => tree.last_child(a).ok_or(())?,
                    Some(_) => return Err(()),
                }
            }
            K::LambdaArgument => tree.first_child(c).ok_or(())?,
            _ => continue,
        };
        if tree.k(e) != K::Lambda || found.replace(e).is_some() {
            return Err(());
        }
    }
    Ok(found)
}

/// Whether a predicate lambda certainly runs no code that could change a list: one expression
/// of its parameter (or `it`), literals, `!` on a `Boolean`, `&&`, `||`, parentheses, `is`/`!is`,
/// `==`/`!=`/`===`/`!==` against `null`, and reads of properties with no getter and no delegate
/// declared in final project classes.
fn pure_predicate(cx: &mut Typed, lambda: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(lit) = tree.child(lambda, K::FunctionLiteral) else { return false };
    let Some(block) = tree.child(lit, K::Block) else { return false };
    let mut stmts = tree.children(block);
    let (Some(e), None) = (stmts.next(), stmts.next()) else { return false };
    let params: Vec<u32> = match tree.child(lit, K::ValueParameterList) {
        None => Vec::new(),
        Some(ps) => tree.children(ps).collect(),
    };
    if params.len() > 1 || params.iter().any(|&p| tree.k(p) != K::ValueParameter || f.name(p).is_none()) {
        return false;
    }
    pure(cx, lambda, &params, e, 0)
}

fn pure(cx: &mut Typed, lambda: u32, params: &[u32], e: u32, depth: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if depth > 32 {
        return false;
    }
    match tree.k(e) {
        K::Null | K::BoolConst | K::IntConst => true,
        K::NameRef => match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::It(l)) => l == lambda,
            Val::Local(Local::Var(p)) => params.contains(&p),
            _ => false,
        },
        K::Parenthesized => tree.first_child(e).is_some_and(|i| pure(cx, lambda, params, i, depth + 1)),
        K::Prefix => {
            let (Some(op), Some(operand)) = (tree.first_child(e), tree.last_child(e)) else { return false };
            tree.k(op) == K::OperationRef && f.text(op) == b"!" && ask::type_of(cx, operand).is_some_and(|t| ty::is_class(&t, "kotlin.Boolean")) && pure(cx, lambda, params, operand, depth + 1)
        }
        K::IsExpr => tree.first_child(e).is_some_and(|l| pure(cx, lambda, params, l, depth + 1)),
        K::Binary => {
            let kids: Vec<u32> = tree.children(e).collect();
            let [l, op, r] = kids[..] else { return false };
            if tree.k(op) != K::OperationRef {
                return false;
            }
            match f.text(op) {
                b"&&" | b"||" => pure(cx, lambda, params, l, depth + 1) && pure(cx, lambda, params, r, depth + 1),
                b"==" | b"!=" | b"===" | b"!==" => match (tree.k(l) == K::Null, tree.k(r) == K::Null) {
                    (true, _) => pure(cx, lambda, params, r, depth + 1),
                    (_, true) => pure(cx, lambda, params, l, depth + 1),
                    _ => false,
                },
                _ => false,
            }
        }
        K::DotQualified | K::SafeQualified => {
            let (Some(recv), Some(sel)) = (tree.first_child(e), tree.last_child(e)) else { return false };
            tree.k(sel) == K::NameRef && pure(cx, lambda, params, recv, depth + 1) && plain_read(cx, recv, sel)
        }
        _ => false,
    }
}

/// Whether `recv.sel` reads a property with no getter and no delegate declared in the project, on
/// a receiver whose static type is a final project class: no code runs.
fn plain_read(cx: &mut Typed, recv: u32, sel: u32) -> bool {
    let Some(t) = ask::type_of(cx, recv) else { return false };
    let Some(fq) = ty::fq_of(&t) else { return false };
    let Some(Cls::Proj(id)) = cx.sem.class(fq) else { return false };
    let d = &cx.sem.w.files[id.0 as usize].decls[id.1 as usize];
    if !matches!(d.kind, DeclKind::Class | DeclKind::Object) || d.flags & (flag::OPEN | flag::ABSTRACT | flag::SEALED | flag::EXPECT) != 0 {
        return false;
    }
    let Ok(props) = cx.sem.selector_props(recv, sel) else { return false };
    props.first().is_some_and(|s| s.kind == SigKind::Prop && s.member && s.decl.is_some() && s.recv.is_none() && s.flags & (flag::GETTER | flag::DELEGATED | flag::EXPECT) == 0)
}

/// Whether the code of a call names the label its name gives a lambda (`return@firstOrNull`).
fn names_label(f: &KtFile, call: u32, name: &[u8]) -> bool {
    let (s, e) = f.span(call);
    let text = &f.src[s as usize..e as usize];
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    text.windows(name.len() + 1).enumerate().any(|(i, w)| w[0] == b'@' && &w[1..] == name && text.get(i + name.len() + 1).is_none_or(|&b| !ident(b)))
}
