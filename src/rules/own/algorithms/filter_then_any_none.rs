//! `xs.filter { p }.isNotEmpty()` / `.any()` → `xs.any { p }`, and
//! `xs.filter { p }.isEmpty()` / `.none()` → `xs.none { p }`.
//!
//! Reports only where every declaration both calls can mean is the standard library's, the
//! predicate lambda is effect-free (so short-circuiting cannot skip side effects), and `any` /
//! `none` binds only to the standard library on the receiver. Safe fix renames `filter` to `any`
//! or `none` and deletes the trailing call.

use crate::rules::own::algorithms::filter_then_first::effect_free_predicate;
use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "FilterThenAnyNone",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`filter { … }.isNotEmpty()` / `.isEmpty()` allocates an intermediate list just to test existence.",
    rationale: "`filter { p }` evaluates the predicate on every element and copies matches into a new list before checking whether it is empty. `any { p }` and `none { p }` stop at the first match with zero allocation.",
    how_to_fix: "Rename `filter` to `any` (for `.isNotEmpty()` / `.any()`) or `none` (for `.isEmpty()` / `.none()`) and delete the trailing call.",
    before: "fun hasErrors(codes: List<Int>): Boolean = codes.filter { it >= 500 }.isNotEmpty()\n",
    after: "fun hasErrors(codes: List<Int>): Boolean = codes.any { it >= 500 }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const PACKAGES: &[&str] = &["kotlin.collections", "kotlin.text"];
const FILTER_RECEIVERS: &[&str] = &[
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
    "kotlin.CharSequence",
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
        let (tail, target) = match callee_name(f, n) {
            Some(b"isNotEmpty") => ("isNotEmpty", "any"),
            Some(b"any") => ("any", "any"),
            Some(b"isEmpty") => ("isEmpty", "none"),
            Some(b"none") => ("none", "none"),
            _ => return,
        };
        if pure::arg_count(f, n) != 0 || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let safe = tree.k(outer) == K::SafeQualified;
        let Some(inner_q) = tree.first_child(outer).filter(|&r| if safe { tree.k(r) == K::SafeQualified } else { tree.k(r) == K::DotQualified }) else {
            return;
        };
        let Some(filter_call) = tree.last_child(inner_q).filter(|&c| tree.k(c) == K::Call) else {
            return;
        };
        if callee_name(f, filter_call) != Some(b"filter") || pure::arg_count(f, filter_call) != 1 {
            return;
        }
        let Some(arg) = pure::single_arg(f, filter_call) else { return };
        if !effect_free_predicate(cx, arg) {
            return;
        }
        let stdlib_filter = |c: &Callee| ask::is_fun_in(c, "filter", PACKAGES) && ask::receiver_class(c).is_some_and(|r| FILTER_RECEIVERS.contains(&r));
        if ask::callees(cx, filter_call, |_, c| Some(stdlib_filter(c))) != Some(true) {
            return;
        }
        let tail_ok = ask::callees(cx, n, |_, c| {
            let in_pkg = ask::is_fun_in(c, tail, PACKAGES) || c.sig.owner.starts_with("kotlin.collections.") || c.sig.owner.as_ref() == "kotlin.CharSequence";
            Some(in_pkg)
        });
        if tail_ok != Some(true) {
            return;
        }
        let Some(base_recv) = tree.first_child(inner_q) else { return };
        let Some(base_ty) = ask::type_of(cx, base_recv) else { return };
        if ask::binds_only_to(cx, filter_call, &base_ty, target, PACKAGES) != Some(true) {
            return;
        }

        let at = tree.first_child(filter_call).unwrap_or(filter_call);
        out.report(&META, filter_call, f.span(at).0, format!("`filter {{ … }}.{tail}()` can be one `{target} {{ … }}` call"));
        if tree.child(filter_call, K::TypeArgumentList).is_some() {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, filter_call, target), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}
