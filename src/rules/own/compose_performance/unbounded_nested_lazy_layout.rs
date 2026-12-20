//! A lazy layout (`LazyColumn`, `LazyVerticalGrid`, `LazyVerticalStaggeredGrid`) nested inside
//! a vertically scrollable parent (`Modifier.verticalScroll(…)` or an outer vertical lazy layout)
//! without an explicit height bound on its `modifier` — or symmetrically a horizontal lazy layout
//! inside a horizontally scrollable parent without an explicit width bound.
//!
//! Compose throws `IllegalStateException` at measure time when a scrollable layout receives
//! infinite constraints along its scroll axis. Reports only when the child's modifier is either
//! omitted or a visible `Modifier` chain without a bounding modifier on that axis (an unknown
//! modifier variable or helper stays silent).

use crate::rules::lint::composable;
use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "UnboundedNestedLazyLayout",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Nesting a lazy layout inside a same-axis scrollable container without a size bound crashes at measure time.",
    rationale: "A vertically scrollable container measures its children with infinite maximum height constraints (and a horizontal one with infinite maximum width). A nested lazy layout scrolling along the same axis throws `IllegalStateException` during measurement unless bounded or flattened into one lazy layout.",
    how_to_fix: "Flatten the outer and inner lists into a single `LazyColumn`/`LazyRow` (using multiple `item`/`items` blocks), or give the nested lazy layout an explicit bound on the scroll axis such as `Modifier.height(…)` / `Modifier.heightIn(max = …)` (or `width` / `widthIn` horizontally).",
    before: "import androidx.compose.foundation.layout.Column\nimport androidx.compose.foundation.lazy.LazyColumn\nimport androidx.compose.foundation.rememberScrollState\nimport androidx.compose.foundation.verticalScroll\nimport androidx.compose.runtime.Composable\nimport androidx.compose.ui.Modifier\n\n@Composable\nfun Screen() {\n    Column(Modifier.verticalScroll(rememberScrollState())) {\n        LazyColumn {}\n    }\n}\n",
    after: "import androidx.compose.foundation.layout.Column\nimport androidx.compose.foundation.layout.height\nimport androidx.compose.foundation.lazy.LazyColumn\nimport androidx.compose.foundation.rememberScrollState\nimport androidx.compose.foundation.verticalScroll\nimport androidx.compose.runtime.Composable\nimport androidx.compose.ui.Modifier\nimport androidx.compose.ui.unit.dp\n\n@Composable\nfun Screen() {\n    Column(Modifier.verticalScroll(rememberScrollState())) {\n        LazyColumn(Modifier.height(300.dp)) {}\n    }\n}\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Vertical,
    Horizontal,
}

const VERT_LAZY: &[&[u8]] = &[b"LazyColumn", b"LazyVerticalGrid", b"LazyVerticalStaggeredGrid"];
const HORIZ_LAZY: &[&[u8]] = &[b"LazyRow", b"LazyHorizontalGrid", b"LazyHorizontalStaggeredGrid"];
const LAZY_PKGS: &[&str] = &[
    "androidx.compose.foundation.lazy",
    "androidx.compose.foundation.lazy.grid",
    "androidx.compose.foundation.lazy.staggeredgrid",
];

const VERT_BOUNDS: &[&[u8]] = &[b"height", b"heightIn", b"requiredHeight", b"requiredHeightIn", b"size", b"sizeIn", b"requiredSize", b"requiredSizeIn", b"aspectRatio", b"layout"];
const HORIZ_BOUNDS: &[&[u8]] = &[b"width", b"widthIn", b"requiredWidth", b"requiredWidthIn", b"size", b"sizeIn", b"requiredSize", b"requiredSizeIn", b"aspectRatio", b"layout"];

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
        let Some(cn) = callee_name(f, n) else { return };
        let axis = if VERT_LAZY.contains(&cn) {
            Axis::Vertical
        } else if HORIZ_LAZY.contains(&cn) {
            Axis::Horizontal
        } else {
            return;
        };
        if !composable::may_be_in_composition(f, n) {
            return;
        }
        let cn_str = std::str::from_utf8(cn).unwrap_or("");
        if ask::calls_fun_in(cx, n, cn_str, LAZY_PKGS) != Some(true) {
            return;
        }
        // Check if this lazy layout's modifier is absent or a literal Modifier chain lacking an axis bound.
        let mod_arg = ask::argument_for(cx, n, "modifier").flatten();
        if let Some(m) = mod_arg {
            if !modifier_is_visibly_unbounded(f, m, axis) {
                return;
            }
        }
        // Walk up enclosing composable call lambdas to see if an ancestor scrolls on the same axis
        // without an intervening bounded container on that axis.
        if !has_unbounded_same_axis_scrollable_ancestor(cx, n, axis) {
            return;
        }
        let at = f.tree.first_child(n).unwrap_or(n);
        let dir = if axis == Axis::Vertical { "vertically" } else { "horizontally" };
        let dim = if axis == Axis::Vertical { "height" } else { "width" };
        out.report(
            &META,
            n,
            f.span(at).0,
            format!("`{cn_str}` inside a {dir} scrollable container has no `{dim}` bound and will throw `IllegalStateException` at measure time"),
        );
    }
}

