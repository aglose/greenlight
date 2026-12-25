//! `xs.filter { p }.firstOrNull()` / `xs.filter { p }.first()`: builds a full intermediate list
//! before taking its first element, where `xs.firstOrNull { p }` / `xs.first { p }` short-circuits
//! at the first match with zero allocation.
//!
//! Reports only where every declaration both calls can mean is the standard library's
//! (`kotlin.collections` / `kotlin.text`), the predicate lambda is effect-free (so short-circuiting
//! cannot skip side effects), and `firstOrNull` / `first` binds only to the standard library on
//! the receiver. Safe fix renames `filter` to `firstOrNull` (or `first`) and deletes the chained
//! call.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "FilterThenFirst",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`filter { … }.firstOrNull()` allocates a full list instead of stopping at the first match.",
    rationale: "`filter { p }` evaluates the predicate on every element and allocates an intermediate list before taking element 0. `firstOrNull { p }` and `first { p }` stop immediately at the first match with no allocation.",
    how_to_fix: "Rename `filter` to `firstOrNull` (or `first`) and delete the trailing `.firstOrNull()` / `.first()`.",
    before: "fun firstPositive(xs: List<Int>): Int? = xs.filter { it > 0 }.firstOrNull()\n",
    after: "fun firstPositive(xs: List<Int>): Int? = xs.firstOrNull { it > 0 }\n",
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
        let target = match callee_name(f, n) {
            Some(b"firstOrNull") => "firstOrNull",
            Some(b"first") => "first",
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
        // Only short-circuit when the predicate lambda body is effect-free.
        let Some(arg) = pure::single_arg(f, filter_call) else { return };
        if !effect_free_predicate(cx, arg) {
            return;
        }
        let stdlib_filter = |c: &Callee| ask::is_fun_in(c, "filter", PACKAGES) && ask::receiver_class(c).is_some_and(|r| FILTER_RECEIVERS.contains(&r));
        if ask::callees(cx, filter_call, |_, c| Some(stdlib_filter(c))) != Some(true) {
            return;
        }
        if ask::callees(cx, n, |_, c| Some(ask::is_fun_in(c, target, PACKAGES))) != Some(true) {
            return;
        }
        let Some(base_recv) = tree.first_child(inner_q) else { return };
        let Some(base_ty) = ask::type_of(cx, base_recv) else { return };
        if ask::binds_only_to(cx, filter_call, &base_ty, target, PACKAGES) != Some(true) {
            return;
        }

        let at = tree.first_child(filter_call).unwrap_or(filter_call);
        out.report(&META, filter_call, f.span(at).0, format!("`filter {{ … }}.{target}()` can be one `{target} {{ … }}` call"));
        if tree.child(filter_call, K::TypeArgumentList).is_some() {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, filter_call, target), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
        }
    }
}

/// Whether `arg` is a lambda literal whose body is a single effect-free expression.
pub(crate) fn effect_free_predicate(cx: &mut Typed, arg: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let arg = pure::unparen(f, arg);
    if tree.k(arg) != K::Lambda {
        return false;
    }
    let lit = tree.child(arg, K::FunctionLiteral).unwrap_or(arg);
    let Some(block) = tree.child(lit, K::Block) else {
        return false;
    };
    let mut stmts = statements(f, block);
    let (Some(only), None) = (stmts.next(), stmts.next()) else {
        return false;
    };
    pure::is_effect_free_expr(cx, only)
}
