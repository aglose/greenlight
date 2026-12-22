//! Androidx constraintlayout-compose lint: the checks that ship inside constraintlayout-compose's
//! AAR (1.1.2, `ConstraintLayoutComposeIssueRegistry`).
//!
//! Source: androidx `constraintlayout/constraintlayout-compose-lint`
//! (`ConstraintLayoutDslDetector`).
//! Issues:
//! - IncorrectReferencesDeclaration: `createRefsFor` of `ConstraintSetScope` or `MotionSceneScope`
//!   anywhere in a destructuring declaration that has another number of variables than the call
//!   has arguments, all of them strings; at the callee's name.
//! - IncorrectMatchParentUsage: `width` or `height` of `ConstrainScope` on the left of a binary
//!   expression (`=`, but also `==`), `Dimension.matchParent` on its right, where a statement of
//!   the block around it constrains that axis to something else than the parent; at the right side.
//! - IncorrectChainMarginsUsage: a reference passed to `createHorizontalChain` or
//!   `createVerticalChain`, where a `constrain(reference) { … }` beside it links the reference to
//!   its neighbour in the chain with a margin, and no `withChainParams` is called on it; at the
//!   reference.
//!
//! The detector compares source text: `start.linkTo(parent .start)` is not to the parent's start,
//! nor is `this.start.linkTo(…)` a constraint. It looks at the statements of the nearest block:
//! the block of a `when` branch is none to UAST, and the last statement of a lambda is an implicit
//! `return`, whatever the lambda's type, so a constraint written last is not seen.
//!
//! Where an argument's type is not known, nothing is reported; nor where a `this` may have another
//! type by a smart cast, by which the call may be of another function.

use super::androidx_navigation_compose::takes;
use super::intent_null_action::{self, is_annotated, is_hidden};
use super::types::Typed;
use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::flag;
use crate::sem::ty;
use crate::sem::{Sig, SigKind};

pub const IMPLEMENTED: bool = true;

pub static INCORRECT_REFERENCES_DECLARATION: RuleMeta = RuleMeta {
    id: "IncorrectReferencesDeclaration",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static INCORRECT_MATCH_PARENT_USAGE: RuleMeta = RuleMeta {
    id: "IncorrectMatchParentUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static INCORRECT_CHAIN_MARGINS_USAGE: RuleMeta = RuleMeta {
    id: "IncorrectChainMarginsUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INCORRECT_REFERENCES_DECLARATION, &INCORRECT_MATCH_PARENT_USAGE, &INCORRECT_CHAIN_MARGINS_USAGE];

pub static UNPORTED: &[(&str, &str)] = &[];

const CONSTRAINT_SET_SCOPE: &str = "androidx.constraintlayout.compose.ConstraintSetScope";
const MOTION_SCENE_SCOPE: &str = "androidx.constraintlayout.compose.MotionSceneScope";
const CONSTRAIN_SCOPE: &str = "androidx.constraintlayout.compose.ConstrainScope";
const CONSTRAINED_LAYOUT_REFERENCE: &str = "androidx.constraintlayout.compose.ConstrainedLayoutReference";
const LAYOUT_REFERENCE: &str = "androidx.constraintlayout.compose.LayoutReference";

/// The anchors of an axis, each with the one it is linked to in the next or previous of a chain.
const HORIZONTAL: &[(&str, &str)] = &[("start", "end"), ("end", "start"), ("absoluteLeft", "absoluteRight"), ("absoluteRight", "absoluteLeft")];
const VERTICAL: &[(&str, &str)] = &[("top", "bottom"), ("bottom", "top")];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::Binary]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        if cx.f.tree.k(n) == K::Binary {
            match_parent(cx, n, out);
            return;
        }
        match callee_name(cx.f, n) {
            Some(b"createRefsFor") => references(cx, n, out),
            Some(b"createHorizontalChain") => chain(cx, n, "createHorizontalChain", HORIZONTAL, out),
            Some(b"createVerticalChain") => chain(cx, n, "createVerticalChain", VERTICAL, out),
            _ => {}
        }
    }
}

// --- the tree as UAST has it ------------------------------------------------------------------

