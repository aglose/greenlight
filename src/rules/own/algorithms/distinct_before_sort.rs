//! Kotlin/JVM's `Iterable.distinct()` copies an insertion-ordered set into a list. A stable
//! sort can consume that set directly. A sorted set would instead drop unequal items tied on
//! the sort key, so preserve both the set's iteration order and the original sort.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "DistinctBeforeSort",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Sorting immediately after `distinct()` makes an unnecessary intermediate list.",
    rationale: "On Kotlin/JVM, `Iterable.distinct()` copies a set into a list before the sort makes its own result. Sorting the insertion-ordered set directly keeps the first equal element and preserves the order of ties.",
    how_to_fix: "Replace `distinct()` with `toMutableSet()` and keep the same sort and selector. A sorted set can lose distinct elements with equal sort keys.",
    before: "fun byLength(names: List<String>) = names.distinct().sortedBy { it.length }\n",
    after: "fun byLength(names: List<String>) = names.toMutableSet().sortedBy { it.length }\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];
const COLLECTIONS: &str = "kotlin.collections";
const ITERABLE: &str = "kotlin.collections.Iterable";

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
        if callee_name(f, n) != Some(b"distinct") || pure::arg_count(f, n) != 0 {
            return;
        }
        let Some((base, sort)) = pure::chained_call(f, n) else { return };
        let (name, count) = match callee_name(f, sort) {
            Some(b"sorted") => ("sorted", 0),
            Some(b"sortedDescending") => ("sortedDescending", 0),
            Some(b"sortedBy") => ("sortedBy", 1),
            Some(b"sortedByDescending") => ("sortedByDescending", 1),
            _ => return,
        };
        if pure::arg_count(f, sort) != count || takes_size_or_endpoint(f, sort) {
            return;
        }
        if ask::calls_library_extension(cx, n, COLLECTIONS, "distinct", ITERABLE) != Some(true)
            || ask::calls_library_extension(cx, sort, COLLECTIONS, name, ITERABLE) != Some(true)
        {
            return;
        }
        // Check both replacement calls. A project extension on MutableSet can change the sort.
        let Some(receiver) = ask::type_of(cx, base) else { return };
        let Some(list) = f.tree.parent_of(n) else { return };
        let Some(Ty::Class { args, .. }) = ask::type_of(cx, list) else { return };
        let Some(element) = args.first().filter(|a| !matches!(a.ty, Ty::Unknown)) else { return };
        let set = ty::cls_args("kotlin.collections.MutableSet", vec![element.ty.clone()]);
        if ask::binds_only_to(cx, n, &receiver, "toMutableSet", &[COLLECTIONS]) == Some(true)
            && ask::binds_only_to(cx, sort, &set, name, &[COLLECTIONS]) == Some(true)
        {
            out.report_node(&META, f, n, "Use `toMutableSet()` instead of `distinct()` before sorting to avoid an intermediate list");
        }
    }
}

/// Leave these chains to SortedCardinality and SortedEndpointSelection, which can avoid the sort.
fn takes_size_or_endpoint(f: &KtFile, sort: u32) -> bool {
    let tree = f.tree;
    let Some(sorted) = tree.parent_of(sort) else { return false };
    let Some(outer) = tree.parent_of(sorted) else { return false };
    if !matches!(tree.k(outer), K::DotQualified | K::SafeQualified) || tree.first_child(outer) != Some(sorted) {
        return false;
    }
    let Some(sel) = tree.last_child(outer) else { return false };
    match tree.k(sel) {
        K::NameRef => ident(f, sel) == b"size",
        K::Call if pure::arg_count(f, sel) == 0 => matches!(
            callee_name(f, sel),
            Some(b"count" | b"isEmpty" | b"isNotEmpty" | b"any" | b"none" | b"first" | b"last" | b"firstOrNull" | b"lastOrNull")
        ),
        _ => false,
    }
}
