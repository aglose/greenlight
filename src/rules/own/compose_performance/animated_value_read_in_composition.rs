//! A value-form `alpha(…)`, `rotate(…)`, `scale(…)`, `graphicsLayer(…)` or `background(color)`
//! whose argument reads an animated value: the read happens in composition, so every animation
//! frame recomposes the scope around it where the lambda form (`graphicsLayer { }`,
//! `drawBehind { }`) would only redraw. Heuristic: what that costs depends on how often the
//! animation runs and how big the scope is.
//!
//! Reports where:
//! - every declaration the call can mean is androidx's `Modifier` function of that name (the
//!   value form of `graphicsLayer`, whose first parameter is `scaleX`; the `Color` overload of
//!   `background`), with no lambda argument, and the call runs in composition;
//! - an argument reads a local `val` of the same named function that is an animation: `val v by
//!   F(…)` (read as `v`) or `val v = F(…)` / `val v = remember { F(…) }` (read as `v.value`), where
//!   every declaration `F` can mean is `animate*AsState`, `Transition`/`InfiniteTransition`'s
//!   `animate*` (packages `androidx.compose.animation.core` and `androidx.compose.animation`) or
//!   `Animatable`. Delegated properties have no type in the type layer, so the delegate's call is
//!   resolved instead;
//! - no other read of that value can be in composition, except in the arguments of another call
//!   this rule reports: a read whose place is unknown counts as one (silent), a read in a lambda
//!   that is not composable (`graphicsLayer { }`, an event handler, an effect) does not.
//!
//! The fix is `suggested`: the call becomes its lambda form (`this.` on every property, since a
//! local of the same name would shadow it), and the import is added. It is left out (the finding
//! kept) where a comment lies in the call it replaces, for `background` with a shape, for
//! `scale(E)` with an `E` that is not a plain read (it would be evaluated twice), and where an argument holds anything but literals, operators, locals,
//! `.value` reads and calls known not to be `@Composable` (a name the lambda's receiver could take,
//! `this`, `MaterialTheme.colors`, a call the resolver cannot pin down).
//!
//! Deviations from the specification: an argument read whose place in composition is unknown is
//! taken as a composition read (silent), not ignored; `scale(E)` is fixed as `this.scaleX = E;
//! this.scaleY = E` only when `E` is a plain read, not with a local `val s` (which could shadow a
//! name in `E`); `graphicsLayer(…)` is fixed only when each argument names a classic
//! `GraphicsLayerScope` property.

use crate::rules::lint::composable;
use crate::sem::infer::Val;
use crate::sem::Local;
use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "AnimatedValueReadInComposition",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Read animated values in `graphicsLayer { }` / `drawBehind { }`, not in value-form modifiers.",
    rationale: "A state read in the composable body invalidates Composition, Layout and Draw on every animation frame. The lambda forms of the modifiers read it in the draw phase only, so the animation redraws instead of recomposing (skill `deferring-state-reads`; Android's Compose performance best practices, \"Defer reads as long as possible\").",
    how_to_fix: "Replace the value-form modifier with its lambda form at the same position in the chain: `graphicsLayer { this.alpha = v; this.clip = this.alpha != 1f }` for `alpha(v)`, `graphicsLayer { this.rotationZ = v }` for `rotate(v)`, `graphicsLayer { this.scaleX = v; this.scaleY = v }` for `scale(v)`, `graphicsLayer { this.<param> = … }` for each argument of `graphicsLayer(…)`, and `drawBehind { drawRect(v) }` for `background(v)` (`drawWithCache` with `drawOutline` when a shape is passed; `drawBehind` does not set the background semantics `background` sets). Write `this.` on every `GraphicsLayerScope` property so that a local of the same name does not shadow it. Fold several animated transforms of one node into one `graphicsLayer { }`. Do not change the animation itself.",
    before: "import androidx.compose.animation.core.animateFloatAsState\nimport androidx.compose.foundation.layout.Box\nimport androidx.compose.foundation.layout.size\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.getValue\nimport androidx.compose.ui.Modifier\nimport androidx.compose.ui.draw.alpha\nimport androidx.compose.ui.unit.dp\n\n@Composable\nfun Dot(visible: Boolean) {\n    val alpha by animateFloatAsState(if (visible) 1f else 0f, label = \"alpha\")\n    Box(Modifier.size(8.dp).alpha(alpha))\n}\n",
    after: "import androidx.compose.animation.core.animateFloatAsState\nimport androidx.compose.foundation.layout.Box\nimport androidx.compose.foundation.layout.size\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.getValue\nimport androidx.compose.ui.Modifier\nimport androidx.compose.ui.graphics.graphicsLayer\nimport androidx.compose.ui.unit.dp\n\n@Composable\nfun Dot(visible: Boolean) {\n    val alpha by animateFloatAsState(if (visible) 1f else 0f, label = \"alpha\")\n    Box(Modifier.size(8.dp).graphicsLayer { this.alpha = alpha; this.clip = this.alpha != 1f })\n}\n",
    autofix: Autofix::Suggested,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const ANIMATION_CORE: &str = "androidx.compose.animation.core";
