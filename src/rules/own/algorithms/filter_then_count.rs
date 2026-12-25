//! `xs.filter { p }.size` / `xs.filter { p }.count()`: builds an intermediate list (or map /
//! string) only to count how many elements matched, where `xs.count { p }` counts in one pass
//! with zero intermediate allocation and identical evaluation order.
//!
//! Reports only where every declaration `filter` (and `count`, when called) can mean is the
//! standard library's (`kotlin.collections` / `kotlin.text`), on `Iterable`, `Array`, primitive
//! arrays, `Map`, or `CharSequence`, and `count` written at `filter` binds only to the standard
//! library. Safe fix renames `filter` to `count` and deletes `.size` / `.count()`.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "FilterThenCount",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`filter { … }.size` and `filter { … }.count()` allocate a filtered collection only to count it; use `count { … }`.",
    rationale: "`filter { p }` allocates and populates a new collection holding every matching element, then discards it immediately after reading its size. `count { p }` evaluates the same predicate on the same elements in the same order with zero intermediate allocation.",
    how_to_fix: "Rename `filter` to `count` and delete the trailing `.size` or `.count()`.",
    before: "fun positives(xs: List<Int>): Int = xs.filter { it > 0 }.size\n",
    after: "fun positives(xs: List<Int>): Int = xs.count { it > 0 }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const PACKAGES: &[&str] = &["kotlin.collections", "kotlin.text"];
const FILTER_RECEIVERS: &[&str] = &[
    "kotlin.collections.Iterable",
    "kotlin.collections.Map",
    "kotlin.Array",
    "kotlin.BooleanArray",
    "kotlin.ByteArray",
    "kotlin.CharArray",
    "kotlin.DoubleArray",
    "kotlin.FloatArray",
    "kotlin.IntArray",
    "kotlin.LongArray",
    "kotlin.ShortArray",
    "kotlin.CharSequence",
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::DotQualified, K::SafeQualified]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(recv) = tree.first_child(n) else { return };
        let Some(sel) = tree.last_child(n).filter(|&s| s != recv) else { return };

        let terminal_label = match tree.k(sel) {
            K::NameRef if f.text(sel) == b"size" => ".size",
            K::Call if callee_name(f, sel) == Some(b"count") && pure::arg_count(f, sel) == 0 && tree.child(sel, K::TypeArgumentList).is_none() => ".count()",
            _ => return,
        };

        // Receiver must be `x.filter(p)` or `x?.filter(p)` with matching `.` / `?.`.
        let safe = tree.k(n) == K::SafeQualified;
        let Some(inner_q) = (match tree.k(recv) {
            K::DotQualified if !safe => Some(recv),
            K::SafeQualified if safe => Some(recv),
            _ => None,
        }) else {
            return;
        };
        let Some(filter_call) = tree.last_child(inner_q).filter(|&c| tree.k(c) == K::Call) else {
            return;
        };
        if callee_name(f, filter_call) != Some(b"filter") || pure::arg_count(f, filter_call) != 1 {
            return;
        }
        let stdlib_filter = |c: &Callee| ask::is_fun_in(c, "filter", PACKAGES) && ask::receiver_class(c).is_some_and(|r| FILTER_RECEIVERS.contains(&r));
        if ask::callees(cx, filter_call, |_, c| Some(stdlib_filter(c))) != Some(true) {
            return;
        }
        if tree.k(sel) == K::Call && ask::callees(cx, sel, |_, c| Some(ask::is_fun_in(c, "count", PACKAGES))) != Some(true) {
            return;
        }
        let Some(base_recv) = tree.first_child(inner_q) else { return };
        let Some(base_ty) = ask::type_of(cx, base_recv) else { return };
        if ask::binds_only_to(cx, filter_call, &base_ty, "count", PACKAGES) != Some(true) {
            return;
        }

        let at = tree.first_child(filter_call).unwrap_or(filter_call);
        out.report(&META, filter_call, f.span(at).0, format!("`filter {{ … }}{terminal_label}` can be one `count {{ … }}` call"));
        if tree.child(filter_call, K::TypeArgumentList).is_some() {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, filter_call, "count"), edit::delete_chained_call(f, sel)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}
