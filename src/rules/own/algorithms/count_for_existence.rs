//! `xs.count { p } > 0` (or `>= 1`, `!= 0`) scans every element even after the first match,
//! where `xs.any { p }` stops immediately; `xs.count { p } == 0` (or `<= 0`) scans every element
//! where `xs.none { p }` stops at the first match.
//!
//! Reports on stdlib `count(predicate)` over `Iterable`, `Array`, primitive arrays, `Map` and
//! `CharSequence` (not `Sequence`), when `any` / `none` binds only to the stdlib at the call site.
//! The fix is `Suggested` because short-circuiting invokes the predicate fewer times if it has
//! side effects.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "CountForExistence",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Comparing `count { … }` against 0 or 1 scans the entire collection instead of stopping at the first match.",
    rationale: "`count { p }` evaluates the predicate on every element before returning a total. When only checking whether at least one element matches (`> 0`, `>= 1`, `!= 0`) or none does (`== 0`, `<= 0`), `any { p }` and `none { p }` short-circuit on the first match.",
    how_to_fix: "Replace `xs.count { p } > 0` (or `>= 1`, `!= 0`) with `xs.any { p }`, and `xs.count { p } == 0` (or `<= 0`) with `xs.none { p }`.",
    before: "fun hasErrors(codes: List<Int>): Boolean = codes.count { it >= 500 } > 0\n",
    after: "fun hasErrors(codes: List<Int>): Boolean = codes.any { it >= 500 }\n",
    autofix: Autofix::Suggested,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const PACKAGES: &[&str] = &["kotlin.collections", "kotlin.text"];
const RECEIVERS: &[&str] = &[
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
        &[K::Binary]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(op) = f.op(n).map(|o| o.kind) else { return };
        if !matches!(op, T::Gt | T::GtEq | T::Lt | T::LtEq | T::EqEq | T::ExclEq) {
            return;
        }
        let mut kids = tree.children(n).filter(|&c| tree.k(c) != K::OperationRef);
        let (Some(lhs), Some(rhs)) = (kids.next(), kids.next()) else { return };
        let (count_expr, lit, flipped) = match (int_lit(f, rhs), int_lit(f, lhs)) {
            (Some(v), None) => (lhs, v, false),
            (None, Some(v)) => (rhs, v, true),
            _ => return,
        };
        let replacement = match (op, lit, flipped) {
            (T::Gt | T::ExclEq, 0, false) | (T::Lt | T::ExclEq, 0, true) | (T::GtEq, 1, false) | (T::LtEq, 1, true) => "any",
            (T::EqEq | T::LtEq, 0, false) | (T::EqEq | T::GtEq, 0, true) => "none",
            _ => return,
        };
        let count_expr = pure::unparen(f, count_expr);
        // Must be `recv.count(pred)` (not `?.`, because `xs?.count { … } == 0` is false on null
        // whereas `xs?.none { … }` is `Boolean?`).
        if tree.k(count_expr) != K::DotQualified {
            return;
        }
        let Some(call) = tree.last_child(count_expr).filter(|&c| tree.k(c) == K::Call) else { return };
        if callee_name(f, call) != Some(b"count") || pure::arg_count(f, call) != 1 {
            return;
        }
        let stdlib = |c: &Callee| ask::is_fun_in(c, "count", PACKAGES) && ask::receiver_class(c).is_some_and(|r| RECEIVERS.contains(&r));
        if ask::callees(cx, call, |_, c| Some(stdlib(c))) != Some(true) {
            return;
        }
        let Some(recv) = tree.first_child(count_expr) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv) else { return };
        if ask::binds_only_to(cx, call, &recv_ty, replacement, PACKAGES) != Some(true) {
            return;
        }
        let at = tree.first_child(call).unwrap_or(call);
        out.report(
            &META,
            n,
            f.span(at).0,
            format!("Use `{replacement} {{ … }}` instead of comparing `count {{ … }}` against `{lit}`"),
        );
        // Offer suggested edit when there are no comments, no label collisions, and the lambda
        // has no direct assignments/increments (`n++`, `x = …`) that short-circuiting would skip.
        if tree.child(call, K::TypeArgumentList).is_some() || lambda_has_mutation(f, call) {
            return;
        }
        let Some(rename) = edit::rename_call(f, call, replacement) else { return };
        let (bin_s, bin_e) = f.span(n);
        let (ce_s, ce_e) = f.span(count_expr);
        // Replace the comparison around `count_expr`, preserving `count_expr` with its renamed call.
        if !no_comments_in_range(f, n) {
            return;
        }
        if ce_s > bin_s {
            out.fix(Edit { start: bin_s, end: ce_s, text: String::new() });
        }
        out.fix(rename);
        if bin_e > ce_e {
            out.fix(Edit { start: ce_e, end: bin_e, text: String::new() });
        }
    }
}

fn lambda_has_mutation(f: &KtFile, call: u32) -> bool {
    let Some(arg) = pure::single_arg(f, call) else { return false };
    let tree = f.tree;
    (arg..tree.end[arg as usize]).any(|x| match tree.k(x) {
        K::Binary => f.op(x).is_some_and(|o| pure::is_assign_op(o.kind)),
        K::Prefix | K::Postfix => f.op(x).is_some_and(|o| matches!(o.kind, T::PlusPlus | T::MinusMinus)),
        _ => false,
    })
}

fn int_lit(f: &KtFile, n: u32) -> Option<i32> {
    let n = pure::unparen(f, n);
    if f.tree.k(n) != K::IntConst {
        return None;
    }
    match f.text(n) {
        b"0" => Some(0),
        b"1" => Some(1),
        _ => None,
    }
}

fn no_comments_in_range(f: &KtFile, n: u32) -> bool {
    let (s, e) = f.span(n);
    let slice = &f.src[s as usize..e as usize];
    !slice.windows(2).any(|w| w == b"//" || w == b"/*")
}