const ANIMATION: &str = "androidx.compose.animation";
const MODIFIER: &str = "androidx.compose.ui.Modifier";
const STATE: &str = "androidx.compose.runtime.State";
const ANIMATABLE: &str = "androidx.compose.animation.core.Animatable";
const GRAPHICS_LAYER: &str = "androidx.compose.ui.graphics.graphicsLayer";
const DRAW_BEHIND: &str = "androidx.compose.ui.draw.drawBehind";

/// `animate*AsState` of `androidx.compose.animation.core`.
const AS_STATE: &[&str] = &[
    "animateDpAsState", "animateFloatAsState", "animateIntAsState", "animateIntOffsetAsState", "animateIntSizeAsState", "animateOffsetAsState", "animateRectAsState",
    "animateSizeAsState", "animateValueAsState",
];
/// `Transition`'s and `InfiniteTransition`'s `animate*` of `androidx.compose.animation.core`.
const OF_TRANSITION: &[&str] = &["animateDp", "animateFloat", "animateInt", "animateIntOffset", "animateIntSize", "animateOffset", "animateRect", "animateSize", "animateValue"];
const TRANSITIONS: &[&str] = &["androidx.compose.animation.core.Transition", "androidx.compose.animation.core.InfiniteTransition"];

/// The properties of `GraphicsLayerScope` a value-form `graphicsLayer(…)` argument is fixed into.
const LAYER_PROPS: &[&str] = &[
    "alpha", "ambientShadowColor", "cameraDistance", "clip", "compositingStrategy", "renderEffect", "rotationX", "rotationY", "rotationZ", "scaleX", "scaleY", "shadowElevation",
    "shape", "spotShadowColor", "transformOrigin", "translationX", "translationY",
];
/// Names a lambda with a `GraphicsLayerScope` or `DrawScope` receiver could bind to the receiver.
const RECEIVER_NAMES: &[&str] = &[
    "alpha", "ambientShadowColor", "blendMode", "cameraDistance", "center", "clip", "colorFilter", "compositingStrategy", "density", "drawContext", "fontScale",
    "layoutDirection", "renderEffect", "rotationX", "rotationY", "rotationZ", "roundToPx", "scaleX", "scaleY", "shadowElevation", "shape", "size", "spotShadowColor",
    "toDp", "toPx", "transformOrigin", "translationX", "translationY",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Alpha,
    Rotate,
    Scale,
    Layer,
    Background,
}

fn form(name: &[u8]) -> Option<Form> {
    Some(match name {
        b"alpha" => Form::Alpha,
        b"rotate" => Form::Rotate,
        b"scale" => Form::Scale,
        b"graphicsLayer" => Form::Layer,
        b"background" => Form::Background,
        _ => return None,
    })
}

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
        let Some(form) = callee_name(f, n).and_then(form) else { return };
        if !composable::may_be_in_composition(f, n) || !value_form(f, n) {
            return;
        }
        // The animated values the arguments read.
        let reads = animated_reads(cx, n);
        if reads.is_empty() || !is_target(cx, n, form) || ask::in_composition(cx, n) != Some(true) {
            return;
        }
        let Some(&(_, decl)) = reads.iter().find(|&&(_, decl)| only_reads_in_targets(cx, decl)) else { return };
        let name = String::from_utf8_lossy(f.name(decl).unwrap_or_default()).into_owned();
        let callee = String::from_utf8_lossy(callee_name(f, n).unwrap_or_default()).into_owned();
        let at = f.tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, &format!("Animated `{name}` is read in composition by `{callee}(…)`, so the scope recomposes every frame; read it in a lambda modifier instead"));
        if let Some(edits) = fix(cx, n, form) {
            for e in edits {
                out.fix(e);
            }
        }
    }
}

