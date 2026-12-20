//! Passing a freshly allocated unstable value (`listOf(a, b)`, `mutableListOf(…)`, `mapOf(…)`,
//! `setOf(…)`, or constructing an unstable class directly) as an argument to a `@Composable`
//! call inside composition: even with Strong Skipping Mode enabled, unstable arguments are
//! compared with reference identity (`===`), so a freshly allocated instance fails equality on
//! every recomposition and forces the child composable to recompose.
//!
//! Excludes 0-arg `listOf()` / `setOf()` / `mapOf()` / `emptyList()` (which return singletons),
//! `remember { … }` blocks (`in_composition == Some(false)`), `@Preview` functions, and `inline`
//! composables.

use crate::rules::lint::composable;
use crate::rules::own::prelude::*;
use crate::rules::own::stability::{self, Stability};
use crate::sem::stub::flag;

pub static META: RuleMeta = RuleMeta {
    id: "FreshUnstableComposableArg",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Passing a freshly allocated unstable collection or object to a `@Composable` call defeats skipping even under Strong Skipping.",
    rationale: "Under Strong Skipping Mode, unstable arguments are compared by reference identity (`===`). Allocating a fresh `listOf(…)`, `mapOf(…)`, `setOf(…)`, or unstable class instance inline during composition creates a new reference on every recomposition, guaranteeing the skip check fails.",
    how_to_fix: "Hoist constant collections to a top-level `val` (ideally `persistentListOf(…)`), wrap dynamic values in `remember(keys) { … }`, or stabilize the constructed model class with `@Immutable` / immutable fields.",
    before: "import androidx.compose.runtime.Composable\n\n@Composable\nfun ActionRow(actions: List<String>) {}\n\n@Composable\nfun Header() {\n    ActionRow(actions = listOf(\"Share\", \"Save\"))\n}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.remember\n\n@Composable\nfun ActionRow(actions: List<String>) {}\n\n@Composable\nfun Header() {\n    val actions = remember { listOf(\"Share\", \"Save\") }\n    ActionRow(actions = actions)\n}\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// Collection factory functions that are guaranteed to allocate a fresh unstable collection
/// when given >= 1 arg (excludes `listOfNotNull`, which returns `EmptyList` singleton when all
/// arguments evaluate to `null`).
const FRESH_UNSTABLE_FACTORIES: &[&str] = &[
    "arrayListOf",
    "arrayOf",
    "booleanArrayOf",
    "byteArrayOf",
    "charArrayOf",
    "doubleArrayOf",
    "floatArrayOf",
    "hashMapOf",
    "hashSetOf",
    "intArrayOf",
    "linkedMapOf",
    "linkedSetOf",
    "listOf",
    "longArrayOf",
    "mapOf",
    "mutableListOf",
    "mutableMapOf",
    "mutableSetOf",
    "setOf",
    "shortArrayOf",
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
        // Skip test sources (UI tests routinely pass inline `listOf(...)` mock data to `setContent`).
        if cx.is_test_source() {
            return;
        }
        let Some(val_args) = tree.child(n, K::ValueArgumentList) else { return };
        if !composable::may_be_in_composition(f, n) {
            return;
        }
        // Fast pure-AST gate: only resolve the outer call if at least one value argument is a
        // call to a known collection factory or a potential constructor (uppercase first char).
        let arg_exprs: Vec<u32> = tree
            .children(val_args)
            .filter(|&a| tree.k(a) == K::ValueArgument)
            .filter_map(|a| arg_expression(f, a))
            .filter(|&e| {
                let c = pure::unparen(f, e);
                if tree.k(c) != K::Call {
                    return false;
                }
                let Some(cn) = callee_name(f, c) else { return false };
                cn.first().is_some_and(|b| b.is_ascii_uppercase())
                    || std::str::from_utf8(cn).is_ok_and(|s| FRESH_UNSTABLE_FACTORIES.binary_search(&s).is_ok())
            })
            .collect();
        if arg_exprs.is_empty() {
            return;
        }
        if ask::in_composition(cx, n) != Some(true) {
            return;
        }
        // Skip inside `@Preview` functions (previews routinely pass inline `listOf(...)` mock data).
        if in_preview_function(cx, n) {
            return;
        }
        // Target call must be a restartable/skippable `@Composable` function returning `Unit`
        // (not `inline`, not `@NonRestartableComposable`/`@NonSkippableComposable`/`@ReadOnlyComposable`).
        let is_skippable_target = ask::callees_where(
            cx,
            n,
            |cx, c| ask::argument_types_fit(cx, n, c),
            |cx, c| {
                if c.sig.kind != SigKind::Fun || (c.sig.flags & flag::INLINE) != 0 {
                    return Some(false);
                }
                if ty::fq_of(&c.sig.ret) != Some("kotlin.Unit") {
                    return Some(false);
                }
                if composable::callee_is_composable(cx, c) != Some(true) {
                    return Some(false);
                }
                if let Some(anns) = cx.own_method_anns(&c.sig) {
                    if anns.iter().any(|a| {
                        matches!(
                            &*a.fq,
                            "androidx.compose.runtime.NonRestartableComposable"
                                | "androidx.compose.runtime.NonSkippableComposable"
                                | "androidx.compose.runtime.ReadOnlyComposable"
                        )
                    }) {
                        return Some(false);
                    }
                }
                Some(true)
            },
        );
        if is_skippable_target != Some(true) {
            return;
        }

        for expr in arg_exprs {
            let call = pure::unparen(f, expr);
            if let Some(desc) = fresh_unstable_call(cx, call) {
                let at = tree.first_child(call).unwrap_or(call);
                out.report(
                    &META,
                    call,
                    f.span(at).0,
                    format!("{desc} allocates a fresh unstable instance on every recomposition, defeating Strong Skipping; hoist or wrap in `remember`"),
                );
            }
        }
    }
}