/// UAST has no element for an annotation on an expression: `@Suppress("x") e` is `e`.
fn unannotated(f: &KtFile, mut n: u32) -> u32 {
    while f.tree.k(n) == K::Annotated {
        let Some(e) = f.tree.last_child(n) else { break };
        n = e;
    }
    n
}

/// Whether lint visits an expression: not what `intent_null_action::is_visited` leaves out, nor
/// the callee of a call where that is more than a name (`f(…)(…)`), nor an accessor that light
/// classes hide: one that is itself deprecated as `HIDDEN`, or since a later Kotlin than this one
/// (here: since any).
fn is_visited(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Call if tree.first_child(p) == Some(cur) => return false,
            K::PropertyAccessor if is_hidden(f, p) || is_annotated(f, p, b"SinceKotlin") => return false,
            K::Property if tree.k(cur) == K::PropertyAccessor && is_annotated(f, p, b"SinceKotlin") => return false,
            _ => cur = p,
        }
    }
    intent_null_action::is_visited(f, n)
}

/// `UBlockExpression.getExpressions()`, but for the declarations and `return`s, which are of no
/// interest here: the last statement of a lambda is one, an implicit `return`.
fn block_expressions(f: &KtFile, block: u32) -> Vec<u32> {
    let mut out: Vec<u32> = statements(f, block).map(|s| unannotated(f, s)).collect();
    if f.tree.parent_of(block).is_some_and(|p| f.tree.k(p) == K::FunctionLiteral) {
        out.pop();
    }
    out
}

/// The expressions of the nearest `UBlockExpression` around an expression, which may be outside
/// of the class it is in (the initializer of an anonymous object's property). None of interest
/// where that is the body of a `fun f() = …`. `None`: no block, or a secondary constructor's
/// call of another.
fn containing_block(f: &KtFile, n: u32) -> Option<(u32, Vec<u32>)> {
    let tree = f.tree;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Block if tree.parent_of(p).is_some_and(|e| tree.k(e) == K::WhenEntry) => {}
            K::Block => return Some((p, block_expressions(f, p))),
            K::Fun if tree.k(cur) != K::ValueParameterList => return None,
            K::PropertyAccessor | K::SecondaryConstructor => return None,
            _ => {}
        }
        cur = p;
    }
    None
}

/// The arguments of a call, its lambdas after the parentheses included.
fn arguments<'a>(f: &'a KtFile, call: u32) -> impl Iterator<Item = u32> + 'a {
    let lambdas = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).filter_map(|l| f.tree.first_child(l));
    value_args(f, call).filter_map(|a| arg_expression(f, a)).chain(lambdas).map(|e| unannotated(f, e))
}

/// The receiver and the call of `receiver.f(…)` or `receiver?.f(…)`.
fn qualified_call(f: &KtFile, n: u32) -> Option<(u32, u32)> {
    if !matches!(f.tree.k(n), K::DotQualified | K::SafeQualified) {
        return None;
    }
    qualified_parts(f, n).filter(|&(_, selector)| f.tree.k(selector) == K::Call)
}

fn unquote(name: &[u8]) -> &[u8] {
    match name {
        [b'`', inner @ .., b'`'] => inner,
        _ => name,
    }
}

// --- what the names mean ----------------------------------------------------------------------

/// Whether `UCallExpression.getMethodName()` is `name`, for a call written with it. It has none
/// where none of the overloads takes the arguments, which looks here like not to know which does.
fn is_call_of(cx: &mut Typed, call: u32, name: &str) -> bool {
    callee_name(cx.f, call) == Some(name.as_bytes()) && cx.callees_rc(call).is_ok_and(|c| c.len() == 1 && is_function(&c[0].sig, name) && takes(cx, call, &c[0]) != Some(false))
}

/// Whether a call may resolve: one of its overloads may take the arguments.
fn may_resolve(cx: &mut Typed, call: u32) -> bool {
    cx.callees_rc(call).is_ok_and(|callees| callees.iter().any(|c| takes(cx, call, c) != Some(false)))
}

/// Whether a callee is a function of this name; a parameter or variable that is a function is
/// none: its method is `invoke`.
fn is_function(sig: &Sig, name: &str) -> bool {
    sig.kind == SigKind::Fun && sig.flags & flag::FN_INVOKE == 0 && &*sig.name == name
}