/// Whether a call passes no lambda (the value form of the modifier).
fn value_form(f: &KtFile, call: u32) -> bool {
    f.tree.child(call, K::LambdaArgument).is_none() && value_args(f, call).filter_map(|a| arg_expression(f, a)).all(|e| f.tree.k(deparenthesize(f, e)) != K::Lambda)
}

/// The argument expressions of a call, in source order.
fn arg_exprs(f: &KtFile, call: u32) -> Vec<u32> {
    value_args(f, call).filter_map(|a| arg_expression(f, a)).collect()
}

/// Whether every declaration the call can mean is androidx's value-form modifier of its name.
/// Overloads the arguments do not fit are left out, and so is `background`'s `Brush` overload
/// when its first argument is a plain read of an animated colour (whose type, a delegated
/// property's, the type layer does not know).
fn is_target(cx: &mut Typed, call: u32, form: Form) -> bool {
    let color_arg = form == Form::Background && first_arg_is_animated_color(cx, call);
    let fits = |cx: &mut Typed, c: &Callee| {
        ask::arguments_fit(cx, call, c) && !(color_arg && c.sig.params.first().is_some_and(|p| ty::fq_of(&p.ty) == Some("androidx.compose.ui.graphics.Brush")))
    };
    ask::callees_where(cx, call, fits, |_, c| {
        let on_modifier = ask::receiver_class(c) == Some(MODIFIER);
        let first = c.sig.params.first();
        Some(
            on_modifier
                && match form {
                    Form::Alpha => ask::is_fun_in(c, "alpha", &["androidx.compose.ui.draw"]),
                    Form::Rotate => ask::is_fun_in(c, "rotate", &["androidx.compose.ui.draw"]),
                    Form::Scale => ask::is_fun_in(c, "scale", &["androidx.compose.ui.draw"]),
                    Form::Layer => ask::is_fun_in(c, "graphicsLayer", &["androidx.compose.ui.graphics"]) && first.is_some_and(|p| &*p.name == "scaleX"),
                    Form::Background => {
                        ask::is_fun_in(c, "background", &["androidx.compose.foundation"])
                            && first.is_some_and(|p| ty::fq_of(&p.ty) == Some("androidx.compose.ui.graphics.Color"))
                    }
                },
        )
    }) == Some(true)
}

/// Whether a call's first argument (positional) is a name delegated to an animated colour
/// (`val c by animateColorAsState(…)`, a transition's `animateColor`): a `Color`.
fn first_arg_is_animated_color(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let Some(arg) = value_args(f, call).next() else { return false };
    if is_named_arg(f, arg) {
        return false;
    }
    let Some(e) = arg_expression(f, arg).map(|e| deparenthesize(f, e)) else { return false };
    if f.tree.k(e) != K::NameRef {
        return false;
    }
    let Some(decl) = local_val(cx, e) else { return false };
    let Some(delegate) = f.tree.child(decl, K::PropertyDelegate) else { return false };
    let Some(factory) = f.tree.first_child(delegate).and_then(|d| selector_call(f, d)) else { return false };
    ask::callees(cx, factory, |_, c| {
        Some(
            c.sig.kind == SigKind::Fun
                && !c.sig.member
                && &*c.sig.owner == ANIMATION
                && (&*c.sig.name == "animateColorAsState" || (&*c.sig.name == "animateColor" && ask::receiver_class(c).is_some_and(|r| TRANSITIONS.contains(&r)))),
        )
    }) == Some(true)
}