fn fresh_unstable_call(cx: &mut Typed, call: u32) -> Option<String> {
    let f = cx.f;
    let cn = callee_name(f, call)?;
    let cn_str = std::str::from_utf8(cn).ok()?;
    let argc = pure::arg_count(f, call);

    // Case 1: stdlib collection/array factory (`listOf(a, b)`, `mutableListOf()`, `mapOf(k to v)`, …).
    if FRESH_UNSTABLE_FACTORIES.binary_search(&cn_str).is_ok() {
        // 0-arg `listOf()`, `setOf()`, `mapOf()`, `listOfNotNull()` return singletons (`EmptyList`/`EmptySet`/`EmptyMap`).
        if argc == 0 && matches!(cn_str, "listOf" | "setOf" | "mapOf" | "listOfNotNull") {
            return None;
        }
        let is_stdlib = ask::callees(cx, call, |_, c| {
            Some(c.sig.kind == SigKind::Fun && !c.sig.member && matches!(&*c.sig.owner, "kotlin" | "kotlin.collections"))
        });
        if is_stdlib == Some(true) {
            return Some(format!("`{cn_str}(…)`"));
        }
        return None;
    }

    // Case 2: direct constructor call of a class whose inferred Compose stability is `Unstable`
    // (e.g. `ArrayList()`, `HashMap()`, or a project `data class` with a `var` / `List` field).
    let is_ctor = ask::callees(cx, call, |_, c| Some(c.sig.kind == SigKind::Ctor)) == Some(true);
    if !is_ctor {
        return None;
    }
    let ty = ask::type_of(cx, call)?;
    if let Stability::Unstable(reason) = stability::stability_of(cx, &ty) {
        return Some(format!("`{cn_str}(…)` ({})", reason.describe()));
    }
    None
}

fn in_preview_function(cx: &mut Typed, n: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        if tree.k(p) == K::Fun && f.name(p).is_some() {
            let mut ctx = None;
            for entry in f.annotations(p) {
                let Some(fq) = cx.annotation_fq_in(entry, &mut ctx) else { continue };
                if matches!(
                    &*fq,
                    "androidx.compose.ui.tooling.preview.Preview" | "org.jetbrains.compose.ui.tooling.preview.Preview"
                ) {
                    return true;
                }
                if let Some(metas) = cx.annotation_metas(&fq) {
                    if metas.iter().any(|m| {
                        matches!(
                            &*m.fq,
                            "androidx.compose.ui.tooling.preview.Preview" | "org.jetbrains.compose.ui.tooling.preview.Preview"
                        )
                    }) {
                        return true;
                    }
                }
            }
            return false;
        }
        cur = p;
    }
    false
}