/// Whether a `this` around `at` may have another type than its declared one: the code around asks
/// for the type of a `this` or of a variable that is one (`val self = this`), casts it, compares
/// it, or calls a function with a contract that may say its type.
fn this_may_be_cast(cx: &mut Typed, at: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let (mut root, mut cur) = (at, at);
    while let Some(p) = tree.parent_of(cur).filter(|&p| tree.k(p) != K::File) {
        root = p;
        cur = p;
    }
    let mut aliases: Vec<&[u8]> = Vec::new();
    for n in tree.descendants(root) {
        let is_this = |n: u32| {
            let n = deparenthesize(f, n);
            tree.k(n) == K::This || tree.k(n) == K::NameRef && aliases.contains(&unquote(f.text(n)))
        };
        let cast = match tree.k(n) {
            K::Property => {
                if initializer(f, n).is_some_and(is_this) {
                    aliases.extend(f.name(n).map(unquote));
                }
                false
            }
            K::IsExpr | K::BinaryWithType => tree.first_child(n).is_some_and(is_this),
            // `when (this) {`, `when (val self = this) {`.
            K::When => tree.first_child(n).is_some_and(|s| is_this(s) || tree.k(s) == K::Property && initializer(f, s).is_some_and(is_this)),
            K::Binary => matches!(f.op_kind(n), T::EqEq | T::EqEqEq) && tree.children(n).any(is_this),
            K::Call => cx.sem.call_cands_rc(n).is_ok_and(|c| c.iter().any(|c| c.sig.flags & flag::CONTRACT != 0 && !c.sig.owner.starts_with("kotlin"))),
            _ => false,
        };
        if cast {
            return true;
        }
    }
    false
}

/// Whether the receivers of the lambdas around `at` are of the classes they are taken for, from
/// the innermost to the first of class `owner`. In `with(any) { … }` the receiver is what `any` is
/// smart cast to, and its members come before those of a receiver further out.
fn receivers_are_certain(cx: &mut Typed, at: u32, owner: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = at;
    while let Some(lambda) = strict_parent(f, cur, K::Lambda) {
        cur = lambda;
        let sig = cx.sem.lambda_sig(lambda);
        let Some(receiver) = &sig.recv else { continue };
        let mut given = lambda;
        while let Some(p) = tree.parent_of(given).filter(|&p| matches!(tree.k(p), K::Parenthesized | K::Labeled | K::Annotated | K::LambdaArgument | K::ValueArgument | K::ValueArgumentList)) {
            given = p;
        }
        let call = tree.parent_of(given).filter(|&c| tree.k(c) == K::Call);
        if call.is_some_and(|c| !may_resolve(cx, c)) {
            return false;
        }
        // A function without type parameters states the receiver itself.
        if let Some(call) = call.filter(|&c| !cx.callees_rc(c).is_ok_and(|c| c.iter().all(|c| c.sig.tparams.is_empty()))) {
            let values: Vec<u32> = cx.sem.call_receiver(call).into_iter().chain(arguments(f, call)).filter(|&e| !matches!(tree.k(deparenthesize(f, e)), K::Lambda | K::Fun | K::CallableRef)).collect();
            if !values.into_iter().all(|e| is_type_certain(cx, e)) {
                return false;
            }
        }
        if ty::is_class(receiver, owner) {
            break;
        }
    }
    true
}

/// Whether an expression has the class where it stands that it is declared with.
fn is_type_certain(cx: &mut Typed, e: u32) -> bool {
    let (declared, here) = (cx.sem.type_of(e), cx.sem.flow_type(e).ty);
    ty::fq_of(&declared).is_some_and(|c| ty::fq_of(&here) == Some(c))
}

/// Whether an argument is a `String` by its type where it stands (`s!!` of what is known to be
/// `null` is a `Nothing`). `false`: not known, too.
fn is_string(cx: &mut Typed, e: u32) -> bool {
    match ty::fq_of(&cx.sem.flow_type(e).ty) {
        Some(class) => class == "kotlin.String",
        None => ty::is_class(&cx.sem.type_of(e), "kotlin.String"),
    }
}