/// The reads of animated values in a call's arguments: (the read, the local it reads).
fn animated_reads(cx: &mut Typed, call: u32) -> Vec<(u32, u32)> {
    let f = cx.f;
    let mut found = Vec::new();
    for e in arg_exprs(f, call) {
        for r in std::iter::once(e).chain(f.tree.descendants(e)) {
            if let Some(decl) = animated_read(cx, r) {
                if !found.iter().any(|&(_, d)| d == decl) {
                    found.push((r, decl));
                }
            }
        }
    }
    found
}

/// The local a node reads an animated value of: a name `v` of `val v by F(…)`, or `v.value` (the
/// node is the `v`) of `val v = F(…)`.
fn animated_read(cx: &mut Typed, r: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(r) != K::NameRef {
        return None;
    }
    let p = tree.parent_of(r)?;
    let value_of = match tree.k(p) {
        K::Call | K::CallableRef | K::ValueArgumentName | K::UserType => return None,
        K::DotQualified | K::SafeQualified if tree.first_child(p) != Some(r) => return None,
        K::DotQualified | K::SafeQualified => tree.last_child(p).filter(|&s| tree.k(s) == K::NameRef && ident(f, s) == b"value").is_some(),
        _ => false,
    };
    let decl = local_val(cx, r)?;
    if let Some(delegate) = tree.child(decl, K::PropertyDelegate) {
        let call = selector_call(f, tree.first_child(delegate)?)?;
        return is_animation(cx, call, false).then_some(decl);
    }
    if !value_of {
        return None;
    }
    let init = unremember(cx, initializer(f, decl)?)?;
    let call = selector_call(f, init)?;
    if !is_animation(cx, call, true) {
        return None;
    }
    // `v.value` is `State.value` or `Animatable.value`.
    let holder = ask::expr_is_subtype(cx, r, STATE) == Some(true) || ask::expr_is_subtype(cx, r, ANIMATABLE) == Some(true);
    holder.then_some(decl)
}

/// The local `val` a name resolves to, declared in the same named function as the name.
fn local_val(cx: &mut Typed, r: u32) -> Option<u32> {
    let f = cx.f;
    let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(r, f.text(r)) else { return None };
    if f.tree.k(decl) != K::Property || !is_local(f, decl) || f.own_token(decl, T::Val).is_none() {
        return None;
    }
    let fun = |n: u32| {
        let mut cur = f.tree.parent_of(n);
        while let Some(p) = cur {
            if f.tree.k(p) == K::Fun && f.name(p).is_some() {
                return Some(p);
            }
            cur = f.tree.parent_of(p);
        }
        None
    };
    let owner = fun(decl)?;
    (fun(r) == Some(owner)).then_some(decl)
}

/// The call an expression ends with: `F(…)` or `recv.F(…)`.
fn selector_call(f: &KtFile, e: u32) -> Option<u32> {
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::Call => Some(e),
        K::DotQualified => f.tree.last_child(e).filter(|&c| f.tree.k(c) == K::Call),
        _ => None,
    }
}

/// `remember { X }` (or `remember(keys) { X }`) of `androidx.compose.runtime` gives `X`; any other
/// expression is itself.
fn unremember(cx: &mut Typed, e: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    if tree.k(e) != K::Call || callee_name(f, e) != Some(b"remember") {
        return Some(e);
    }
    let lambda = tree.child(e, K::LambdaArgument).and_then(|a| tree.first_child(a)).map(|l| deparenthesize(f, l)).filter(|&l| tree.k(l) == K::Lambda)?;
    let block = tree.child(tree.child(lambda, K::FunctionLiteral)?, K::Block)?;
    let mut statements = tree.children(block);
    let only = statements.next()?;
    if statements.next().is_some() || ask::calls_fun_in(cx, e, "remember", &["androidx.compose.runtime"]) != Some(true) {
        return None;
    }
    Some(only)
}

