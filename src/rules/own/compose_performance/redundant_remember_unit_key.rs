//! `remember(Unit) { … }` passes a constant singleton key that never changes across
//! recompositions; `remember { … }` is identical in behavior and avoids the extra key slot and
//! `composer.changed(Unit)` check on every recomposition.
//!
//! Unlike Android lint's `OpaqueUnitKey` (which intentionally ignores literal `Unit` keys and
//! only flags expressions that implicitly evaluate to `Unit`), this rule targets the common
//! Compose anti-pattern — frequently produced by LLMs confusing `remember` with
//! `LaunchedEffect(Unit)` — of passing literal `Unit` as the sole key to `remember`.

use crate::rules::own::prelude::*;
use crate::sem::infer::Val;

pub static META: RuleMeta = RuleMeta {
    id: "RedundantRememberUnitKey",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`remember(Unit) { … }` has a constant key that never invalidates; use `remember { … }`.",
    rationale: "`Unit` is a singleton that never changes, so passing it as the sole key to `remember` behaves identically to `remember { … }` while storing an extra slot and running an unnecessary key comparison on every recomposition.",
    how_to_fix: "Remove the redundant `(Unit)` key argument from `remember`.",
    before: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.remember\n\n@Composable\nfun Demo(): Int = remember(Unit) { 42 }\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.remember\n\n@Composable\nfun Demo(): Int = remember { 42 }\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];
const COMPOSE_RUNTIME: &[&str] = &["androidx.compose.runtime"];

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
        if callee_name(f, n) != Some(b"remember") {
            return;
        }
        // Require a trailing lambda and a `(Unit)` value argument list with exactly one positional arg.
        if tree.child(n, K::LambdaArgument).is_none() {
            return;
        }
        let Some(val_list) = tree.child(n, K::ValueArgumentList) else { return };
        let mut args = tree.children(val_list).filter(|&c| tree.k(c) == K::ValueArgument);
        let (Some(only_arg), None) = (args.next(), args.next()) else { return };
        if is_named_arg(f, only_arg) || f.tok(tree.tok_start[only_arg as usize]).kind == T::Mul {
            return;
        }
        let Some(expr) = arg_expression(f, only_arg) else { return };
        let bare = deparenthesize(f, expr);
        if tree.k(bare) != K::NameRef || f.text(bare) != b"Unit" {
            return;
        }
        // Confirm `Unit` resolves to `kotlin.Unit` and `remember` resolves to `androidx.compose.runtime.remember`.
        match cx.sem.resolve_value(bare, b"Unit") {
            Val::Classifier(fq) if &*fq == "kotlin.Unit" => {}
            _ => return,
        }
        if ask::calls_fun_in(cx, n, "remember", COMPOSE_RUNTIME) != Some(true) {
            return;
        }
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, "`remember(Unit) { … }` has a constant key; use `remember { … }`");

        // Safe edit: delete `(Unit)` when there are no comments inside the value argument list.
        let (start, end) = f.span(val_list);
        let slice = &f.src[start as usize..end as usize];
        if !slice.windows(2).any(|w| w == b"//" || w == b"/*") {
            out.fix(Edit { start, end, text: String::new() });
        }
    }
}
