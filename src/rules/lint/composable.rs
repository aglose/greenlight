//! What the androidx Compose lint checks share on the `Typed` bridge: whether code runs in
//! composition (`isInvokedWithinComposable`, compose `lint/common`'s `ComposableUtils.kt`).
//!
//! lint walks up from an expression to the nearest function or lambda, and asks whether it is
//! `@Composable`:
//! - a function, a property getter: annotated `@Composable`. A local function is a lambda in a
//!   variable to UAST, and the same: composable if annotated. An anonymous function (`fun() {}`)
//!   is a lambda;
//! - a lambda passed to a call: the parameter's type is `@Composable` (`@Composable () -> Unit`).
//!   A lambda passed to an inline function that is not `@Composable`, for a parameter that is
//!   neither `noinline` nor `crossinline`, is no boundary: the walk goes on above the call;
//! - a lambda that initializes a variable (or is a parameter's default value): annotated
//!   `@Composable`, or the variable's type is.
//!   Any other lambda is not composable;
//! - a labeled lambda (`label@{ … }`) is never composable, and an annotated one passed to a call
//!   (`Slot(@Composable { … })`) is not either, though it is inlined through (`call_step`).
//!
//! A local property, an anonymous object and a property inside one are walked through; any
//! other declaration (a member or top-level property, a parameter's default, a constructor, an
//! `init` block, a class) ends the walk outside composition. So do the left side of an elvis
//! (`a ?: b`) and the initializer of `val (a, b) = …`: UAST makes each the initializer of a
//! variable of its own.

use super::types::{Callee, Origin, Typed};
use crate::classpath::param_flags as pf;
use crate::rules::prelude::*;
use crate::sem::stub::{flag, is_composable_type};

pub const COMPOSABLE: &str = "androidx.compose.runtime.Composable";

/// Whether an annotation entry names `@Composable`, written out or imported.
fn is_composable_entry(f: &KtFile, a: u32) -> bool {
    let Some(r) = f.tree.child(a, K::TypeReference) else { return false };
    match f.text(r) {
        b"androidx.compose.runtime.Composable" => true,
        b"Composable" => has_import(f, COMPOSABLE),
        _ => false,
    }
}

/// Whether a declaration of this file is annotated `@Composable`.
pub fn has_composable_annotation(f: &KtFile, n: u32) -> bool {
    f.annotations(n).any(|a| is_composable_entry(f, a))
}

/// Whether a declaration a call resolves to is `@Composable` (its own annotation). `None`: not
/// known.
pub fn callee_is_composable(cx: &mut Typed, callee: &Callee) -> Option<bool> {
    let context = cx.context(callee)?;
    if context.is_empty() {
        return Some(false);
    }
    let infos = cx.relevant(&context, &[COMPOSABLE])?;
    Some(infos.iter().any(|i| i.origin == Origin::Method && !i.inherited && i.fq() == COMPOSABLE))
}

/// The function or lambda lint's walk up from an expression ends at (`ComposableBodyVisitor`).
#[derive(Clone, Copy)]
pub struct Boundary {
    pub composable: bool,
    /// The lambda (or anonymous function) it ends at; `None` for any other declaration.
    pub lambda: Option<u32>,
}

enum Step {
    /// Not a boundary: go on above it.
    Through,
    /// The boundary: composable or not.
    Stop(bool),
}

/// Fast pure-AST pre-check for [`in_composition`]. Returns `false` only when `in_composition`
/// is guaranteed to return `Some(false)` (outside any `@Composable` function/getter, lambda, or
/// anonymous function), avoiding expensive semantic calls on non-composable code.
pub fn may_be_in_composition(f: &KtFile, node: u32) -> bool {
    let tree = f.tree;
    let mut cur = node;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Lambda => return true,
            K::Fun if f.name(p).is_none() => return true,
            K::Fun | K::PropertyAccessor => return has_composable_annotation(f, p),
            K::Property => {
                let Some(parent) = tree.parent_of(p) else { return false };
                let local = !matches!(tree.k(parent), K::File | K::ClassBody);
                let in_anonymous = tree.k(parent) == K::ClassBody
                    && tree.parent_of(parent).and_then(|d| tree.parent_of(d)).is_some_and(|l| tree.k(l) == K::ObjectLiteral);
                if !local && !in_anonymous {
                    return false;
                }
            }
            K::Binary if tree.first_child(p) == Some(cur) && f.op_kind(p) == T::Elvis => return false,
            K::DestructuringDeclaration => return false,
            K::ObjectLiteral => {}
            K::ObjectDeclaration if tree.parent_of(p).is_some_and(|l| tree.k(l) == K::ObjectLiteral) => {}
            K::ValueParameter | K::SecondaryConstructor | K::ClassInitializer | K::Class | K::ObjectDeclaration | K::EnumEntry | K::File => {
                return false;
            }
            _ => {}
        }
        cur = p;
    }
    false
}

/// Whether `node` runs in composition, as lint's `isInvokedWithinComposable` answers. `None`:
/// not known.
pub fn in_composition(cx: &mut Typed, node: u32) -> Option<bool> {
    boundary(cx, node).map(|b| b.composable)
}