/// Whether every declaration a call can mean makes an animation: `animate*AsState`, a
/// transition's `animate*`, or (with `animatable`) `Animatable(…)`.
fn is_animation(cx: &mut Typed, call: u32, animatable: bool) -> bool {
    ask::callees(cx, call, |_, c| {
        let name = &*c.sig.name;
        if c.sig.kind == SigKind::Ctor {
            return Some(animatable && &*c.sig.owner == ANIMATABLE);
        }
        if c.sig.kind != SigKind::Fun || c.sig.member {
            return Some(false);
        }
        let yes = match &*c.sig.owner {
            ANIMATION_CORE => {
                AS_STATE.contains(&name)
                    || (OF_TRANSITION.contains(&name) && ask::receiver_class(c).is_some_and(|r| TRANSITIONS.contains(&r)))
                    || (animatable && name == "Animatable")
            }
            ANIMATION => name == "animateColorAsState" || (name == "animateColor" && ask::receiver_class(c).is_some_and(|r| TRANSITIONS.contains(&r))),
            _ => false,
        };
        Some(yes)
    }) == Some(true)
}

/// Whether every read of the animated local `decl` that may be in composition is in the
/// arguments of a call this rule reports.
fn only_reads_in_targets(cx: &mut Typed, decl: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(scope) = tree.parent_of(decl) else { return false };
    let Some(name) = f.name(decl) else { return false };
    for r in tree.descendants(scope) {
        if tree.k(r) != K::NameRef || ident(f, r) != name || r >= decl && r < tree.end[decl as usize] {
            continue;
        }
        if animated_read(cx, r) != Some(decl) {
            // Another use of the name: the `State` or `Animatable` itself (`x.animateTo(…)`,
            // passed on), or something else of that name.
            continue;
        }
        if ask::in_composition(cx, r) == Some(false) {
            continue;
        }
        let Some(target) = target_around(cx, r) else { return false };
        let Some(form) = callee_name(f, target).and_then(form) else { return false };
        if !value_form(f, target) || !is_target(cx, target, form) || ask::in_composition(cx, target) != Some(true) {
            return false;
        }
    }
    true
}

/// The nearest call whose value arguments hold `n`, with no lambda in between.
fn target_around(cx: &Typed, n: u32) -> Option<u32> {
    let tree = cx.f.tree;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Lambda | K::Fun | K::Property | K::Block => return None,
            K::ValueArgumentList => return tree.parent_of(p).filter(|&c| tree.k(c) == K::Call),
            _ => {}
        }
        cur = p;
    }
    None
}

/// The edits of the suggested fix: the call becomes its lambda form, and the import is added.
fn fix(cx: &mut Typed, call: u32, form: Form) -> Option<Vec<Edit>> {
    let f = cx.f;
    // Each argument with the parameter it is for, in source order.
    let color_arg = form == Form::Background && first_arg_is_animated_color(cx, call);
    let fits = |cx: &mut Typed, c: &Callee| {
        ask::arguments_fit(cx, call, c) && !(color_arg && c.sig.params.first().is_some_and(|p| ty::fq_of(&p.ty) == Some("androidx.compose.ui.graphics.Brush")))
    };
    let mut args = ask::callees_where(cx, call, fits, |cx, c| {
        let mapped = cx.arguments(call, c)?;
        Some(mapped.into_iter().map(|(e, i)| (e, c.sig.params.get(i).map(|p| p.name.to_string()).unwrap_or_default())).collect::<Vec<_>>())
    })?;
    args.sort_by_key(|&(e, _)| e);
    for &(e, _) in &args {
        if !movable(cx, e) {
            return None;
        }
    }
    let text = |e: u32| String::from_utf8_lossy(f.text(e)).into_owned();
    let (body, import) = match form {
        Form::Alpha => {
            let [(e, _)] = args.as_slice() else { return None };
            (format!("graphicsLayer {{ this.alpha = {}; this.clip = this.alpha != 1f }}", text(*e)), GRAPHICS_LAYER)
        }
        Form::Rotate => {
            let [(e, _)] = args.as_slice() else { return None };
            (format!("graphicsLayer {{ this.rotationZ = {} }}", text(*e)), GRAPHICS_LAYER)
        }
        Form::Scale => match args.as_slice() {
            [(e, p)] if p == "scale" => {
                // Written twice: only a plain read (`v`, `v.value`) keeps its meaning.
                if !plain_read(f, *e) {
                    return None;
                }
                (format!("graphicsLayer {{ this.scaleX = {0}; this.scaleY = {0} }}", text(*e)), GRAPHICS_LAYER)
            }
            several if several.iter().all(|(_, p)| p == "scaleX" || p == "scaleY") => {
                let sets: Vec<String> = several.iter().map(|(e, p)| format!("this.{p} = {}", text(*e))).collect();
                (format!("graphicsLayer {{ {} }}", sets.join("; ")), GRAPHICS_LAYER)
            }
            _ => return None,
        },
        Form::Layer => {
            if args.is_empty() || !args.iter().all(|(_, p)| LAYER_PROPS.contains(&p.as_str())) {
                return None;
            }
            let sets: Vec<String> = args.iter().map(|(e, p)| format!("this.{p} = {}", text(*e))).collect();
            (format!("graphicsLayer {{ {} }}", sets.join("; ")), GRAPHICS_LAYER)
        }
        Form::Background => {
            let [(e, p)] = args.as_slice() else { return None };
            if p != "color" {
                return None;
            }
            (format!("drawBehind {{ drawRect({}) }}", text(*e)), DRAW_BEHIND)
        }
    };
    // The whole call is replaced: a comment anywhere in it would be lost.
    if has_comment(f, call) {
        return None;
    }
    let (start, end) = f.span(call);
    let mut edits = vec![Edit { start, end, text: body }];
    edits.extend(edit::add_import(f, import)?);
    Some(edits)
}

