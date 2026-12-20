//! `xs.distinct().size` (or `.count()`): `distinct()` is `toMutableSet().toList()`, a set and then
//! a list copy of it, and only the list's size is read. `toSet().size` is the same number without
//! the copy (and `toSet()` allocates nothing extra for 0 or 1 elements).
//!
//! Reports only where every declaration `distinct` can mean is the standard library's
//! (`kotlin.collections`, on an `Iterable`, an `Array` or a primitive array) and what reads its
//! value is the property `size` of `Collection`/`List` or a `count()` of `kotlin.collections` with
//! no argument: a `Sequence`'s `distinct` (already lazy), a Java `Stream`'s, the project's own,
//! `distinctBy`, a predicate `count { }`, a list kept in a variable are silent.
//!
//! The fix renames `distinct` to `toSet` (`.` and `?.` kept), only where `toSet` at that call
//! means only the standard library's (`ask::renamed_call_means`) and, for `count()`, where
//! `count` on the resulting `Set` means only the standard library's too.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "DistinctCountWithoutList",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`distinct().size` copies the distinct elements into a new list only to count them.",
    rationale: "In the Kotlin standard library `distinct()` is `toMutableSet().toList()`: a set to drop duplicates, then a list copy of that set. When only the count is needed, `toSet().size` gives the same number without the list copy, and `toSet()` allocates nothing extra for empty or single-element inputs.",
    how_to_fix: "Replace `distinct()` with `toSet()` when the only thing read from its result is `size` or `count()`. Leave Sequences (`asSequence().distinct().count()`) as they are.",
    before: "data class Span(val family: String)\n\nfun isMixed(spans: List<Span>): Boolean = spans.map { it.family }.distinct().size > 1\n",
    after: "data class Span(val family: String)\n\nfun isMixed(spans: List<Span>): Boolean = spans.map { it.family }.toSet().size > 1\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The receivers of the standard library's `distinct()` (and `toSet()`).
const RECEIVERS: &[&str] = &[
    "kotlin.collections.Iterable",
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
        if callee_name(f, n) != Some(b"distinct") || has_arguments(f, n) {
            return;
        }
        // `recv.distinct()` (or `?.`), itself the receiver of `.size` or `.count()`.
        let Some(inner) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(outer) = tree.parent_of(inner).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.first_child(q) == Some(inner)) else {
            return;
        };
        let Some(sel) = tree.last_child(outer).filter(|&s| s != inner) else { return };
        let count = match tree.k(sel) {
            K::NameRef if ident(f, sel) == b"size" => None,
            K::Call if callee_name(f, sel) == Some(b"count") && !has_arguments(f, sel) && tree.child(sel, K::TypeArgumentList).is_none() => Some(sel),
            _ => return,
        };
        let stdlib = |c: &Callee, name: &str| ask::is_fun_in(c, name, COLLECTIONS) && ask::receiver_class(c).is_some_and(|r| RECEIVERS.contains(&r));
        if ask::callees(cx, n, |_, c| Some(stdlib(c, "distinct"))) != Some(true) {
            return;
        }
        match count {
            Some(call) => {
                if ask::calls_fun_in(cx, call, "count", COLLECTIONS) != Some(true) {
                    return;
                }
            }
            None => {
                let Ok(props) = cx.sem.selector_props(inner, sel) else { return };
                if props.is_empty() || !props.iter().all(|s| s.kind == SigKind::Prop && s.member && matches!(&*s.owner, "kotlin.collections.Collection" | "kotlin.collections.List")) {
                    return;
                }
            }
        }
        // `toSet` must mean the standard library's function there (a receiver written out, of a
        // known type): elsewhere the rule says nothing.
        let to_set = |s: &Sig| s.kind == SigKind::Fun && !s.member && &*s.name == "toSet" && &*s.owner == "kotlin.collections";
        if ask::renamed_call_means(cx, n, "toSet", to_set) != Some(true) {
            return;
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, "Use `toSet().size`: `distinct()` builds a set and then copies it into a list that is only counted");
        if let Some(call) = count {
            if count_on_set_means_stdlib(cx, n, call) != Some(true) {
                return;
            }
        }
        if let Some(rename) = edit::rename_call(f, n, "toSet") {
            out.fix(rename);
        }
    }
}

/// Whether `count()` on the `Set` that `toSet()` gives in place of `distinct` (`call`'s list)
/// means only the standard library's `count`.
fn count_on_set_means_stdlib(cx: &mut Typed, distinct: u32, count: u32) -> Option<bool> {
    let Ty::Class { fq: _, args, null, ext_fn, suspend_fn, flex_mut } = ask::type_of(cx, distinct)? else { return None };
    let set = Ty::Class { fq: "kotlin.collections.Set".into(), args, null, ext_fn, suspend_fn, flex_mut };
    let (members, complete) = cx.sem.members(&set, "count");
    if !complete || !members.is_empty() {
        return None;
    }
    let exts = cx.sem.receiver_exts(count, b"count", &set).ok()?;
    Some(!exts.is_empty() && exts.iter().all(|c| c.sig.kind == SigKind::Fun && !c.sig.member && &*c.sig.owner == "kotlin.collections"))
}

/// Whether a call passes any argument (a value argument or a lambda).
fn has_arguments(f: &KtFile, call: u32) -> bool {
    f.tree.children(call).any(|c| match f.tree.k(c) {
        K::ValueArgumentList => f.tree.children(c).any(|a| f.tree.k(a) == K::ValueArgument),
        K::LambdaArgument => true,
        _ => false,
    })
}
