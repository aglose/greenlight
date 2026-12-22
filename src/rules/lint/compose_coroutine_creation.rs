//! androidx Compose runtime lint's `ComposableCoroutineCreationDetector`.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint/ComposableCoroutineCreationDetector.kt
//! Issues:
//! - CoroutineCreationDuringComposition: Calls to `async` or `launch` should happen inside a
//!   LaunchedEffect and not composition (kotlin-semantic)
//!
//! A call named `async`, `launch` or `launchIn` (by an import alias too) that resolves to a
//! top-level function of package `kotlinx.coroutines` or `kotlinx.coroutines.flow`, in
//! composition (`composable::in_composition`), reported at the callee's name with the
//! declaration's own name.
//!
//! Not ported: lint's package test (`isInPackageName`) also takes a member of a class declared
//! in one of the two packages; greenlight reports top-level functions only (the libraries
//! declare no such member under these names).

use super::composable::in_composition;
use super::types::Typed;
use crate::rules::prelude::*;
use crate::sem::SigKind;

pub const IMPLEMENTED: bool = true;

pub static COROUTINE_CREATION_DURING_COMPOSITION: RuleMeta = RuleMeta {
    id: "CoroutineCreationDuringComposition",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&COROUTINE_CREATION_DURING_COMPOSITION];

pub static UNPORTED: &[(&str, &str)] = &[];

/// lint's `getApplicableMethodNames()`.
const NAMES: &[&[u8]] = &[b"async", b"launch", b"launchIn"];

const PACKAGES: &[&str] = &["kotlinx.coroutines", "kotlinx.coroutines.flow"];

#[derive(Default)]
pub struct Check;

fn unquote(t: &[u8]) -> &[u8] {
    match t {
        [b'`', inner @ .., b'`'] => inner,
        _ => t,
    }
}

/// Whether a callee's name (backticks aside) may stand for one of `names`: written so, or an
/// import alias of a declaration so named. Not when the name is an import alias written only in
/// backticks (``import kotlinx.coroutines.launch as `go` ``): lint reports no call through such
/// an alias, even one named like the declaration (the oracle).
pub(super) fn may_name(imports: &[crate::rules::android::Import], name: &[u8], names: &[&[u8]]) -> bool {
    let name = unquote(name);
    let (mut ticked, mut plain) = (false, false);
    for i in imports {
        let Some(alias) = i.alias else { continue };
        if unquote(alias) != name {
            continue;
        }
        if alias.first() == Some(&b'`') {
            ticked = true;
        } else {
            plain = true;
            if names.contains(&unquote(i.last())) {
                return true;
            }
        }
    }
    !(ticked && !plain) && names.contains(&name)
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(callee) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else { return };
        if !may_name(cx.imports(), f.text(callee), NAMES) {
            return;
        }
        let name = cx.for_all_callees(call, |_, c| {
            let s = &c.sig;
            let hit = s.kind == SigKind::Fun && !s.member && PACKAGES.contains(&&*s.owner) && NAMES.contains(&s.name.as_bytes());
            Some(hit.then(|| s.name.clone()))
        });
        let Some(Some(name)) = name else { return };
        if in_composition(cx, call) != Some(true) {
            return;
        }
        out.report(&COROUTINE_CREATION_DURING_COMPOSITION, call, f.span(callee).0, &format!("Calls to {name} should happen inside a LaunchedEffect and not composition"));
    }
}