/// `isOfLayoutReferenceType()`, with the class. `None`: not known.
fn layout_reference(cx: &mut Typed, e: u32) -> Option<Option<&'static str>> {
    let f = cx.f;
    if matches!(f.tree.k(e), K::Lambda | K::Fun | K::CallableRef) {
        return Some(None);
    }
    let t = match cx.sem.flow_type(e).ty {
        ty::Ty::Unknown => cx.sem.type_of(e),
        t => t,
    };
    match ty::fq_of(&t)? {
        CONSTRAINED_LAYOUT_REFERENCE => Some(Some(CONSTRAINED_LAYOUT_REFERENCE)),
        // Its other subclasses are none to the detector.
        LAYOUT_REFERENCE => (!asks_for_types(f, e)).then_some(Some(LAYOUT_REFERENCE)),
        "kotlin.Any" | "kotlin.Nothing" => None,
        _ => Some(None),
    }
}

/// Whether the function around asks for the type of anything, or casts to one.
fn asks_for_types(f: &KtFile, at: u32) -> bool {
    let tree = f.tree;
    let mut cur = at;
    let mut root = at;
    while let Some(p) = tree.parent_of(cur) {
        if tree.k(p) == K::Fun {
            root = p;
        }
        cur = p;
    }
    let root = if root == at { cur } else { root };
    tree.descendants(root).any(|n| matches!(tree.k(n), K::IsExpr | K::BinaryWithType | K::WhenConditionIsPattern))
}

// --- IncorrectReferencesDeclaration -----------------------------------------------------------

fn references(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(declaration) = strict_parent(f, call, K::DestructuringDeclaration) else { return };
    let variables = tree.children(declaration).filter(|&c| tree.k(c) == K::DestructuringEntry).count();
    let given: Vec<u32> = arguments(f, call).collect();
    if given.len() == variables || !out.is_enabled(&INCORRECT_REFERENCES_DECLARATION) || !is_visited(f, call) {
        return;
    }
    // `*ids` is the array.
    if value_args(f, call).any(|a| f.own_token(a, T::Mul).is_some()) || !given.iter().all(|&e| is_string(cx, e)) {
        return;
    }
    let library = cx.for_all_callees(call, |_, c| [CONSTRAINT_SET_SCOPE, MOTION_SCENE_SCOPE].into_iter().find(|o| c.sig.member && c.sig.kind == SigKind::Fun && *c.sig.owner == **o));
    let Some(owner) = library else { return };
    if this_may_be_cast(cx, call) || cx.sem.call_receiver(call).is_none() && !receivers_are_certain(cx, call, owner) {
        return;
    }
    let message = format!("Arguments of `createRefsFor` ({}) do not match assigned variables ({variables})", given.len());
    out.report(&INCORRECT_REFERENCES_DECLARATION, call, f.span(call).0, &message);
}

// --- IncorrectMatchParentUsage ----------------------------------------------------------------

fn match_parent(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let (Some(left), Some(right)) = (tree.first_child(n), tree.last_child(n)) else { return };
    let (left, right) = (unannotated(f, left), unannotated(f, right));
    if f.text(right) != b"Dimension.matchParent" || f.op_kind(n) == T::Elvis {
        return;
    }
    let (anchors, center) = match f.text(left) {
        b"width" => (HORIZONTAL, "centerHorizontallyTo"),
        b"height" => (VERTICAL, "centerVerticallyTo"),
        _ => return,
    };
    if !out.is_enabled(&INCORRECT_MATCH_PARENT_USAGE) || !is_visited(f, n) {
        return;
    }
    let Some((_, expressions)) = containing_block(f, n) else { return };
    let own = |cx: &mut Typed| matches!(cx.sem.resolve_value(left, f.text(left)), Val::Member(m) if m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && &*m.sig.owner == CONSTRAIN_SCOPE);
    if !expressions.into_iter().any(|e| constrains_to_another(cx, e, anchors, center)) || !own(cx) || this_may_be_cast(cx, n) || !receivers_are_certain(cx, n, CONSTRAIN_SCOPE) {
        return;
    }
    let message = format!("`Dimension.matchParent` will override constraints to an equivalent of `{center}(parent)`.\nUse `Dimension.percent(1f)` to respect constraints.");
    out.report(&INCORRECT_MATCH_PARENT_USAGE, right, f.span(right).0, &message);
}

