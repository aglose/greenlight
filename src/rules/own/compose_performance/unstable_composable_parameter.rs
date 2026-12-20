//! A restartable `@Composable` function taking a parameter whose Compose compiler stability
//! evaluates to `Unstable` (via the 12-phase stability inference algorithm, respecting `@Stable`,
//! `@Immutable`, `@StableMarker`, `KnownStableConstructs`, `stability_config.conf`, and
//! `@StabilityInferred`).
//!
//! Heuristic (`info`, off unless named) because under Kotlin 2.0.20+ Strong Skipping Mode,
//! restartable composables with unstable parameters remain skippable via reference equality
//! (`===`); whether structural `equals()` skipping matters depends on whether callers pass fresh
//! copies on recomposition.
//!
//! Silent on `@Preview`, `inline`, `override`, `abstract`, `expect`, non-`Unit`-returning
//! composables, `@NonRestartableComposable` / `@NonSkippableComposable` / `@ReadOnlyComposable`,
//! `runtime stable` (`@StabilityInferred`), interfaces other than standard collections, and any
//! unknown/unresolved type.

use crate::rules::lint::composable;
use crate::rules::own::prelude::*;
use crate::rules::own::stability::{self, Stability};
use crate::rules::psi;

pub static META: RuleMeta = RuleMeta {
    id: "UnstableComposableParameter",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "A restartable `@Composable` parameter has an unstable Compose type, preventing structural `equals()` skipping.",
    rationale: "The Compose compiler compares stable parameters with `equals()` and unstable parameters only with reference identity `===` (under Strong Skipping) or disables skipping outright (without Strong Skipping). A `var` property, a standard `List`/`Set`/`Map` field, an unconfigured Java class, or an unannotated recursive type makes a model unstable, causing recompositions whenever a copy or fresh instance is passed.",
    how_to_fix: "Stabilize the parameter type: replace `var` with `val`, use `ImmutableList`/`PersistentList` (or an `@Immutable` wrapper) for collections, add external third-party/Java immutable classes to `stability_config.conf`, or annotate truly immutable classes with `@Immutable`.",
    before: "import androidx.compose.runtime.Composable\n\ndata class Filter(var query: String, val tags: List<String>)\n\n@Composable\nfun FilterBar(filter: Filter) {}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.Immutable\n\n@Immutable\ndata class Filter(val query: String, val tags: List<String>)\n\n@Composable\nfun FilterBar(filter: Filter) {}\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        // Fast pure-syntax gates: named, `@Composable`, restartable (not inline/override/abstract/expect).
        if f.name(n).is_none() || !composable::has_composable_annotation(f, n) {
            return;
        }
        if f.has_modifier(n, Soft::Inline)
            || f.has_modifier(n, Soft::Override)
            || f.has_modifier(n, Soft::Abstract)
            || f.has_modifier(n, Soft::Expect)
        {
            return;
        }
        if cx.is_test_source() {
            return;
        }
        // Non-Unit composables are never restartable/skippable. For expression-bodied composables
        // without an explicit `: Unit`, infer the body expression's type and skip unless Unit.
        if let Some(ret) = psi::return_type(f, n) {
            let ret_ty = cx.sem.type_of_ref(ret);
            if ty::fq_of(&ret_ty) != Some("kotlin.Unit") {
                return;
            }
        } else if f.own_token(n, T::Eq).is_some() {
            let Some(body_expr) = f.tree.last_child(n) else { return };
            let body_ty = cx.sem.type_of(body_expr);
            if ty::fq_of(&body_ty) != Some("kotlin.Unit") {
                return;
            }
        }
        // Skip `@Preview`, `@NonRestartableComposable`, `@NonSkippableComposable`, `@ReadOnlyComposable`.
        if has_excluded_composable_annotation(cx, n) {
            return;
        }
        // Verify Compose runtime is actually on the classpath (silent without libraries).
        if cx.sem.class("androidx.compose.runtime.Composable").is_none() {
            return;
        }
        for p in psi::value_params(f, n) {
            let Some(tr) = psi::declared_type(f, p) else { continue };
            let param_ty = cx.sem.type_of_ref(tr);
            if matches!(param_ty, Ty::Unknown | Ty::Param { .. }) {
                continue;
            }
            if let Stability::Unstable(reason) = stability::stability_of(cx, &param_ty) {
                let pname = String::from_utf8_lossy(f.name(p).unwrap_or(b"_"));
                let ty_text = f.text_str(tr);
                out.report(
                    &META,
                    tr,
                    f.span(tr).0,
                    format!("Parameter `{pname}: {ty_text}` is unstable for Compose skipping: {}", reason.describe()),
                );
            }
        }
    }
}

fn has_excluded_composable_annotation(cx: &mut Typed, fun_node: u32) -> bool {
    let f = cx.f;
    let mut ctx = None;
    for entry in f.annotations(fun_node) {
        let Some(fq) = cx.annotation_fq_in(entry, &mut ctx) else { continue };
        if matches!(
            &*fq,
            "androidx.compose.runtime.NonRestartableComposable"
                | "androidx.compose.runtime.NonSkippableComposable"
                | "androidx.compose.runtime.ReadOnlyComposable"
                | "androidx.compose.ui.tooling.preview.Preview"
                | "org.jetbrains.compose.ui.tooling.preview.Preview"
        ) {
            return true;
        }
        // Multi-preview annotations are meta-annotated with `@Preview`.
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
    false
}