/// Where the walk up from `node` ends. `None`: not known. Results for enclosing lambdas /
/// anonymous functions are cached per file on `cx`.
pub fn boundary(cx: &mut Typed, node: u32) -> Option<Boundary> {
    let declaration = |composable| Some(Boundary { composable, lambda: None });
    let f = cx.f;
    let tree = f.tree;
    let mut cur = node;
    loop {
        let p = tree.parent_of(cur)?;
        match tree.k(p) {
            K::Lambda => {
                if let Some(&cached) = cx.in_comp.get(&p) {
                    return cached;
                }
                let res = match lambda_step(cx, p, false) {
                    None => None,
                    Some(Step::Stop(composable)) => Some(Boundary { composable, lambda: Some(p) }),
                    Some(Step::Through) => boundary(cx, p),
                };
                cx.in_comp.insert(p, res);
                return res;
            }
            // An anonymous function (`fun() {}`) is a lambda to UAST.
            K::Fun if f.name(p).is_none() => {
                if let Some(&cached) = cx.in_comp.get(&p) {
                    return cached;
                }
                let res = match lambda_step(cx, p, has_composable_annotation(f, p)) {
                    None => None,
                    Some(Step::Stop(composable)) => Some(Boundary { composable, lambda: Some(p) }),
                    Some(Step::Through) => boundary(cx, p),
                };
                cx.in_comp.insert(p, res);
                return res;
            }
            K::Fun => return declaration(has_composable_annotation(f, p)),
            K::PropertyAccessor => return declaration(has_composable_annotation(f, p)),
            K::Property => {
                let parent = tree.parent_of(p)?;
                let local = !matches!(tree.k(parent), K::File | K::ClassBody);
                let in_anonymous = tree.k(parent) == K::ClassBody
                    && tree.parent_of(parent).and_then(|d| tree.parent_of(d)).is_some_and(|l| tree.k(l) == K::ObjectLiteral);
                if !local && !in_anonymous {
                    return declaration(false);
                }
            }
            // The left side of `a ?: b` initializes a variable UAST makes up (`KotlinUElvisExpression`),
            // which is the declaration the walk ends at.
            K::Binary if tree.first_child(p) == Some(cur) && f.op_kind(p) == T::Elvis => return declaration(false),
            // So does the initializer of `val (a, b) = …` (`KotlinUDestructuringDeclarationExpression`'s
            // variable is not a `KtProperty`, so not a local property to walk through).
            K::DestructuringDeclaration => return declaration(false),
            K::ObjectLiteral => {}
            K::ObjectDeclaration if tree.parent_of(p).is_some_and(|l| tree.k(l) == K::ObjectLiteral) => {}
            K::ValueParameter | K::SecondaryConstructor | K::ClassInitializer | K::Class | K::ObjectDeclaration | K::EnumEntry | K::File => {
                return declaration(false);
            }
            _ => {}
        }
        cur = p;
    }
}

/// A lambda, or an anonymous function (`annotated`: by its own modifiers).
fn lambda_step(cx: &mut Typed, lambda: u32, annotated: bool) -> Option<Step> {
    let f = cx.f;
    let tree = f.tree;
    // `@Composable { … }` wraps the lambda; `label@{ … }` makes it a boundary of its own.
    let mut top = lambda;
    let mut annotated = annotated;
    let mut wrapped = false;
    while let Some(p) = tree.parent_of(top) {
        match tree.k(p) {
            K::Annotated => {
                annotated |= tree.children(p).any(|a| tree.k(a) == K::AnnotationEntry && is_composable_entry(f, a));
                wrapped = true;
                top = p;
            }
            // A labeled lambda's parent is the label to UAST: neither a call's argument nor a
            // variable's initializer (measured: never composable, never inlined through).
            K::Labeled => return Some(Step::Stop(false)),
            _ => break,
        }
    }
    let parent = tree.parent_of(top)?;
    match tree.k(parent) {
        // A parameter's default value is its variable's initializer to UAST, too.
        K::Property | K::ValueParameter => {
            if crate::rules::psi::initializer(f, parent) != Some(top) {
                return Some(Step::Stop(false));
            }
            let typed = tree.child(parent, K::TypeReference).is_some_and(|t| is_composable_type(f, t));
            Some(Step::Stop(annotated || typed))
        }
        K::LambdaArgument => call_step(cx, tree.parent_of(parent)?, top, wrapped),
        K::ValueArgument => {
            let list = tree.parent_of(parent)?;
            let call = tree.parent_of(list).filter(|&c| tree.k(c) == K::Call)?;
            call_step(cx, call, top, wrapped)
        }
        _ => Some(Step::Stop(false)),
    }
}

/// A lambda `arg` passed to `call`: the same answer for every declaration the call can mean.
///
/// `annotated`: the argument is an annotated lambda (`@Composable { … }`). lint looks the lambda
/// up in the call's argument mapping, whose key is the annotated expression: it finds no
/// parameter, so the lambda is not composable, and is inlined through as if its parameter were
/// neither `noinline` nor `crossinline` (measured).
fn call_step(cx: &mut Typed, call: u32, arg: u32, annotated: bool) -> Option<Step> {
    if cx.f.tree.k(call) != K::Call {
        return None;
    }
    let callees = cx.callees(call).ok()?;
    let mut out: Option<(bool, bool)> = None;
    for c in &callees {
        let args = cx.arguments(call, c)?;
        let &(_, i) = args.iter().find(|(e, _)| *e == arg)?;
        let param = c.sig.params.get(i)?;
        let flags = if annotated { 0 } else { param.flags };
        let inline_through = if c.sig.flags & flag::INLINE != 0 && flags & (pf::NOINLINE | pf::CROSSINLINE) == 0 {
            !callee_is_composable(cx, c)?
        } else {
            false
        };
        let step = (inline_through, flags & pf::COMPOSABLE != 0);
        match out {
            None => out = Some(step),
            Some(o) if o == step => {}
            Some(_) => return None,
        }
    }
    let (through, composable) = out?;
    Some(if through { Step::Through } else { Step::Stop(composable) })
}
