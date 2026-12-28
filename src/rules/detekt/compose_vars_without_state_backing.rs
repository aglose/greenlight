//! compose-rules' `VarsWithoutStateBacking` (io.nlopez.compose.rules 0.6.10, the detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10
//! (rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/VarsWithoutStateBackingCheck.kt
//! and the `*.analysis.kt` helpers beside it). Configured under `Compose:` in a detekt
//! configuration, as the plugin is. Default options: none.
//!
//! A rule of the second pass: the detekt flavour is `RequiresAnalysisApi`, so detekt runs it only
//! with `--analysis-mode full`. Its visitor keeps a depth of composable scopes: a `@Composable`
//! function (named or anonymous) or getter, and a composable lambda (annotated `@Composable` as
//! written, or of, or expected to be of, a composable function type), go one deeper. Inside a
//! composable scope it does not go into a function or accessor that is not composable, nor into a
//! class or object; a lambda that is not composable keeps the depth only when it is passed to one
//! of compose-rules' eager standard library functions (`run`, `let`, `forEach`, …) and otherwise
//! starts again at depth 0. Every `var` property met at a depth above 0 (a local `var`, in
//! practice) is reported unless its delegate's type is one of compose's states
//! (`State`, `MutableState`, `IntState`, …, or a subtype). The finding is at the property
//! (`Entity.from`).
//!
//! Where the resolver cannot tell whether a scope is composable, or whether a lambda keeps the
//! depth, nothing inside it is reported; nor is a delegated `var` whose delegate's type is not
//! known.
//!
//! compose-rules 0.6.8 has the same rule (its sources differ only in formatting): the fixture's
//! report is the same with both.

use super::compose_read_only as ro;
use crate::rules::prelude::*;
use crate::sem::Sem;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "VarsWithoutStateBacking",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "Local var properties in composable scopes should be backed by observable State.\n\nSee https://mrmans0n.github.io/compose-rules/rules/#back-composable-vars-with-state for more information.";

#[derive(Default)]
pub struct Rule;

/// The visitor's `composableScopeDepth`: 0, above 0, or not known (then nothing is reported).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    Zero,
    Inside,
    Unknown,
}

/// The depth inside a function or getter whose composability is `comp`, met at `d`: a composable
/// one is entered one deeper; another is entered at depth 0 and skipped inside a composable
/// scope (`None`).
fn enter_declaration(comp: ro::Tri, d: Depth) -> Option<Depth> {
    match (comp, d) {
        (Some(true), _) => Some(Depth::Inside),
        (Some(false), Depth::Zero) => Some(Depth::Zero),
        (Some(false), _) => None,
        (None, Depth::Zero) => Some(Depth::Unknown),
        // Composable, and visited; or not, and skipped: either way nothing in it is known.
        (None, _) => None,
    }
}

/// `vars`: the file's `var` properties, in order; a subtree without one is not looked at.
fn walk(cx: &mut Sem, n: u32, d: Depth, vars: &[u32], out: &mut Sink) {
    let f = cx.f;
    let end = f.tree.end[n as usize];
    let at = vars.partition_point(|&v| v < n);
    if vars.get(at).is_none_or(|&v| v >= end) {
        return;
    }
    let inner = match f.tree.k(n) {
        K::Fun => match enter_declaration(ro::decl_is_composable(cx, n), d) {
            Some(x) => x,
            None => return,
        },
        K::PropertyAccessor => {
            let comp = if ro::is_getter(f, n) { ro::decl_is_composable(cx, n) } else { Some(false) };
            match enter_declaration(comp, d) {
                Some(x) => x,
                None => return,
            }
        }
        K::Lambda => match ro::lambda_is_composable(cx, n) {
            Some(true) => Depth::Inside,
            Some(false) => match d {
                Depth::Zero => Depth::Zero,
                Depth::Unknown => Depth::Unknown,
                Depth::Inside => match ro::eager_stdlib_lambda(cx, n) {
                    Some(true) => Depth::Inside,
                    Some(false) => Depth::Zero,
                    None => Depth::Unknown,
                },
            },
            None => Depth::Unknown,
        },
        K::Class | K::ObjectDeclaration | K::EnumEntry => match d {
            Depth::Zero => Depth::Zero,
            _ => return,
        },
        K::Property => {
            if d == Depth::Inside && f.own_token(n, T::Var).is_some() {
                let backed = match ro::delegate_expr(f, n) {
                    None if f.tree.child(n, K::PropertyDelegate).is_none() => Some(false),
                    None => None,
                    Some(e) => ro::expr_type_in(cx, e, ro::STATE_TYPES),
                };
                if backed == Some(false) {
                    out.at(n, psi_start(f, n), MSG);
                }
            }
            d
        }
        _ => d,
    };
    for c in f.tree.children(n) {
        walk(cx, c, inner, vars, out);
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        if !f.utf8.map_or_else(|| crate::classpath::contains(f.src, b"var"), |s| s.contains("var")) {
            return;
        }
        // Only local `var` properties (inside a function/accessor/lambda body, never file or
        // class-body properties) can be met at composable depth > 0.
        let vars: Vec<u32> = (0..f.tree.len())
            .filter(|&n| {
                f.tree.k(n) == K::Property
                    && f.tree.parent_of(n).is_some_and(|p| !matches!(f.tree.k(p), K::File | K::ClassBody))
                    && f.own_token(n, T::Var).is_some()
            })
            .collect();
        if vars.is_empty() {
            return;
        }
        walk(cx, 0, Depth::Zero, &vars, out);
    }
}
