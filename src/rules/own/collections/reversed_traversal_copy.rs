//! `list.reversed()` walked once by a `for` or a `forEach`: `reversed()` copies the list, where
//! `asReversed()` is a view walking the same list from the end. Heuristic: for 0 or 1 elements
//! the copy allocates less than the view, so the finding is worth acting on only for longer lists.
//!
//! The copy is a snapshot and the view is not: they differ when the list changes during the walk,
//! which nothing in the loop body tells for sure (any call may change a list reachable from
//! elsewhere). So the rule reports only on a list nothing else can reach: one a standard library
//! function has just returned new or read-only (`map`, `filter`, `listOf`, `toList`, …), an
//! enum's `entries`, or a local `val` initialized with one of those and named only here.
//!
//! Reports only where every declaration `reversed` can mean is the standard library's
//! `Iterable<T>.reversed()` (a member, JDK 21's `List.reversed()`, is not), the receiver is a
//! `kotlin.collections.List`, and `forEach`/`forEachIndexed` are the standard library's. A
//! `String`'s, an array's, a `Set`'s, a range's `reversed()`, a parameter or a property, a list
//! kept, passed on or searched are silent; a sort before it is `UnnecessaryReversed`'s.
//!
//! The edit renames `reversed` to `asReversed` where `asReversed` at that call means only the
//! standard library's (`ask::renamed_call_means`).
//!
//! Deviation from the specification: the fix is `suggested`, not `safe`. The specification argues
//! the edit is exact under its trigger, but a heuristic rule's fix cannot be `safe` here (a
//! heuristic finding may be one not worth changing, and `fix --greenlight` applies every safe
//! fix); the edit is still offered in the JSON and SARIF reports.

use crate::rules::own::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "ReversedTraversalCopy",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`reversed()` before a `for`/`forEach` copies the whole list just to iterate it backwards.",
    rationale: "`reversed()` allocates a new list and copies every element into it; `asReversed()` returns a view that walks the same list from the end (Kotlin `ReversedViews.kt`). For a list nothing else can modify during the loop the elements and their order are identical; for very small lists the view can allocate slightly more, so this is a size-dependent improvement.",
    how_to_fix: "Replace `.reversed()` with `.asReversed()` in the `for` range or before `forEach`/`forEachIndexed`. Only do it when the list cannot change while the loop runs (the loop body and code it calls must not add or remove elements of it); otherwise keep the copy.",
    before: "enum class Zone { LOW, MID, HIGH }\n\nfun printTopDown() {\n    Zone.entries.reversed().forEach { println(it) }\n}\n",
    after: "enum class Zone { LOW, MID, HIGH }\n\nfun printTopDown() {\n    Zone.entries.asReversed().forEach { println(it) }\n}\n",
    autofix: Autofix::Suggested,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const COLLECTIONS: &[&str] = &["kotlin.collections"];

/// Standard library functions of `kotlin.collections` that return a new list, or a read-only one
/// nothing else holds.
const FRESH: &[&str] = &[
    "arrayListOf",
    "chunked",
    "distinct",
    "distinctBy",
    "drop",
    "dropLast",
    "emptyList",
    "filter",
    "filterIndexed",
    "filterIsInstance",
    "filterNot",
    "filterNotNull",
    "flatMap",
    "flatten",
    "listOf",
    "listOfNotNull",
    "map",
    "mapIndexed",
    "mapIndexedNotNull",
    "mapNotNull",
    "minus",
    "mutableListOf",
    "plus",
    "take",
    "takeLast",
    "toList",
    "toMutableList",
    "windowed",
    "zip",
];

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
        // `x.reversed()`, the range of a `for` or the receiver of `forEach`/`forEachIndexed`.
        let Some(q) = tree.parent_of(n).filter(|&q| tree.k(q) == K::DotQualified && tree.last_child(q) == Some(n)) else { return };
        let Some(x) = tree.first_child(q).filter(|&x| x != n) else { return };
        let Some(p) = tree.parent_of(q) else { return };
        let each = match tree.k(p) {
            K::LoopRange => None,
            K::DotQualified if tree.first_child(p) == Some(q) => match tree.last_child(p).filter(|&c| tree.k(c) == K::Call) {
                Some(c) if matches!(callee_name(f, c), Some(b"forEach" | b"forEachIndexed")) => Some(c),
                _ => return,
            },
            _ => return,
        };
        if !fresh_syntax(f, x) {
            return;
        }
        let reversed = |c: &Callee| ask::is_fun_in(c, "reversed", COLLECTIONS) && ask::receiver_class(c) == Some("kotlin.collections.Iterable");
        if ask::callees(cx, n, |_, c| Some(reversed(c))) != Some(true) {
            return;
        }
        if ask::expr_is_subtype(cx, x, "kotlin.collections.List") != Some(true) {
            return;
        }
        if let Some(c) = each {
            let name = if callee_name(f, c) == Some(b"forEach") { "forEach" } else { "forEachIndexed" };
            if ask::calls_fun_in(cx, c, name, COLLECTIONS) != Some(true) {
                return;
            }
        }
        if fresh(cx, x) != Some(true) {
            return;
        }
        // `asReversed` must mean the standard library's function there, or the rule says nothing.
        let as_reversed = |s: &Sig| s.kind == SigKind::Fun && !s.member && &*s.name == "asReversed" && &*s.owner == "kotlin.collections";
        if ask::renamed_call_means(cx, n, "asReversed", as_reversed) != Some(true) {
            return;
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, "`reversed()` copies the list only to walk it backwards: use `asReversed()`");
        if let Some(rename) = edit::rename_call(f, n, "asReversed") {
            out.fix(rename);
        }
    }
}