/// Whether a statement is `start.linkTo(…)` or `centerTo(…)`, for the axis of `anchors`, with a
/// first argument that is not written as the parent's.
fn constrains_to_another(cx: &mut Typed, e: u32, anchors: &[(&str, &str)], center: &str) -> bool {
    let f = cx.f;
    let (call, name, parent) = match qualified_call(f, e) {
        Some((receiver, call)) => {
            let Some((anchor, _)) = anchors.iter().find(|(a, _)| a.as_bytes() == f.text(receiver)) else { return false };
            (call, "linkTo", format!("parent.{anchor}"))
        }
        None if f.tree.k(e) == K::Call => match callee_name(f, e) {
            Some(b"centerTo") => (e, "centerTo", "parent".to_string()),
            Some(name) if name == center.as_bytes() => (e, center, "parent".to_string()),
            _ => return false,
        },
        None => return false,
    };
    let other = arguments(f, call).next().is_some_and(|a| f.text(a) != parent.as_bytes());
    other && is_call_of(cx, call, name)
}

// --- IncorrectChainMarginsUsage ---------------------------------------------------------------

/// `ChainNode`: a reference of a chain by its name, and whether margins are given with it.
struct ChainNode<'a> {
    name: &'a [u8],
    at: u32,
    has_params: bool,
}

fn chain(cx: &mut Typed, call: u32, name: &str, anchors: &[(&str, &str)], out: &mut Sink) {
    let f = cx.f;
    if !out.is_enabled(&INCORRECT_CHAIN_MARGINS_USAGE) || !is_visited(f, call) {
        return;
    }
    let Some((block, expressions)) = containing_block(f, call) else { return };
    // The `constrain(…) { … }` beside the chain.
    let constrains: Vec<u32> = expressions.into_iter().filter(|&e| f.tree.k(e) == K::Call && callee_name(f, e) == Some(b"constrain")).collect();
    if constrains.is_empty() {
        return;
    }
    let mut nodes: Vec<ChainNode> = Vec::new();
    for arg in value_args(f, call) {
        // `*refs` is the array.
        if f.own_token(arg, T::Mul).is_some() {
            continue;
        }
        let Some(e) = arg_expression(f, arg).map(|e| unannotated(f, e)) else { return };
        match layout_reference(cx, e) {
            Some(Some(_)) => {}
            Some(None) => continue,
            None => return,
        }
        let Some(identifier) = child_identifier(cx, e) else { return };
        // Any other expression is left out of the chain: its neighbours are each other's.
        let Some(at) = identifier else { continue };
        let has_params = at != e || chain_params_are_called(cx, block, at);
        nodes.push(ChainNode { name: unquote(f.text(at)), at, has_params });
    }
    let found: Vec<u32> = (0..nodes.len()).filter(|&i| !nodes[i].has_params && constrains.iter().any(|&c| links_with_margin(cx, c, &nodes, i, anchors))).map(|i| nodes[i].at).collect();
    if found.is_empty() || !is_call_of(cx, call, name) || this_may_be_cast(cx, call) {
        return;
    }
    for at in found {
        out.report(&INCORRECT_CHAIN_MARGINS_USAGE, call, f.span(at).0, "Margins for elements in a Chain should be applied with `LayoutReference.withChainParams(...)`.");
    }
}

/// `findChildIdentifier()`: the last name of a reference's type in `a`, `a.b` or `a.f(…)`.
/// `Some(None)`: there is none. `None`: not known.
fn child_identifier(cx: &mut Typed, e: u32) -> Option<Option<u32>> {
    let f = cx.f;
    match f.tree.k(e) {
        K::NameRef => Some(layout_reference(cx, e)?.map(|_| e)),
        K::DotQualified | K::SafeQualified => {
            let (receiver, selector) = qualified_parts(f, e)?;
            if f.tree.k(selector) == K::NameRef {
                // Its type is that of the whole.
                if layout_reference(cx, e)?.is_some() {
                    return Some(Some(selector));
                }
            }
            child_identifier(cx, unannotated(f, receiver))
        }
        _ => Some(None),
    }
}

