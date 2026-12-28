//! compose-rules' `InvalidReadOnlyComposable` (io.nlopez.compose.rules 0.6.10, the detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10
//! (rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/InvalidReadOnlyComposableCheck.kt
//! and the `*.analysis.kt` helpers beside it). Configured under `Compose:` in a detekt
//! configuration, as the plugin is. Default options: none.
//!
//! A rule of the second pass: the detekt flavour is `RequiresAnalysisApi`, so detekt runs it only
//! with `--analysis-mode full`. In a function (named or anonymous) or getter that is both
//! `@Composable` and `@ReadOnlyComposable`, it reports the first thing, in the order the PSI
//! visitor meets it, that is a call of a composable function (or composable function-typed value)
//! that is not read-only (reported at the call), or a read of a property whose getter is
//! composable and not read-only (reported at the name). The walk does not go into nested
//! functions or accessors, and into a lambda only when it is eager (passed to one of
//! compose-rules' scope functions, or inlined); what is under a call it reports is not looked at.
//!
//! Only the first is reported, so anything before it that the resolver cannot answer (a call it
//! cannot resolve, a library function whose annotations it cannot read, a lambda whose eagerness
//! it cannot tell with a finding inside) leaves the declaration without a finding.
//!
//! compose-rules 0.6.8 has the same rule (its sources differ only in formatting): the fixture's
//! report is the same with both.

use super::compose_read_only::{self as ro, Cache, Step};
use crate::rules::prelude::*;
use crate::sem::Sem;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "InvalidReadOnlyComposable",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "This @ReadOnlyComposable declaration calls a composable that is not read-only.\n\nSee https://mrmans0n.github.io/compose-rules/rules/#do-not-mark-composables-that-emit-content-as-read-only for more information.";

#[derive(Default)]
pub struct Rule {
    cache: Cache,
}

/// What the walk came to.
enum Res {
    /// Nothing yet: go on.
    Go,
    /// The first invalid call or property read.
    Found(u32),
    /// Something that could be the first is not known: stop, report nothing.
    Unknown,
}

/// Composable and not read-only: yes, no, or not known.
fn invalid(m: ro::Marks) -> ro::Tri {
    match (m.composable, m.read_only) {
        (Some(false), _) | (_, Some(true)) => Some(false),
        (Some(true), Some(false)) => Some(true),
        _ => None,
    }
}

/// `findFirstNonReadOnlyComposableCall()`.
fn walk(cx: &mut Sem, cache: &Cache, n: u32) -> Res {
    let f = cx.f;
    match f.tree.k(n) {
        K::Call => match invalid(ro::call_marks(cx, cache, n)) {
            Some(true) => return Res::Found(n),
            Some(false) => {}
            None => return Res::Unknown,
        },
        K::NameRef => {
            let target = ro::name_target(cx, n);
            return match invalid(ro::property_read_marks(cx, cache, &target)) {
                Some(true) => Res::Found(n),
                Some(false) => Res::Go,
                None => Res::Unknown,
            };
        }
        _ => match ro::scope_step(cx, n) {
            Some(Step::Skip) => return Res::Go,
            Some(Step::Maybe) => {
                // Visited or not: only a lambda where nothing could be the first is harmless.
                for c in f.tree.children(n) {
                    match walk(cx, cache, c) {
                        Res::Go => {}
                        _ => return Res::Unknown,
                    }
                }
                return Res::Go;
            }
            Some(Step::Into) | None => {}
        },
    }
    for c in f.tree.children(n) {
        match walk(cx, cache, c) {
            Res::Go => {}
            r => return r,
        }
    }
    Res::Go
}

impl Rule {
    fn check(&self, cx: &mut Sem, decl: u32, out: &mut Sink) {
        if ro::decl_is_composable(cx, decl) != Some(true) || ro::decl_is_read_only(cx, decl) != Some(true) {
            return;
        }
        let f = cx.f;
        let Some(body) = body_expression(f, decl) else { return };
        if let Res::Found(n) = walk(cx, &self.cache, body) {
            out.at(n, psi_start(f, n), MSG);
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun, K::PropertyAccessor]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        if f.tree.k(n) == K::PropertyAccessor && !ro::is_getter(f, n) {
            return;
        }
        self.check(cx, n, out);
    }
}