/// Whether nothing but expression `x` can reach the list it is (`fresh`), for another rule of the
/// set (`ReversedThenFirst`). `None`: not known.
pub(crate) fn unreachable_list(cx: &mut Typed, x: u32) -> Option<bool> {
    if !fresh_syntax(cx.f, x) {
        return None;
    }
    fresh(cx, x)
}

/// The call an expression's value is: `f(…)` or `r.f(…)`.
fn call_of(f: &KtFile, e: u32) -> Option<u32> {
    let tree = f.tree;
    match tree.k(e) {
        K::Call => Some(e),
        K::DotQualified | K::SafeQualified => tree.last_child(e).filter(|&c| tree.k(c) == K::Call),
        _ => None,
    }
}

/// Whether an expression may be a fresh list by its shape: a call of one of `FRESH`, `….entries`,
/// or a name (a local `val` to look at).
fn fresh_syntax(f: &KtFile, x: u32) -> bool {
    let tree = f.tree;
    match tree.k(x) {
        K::NameRef => true,
        K::DotQualified => match tree.last_child(x) {
            Some(s) if tree.k(s) == K::NameRef => ident(f, s) == b"entries",
            Some(s) => call_of(f, x) == Some(s) && callee_name(f, s).is_some_and(|nm| FRESH.iter().any(|w| w.as_bytes() == nm)),
            None => false,
        },
        K::Call => callee_name(f, x).is_some_and(|nm| FRESH.iter().any(|w| w.as_bytes() == nm)),
        _ => false,
    }
}

/// Whether nothing but this expression can reach the list it is: a new or read-only list a
/// standard library function of `FRESH` has just returned, an enum's `entries`
/// (`kotlin.enums.EnumEntries`), or a local `val` initialized with one of those and named only
/// here. `None`: not known.
fn fresh(cx: &mut Typed, x: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(x) == K::NameRef {
        let Val::Local(Local::Var(prop)) = cx.sem.resolve_value(x, f.text(x)) else { return None };
        if tree.k(prop) != K::Property || !psi::is_local(f, prop) || f.own_token(prop, T::Val).is_none() || tree.child(prop, K::PropertyDelegate).is_some() {
            return None;
        }
        let init = psi::initializer(f, prop)?;
        if tree.k(init) == K::NameRef || !fresh_syntax(f, init) || fresh(cx, init) != Some(true) {
            return None;
        }
        return (only_reference(cx, prop)? == x).then_some(true);
    }
    if let Some(call) = call_of(f, x) {
        let name = std::str::from_utf8(callee_name(f, call)?).ok()?;
        if !FRESH.contains(&name) {
            return None;
        }
        return ask::calls_fun_in(cx, call, name, COLLECTIONS);
    }
    // `E.entries`.
    let t = ask::type_of(cx, x)?;
    Some(ty::fq_of(&t) == Some("kotlin.enums.EnumEntries"))
}

/// The one reference to a local property in its scope; `None` when there are several, or one
/// cannot be told apart (`x(…)`, `::x`).
fn only_reference(cx: &mut Typed, prop: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    let name = f.name(prop)?;
    let scope = tree.parent_of(prop)?;
    let mut found = None;
    for r in tree.end[prop as usize]..tree.end[scope as usize] {
        if tree.k(r) != K::NameRef || ident(f, r) != name {
            continue;
        }
        let p = tree.parent_of(r)?;
        match tree.k(p) {
            K::UserType | K::ValueArgumentName => continue,
            K::DotQualified | K::SafeQualified if tree.first_child(p) != Some(r) => continue,
            K::Call | K::CallableRef => return None,
            _ => {}
        }
        match cx.sem.resolve_value(r, f.text(r)) {
            Val::Local(Local::Var(n)) if n == prop => {
                if found.replace(r).is_some() {
                    return None;
                }
            }
            Val::Unknown(_) => return None,
            _ => {}
        }
    }
    found
}
