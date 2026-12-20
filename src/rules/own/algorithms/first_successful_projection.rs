//! `xs.mapNotNull { f }.firstOrNull()`: transforms every element of the collection and builds a
//! temporary list just to take the first non-null result, where `xs.firstNotNullOfOrNull { f }`
//! stops as soon as the first non-null result is found.
//!
//! Reports on eager `Iterable`, `Array`, and `Map` receivers (not `Sequence`, which is already
//! lazy) when every callee is stdlib and `firstNotNullOfOrNull` binds only to stdlib at the call
//! site. The fix is `Suggested` because short-circuiting skips invoking `f` on elements after the
//! first match.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "FirstSuccessfulProjection",
    origin: Origin::Greenlight,
    set: "algorithms",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`mapNotNull { … }.firstOrNull()` maps every element before taking the first result.",
    rationale: "`mapNotNull` allocates a list and runs the transform on every element even when only the first non-null result is needed. `firstNotNullOfOrNull` stops at the first non-null result with no intermediate list.",
    how_to_fix: "Replace `mapNotNull { … }.firstOrNull()` with `firstNotNullOfOrNull { … }` when the transform does not need to run for side effects on later elements.",
    before: "fun firstId(raw: List<String>): Int? = raw.mapNotNull { it.toIntOrNull() }.firstOrNull()\n",
    after: "fun firstId(raw: List<String>): Int? = raw.firstNotNullOfOrNull { it.toIntOrNull() }\n",
    autofix: Autofix::Suggested,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const COLLECTIONS: &[&str] = &["kotlin.collections"];
const MAP_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.Array", "kotlin.collections.Map"];
const FIRST_RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.collections.List", "kotlin.Array"];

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
        if callee_name(f, n) != Some(b"firstOrNull") || pure::arg_count(f, n) != 0 {
            return;
        }
        let Some(outer) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n)) else {
            return;
        };
        let Some(recv) = tree.first_child(outer) else { return };
        let (map_call, inner) = match tree.k(recv) {
            K::DotQualified | K::SafeQualified => match tree.last_child(recv).filter(|&c| tree.k(c) == K::Call) {
                Some(c) => (c, recv),
                None => return,
            },
            _ => return,
        };
        if callee_name(f, map_call) != Some(b"mapNotNull") || pure::arg_count(f, map_call) != 1 {
            return;
        }
        let safe = tree.k(outer) == K::SafeQualified;
        if (tree.k(inner) == K::SafeQualified) != safe {
            return;
        }
        let stdlib = |c: &Callee, name: &str, receivers: &[&str]| {
            ask::is_fun_in(c, name, COLLECTIONS) && ask::receiver_class(c).is_some_and(|r| receivers.contains(&r))
        };
        if ask::callees(cx, map_call, |_, c| Some(stdlib(c, "mapNotNull", MAP_RECEIVERS))) != Some(true) {
            return;
        }
        if ask::callees(cx, n, |_, c| Some(stdlib(c, "firstOrNull", FIRST_RECEIVERS))) != Some(true) {
            return;
        }
        let Some(recv_expr) = tree.first_child(inner) else { return };
        let Some(recv_ty) = ask::type_of(cx, recv_expr) else { return };
        if ask::binds_only_to(cx, map_call, &recv_ty, "firstNotNullOfOrNull", COLLECTIONS) != Some(true) {
            return;
        }
        let at = tree.first_child(map_call).unwrap_or(map_call);
        out.report(&META, map_call, f.span(at).0, "`mapNotNull { … }.firstOrNull()` maps every element; use `firstNotNullOfOrNull { … }` to stop at the first match");
        if tree.child(map_call, K::TypeArgumentList).is_some()
            || tree.child(n, K::TypeArgumentList).is_some()
            || lambda_has_mutation(f, map_call)
        {
            return;
        }
        if let (Some(rename), Some(delete)) = (edit::rename_call(f, map_call, "firstNotNullOfOrNull"), edit::delete_chained_call(f, n)) {
            out.fix(rename);
            out.fix(delete);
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
