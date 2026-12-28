//! compose-rules' `UnnecessaryComposable` (io.nlopez.compose.rules 0.6.10, the detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10
//! (rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/UnnecessaryComposableCheck.kt and
//! the `*.analysis.kt` helpers beside it). Configured under `Compose:` in a detekt configuration,
//! as the plugin is. Default options: none.
//!
//! A rule of the second pass: the detekt flavour is `RequiresAnalysisApi`, so detekt runs it only
//! with `--analysis-mode full`. It reports a `@Composable` function (named or anonymous) or getter
//! that is not `@ReadOnlyComposable`, is no contract declaration (`override`, `open`, `abstract`,
//! `expect`, `actual`, `external`, or in an interface: the nearest class around it), has no
//! composable slot parameter or receiver (a type whose text has `@Composable`, or whose type is
//! composable), has a body that is not an empty block, and whose body (and, for a function, its
//! parameters' defaults) does not use composition: no call of a composable function (or of a
//! composable function-typed value), no read of a property with a composable getter, of a
//! property or local variable delegated to a `State`, of `x.current` on a `CompositionLocal`, nor
//! of `x.value` (`intValue`, …) on a state that is not the target of `=`. The walk does not go
//! into nested functions or accessors, and into a lambda only when it is eager (passed to one of
//! compose-rules' scope functions, or inlined). The finding is at the declaration
//! (`Entity.from`).
//!
//! What the resolver cannot answer is unknown and the declaration is not reported: a call it
//! cannot resolve, a library function whose annotations cannot be read, a name it cannot resolve,
//! a lambda whose eagerness it cannot tell. Quirks kept (measured with the oracle): a composable
//! operator (`a + b`) or indexing operator is no call to the original, so it does not count;
//! `state.value += 1` is a read, `state.value = 1` is not; `content.invoke()` written out is no
//! composable call even for a composable `content` (`content()` is); a value smart cast to a
//! `State` is not a state to it (here: unknown); `@get:Composable` makes the getter composable.
//!
//! `missed.txt`: one case of the fixture (`f()` for `val f = fun() { … }`) needs the type of an
//! anonymous function, which the resolver does not give.
//!
//! compose-rules 0.6.8 has the same rule (its sources differ only in formatting): the fixture's
//! report is the same with both.

use super::compose_read_only::{self as ro, Cache, Step};
use crate::rules::prelude::*;
use crate::sem::Sem;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnnecessaryComposable",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "This @Composable declaration does not use composition and should not be marked @Composable.\n\nSee https://mrmans0n.github.io/compose-rules/rules/#do-not-mark-functions-as-composable-when-they-dont-need-it for more information.";

#[derive(Default)]
pub struct Rule {
    cache: Cache,
}

/// What a walk found: a certain use of composition, or something it could not tell.
#[derive(Default)]
struct Found {
    uses: bool,
    unknown: bool,
}

impl Found {
    fn hit(&mut self, certain: bool) {
        if certain {
            self.uses = true;
        } else {
            self.unknown = true;
        }
    }

    fn tri(&mut self, x: ro::Tri, certain: bool) {
        match x {
            Some(true) => self.hit(certain),
            Some(false) => {}
            None => self.unknown = true,
        }
    }
}