/// True only when `expr` is a direct `Modifier` chain (starting at `Modifier` companion) that
/// contains none of the bounding modifiers for `axis`. If the chain starts from a parameter or
/// variable (`modifier.fillMaxWidth()`) or calls an unknown extension that could set a bound,
/// returns `false` (conservative/silent).
fn modifier_is_visibly_unbounded(f: &KtFile, expr: u32, axis: Axis) -> bool {
    let bounds = if axis == Axis::Vertical { VERT_BOUNDS } else { HORIZ_BOUNDS };
    let mut cur = pure::unparen(f, expr);
    loop {
        match f.tree.k(cur) {
            K::NameRef => return ident(f, cur) == b"Modifier",
            K::DotQualified => {
                let Some(recv) = f.tree.first_child(cur) else { return false };
                let Some(sel) = f.tree.last_child(cur) else { return false };
                if f.tree.k(sel) != K::Call {
                    return false;
                }
                let Some(cn) = callee_name(f, sel) else { return false };
                if bounds.contains(&cn) {
                    return false;
                }
                // Only continue if this is a standard non-sizing modifier or wait: any custom
                // modifier helper could add a height bound! Keep only known non-bounding ones
                // (or `then` with unbounded arg).
                if !is_known_non_bounding_modifier(cn, axis) {
                    return false;
                }
                cur = pure::unparen(f, recv);
            }
            _ => return false,
        }
    }
}

fn is_known_non_bounding_modifier(name: &[u8], axis: Axis) -> bool {
    let other_axis = match axis {
        Axis::Vertical => matches!(name, b"fillMaxWidth" | b"width" | b"widthIn" | b"requiredWidth" | b"requiredWidthIn" | b"wrapContentWidth"),
        Axis::Horizontal => matches!(name, b"fillMaxHeight" | b"height" | b"heightIn" | b"requiredHeight" | b"requiredHeightIn" | b"wrapContentHeight"),
    };
    other_axis
        || matches!(
            name,
            b"padding"
                | b"background"
                | b"clip"
                | b"border"
                | b"alpha"
                | b"testTag"
                | b"semantics"
                | b"clearAndSetSemantics"
                | b"clickable"
                | b"fillMaxSize"
                | b"wrapContentSize"
                | b"animateContentSize"
                | b"graphicsLayer"
                | b"drawBehind"
                | b"shadow"
                | b"zIndex"
                | b"imePadding"
                | b"navigationBarsPadding"
                | b"statusBarsPadding"
                | b"systemBarsPadding"
                | b"safeDrawingPadding"
                | b"windowInsetsPadding"
        )
}

fn has_unbounded_same_axis_scrollable_ancestor(cx: &mut Typed, start: u32, axis: Axis) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let scroll_mod = if axis == Axis::Vertical { b"verticalScroll".as_slice() } else { b"horizontalScroll".as_slice() };
    let scroll_name = if axis == Axis::Vertical { "verticalScroll" } else { "horizontalScroll" };
    let same_lazy = if axis == Axis::Vertical { VERT_LAZY } else { HORIZ_LAZY };
    let bounds = if axis == Axis::Vertical { VERT_BOUNDS } else { HORIZ_BOUNDS };

    let mut cur = start;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            // Stop at function or class boundary.
            K::Fun if f.name(p).is_some() => return false,
            K::Class | K::ObjectDeclaration | K::ObjectLiteral => return false,
            K::Lambda => {
                // Find the call that owns this lambda.
                let call = match tree.parent_of(p) {
                    Some(la) if tree.k(la) == K::LambdaArgument => tree.parent_of(la).filter(|&c| tree.k(c) == K::Call),
                    Some(va) if tree.k(va) == K::ValueArgument => tree.parent_of(va).and_then(|l| tree.parent_of(l)).filter(|&c| tree.k(c) == K::Call),
                    _ => None,
                };
                if let Some(call) = call {
                    // Check if `call` is itself a same-axis lazy layout (when `start` is inside its item/items lambda).
                    if let Some(cn) = callee_name(f, call) {
                        if same_lazy.contains(&cn) {
                            let cn_str = std::str::from_utf8(cn).unwrap_or("");
                            if ask::calls_fun_in(cx, call, cn_str, LAZY_PKGS) == Some(true) {
                                return true;
                            }
                        }
                        // Check if `call` has a `modifier` argument:
                        // - If the modifier contains `verticalScroll`/`horizontalScroll` WITHOUT
                        //   a same-axis bound in the same chain, we found our unbounded scrollable parent!
                        // - If the modifier is NOT visibly unbounded (e.g. an opaque variable `val m = Modifier.height(200.dp)`
                        //   or contains a height/width bound), stop and return `false` because this
                        //   intermediate container may bound the child's constraints!
                        if let Some(Some(mod_expr)) = ask::argument_for(cx, call, "modifier") {
                            let has_scroll = modifier_contains_scroll(cx, mod_expr, scroll_mod, scroll_name);
                            let has_bound = modifier_contains_any_call(f, mod_expr, bounds);
                            if has_scroll && !has_bound {
                                return true;
                            }
                            if has_bound || !modifier_is_visibly_unbounded(f, mod_expr, axis) {
                                return false;
                            }
                        }
                    }
                    cur = call;
                    continue;
                }
            }
            _ => {}
        }
        cur = p;
    }
    false
}

fn modifier_contains_scroll(cx: &mut Typed, expr: u32, scroll_bytes: &[u8], scroll_str: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    for x in expr..tree.end[expr as usize] {
        if tree.k(x) == K::Call && callee_name(f, x) == Some(scroll_bytes) {
            if ask::calls_fun_in(cx, x, scroll_str, &["androidx.compose.foundation"]) == Some(true) {
                return true;
            }
        }
    }
    false
}

fn modifier_contains_any_call(f: &KtFile, expr: u32, names: &[&[u8]]) -> bool {
    let tree = f.tree;
    (expr..tree.end[expr as usize]).any(|x| tree.k(x) == K::Call && callee_name(f, x).is_some_and(|cn| names.contains(&cn)))
}