/// `isChainParamsCalledInIdentifier()`: whether the block calls `withChainParams` on the name `at`.
/// The detector's visitor does not go into any qualified expression but such a call. `true`: may
/// be, too.
fn chain_params_are_called(cx: &mut Typed, block: u32, at: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let name = unquote(f.text(at));
    let mut names: Vec<&[u8]> = vec![b"withChainParams"];
    names.extend(cx.imports().iter().filter(|i| unquote(i.last()) == b"withChainParams").filter_map(|i| i.alias).map(unquote));
    let mut queue = vec![block];
    while let Some(n) = queue.pop() {
        if !matches!(tree.k(n), K::DotQualified | K::SafeQualified) {
            queue.extend(tree.children(n));
            continue;
        }
        let Some((receiver, call)) = qualified_call(f, n) else { continue };
        let receiver = unannotated(f, receiver);
        let named = tree.k(receiver) == K::NameRef && unquote(f.text(receiver)) == name && callee_name(f, call).is_some_and(|c| names.contains(&unquote(c)));
        // Another variable of the name, of another type, is not the one.
        if named && (receiver == at || layout_reference(cx, receiver).is_none_or(|t| layout_reference(cx, at) == Some(t))) {
            return true;
        }
    }
    false
}

/// `findChainLikeConstraints()`: whether `constrain`, a call of `constrain(…) { … }`, is of node `i`
/// of the chain and links it with a margin to its neighbour, or the first or last of the chain to
/// the parent.
fn links_with_margin(cx: &mut Typed, constrain: u32, nodes: &[ChainNode], i: usize, anchors: &[(&str, &str)]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if !arguments(f, constrain).any(|a| f.text(a) == nodes[i].name) {
        return false;
    }
    let Some(lambda) = arguments(f, constrain).filter(|&a| matches!(tree.k(a), K::Lambda | K::Fun)).last() else { return false };
    let body = if tree.k(lambda) == K::Lambda { tree.child(lambda, K::FunctionLiteral).and_then(|l| tree.child(l, K::Block)) } else { body_block(f, lambda) };
    let Some(body) = body else { return false };
    let previous = i.checked_sub(1).map(|p| nodes[p].name);
    let next = nodes.get(i + 1).map(|n| n.name);
    let mut found = false;
    for e in block_expressions(f, body) {
        let Some((receiver, link)) = qualified_call(f, e).filter(|&(_, c)| callee_name(f, c) == Some(b"linkTo")) else { continue };
        let Some((anchor, opposite)) = anchors.iter().find(|(a, _)| a.as_bytes() == f.text(receiver)) else { continue };
        let Some(target) = arguments(f, link).next().map(|a| f.text(a)) else { continue };
        let is_of = |neighbour: Option<&[u8]>| match neighbour {
            Some(name) => target == [name, b".", opposite.as_bytes()].concat(),
            None => target == format!("parent.{anchor}").as_bytes(),
        };
        if (is_of(previous) || is_of(next)) && is_call_of(cx, link, "linkTo") && has_margin(cx, link) {
            found = true;
            break;
        }
    }
    if !found || cx.for_all_callees(constrain, |_, c| Some(is_function(&c.sig, "constrain"))) != Some(true) || !may_resolve(cx, constrain) {
        return false;
    }
    // One reference is what two of the library's overloads take; for anything else, not to know
    // which is called may mean that none is.
    cx.callees_rc(constrain).is_ok_and(|c| c.len() == 1) || value_args(f, constrain).filter_map(|a| arg_expression(f, a)).all(|a| a == lambda || matches!(layout_reference(cx, a), Some(Some(_))))
}

/// Whether a call of `linkTo` has two arguments or more, one of them for the parameter 1 or 2: the
/// margins of the library's, counted from the receiver of an extension.
fn has_margin(cx: &mut Typed, link: u32) -> bool {
    arguments(cx.f, link).count() >= 2
        && cx.for_all_callees(link, |cx, c| {
            let first = usize::from(c.sig.recv.is_none());
            Some(cx.arguments(link, c)?.iter().any(|&(_, i)| i == first || i == first + 1))
        }) == Some(true)
}
