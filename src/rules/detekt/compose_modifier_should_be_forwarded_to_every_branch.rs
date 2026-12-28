//! compose-rules' `ModifierShouldBeForwardedToEveryBranch` (io.nlopez.compose.rules 0.6.10, the
//! detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10,
//! rules/common/src/main/kotlin/io/nlopez/compose/rules/ModifierShouldBeForwardedToEveryBranch.kt
//! (the visitor) with rules/detekt/.../ModifierShouldBeForwardedToEveryBranchCheck.kt (its
//! resolver, `resolvedBranchForwarding`). Configured under `Compose:` in a detekt configuration,
//! as the plugin is. Options: `customModifiers` (none by default).
//!
//! The detekt flavour is `RequiresAnalysisApi`: detekt runs it only with `--analysis-mode full`,
//! and so it is a rule of greenlight's second pass, deciding from the resolver (`crate::sem`).
//! For a `@Composable` function (by the annotation's text, as `DetektRule` hands functions to
//! `visitComposable`) whose body is, after unwrapping one-statement blocks, parentheses and
//! `return`, an `if` or a `when`: it collects the calls its branches end in (`A()`, `x.A()`,
//! `x?.A()`, through nested `if`s and `when`s), and asks of each, when the function returns `Unit`
//! and has a modifier parameter (one of type `androidx.compose.ui.Modifier`,
//! `androidx.glance.GlanceModifier` or a `customModifiers` type, aliases expanded: the one named
//! `modifier`, else the only one), whether the call forwards it: the call must resolve to a
//! `@Composable`, not `@ReadOnlyComposable`, function returning `Unit` with a parameter of the same
//! modifier class (the one named `modifier`, else the only one). Its argument for that parameter
//! forwards when it is the parameter itself, or a chain of `Modifier` calls on it (or `.then(it)`);
//! it does not when there is none, or it is the `Modifier` class (its companion) or a chain on that;
//! anything else is not known, and leaves the call out. When one call forwards, every call that
//! does not is reported, with `Entity.from(call)`.
//!
//! Where the resolver cannot say (an annotation of the callee is not known, a parameter type
//! cannot be read), the call is left out, which can only take findings away. A call the resolver
//! leaves between overloads is answered when every overload gives the same answer. Known misses:
//! overloads that answer differently, between which the compiler chooses by rules this code does
//! not follow (the fixture's `Mixed()`, one `@Composable` and one not, both taking only defaults:
//! `missed.txt`); calls to library member functions (their annotations are not read here); an
//! argument whose class is named through an import alias.
//!
//! compose-rules 0.6.8 on detekt 2.0.0-alpha.7 reports nothing at all: its resolver runs inside
//! `runCatching { … }.getOrDefault(emptyMap())` and fails against alpha.7's Analysis API, so every
//! function's answer is empty (measured on this rule's fixture: 0.6.10 reports 35, 0.6.8 none).

use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::flag;
use crate::sem::ty::{self, Ty};
use crate::sem::{Local, Sem, Sig};

use super::compose_common::cfg_set;
use super::compose_missing_non_restartable_composable::{callee_facts, callees, is_unit, COMPOSABLE, READ_ONLY_COMPOSABLE};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "ModifierShouldBeForwardedToEveryBranch",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "One branch forwards the modifier parameter, but this branch does not. Pass it to every branch whose composable accepts a modifier.";

pub struct Rule {
    custom_modifiers: Vec<String>,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { custom_modifiers: Vec::new() };
        r.configure(&RuleConfig::empty());
        r
    }
}

/// `singleStatement()`: a one-statement block's statement, a parenthesized expression's inside, a
/// `return`'s value, recursively.
fn single_statement(f: &KtFile, e: u32) -> Option<u32> {
    match f.tree.k(e) {
        K::Block => {
            let mut st = statements(f, e);
            match (st.next(), st.next()) {
                (Some(s), None) => single_statement(f, s),
                _ => None,
            }
        }
        K::Parenthesized => single_statement(f, f.tree.last_child(e)?),
        K::Return => {
            let v = f.tree.children(e).find(|&c| f.tree.k(c) != K::LabelQualifier)?;
            single_statement(f, v)
        }
        _ => Some(e),
    }
}

/// The expression inside an `if`'s `Then` or `Else`.
fn branch(f: &KtFile, iff: u32, kind: K) -> Option<u32> {
    let c = f.tree.child(iff, kind)?;
    f.tree.first_child(c)
}

/// `branchCalls()`.
fn branch_calls(f: &KtFile, e: u32, out: &mut Vec<u32>) {
    let Some(e) = single_statement(f, e) else { return };
    match f.tree.k(e) {
        K::If => {
            if let Some(t) = branch(f, e, K::Then) {
                branch_calls(f, t, out);
            }
            if let Some(x) = branch(f, e, K::Else) {
                branch_calls(f, x, out);
            }
        }
        K::When => {
            for entry in f.tree.children(e).filter(|&c| f.tree.k(c) == K::WhenEntry) {
                if let Some(b) = crate::sem::solve::when_body(f, entry) {
                    branch_calls(f, b, out);
                }
            }
        }
        K::DotQualified | K::SafeQualified => {
            if let Some((_, sel)) = qualified_parts(f, e) {
                if f.tree.k(sel) == K::Call {
                    out.push(sel);
                }
            }
        }
        K::Call => out.push(e),
        _ => {}
    }
}

