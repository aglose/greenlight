//! `xs.distinct().toSet()`: `distinct()` allocates a `LinkedHashSet` and copies it into a
//! `List`, then `toSet()` copies that `List` back into a `LinkedHashSet` (or empty/singleton set).
//! `xs.toSet()` produces the exact same `Set` in the exact same first-seen iteration order with
//! half the work and half the allocations.
//!
//! Reports only where every declaration both calls can mean is the standard library's
//! (`kotlin.collections`), on `Iterable`, `Array`, or primitive arrays, and `toSet` binds only to
//! the standard library on the receiver. Safe fix deletes `.distinct()`.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "DistinctThenToSet",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`distinct().toSet()` deduplicates twice; `toSet()` already deduplicates in one pass.",
    rationale: "`distinct()` builds an intermediate `LinkedHashSet` and copies it into an `ArrayList`, which `toSet()` immediately copies back into a `Set`. Calling `toSet()` directly returns the exact same `Set` in the exact same insertion order.",
    how_to_fix: "Delete the redundant `.distinct()` call before `.toSet()`.",
    before: "fun uniqueIds(ids: List<String>): Set<String> = ids.distinct().toSet()\n",
    after: "fun uniqueIds(ids: List<String>): Set<String> = ids.toSet()\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const PACKAGES: &[&str] = &["kotlin.collections"];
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
        if callee_name(f, n) != Some(b"toSet") || pure::arg_count(f, n) != 0 || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let safe = tree.k(outer) == K::SafeQualified;
        let Some(inner_q) = tree.first_child(outer).filter(|&r| if safe { tree.k(r) == K::SafeQualified } else { tree.k(r) == K::DotQualified }) else {
            return;
        };
        let Some(distinct_call) = tree.last_child(inner_q).filter(|&c| tree.k(c) == K::Call) else {
            return;
        };
        if callee_name(f, distinct_call) != Some(b"distinct") || pure::arg_count(f, distinct_call) != 0 || tree.child(distinct_call, K::TypeArgumentList).is_some() {
            return;
        }
        let stdlib = |c: &Callee, name: &str| ask::is_fun_in(c, name, PACKAGES) && ask::receiver_class(c).is_some_and(|r| RECEIVERS.contains(&r));
        if ask::callees(cx, distinct_call, |_, c| Some(stdlib(c, "distinct"))) != Some(true) {
            return;
        }
        if ask::callees(cx, n, |_, c| Some(stdlib(c, "toSet"))) != Some(true) {
            return;
        }
        let Some(base_recv) = tree.first_child(inner_q) else { return };
        let Some(base_ty) = ask::type_of(cx, base_recv) else { return };
        if ask::binds_only_to(cx, n, &base_ty, "toSet", PACKAGES) != Some(true) {
            return;
        }

        let at = tree.first_child(distinct_call).unwrap_or(distinct_call);
        out.report(&META, distinct_call, f.span(at).0, "`distinct().toSet()` deduplicates twice; call `toSet()` directly");
        if let Some(delete) = edit::delete_chained_call(f, distinct_call) {
            out.fix(delete);
        }
    }
}
