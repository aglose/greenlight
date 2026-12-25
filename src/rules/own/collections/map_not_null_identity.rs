//! `xs.mapNotNull { it }` (or `xs.mapNotNull { x -> x }`) maps every element to itself only to
//! drop nulls; `xs.filterNotNull()` expresses the exact same intent directly without a no-op
//! lambda.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "MapNotNullIdentity",
    origin: Origin::Greenlight,
    set: "collections",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`mapNotNull { it }` is just `filterNotNull()`.",
    rationale: "Using `mapNotNull` with an identity lambda (`{ it }` or `{ x -> x }`) obscures intent when `filterNotNull()` directly expresses filtering out null elements with the same result type.",
    how_to_fix: "Replace `mapNotNull { it }` with `filterNotNull()`.",
    before: "fun f(xs: List<String?>): List<String> = xs.mapNotNull { it }\n",
    after: "fun f(xs: List<String?>): List<String> = xs.filterNotNull()\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];
const RECEIVERS: &[&str] = &["kotlin.collections.Iterable", "kotlin.sequences.Sequence", "kotlin.Array"];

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
        if callee_name(f, n) != Some(b"mapNotNull") || tree.child(n, K::TypeArgumentList).is_some() {
            return;
        }
        // Must have a single trailing lambda and no value arguments.
        if tree.child(n, K::ValueArgumentList).is_some() {
            return;
        }
        let Some(lam_arg) = tree.child(n, K::LambdaArgument) else { return };
        let Some(lam) = tree.first_child(lam_arg).filter(|&c| tree.k(c) == K::Lambda) else { return };
        let lit = tree.child(lam, K::FunctionLiteral).unwrap_or(lam);
        let Some(block) = tree.child(lit, K::Block) else { return };
        let mut stmts = statements(f, block);
        let (Some(only_stmt), None) = (stmts.next(), stmts.next()) else { return };
        let body_expr = deparenthesize(f, only_stmt);
        if tree.k(body_expr) != K::NameRef {
            return;
        }
        // Check whether lambda parameter is implicit `it` or a single explicit `x -> x`.
        let param_name: &[u8] = if let Some(plist) = tree.child(lit, K::ValueParameterList) {
            let mut params = tree.children(plist).filter(|&c| tree.k(c) == K::ValueParameter);
            let (Some(p), None) = (params.next(), params.next()) else { return };
            if tree.child(p, K::TypeReference).is_some() {
                return;
            }
            let Some(pn) = f.name(p) else { return };
            pn
        } else {
            b"it"
        };
        if f.text(body_expr) != param_name {
            return;
        }
        let Some(q) = tree.parent_of(n).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(n)) else {
            return;
        };
        let Some(recv_expr) = tree.first_child(q) else { return };
        let stdlib = |c: &Callee| ask::is_fun_in(c, "mapNotNull", ask::STDLIB_COLLECTIONS) && ask::receiver_class(c).is_some_and(|r| RECEIVERS.contains(&r));
        if ask::callees(cx, n, |_, c| Some(stdlib(c))) != Some(true) {
            return;
        }
        let Some(recv_ty) = ask::type_of(cx, recv_expr) else { return };
        if ask::binds_only_to(cx, n, &recv_ty, "filterNotNull", ask::STDLIB_COLLECTIONS) != Some(true) {
            return;
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, "`mapNotNull { it }` can be `filterNotNull()`");

        let (start, end) = (f.span(at).0, f.span(n).1);
        let slice = &f.src[start as usize..end as usize];
        if !slice.windows(2).any(|w| w == b"//" || w == b"/*") {
            out.fix(Edit { start, end, text: "filterNotNull()".to_string() });
        }
    }
}
