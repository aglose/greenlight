//! androidx Compose runtime lint's `UnrememberedStateDetector`.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint/UnrememberedStateDetector.kt
//! Issues:
//! - UnrememberedMutableState: Creating a state object during composition without using
//!   `remember` (kotlin-semantic; lint keeps the old id, the detector calls it
//!   `UnrememberedState`)
//!
//! lint reports, at the callee's name, a call that resolves to a function annotated
//! `@androidx.compose.runtime.snapshots.StateFactoryMarker` (its own annotation: an override of
//! an annotated function does not count) or to a constructor of a class inheriting from
//! `androidx.compose.runtime.State`, and, at `object`, an object literal inheriting from `State`;
//! in either case when the expression is not remembered (`isNotRemembered` in compose
//! `lint/common`'s `ComposableUtils.kt`). Without keys asked for, that is
//! `isInvokedWithinComposable` (`composable::in_composition`): the lambda of `remember` is not
//! composable, so whatever runs in it is not in composition.
//!
//! The cheap questions come first: for a factory, whether a declaration of the callee's name (or
//! of the name an import aliases, or an `invoke` operator, for a value called) may carry the
//! marker; for a constructor, whether the callee's
//! name, where it is written, is a class (or an alias of one) inheriting from `State`.
//!
//! Known gaps (lint reports these; greenlight leaves them to it):
//! - an inner class's constructor called on an instance (`outer.Inner()`): the resolver does
//!   not resolve that call;
//! - a local class's constructor: the name is not resolved as a class where it is written;
//! - a lambda whose parameter or variable type is a typealias of a `@Composable` function type,
//!   and a lambda passed to an inline `invoke` operator (`Runner { … }`), in `in_composition`;
//! - the second finding lint makes for a `val` constructor parameter's default lambda (it
//!   visits it as the parameter and as the property).

use super::composable::{in_composition, may_be_in_composition};
use super::composable_state_flow_value::inherits;
use super::types::{Callee, Origin as AnnOrigin, Typed};
use crate::rules::prelude::*;
use crate::sem::ty::{self, Ty};
use crate::sem::SigKind;

pub const IMPLEMENTED: bool = true;

pub static UNREMEMBERED_MUTABLE_STATE: RuleMeta = RuleMeta {
    id: "UnrememberedMutableState",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&UNREMEMBERED_MUTABLE_STATE];

pub static UNPORTED: &[(&str, &str)] = &[];

const STATE: &str = "androidx.compose.runtime.State";
const MARKER: &str = "androidx.compose.runtime.snapshots.StateFactoryMarker";
const MARKERS: &[&str] = &[MARKER];
const MESSAGE: &str = "Creating a state object during composition without using `remember`";

#[derive(Default)]
pub struct Check;

/// Whether the declaration a call resolves to carries `@StateFactoryMarker` itself. `None`: not
/// known.
fn is_factory(cx: &mut Typed, callee: &Callee) -> Option<bool> {
    let context = cx.context(callee)?;
    if context.is_empty() {
        return Some(false);
    }
    let infos = cx.relevant(&context, MARKERS)?;
    Some(infos.iter().any(|i| i.origin == AnnOrigin::Method && !i.inherited && i.fq() == MARKER))
}

/// Whether the name a call is written with is, where it is written, a class (or an alias of one)
/// that certainly inherits from `State`.
fn may_construct_state(cx: &mut Typed, call: u32, name: &[u8]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let name = String::from_utf8_lossy(name);
    let ctx = cx.sem.node_ctx(call);
    let recv = tree
        .parent_of(call)
        .filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call))
        .map(|q| (q, tree.first_child(q).filter(|&r| r != call)));
    let fq = match recv {
        None => ty::fq_of(&cx.sem.resolve_text(&name, &ctx)).map(str::to_string),
        Some((_, None)) => None,
        Some((q, Some(recv))) => {
            // A package or a class (`test.pkg.MyState()`, `Outer.Nested()`); not an instance.
            let r = f.text(recv);
            let path = tree.k(q) == K::DotQualified && r.iter().all(|&b| b == b'.' || b == b'_' || b.is_ascii_alphanumeric());
            if path {
                ty::fq_of(&cx.sem.resolve_text(&format!("{}.{name}", String::from_utf8_lossy(r)), &ctx)).map(str::to_string)
            } else {
                None
            }
        }
    };
    let Some(fq) = fq else { return false };
    inherits(cx, &fq, STATE) == Some(true)
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::ObjectLiteral]
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[MARKERS]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        if !may_be_in_composition(f, n) {
            return;
        }
        let tree = f.tree;
        match tree.k(n) {
            K::Call => {
                let Some(callee) = tree.first_child(n).filter(|&c| tree.k(c) == K::NameRef) else { return };
                // Check cached `in_composition` early: non-composable lambdas (`.map { }`,
                // `.forEach { }`, etc.) are cached once per lambda so all calls inside return O(1).
                if in_composition(cx, n) != Some(true) {
                    return;
                }
                let written = f.text_str(callee).trim_matches('`');
                let name = written.as_bytes();
                // An import alias: the declaration's own name is the import's last segment.
                let real = cx.imported(name).and_then(|p| p.rsplit(|&b| b == b'.').next()).and_then(|r| std::str::from_utf8(r).ok());
                // A value called (`box()`) is a call of its `invoke`, which may carry the marker.
                let factory = cx.may_be_annotated(written, MARKERS)
                    || real.is_some_and(|r| r != written && cx.may_be_annotated(r, MARKERS))
                    || cx.may_be_annotated("invoke", MARKERS);
                if !factory && !may_construct_state(cx, n, name) {
                    return;
                }
                let state = cx.for_all_callees(n, |cx, c| {
                    if c.sig.kind == SigKind::Ctor {
                        let owner = c.sig.owner.clone();
                        return inherits(cx, &owner, STATE);
                    }
                    if !factory {
                        return Some(false);
                    }
                    is_factory(cx, c)
                });
                if state != Some(true) {
                    return;
                }
                out.report(&UNREMEMBERED_MUTABLE_STATE, n, f.span(callee).0, MESSAGE);
            }
            K::ObjectLiteral => {
                let Some(decl) = tree.child(n, K::ObjectDeclaration) else { return };
                if tree.child(decl, K::SuperTypeList).is_none() {
                    return;
                }
                if in_composition(cx, n) != Some(true) {
                    return;
                }
                let (supers, _) = cx.sem.node_supers(decl);
                let mut state = false;
                for t in &supers {
                    if let Ty::Class { fq, .. } = t {
                        let fq = fq.to_string();
                        if inherits(cx, &fq, STATE) == Some(true) {
                            state = true;
                            break;
                        }
                    }
                }
                if !state {
                    return;
                }
                out.report(&UNREMEMBERED_MUTABLE_STATE, n, f.span(n).0, MESSAGE);
            }
            _ => {}
        }
    }
}