/// `unwrapArgumentExpression()`.
fn unwrap(f: &KtFile, mut e: u32) -> u32 {
    while matches!(f.tree.k(e), K::Annotated | K::Labeled | K::Parenthesized) {
        match f.tree.last_child(e) {
            Some(c) => e = c,
            None => return e,
        }
    }
    e
}

struct Ctx<'m> {
    /// The enclosing function's modifier parameter.
    param: u32,
    /// Its class.
    class: &'m str,
}

/// The class a type names, aliases expanded (`fullyExpandedType … classId`). `None`: not known.
fn class_of(t: &Ty) -> Option<Option<&str>> {
    match t {
        Ty::Unknown => None,
        Ty::Class { .. } => Some(ty::fq_of(t)),
        Ty::Param { .. } => Some(None),
    }
}

/// A class named by its own simple name: `Modifier`, `Modifier.Companion`, not an import alias.
fn named_as(f: &KtFile, name: u32, fq: &str) -> bool {
    fq.rsplit('.').next() == Some(crate::sem::name_str(f.text(name)))
}

/// What a class named as a value says: `false` for the modifier class or its `Companion`.
fn class_forwarding(m: &Ctx, fq: &str) -> Option<bool> {
    if fq == m.class || fq.strip_suffix(".Companion") == Some(m.class) {
        Some(false)
    } else {
        None
    }
}