/// `KtElement.usesComposition()`.
fn walk(cx: &mut Sem, cache: &Cache, n: u32, certain: bool, st: &mut Found) {
    if st.uses {
        return;
    }
    let f = cx.f;
    let into = match f.tree.k(n) {
        K::Call => match ro::call_marks(cx, cache, n).composable {
            Some(true) => {
                st.hit(certain);
                false
            }
            Some(false) => true,
            // Composable, or not and then what is inside is visited: either way a use inside
            // decides.
            None => {
                st.unknown = true;
                true
            }
        },
        K::NameRef => {
            let target = ro::name_target(cx, n);
            let read = ro::property_read_marks(cx, cache, &target).composable;
            let x = if read == Some(true) { Some(true) } else { ro::or(read, ro::delegated_state_read(cx, n, &target)) };
            st.tri(x, certain);
            false
        }
        K::DotQualified | K::SafeQualified => {
            let local = if f.tree.k(n) == K::DotQualified { ro::composition_local_read(cx, n) } else { Some(false) };
            // `isComposeStateValueReadExpression()`: not the target of `=`.
            let state = if is_assigned(f, n) { Some(false) } else { ro::state_value_read(cx, n) };
            let read = ro::or(local, state);
            match read {
                Some(true) => {
                    st.hit(certain);
                    false
                }
                Some(false) => true,
                None => {
                    st.unknown = true;
                    true
                }
            }
        }
        _ => match ro::scope_step(cx, n) {
            Some(Step::Skip) => return,
            Some(Step::Maybe) => {
                for c in f.tree.children(n) {
                    walk(cx, cache, c, false, st);
                }
                return;
            }
            Some(Step::Into) | None => true,
        },
    };
    if into {
        for c in f.tree.children(n) {
            walk(cx, cache, c, certain, st);
        }
    }
}

/// Whether a qualified expression is the left side of `=`.
fn is_assigned(f: &KtFile, q: u32) -> bool {
    f.tree.parent_of(q).is_some_and(|b| f.tree.k(b) == K::Binary && f.op_kind(b) == T::Eq && f.tree.first_child(b) == Some(q))
}

/// Whether an expression certainly does not use composition.
fn no_composition(cx: &mut Sem, cache: &Cache, e: u32) -> bool {
    let mut st = Found::default();
    // The walk starts at the element itself: a body that is a lambda is looked at as a lambda.
    walk(cx, cache, e, true, &mut st);
    !st.uses && !st.unknown
}

/// `hasComposableType()` of a parameter's or receiver's type: its text has `@Composable`, or its
/// type is composable.
fn slot_type(cx: &mut Sem, tref: u32) -> ro::Tri {
    if cx.f.text_str(tref).contains("@Composable") {
        return Some(true);
    }
    ro::type_ref_composable(cx, tref)
}

impl Rule {
    fn check_function(&self, cx: &mut Sem, fun: u32, out: &mut Sink) {
        let f = cx.f;
        if ro::decl_is_composable(cx, fun) != Some(true) || ro::decl_is_read_only(cx, fun) != Some(false) {
            return;
        }
        if ro::is_contract_declaration(f, fun, fun) {
            return;
        }
        // `hasComposableSlotParameter()`.
        let params: Vec<u32> = value_params(f, fun).collect();
        for &p in &params {
            match f.tree.child(p, K::TypeReference) {
                Some(t) => {
                    if slot_type(cx, t) != Some(false) {
                        return;
                    }
                }
                // A lambda's parameter without a type: no `typeReference`.
                None => {}
            }
        }
        if let Some(r) = receiver_type(f, fun) {
            if slot_type(cx, r) != Some(false) {
                return;
            }
        }
        let Some((body, empty)) = ro::body_of(f, fun) else { return };
        if empty || !no_composition(cx, &self.cache, body) {
            return;
        }
        for &p in &params {
            if let Some(d) = initializer_of_param(f, p) {
                if !no_composition(cx, &self.cache, d) {
                    return;
                }
            }
        }
        out.at(fun, psi_start(f, fun), MSG);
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
        if ro::is_contract_declaration(f, acc, prop) {
            return;
        }
        let Some((body, empty)) = ro::body_of(f, acc) else { return };
        if empty || !no_composition(cx, &self.cache, body) {
            return;
        }
        out.at(acc, psi_start(f, acc), MSG);
    }
}

/// A parameter's default value.
fn initializer_of_param(f: &KtFile, p: u32) -> Option<u32> {
    let eq = f.own_token(p, T::Eq)?;
    f.tree.children(p).find(|&c| f.tree.tok_start[c as usize] > eq && is_expression(f.tree.k(c)))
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
