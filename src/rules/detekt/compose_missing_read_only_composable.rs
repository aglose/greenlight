//! compose-rules' `MissingReadOnlyComposable` (io.nlopez.compose.rules 0.6.10, the detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10
//! (rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/MissingReadOnlyComposableCheck.kt
//! and the `*.analysis.kt` helpers beside it). Configured under `Compose:` in a detekt
//! configuration, as the plugin is. Default options: none.
//!
//! A rule of the second pass: the detekt flavour is `RequiresAnalysisApi`, so detekt runs it only
//! with `--analysis-mode full`. It reports a `@Composable` function (named or anonymous) or getter
//! that is not `@ReadOnlyComposable` nor `override` (for a getter: its property), with a body (for
//! a function: not an empty block), whose body makes at least one read-only composable use and
//! nothing else that may do work: every call is a read-only composable one, an eager scope
//! function's (compose-rules' list) or a library function's given no lambda; every name read is no
//! composable property's unless a read-only one, and no property of the project with a getter body
//! or a delegate; `x.current` of a `CompositionLocal` is a read-only use (its receiver is still
//! looked at, its `current` is not); no indexing, no assignment, no `++`/`--`, and every binary
//! operator is built in (`&&`, `?:`), an identity or `null` check, or a library function's (a data
//! class's generated `equals` included). The walk does not go into nested functions or accessors,
//! and into a lambda only when it is eager. The finding is at the declaration (`Entity.from`).
//!
//! Whatever the resolver cannot answer stops the walk and the declaration is not reported. An
//! operator is taken as the library's when no function of the project has its name; when one
//! does, only an operation on two primitives or strings is known. A library operator is taken as
//! not composable without reading its annotations.
//!
//! `missed.txt`: six cases of the fixture need what the resolver does not give: the type a
//! `compositionLocalOf { "name" }` infers from its lambda's result (to type `x.current`, and so
//! resolve what is called on it or the operator applied to it), and the members `kotlin.Any`
//! gives every type (`toString()` on a `CharSequence`).
//!
//! compose-rules 0.6.8 has the same rule (its sources differ only in formatting): the fixture's
//! report is the same with both.

use super::compose_read_only::{self as ro, Cache, Step};
use crate::rules::prelude::*;
use crate::sem::Sem;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "MissingReadOnlyComposable",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "This @Composable declaration only calls read-only composables and should be marked @ReadOnlyComposable.\n\nSee https://mrmans0n.github.io/compose-rules/rules/#mark-read-only-composables-as-read-only for more information.";

#[derive(Default)]
pub struct Rule {
    cache: Cache,
}

/// The walk's state: a read-only use seen; something that is not read-only, or that could not be
/// told, seen (then the walk stops).
#[derive(Default)]
struct Usage {
    read_only: bool,
    other: bool,
}

/// `readOnlyComposableUsage()`.
fn walk(cx: &mut Sem, cache: &Cache, n: u32, st: &mut Usage) {
    if st.other {
        return;
    }
    let f = cx.f;
    match f.tree.k(n) {
        K::Call => {
            let m = ro::call_marks(cx, cache, n);
            match m.composable {
                Some(true) => match m.read_only {
                    Some(true) => st.read_only = true,
                    _ => {
                        st.other = true;
                        return;
                    }
                },
                Some(false) => {
                    let named = ro::call_named(cx, n, false);
                    let ok = if named == Some(true) { named } else { ro::or(named, ro::lambda_less_library_call(cx, n)) };
                    if ok != Some(true) {
                        st.other = true;
                        return;
                    }
                }
                None => {
                    st.other = true;
                    return;
                }
            }
        }
        K::NameRef => {
            let target = ro::name_target(cx, n);
            let m = ro::property_read_marks(cx, cache, &target);
            match m.composable {
                Some(true) => match m.read_only {
                    Some(true) => st.read_only = true,
                    _ => st.other = true,
                },
                Some(false) => {
                    if ro::executable_access(cx, &target) != Some(false) {
                        st.other = true;
                    }
                }
                None => st.other = true,
            }
            return;
        }
        K::DotQualified => match ro::composition_local_read(cx, n) {
            Some(true) => {
                st.read_only = true;
                if let Some(recv) = f.tree.first_child(n) {
                    walk(cx, cache, recv, st);
                }
                return;
            }
            Some(false) => {}
            None => {
                st.other = true;
                return;
            }
        },
        K::ArrayAccess => {
            st.other = true;
            return;
        }
        K::Binary => {
            let op = f.op_kind(n);
            if crate::sem::solve::is_assignment(op) {
                st.other = true;
                return;
            }
            if !is_identity_or_null_check(f, n) && ro::builtin_or_library_operator(cx, cache, n) != Some(true) {
                st.other = true;
                return;
            }
        }
        K::Prefix | K::Postfix if matches!(f.op_kind(n), T::PlusPlus | T::MinusMinus) => {
            st.other = true;
            return;
        }
        _ => match ro::scope_step(cx, n) {
            Some(Step::Skip) => return,
            Some(Step::Maybe) => {
                st.other = true;
                return;
            }
            Some(Step::Into) | None => {}
        },
    }
    for c in f.tree.children(n) {
        walk(cx, cache, c, st);
    }
}

/// `isIdentityOrNullCheck()`: `===`, `!==`, or `==`/`!=` with a `null` operand.
fn is_identity_or_null_check(f: &KtFile, b: u32) -> bool {
    match f.op_kind(b) {
        T::EqEqEq | T::ExclEqEq => true,
        T::EqEq | T::ExclEq => f.tree.children(b).filter(|&c| f.tree.k(c) != K::OperationRef).any(|c| f.tree.k(deparenthesize(f, c)) == K::Null),
        _ => false,
    }
}

impl Rule {
    fn report_if_read_only(&self, cx: &mut Sem, decl: u32, body: u32, out: &mut Sink) {
        let mut st = Usage::default();
        walk(cx, &self.cache, body, &mut st);
        if st.read_only && !st.other {
            out.at(decl, psi_start(cx.f, decl), MSG);
        }
    }

    fn check_function(&self, cx: &mut Sem, fun: u32, out: &mut Sink) {
        let f = cx.f;
        if ro::decl_is_composable(cx, fun) != Some(true) || ro::decl_is_read_only(cx, fun) != Some(false) {
            return;
        }
        if f.has_modifier(fun, Soft::Override) {
            return;
        }
        let Some((body, empty)) = ro::body_of(f, fun) else { return };
        if empty {
            return;
        }
        self.report_if_read_only(cx, fun, body, out);
    }

    fn check_getter(&self, cx: &mut Sem, acc: u32, out: &mut Sink) {
        let f = cx.f;
        if !ro::is_getter(f, acc) {
            return;
        }
        let Some(prop) = f.tree.parent_of(acc).filter(|&p| f.tree.k(p) == K::Property) else { return };
        if ro::decl_is_composable(cx, acc) != Some(true) || ro::decl_is_read_only(cx, acc) != Some(false) {
            return;
        }
        if f.has_modifier(prop, Soft::Override) {
            return;
        }
        let Some((body, _)) = ro::body_of(f, acc) else { return };
        self.report_if_read_only(cx, acc, body, out);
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
        match cx.f.tree.k(n) {
            K::Fun => self.check_function(cx, n, out),
            K::PropertyAccessor => self.check_getter(cx, n, out),
            _ => {}
        }
    }
}
