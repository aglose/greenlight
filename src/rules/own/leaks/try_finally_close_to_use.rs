//! `try { … } finally { x.close() }` on a non-null `java.io.Closeable` can swallow the primary
//! exception if `close()` throws; Kotlin's stdlib `x.use { … }` closes safely with proper
//! exception suppression (`addSuppressed`) and is more concise.

use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "TryFinallyCloseToUse",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "`try { … } finally { x.close() }` can lose the original exception; use `x.use { … }`.",
    rationale: "If the `try` body throws and `x.close()` also throws in `finally`, the close exception replaces and hides the original failure. Kotlin's inline `Closeable.use` preserves the primary exception and attaches close failures as suppressed.",
    how_to_fix: "Replace `try { … } finally { x.close() }` with `x.use { … }`.",
    before: "import java.io.Closeable\n\nfun run(c: Closeable) {\n    try {\n        println(c)\n    } finally {\n        c.close()\n    }\n}\n",
    after: "import java.io.Closeable\n\nfun run(c: Closeable) {\n    c.use {\n        println(c)\n    }\n}\n",
    autofix: Autofix::Safe,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];
const KOTLIN_USE_PKGS: &[&str] = &["kotlin.io", "kotlin"];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Try]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        // Must have no `catch` blocks and a single `finally` block.
        if tree.child(n, K::Catch).is_some() {
            return;
        }
        let Some(try_block) = tree.child(n, K::Block) else { return };
        let Some(finally) = tree.child(n, K::Finally) else { return };
        let Some(fin_block) = tree.child(finally, K::Block) else { return };
        let mut stmts = statements(f, fin_block);
        let (Some(only_stmt), None) = (stmts.next(), stmts.next()) else { return };
        if tree.k(only_stmt) != K::DotQualified {
            return;
        }
        let Some((recv, sel)) = qualified_parts(f, only_stmt) else { return };
        if tree.k(recv) != K::NameRef || tree.k(sel) != K::Call || callee_name(f, sel) != Some(b"close") {
            return;
        }
        if value_args(f, sel).next().is_some() || tree.child(sel, K::LambdaArgument).is_some() {
            return;
        }
        // Confirm `recv` is a non-nullable subtype of `java.io.Closeable` and `use` resolves to `kotlin.io.use`.
        let Some(ty) = ask::type_of(cx, recv) else { return };
        if matches!(&ty, Ty::Class { null: crate::classpath::Null::Nullable, .. }) {
            return;
        }
        if ask::is_subtype(cx, &ty, "java.io.Closeable") != Some(true) {
            return;
        }
        if ask::binds_only_to(cx, n, &ty, "use", KOTLIN_USE_PKGS) != Some(true) {
            return;
        }
        // Ensure `try` body has no `break` / `continue` / `return` that would change meaning inside `use { }`,
        // and no nested `it` reference that `use`'s implicit `it` parameter would shadow.
        for d in tree.descendants(try_block) {
            if matches!(tree.k(d), K::Break | K::Continue) {
                return;
            }
            if tree.k(d) == K::NameRef && f.text(d) == b"it" {
                return;
            }
        }
        // `recv` must not be reassigned inside `try_block`.
        let var_name = f.text(recv);
        for d in tree.descendants(try_block) {
            if tree.k(d) == K::Binary && f.op_kind(d) == T::Eq && tree.first_child(d).is_some_and(|lhs| tree.k(lhs) == K::NameRef && f.text(lhs) == var_name) {
                return;
            }
        }
        let Ok(var_str) = std::str::from_utf8(var_name) else { return };
        out.report(&META, n, f.span(n).0, format!("`try {{ … }} finally {{ {var_str}.close() }}` can be `{var_str}.use {{ … }}`"));

        // Safe edit: replace `try` token with `<var>.use` and delete ` finally { <var>.close() }` when no comments are lost.
        let try_tok = f.tok(tree.tok_start[n as usize]);
        let del_start = f.span(try_block).1;
        let del_end = f.span(finally).1;
        let tail = &f.src[del_start as usize..del_end as usize];
        if !tail.windows(2).any(|w| w == b"//" || w == b"/*") {
            out.fix(Edit { start: try_tok.start, end: try_tok.end, text: format!("{var_str}.use") });
            out.fix(Edit { start: del_start, end: del_end, text: String::new() });
        }
    }
}