/// `forwarding(value)`: whether an argument is the modifier parameter (or built on it), certainly
/// not, or not known.
fn forwarding(cx: &mut Sem, m: &Ctx, value: u32, depth: u32) -> Option<bool> {
    if depth > 16 {
        return None;
    }
    let f = cx.f;
    let e = unwrap(f, value);
    match f.tree.k(e) {
        K::NameRef => match cx.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(p)) if p == m.param => Some(true),
            Val::Classifier(fq) if named_as(f, e, &fq) => class_forwarding(m, &fq),
            _ => None,
        },
        K::DotQualified => {
            let (recv, sel) = qualified_parts(f, e)?;
            match f.tree.k(sel) {
                K::NameRef => match cx.qualifier(e) {
                    Qual::Class(fq) if named_as(f, sel, &fq) => class_forwarding(m, &fq),
                    _ => None,
                },
                K::Call => {
                    // Every function the call may mean returns the modifier class and is called on
                    // it (an extension of it, or one of its members): the answer is the same
                    // whichever the compiler picks.
                    let sigs = callees(cx, sel)?;
                    for sig in &sigs {
                        if sig.flags & flag::FN_INVOKE != 0 {
                            return None;
                        }
                        let ret = class_of(&sig.ret)??;
                        let on_modifier = sig.recv.as_ref().and_then(|r| class_of(r).flatten()) == Some(m.class) || (sig.member && &*sig.owner == m.class);
                        if ret != m.class || !on_modifier {
                            return None;
                        }
                    }
                    let receiver = forwarding(cx, m, recv, depth + 1);
                    let appended = if f.tree.first_child(sel).is_some_and(|c| f.tree.k(c) == K::NameRef && f.text(c) == b"then") {
                        let mut args = value_args(f, sel);
                        let lambdas = f.tree.children(sel).filter(|&c| f.tree.k(c) == K::LambdaArgument).count();
                        match (args.next(), args.next(), lambdas) {
                            (Some(a), None, 0) => arg_expression(f, a).and_then(|x| forwarding(cx, m, x, depth + 1)),
                            _ => None,
                        }
                    } else {
                        Some(false)
                    };
                    match (receiver, appended) {
                        (Some(true), _) | (_, Some(true)) => Some(true),
                        (Some(false), Some(false)) => Some(false),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

impl Rule {
    /// Whether a type names a modifier class (`Modifier`, `GlanceModifier`, a custom one).
    fn is_modifier_class(&self, fq: &str) -> bool {
        let short = fq.rsplit('.').next().unwrap_or(fq);
        fq == "androidx.compose.ui.Modifier" || fq == "androidx.glance.GlanceModifier" || self.custom_modifiers.iter().any(|c| c == fq || c == short)
    }

    /// The function's modifier parameter and its class; `None` when there is none, or which one it
    /// is cannot be told.
    fn modifier_param(&self, cx: &mut Sem, fun: u32) -> Option<(u32, String)> {
        let f = cx.f;
        let mut known: Vec<(u32, String)> = Vec::new();
        let mut unknown = false;
        for p in value_params(f, fun) {
            let Some(t) = declared_type(f, p) else {
                unknown = true;
                continue;
            };
            let t = cx.type_of_ref(t);
            match class_of(&t) {
                None => unknown = true,
                Some(Some(fq)) if self.is_modifier_class(fq) => known.push((p, fq.to_string())),
                Some(_) => {}
            }
        }
        if let Some(named) = known.iter().find(|(p, _)| f.name(*p).map(crate::sem::name_str) == Some("modifier")) {
            return Some(named.clone());
        }
        if unknown || known.len() != 1 {
            return None;
        }
        known.pop()
    }

    fn visit(&self, cx: &mut Sem, fun: u32, out: &mut Sink) {
        let f = cx.f;
        if !super::compose_common::is_composable(f, fun) {
            return;
        }
        let Some(body) = body_expression(f, fun) else { return };
        let Some(root) = single_statement(f, body) else { return };
        if !matches!(f.tree.k(root), K::If | K::When) {
            return;
        }
        let mut calls = Vec::new();
        branch_calls(f, root, &mut calls);
        if calls.len() < 2 {
            return;
        }
        // The function returns `Unit`.
        let ret = match return_type(f, fun) {
            Some(t) => cx.type_of_ref(t),
            None if f.tree.k(body) == K::Block => ty::cls("kotlin.Unit"),
            None => cx.type_of(body),
        };
        if is_unit(&ret) != Some(true) {
            return;
        }
        let Some((param, class)) = self.modifier_param(cx, fun) else { return };
        let m = Ctx { param, class: &class };
        let mut answers: Vec<(u32, bool)> = Vec::new();
        for call in calls {
            if let Some(a) = self.call_forwarding(cx, &m, call) {
                answers.push((call, a));
            }
        }
        if !answers.iter().any(|&(_, a)| a) {
            return;
        }
        for (call, a) in answers {
            if !a {
                out.node(f, call, MSG);
            }
        }
    }

    /// One branch call's answer: `None` when it is left out. The call may mean several functions
    /// (overloads the resolver does not choose between): each is asked, and the answer is theirs
    /// when they agree.
    fn call_forwarding(&self, cx: &mut Sem, m: &Ctx, call: u32) -> Option<bool> {
        let sigs = callees(cx, call)?;
        let single = sigs.len() == 1;
        let mut answer = None;
        for (i, sig) in sigs.iter().enumerate() {
            if sig.flags & flag::FN_INVOKE != 0 && !single {
                return None;
            }
            let a = self.sig_forwarding(cx, m, call, sig, single)?;
            if i > 0 && answer != Some(a) {
                return None;
            }
            answer = Some(a);
        }
        answer
    }

    /// The answer for a call if it means `sig`.
    fn sig_forwarding(&self, cx: &mut Sem, m: &Ctx, call: u32, sig: &Sig, single: bool) -> Option<bool> {
        let f = cx.f;
        let invoke = sig.flags & flag::FN_INVOKE != 0;
        if invoke {
            // A value of a `@Composable` function type, called: one of the function's parameters.
            let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
            let Val::Local(Local::Var(p)) = cx.resolve_value(callee, f.text(callee)) else { return None };
            if f.tree.k(p) != K::ValueParameter {
                return None;
            }
            let t = declared_type(f, p)?;
            if !crate::sem::stub::is_composable_type(f, t) {
                return None;
            }
        } else {
            let facts = callee_facts(cx, sig)?;
            if !facts.annotations.iter().any(|a| a == COMPOSABLE) || facts.annotations.iter().any(|a| a == READ_ONLY_COMPOSABLE) {
                return None;
            }
        }
        let ret = if single && sig.ret == Ty::Unknown { cx.call_type(call) } else { sig.ret.clone() };
        if is_unit(&ret) != Some(true) {
            return None;
        }
        let mut targets = Vec::new();
        for (i, p) in sig.params.iter().enumerate() {
            match class_of(&p.ty)? {
                Some(fq) if fq == m.class => targets.push(i),
                _ => {}
            }
        }
        let target = match targets.iter().find(|&&i| !invoke && &*sig.params[i].name == "modifier") {
            Some(&i) => i,
            None if targets.len() == 1 => targets[0],
            None => return None,
        };
        if sig.params[target].vararg {
            return None;
        }
        let args: Vec<u32> = value_args(f, call).collect();
        let argument = if invoke {
            if args.iter().any(|&a| is_named_arg(f, a)) {
                return None;
            }
            args.get(target).copied()
        } else {
            let mapped = super::call_args::map_args(f, sig, &args)?;
            let name = &sig.params[target].name;
            args.iter().zip(&mapped).find(|(_, p)| p.as_ref().is_some_and(|p| &p.name == name)).map(|(&a, _)| a)
        };
        match argument {
            None => Some(false),
            Some(a) => forwarding(cx, m, arg_expression(f, a)?, 0),
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.custom_modifiers = cfg_set(cfg, "customModifiers");
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        self.visit(cx, n, out);
    }
}