/// Whether an expression is `v` or `v.value` for a name `v`.
fn plain_read(f: &KtFile, e: u32) -> bool {
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::NameRef => true,
        K::DotQualified => qualified_parts(f, e).is_some_and(|(r, s)| f.tree.k(r) == K::NameRef && f.tree.k(s) == K::NameRef && ident(f, s) == b"value"),
        _ => false,
    }
}

/// Whether an argument expression keeps its meaning inside a non-composable lambda with a
/// `GraphicsLayerScope` or `DrawScope` receiver: literals, operators, locals (which win over the
/// receiver's members), `.value`, and calls known not to be `@Composable` whose names the
/// receiver does not have.
fn movable(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(e) {
        K::IntConst | K::FloatConst | K::BoolConst | K::Null | K::CharConst | K::StringTemplate if tree.descendants(e).all(|d| !matches!(tree.k(d), K::ShortTemplateEntry | K::LongTemplateEntry)) => true,
        K::Parenthesized | K::Prefix | K::Postfix | K::Binary | K::If | K::Then | K::Else | K::Condition | K::OperationRef => {
            tree.children(e).all(|c| movable(cx, c))
        }
        K::NameRef => matches!(cx.sem.resolve_value(e, f.text(e)), Val::Local(_)),
        K::DotQualified | K::SafeQualified => {
            let Some((recv, sel)) = qualified_parts(f, e) else { return false };
            if !movable(cx, recv) {
                return false;
            }
            match tree.k(sel) {
                K::NameRef => ident(f, sel) == b"value",
                K::Call => movable_call(cx, sel),
                _ => false,
            }
        }
        K::Call => movable_call(cx, e),
        _ => false,
    }
}

/// A call that is not `@Composable`, with movable arguments and a name no receiver of the lambda
/// has.
fn movable_call(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let Some(name) = callee_name(f, call) else { return false };
    if RECEIVER_NAMES.iter().any(|r| r.as_bytes() == name) || f.tree.child(call, K::LambdaArgument).is_some() {
        return false;
    }
    if ask::callees(cx, call, composable::callee_is_composable) != Some(false) {
        return false;
    }
    arg_exprs(f, call).into_iter().all(|a| movable(cx, a))
}

/// Whether a comment lies between the first and the last token of a node.
fn has_comment(f: &KtFile, n: u32) -> bool {
    let toks = f.toks();
    let (s, e) = (f.tree.tok_start[n as usize] as usize, f.tree.tok_end[n as usize] as usize);
    if e > toks.len() || e <= s + 1 {
        return false;
    }
    toks[s..e].windows(2).any(|w| !f.src[w[0].end as usize..w[1].start as usize].iter().all(|b| b.is_ascii_whitespace()))
}
