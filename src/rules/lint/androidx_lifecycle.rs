//! Androidx lifecycle lint (lifecycle-runtime, livedata, viewmodel-compose, runtime-compose): the checks that ship inside the library's AAR.
//!
//! Source: https://github.com/androidx/androidx/tree/androidx-main/lifecycle (`lifecycle-runtime-lint`,
//! `lifecycle-runtime-compose-lint`, `lifecycle-livedata-core-lint`,
//! `lifecycle-viewmodel-compose-lint`); measured against the 2.11.0 jars HomeSafe and Element X
//! load. Registries: LifecycleRuntimeIssueRegistry, LifecycleRuntimeComposeIssueRegistry,
//! LiveDataCoreIssueRegistry, LifecycleViewModelComposeIssueRegistry.
//! Issues:
//! - RepeatOnLifecycleWrongUsage (RepeatOnLifecycleDetector): in a Kotlin class that inherits from
//!   `androidx.fragment.app.Fragment` or `androidx.core.app.ComponentActivity`, lint walks the
//!   bodies of the class's methods named `onStart` and `onResume` (in declaration order) and, for
//!   each call, reports it if it resolves to `androidx.lifecycle.repeatOnLifecycle`, and otherwise
//!   walks the body of the method it resolves to, once per class (a method reached from `onStart`
//!   is not walked again from `onResume`); at the call, receiver included: "Wrong usage of
//!   repeatOnLifecycle from {class}.{onStart|onResume}." (`null` for an anonymous class).
//! - LifecycleCurrentStateInComposition (ComposableLifecycleCurrentStateDetector): references to
//!   `currentState` resolving to a property member on a class inheriting from
//!   `androidx.lifecycle.Lifecycle` (excluding primary constructor `val` parameters) invoked during
//!   composition (`composable::in_composition`), including test sources.
//! - ViewModelConstructorInComposable (ViewModelConstructorInComposableDetector): constructor calls
//!   for classes inheriting from `androidx.lifecycle.ViewModel` (including inner classes and
//!   typealiases) invoked during composition (`composable::in_composition`), including test sources.
//!
//! greenlight follows the calls it can resolve from the source: an unqualified (or `this.`) call of a
//! function the class itself declares once by that name, with no local function of that name in
//! scope. Calls lint resolves elsewhere (other classes, other files, top-level and extension
//! functions, overloads) are not followed: a `repeatOnLifecycle` only reachable through them is not
//! reported. The class hierarchy goes through the project's Kotlin classes and the library classes
//! of `androidx_activity_fragment::supers::LIBRARY`.

use crate::rules::lint::androidx_activity_fragment::supers;
use crate::rules::lint::hardware_id::{call_start, selector_parent};
use crate::rules::lint::types::{LambdaResult, Typed};
use crate::rules::prelude::*;
use crate::sem::flow::Nn;
use crate::sem::infer::Val;
use crate::sem::stub::{flag, DeclId, DeclKind, Hint};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, Local, Sig, SigKind};
use std::collections::HashMap;

pub const IMPLEMENTED: bool = true;

pub static REPEAT_ON_LIFECYCLE_WRONG_USAGE: RuleMeta = RuleMeta {
    id: "RepeatOnLifecycleWrongUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static UNSAFE_LIFECYCLE_WHEN_USAGE: RuleMeta = RuleMeta {
    id: "UnsafeLifecycleWhenUsage",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static NULL_SAFE_MUTABLE_LIVE_DATA: RuleMeta = RuleMeta {
    id: "NullSafeMutableLiveData",
    origin: Origin::Lint,
    set: "Interoperability",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static LIFECYCLE_CURRENT_STATE_IN_COMPOSITION: RuleMeta = RuleMeta {
    id: "LifecycleCurrentStateInComposition",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static VIEW_MODEL_CONSTRUCTOR_IN_COMPOSABLE: RuleMeta = RuleMeta {
    id: "ViewModelConstructorInComposable",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &REPEAT_ON_LIFECYCLE_WRONG_USAGE,
    &UNSAFE_LIFECYCLE_WHEN_USAGE,
    &NULL_SAFE_MUTABLE_LIVE_DATA,
    &LIFECYCLE_CURRENT_STATE_IN_COMPOSITION,
    &VIEW_MODEL_CONSTRUCTOR_IN_COMPOSABLE,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A finding to report if its class inherits from Fragment or ComponentActivity (`a` = the class's
/// superclass, encoded by `supers::encode_superclass`; `c` = the message; `n` =
/// `supers::AMBIGUOUS`).
const WRONG_USAGE: u16 = 2;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Class, K::ObjectDeclaration, K::TypeAlias]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        supers::record(f, n, out);
        if f.tree.k(n) == K::TypeAlias || (f.tree.k(n) == K::Class && is_interface(f, n)) {
            return;
        }
        // The class's methods named onStart / onResume, in declaration order.
        let lifecycle: Vec<u32> = members(f, n).filter(|&m| f.tree.k(m) == K::Fun && matches!(f.name(m), Some(b"onStart" | b"onResume"))).collect();
        if lifecycle.is_empty() {
            return;
        }
        let mut enc = Vec::new();
        let ambiguous = supers::encode_superclass(f, n, &mut enc);
        let class_name = match f.name(n) {
            Some(name) => String::from_utf8_lossy(name).into_owned(),
            None if f.tree.k(n) == K::ObjectDeclaration && is_companion(f, n) => "Companion".to_string(),
            None => "null".to_string(),
        };
        let mut visited: Vec<u32> = Vec::new();
        for m in lifecycle {
            let Some(body) = body_block(f, m).or_else(|| body_expression(f, m)) else { continue };
            let msg = format!("Wrong usage of repeatOnLifecycle from {class_name}.{}.", String::from_utf8_lossy(f.name(m).unwrap_or(b"")));
            walk(f, n, body, &msg, &mut visited, &enc, ambiguous, out);
        }
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        check_lifecycle_when(cx, out);
        check_null_safe_livedata(cx, out);
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::NameRef, K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        match cx.f.tree.k(n) {
            K::NameRef => {
                if out.is_enabled(&LIFECYCLE_CURRENT_STATE_IN_COMPOSITION) {
                    check_lifecycle_current_state(cx, n, out);
                }
            }
            K::Call => {
                if out.is_enabled(&VIEW_MODEL_CONSTRUCTOR_IN_COMPOSABLE) {
                    check_viewmodel_constructor(cx, n, out);
                }
            }
            _ => {}
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let found = p.own(WRONG_USAGE);
        if found.is_empty() {
            return;
        }
        let h = supers::Hierarchy::new(p);
        for c in found {
            // `applicableSuperClasses`: Fragment or androidx.core.app.ComponentActivity.
            let verdict = h.walk(p.s(c.a), c.n & supers::AMBIGUOUS != 0, |fq| match fq {
                b"androidx.fragment.app.Fragment" | b"androidx.core.app.ComponentActivity" => Some(true),
                _ => None,
            });
            if verdict == Some(true) {
                out.report(&REPEAT_ON_LIFECYCLE_WRONG_USAGE, c, p.str(c.c));
            }
        }
    }
}

/// `RecursiveMethodVisitor` over one body: every call, in or out of lambdas and local classes.
#[allow(clippy::too_many_arguments)]
fn walk(f: &KtFile, class: u32, body: u32, msg: &str, visited: &mut Vec<u32>, enc: &[u8], ambiguous: bool, out: &mut Sink) {
    for d in f.tree.descendants(body) {
        if f.tree.k(d) != K::Call {
            continue;
        }
        let Some(name) = callee_name(f, d) else { continue };
        let qualifier = selector_parent(f, d).and_then(|q| f.tree.first_child(q));
        if name == b"repeatOnLifecycle" {
            if is_repeat_on_lifecycle(f, d, class) {
                let flags = if ambiguous { supers::AMBIGUOUS } else { 0 };
                out.fact(WRONG_USAGE, d, call_start(f, d), enc, b"", msg.as_bytes(), flags);
            }
            continue;
        }
        // A call of a function of this class: walk its body once.
        let unqualified = match qualifier {
            None => true,
            Some(q) => f.tree.k(q) == K::This && f.tree.child(q, K::LabelQualifier).is_none(),
        };
        if !unqualified || local_function_in_scope(f, d, name) || nearest_class(f, d) != Some(class) {
            continue;
        }
        let mut target = members(f, class).filter(|&m| f.tree.k(m) == K::Fun && f.name(m) == Some(name));
        let (Some(t), None) = (target.next(), target.next()) else { continue };
        if visited.contains(&t) {
            continue;
        }
        visited.push(t);
        if let Some(b) = body_block(f, t).or_else(|| body_expression(f, t)) {
            walk(f, class, b, msg, visited, enc, ambiguous, out);
        }
    }
}

/// Whether a call named `repeatOnLifecycle` is `androidx.lifecycle.RepeatOnLifecycleKt`'s: imported
/// so, and not a function of the class or a local function of that name.
fn is_repeat_on_lifecycle(f: &KtFile, call: u32, class: u32) -> bool {
    refers_to(f, b"repeatOnLifecycle", "androidx.lifecycle.repeatOnLifecycle")
        && !local_function_in_scope(f, call, b"repeatOnLifecycle")
        && !members(f, class).any(|m| f.tree.k(m) == K::Fun && f.name(m) == Some(b"repeatOnLifecycle"))
}

/// The nearest class or object around a node.
fn nearest_class(f: &KtFile, n: u32) -> Option<u32> {
    f.tree.ancestor(n, &[K::Class, K::ObjectDeclaration])
}

/// Whether a local function of this name is declared in a block around the node.
fn local_function_in_scope(f: &KtFile, n: u32, name: &[u8]) -> bool {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        if f.tree.k(a) == K::Block && f.tree.children(a).any(|s| f.tree.k(s) == K::Fun && f.name(s) == Some(name)) {
            return true;
        }
        if matches!(f.tree.k(a), K::Class | K::ObjectDeclaration) {
            return false;
        }
        p = f.tree.parent_of(a);
    }
    false
}

// --- UnsafeLifecycleWhenUsage (LifecycleWhenChecks) -------------------------------------------

const MAX_INSPECTION_DEPTH: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchState {
    DontSearch,
    Search,
    Found,
}

#[derive(Clone, Copy)]
struct WhenState {
    check_ui: bool,
    suspend_search: SearchState,
}

fn check_lifecycle_when(cx: &mut Typed, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let mut calls = Vec::new();
    for n in 0..tree.len() {
        if tree.k(n) == K::Call && matches!(callee_name(f, n), Some(b"whenCreated" | b"whenStarted" | b"whenResumed")) {
            calls.push(n);
        }
    }
    for call in calls {
        let Some(when_name) = lifecycle_when_name(cx, call) else { continue };
        let Some(lambda) = single_lambda_arg(f, call) else { continue };
        let Some(body) = f.tree.child(lambda, K::FunctionLiteral).and_then(|fl| f.tree.child(fl, K::Block)) else { continue };
        let mut visitor = LifecycleWhenVisitor {
            when_name,
            states: vec![WhenState { check_ui: false, suspend_search: SearchState::DontSearch }],
            visited_methods: Vec::new(),
            depth: 0,
        };
        visitor.walk(cx, body, out);
    }
}

/// Whether `call` resolves to `androidx.lifecycle.PausingDispatcherKt.when{Created,Started,Resumed}`
/// with 1 argument (the suspend block).
fn lifecycle_when_name(cx: &mut Typed, call: u32) -> Option<&'static str> {
    let f = cx.f;
    let arg_count = value_args(f, call).count()
        + f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).count();
    if arg_count != 1 {
        return None;
    }
    let callees = cx.callees(call).ok()?;
    if callees.is_empty() {
        return None;
    }
    let mut matched: Option<&'static str> = None;
    for c in &callees {
        if c.sig.member || &*c.sig.owner != "androidx.lifecycle" || c.sig.params.len() != 1 {
            return None;
        }
        let recv_ok = c.sig.recv.as_ref().and_then(ty::fq_of).is_some_and(|fq| {
            matches!(fq, "androidx.lifecycle.Lifecycle" | "androidx.lifecycle.LifecycleOwner")
        });
        if !recv_ok {
            return None;
        }
        let name = match &*c.sig.name {
            "whenCreated" => "whenCreated",
            "whenStarted" => "whenStarted",
            "whenResumed" => "whenResumed",
            _ => return None,
        };
        match matched {
            None => matched = Some(name),
            Some(prev) if prev == name => {}
            Some(_) => return None,
        }
    }
    matched
}

/// The single argument of `call`, if it is a `K::Lambda` (`ULambdaExpression`).
fn single_lambda_arg(f: &KtFile, call: u32) -> Option<u32> {
    let expr = match value_args(f, call).next() {
        Some(a) => arg_expression(f, a)?,
        None => f.tree.child(call, K::LambdaArgument).and_then(|l| f.tree.first_child(l))?,
    };
    (f.tree.k(expr) == K::Lambda).then_some(expr)
}

struct LifecycleWhenVisitor {
    when_name: &'static str,
    states: Vec<WhenState>,
    visited_methods: Vec<u32>,
    depth: u32,
}

impl LifecycleWhenVisitor {
    fn current(&self) -> WhenState {
        *self.states.last().unwrap()
    }

    fn set_suspend_found(&mut self) {
        if let Some(top) = self.states.last_mut() {
            top.suspend_search = SearchState::Found;
        }
    }

    fn pop_state(&mut self) -> WhenState {
        let popped = self.states.pop().unwrap();
        if let Some(outer) = self.states.last_mut() {
            if outer.suspend_search == SearchState::Search && popped.suspend_search == SearchState::Found {
                outer.suspend_search = SearchState::Found;
            }
        }
        popped
    }

    fn visit_method_if_needed(&mut self, cx: &mut Typed, sig: &Sig, out: &mut Sink) {
        let Some(fun_node) = cx.sem.node_of_sig(sig) else { return };
        if cx.f.tree.k(fun_node) != K::Fun {
            return;
        }
        if self.visited_methods.contains(&fun_node) {
            return;
        }
        self.visited_methods.push(fun_node);
        if self.depth >= MAX_INSPECTION_DEPTH {
            return;
        }
        let Some(body) = body_block(cx.f, fun_node).or_else(|| body_expression(cx.f, fun_node)) else {
            return;
        };
        self.depth += 1;
        self.walk(cx, body, out);
        self.depth -= 1;
    }

    fn walk(&mut self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        match tree.k(n) {
            // `visitClass` and `visitDeclaration` both return `true` (do not descend).
            K::Class | K::ObjectDeclaration | K::Fun | K::Property => return,
            K::Lambda => {
                if cx.lambda_result(n) == Some(LambdaResult::Suspend) {
                    return;
                }
                let kids: Vec<u32> = tree.children(n).collect();
                for c in kids {
                    self.walk(cx, c, out);
                }
                return;
            }
            K::Try => {
                // `visitTryExpression`: visits `tryClause` with SearchState::Search, then
                // `finallyClause` with `check_ui || found_suspend`. Never visits `catch` clauses.
                let cur = self.current();
                self.states.push(WhenState { check_ui: cur.check_ui, suspend_search: SearchState::Search });
                if let Some(try_block) = tree.child(n, K::Block) {
                    self.walk(cx, try_block, out);
                }
                let try_state = self.pop_state();
                let check_finally = self.current().check_ui || try_state.suspend_search == SearchState::Found;
                let outer_search = self.current().suspend_search;
                self.states.push(WhenState { check_ui: check_finally, suspend_search: outer_search });
                if let Some(fin_block) = tree.child(n, K::Finally).and_then(|fin| tree.child(fin, K::Block)) {
                    self.walk(cx, fin_block, out);
                }
                self.pop_state();
                return;
            }
            K::If => {
                if self.current().check_ui {
                    let cond = tree.child(n, K::Condition).and_then(|c| tree.first_child(c));
                    if cond.is_some_and(|c| is_lifecycle_is_at_least_expr(cx, c)) {
                        let cur = self.current();
                        self.states.push(WhenState { check_ui: false, suspend_search: cur.suspend_search });
                        if let Some(then_node) = tree.child(n, K::Then) {
                            self.walk(cx, then_node, out);
                        }
                        self.pop_state();
                        if let Some(else_node) = tree.child(n, K::Else) {
                            self.walk(cx, else_node, out);
                        }
                        return;
                    }
                }
            }
            K::WhenEntry => {
                if self.current().check_ui {
                    let guarded = tree.children(n).any(|c| {
                        tree.k(c) == K::WhenConditionExpr
                            && tree.first_child(c).is_some_and(|e| is_lifecycle_is_at_least_expr(cx, e))
                    });
                    if guarded {
                        let cur = self.current();
                        self.states.push(WhenState { check_ui: false, suspend_search: cur.suspend_search });
                        // Walk the entry's body (the last non-condition child).
                        if let Some(body) = tree
                            .children(n)
                            .filter(|&c| {
                                !matches!(
                                    tree.k(c),
                                    K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern | K::WhenGuard
                                )
                            })
                            .last()
                        {
                            self.walk(cx, body, out);
                        }
                        self.pop_state();
                        return;
                    }
                }
            }
            K::Call => {
                if let Ok(callees) = cx.callees(n) {
                    if !callees.is_empty() {
                        if callees.iter().all(|c| c.sig.flags & flag::SUSPEND != 0) {
                            self.set_suspend_found();
                            if callees.len() == 1 {
                                self.visit_method_if_needed(cx, &callees[0].sig, out);
                            }
                        }
                        if self.current().check_ui && call_accesses_ui(cx, n) {
                            let msg = format!(
                                "Unsafe View access from finally/catch block inside of `Lifecycle.{}` scope",
                                self.when_name
                            );
                            out.report(&UNSAFE_LIFECYCLE_WHEN_USAGE, n, call_start(f, n), msg);
                        }
                    }
                }
            }
            K::Binary if f.op_kind(n) == T::Eq => {
                // Kotlin synthetic Java setter on a View (`v.visibility = View.GONE`) is a
                // `UCallExpression` in UAST.
                if self.current().check_ui && is_view_synthetic_setter(cx, n) {
                    let msg = format!(
                        "Unsafe View access from finally/catch block inside of `Lifecycle.{}` scope",
                        self.when_name
                    );
                    out.report(&UNSAFE_LIFECYCLE_WHEN_USAGE, n, f.span(n).0, msg);
                }
            }
            _ => {}
        }
        let kids: Vec<u32> = tree.children(n).collect();
        for c in kids {
            self.walk(cx, c, out);
        }
    }
}

/// `LifecycleWhenChecksKt.isLifecycleIsAtLeastMethod`: matches `isAtLeast` declared directly in
/// `androidx.lifecycle.Lifecycle` (note: NOT `androidx.lifecycle.Lifecycle.State`).
fn is_lifecycle_is_at_least_expr(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let e = deparenthesize(f, e);
    let call = match f.tree.k(e) {
        K::Call => e,
        K::DotQualified | K::SafeQualified => match f.tree.last_child(e) {
            Some(sel) if f.tree.k(sel) == K::Call => sel,
            _ => return false,
        },
        _ => return false,
    };
    if callee_name(f, call) != Some(b"isAtLeast") {
        return false;
    }
    let Ok(callees) = cx.callees(call) else { return false };
    !callees.is_empty() && callees.iter().all(|c| c.sig.member && &*c.sig.owner == "androidx.lifecycle.Lifecycle" && &*c.sig.name == "isAtLeast")
}

fn call_receiver_is_view(cx: &mut Typed, call: u32) -> bool {
    if let Some(recv) = cx.sem.call_receiver(call) {
        let t = cx.sem.type_of(recv);
        return ty::fq_of(&t).is_some_and(|fq| cx.is_subclass_of(fq, "android.view.View"));
    }
    let Ok(cands) = cx.sem.call_cands(call) else { return false };
    !cands.is_empty()
        && cands
            .iter()
            .all(|c| c.recv.as_ref().and_then(ty::fq_of).is_some_and(|fq| cx.is_subclass_of(fq, "android.view.View")))
}

fn is_view_synthetic_setter(cx: &mut Typed, bin: u32) -> bool {
    let f = cx.f;
    if f.op_kind(bin) != T::Eq {
        return false;
    }
    let Some(lhs) = f.tree.first_child(bin) else { return false };
    if !matches!(f.tree.k(lhs), K::DotQualified | K::SafeQualified) {
        return false;
    }
    let Some((recv, sel)) = qualified_parts(f, lhs) else { return false };
    if f.tree.k(sel) != K::NameRef {
        return false;
    }
    let recv_ty = cx.sem.type_of(recv);
    let Some(fq) = ty::fq_of(&recv_ty) else { return false };
    if !cx.is_subclass_of(fq, "android.view.View") {
        return false;
    }
    let prop = f.text_str(sel).trim_matches('`');
    let mut setter = String::with_capacity(3 + prop.len());
    setter.push_str("set");
    let mut chars = prop.chars();
    if let Some(first) = chars.next() {
        setter.extend(first.to_uppercase());
        setter.push_str(chars.as_str());
    }
    let (mems, _) = cx.sem.members(&recv_ty, &setter);
    mems.iter().any(|m| m.sig.kind == SigKind::Fun && m.sig.params.len() == 1)
}

fn call_accesses_ui(cx: &mut Typed, call: u32) -> bool {
    let mut v = CheckAccessUiVisitor { found: false, visited: Vec::new(), depth: 0 };
    v.walk(cx, call);
    v.found
}

struct CheckAccessUiVisitor {
    found: bool,
    visited: Vec<u32>,
    depth: u32,
}

impl CheckAccessUiVisitor {
    fn walk(&mut self, cx: &mut Typed, n: u32) {
        if self.found {
            return;
        }
        let f = cx.f;
        let tree = f.tree;
        match tree.k(n) {
            K::Class | K::ObjectDeclaration | K::Fun | K::Property | K::Lambda => return,
            K::Call => {
                if call_receiver_is_view(cx, n) {
                    self.found = true;
                    return;
                }
                if let Ok(callees) = cx.callees(n) {
                    if callees.len() == 1 {
                        if let Some(fun_node) = cx.sem.node_of_sig(&callees[0].sig) {
                            if tree.k(fun_node) == K::Fun && !self.visited.contains(&fun_node) {
                                self.visited.push(fun_node);
                                if self.depth < MAX_INSPECTION_DEPTH {
                                    if let Some(body) = body_block(f, fun_node).or_else(|| body_expression(f, fun_node)) {
                                        self.depth += 1;
                                        self.walk(cx, body);
                                        self.depth -= 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            K::Binary if f.op_kind(n) == T::Eq => {
                if is_view_synthetic_setter(cx, n) {
                    self.found = true;
                    return;
                }
            }
            K::NameRef => {
                if let Some(getter) = cx.getter(n) {
                    if cx.is_subclass_of(&getter.sig.owner, "android.view.View") {
                        self.found = true;
                        return;
                    }
                }
            }
            _ => {}
        }
        if self.found {
            return;
        }
        let kids: Vec<u32> = tree.children(n).collect();
        for c in kids {
            self.walk(cx, c);
            if self.found {
                return;
            }
        }
    }
}

// --- NullSafeMutableLiveData (NonNullableMutableLiveDataDetector) -----------------------------

const LIVE_DATA: &str = "androidx.lifecycle.LiveData";

/// Maps field/property names to their written single type-argument `K::TypeReference` node (if
/// non-nullability can be read from the field declaration or its `MutableLiveData<T>()` call),
/// mirroring `NonNullableMutableLiveDataDetector.typesMap`.
fn collect_livedata_field_types<'a>(f: &'a KtFile<'a>) -> HashMap<&'a [u8], u32> {
    let mut map = HashMap::new();
    let tree = f.tree;
    for n in 0..tree.len() {
        let is_field = match tree.k(n) {
            K::Property => !is_local(f, n),
            K::ValueParameter => {
                f.own_token(n, T::Val).is_some() || f.own_token(n, T::Var).is_some()
            }
            _ => false,
        };
        if !is_field {
            continue;
        }
        let Some(name) = f.name(n) else { continue };
        let type_arg = declared_type(f, n)
            .and_then(|tr| single_type_arg_ref(f, tr))
            .or_else(|| initializer(f, n).and_then(|init| call_single_type_arg_ref(f, init)));
        if let Some(tr) = type_arg {
            map.insert(name, tr);
        }
    }
    map
}

/// If `type_ref` is `Foo<T>` (a single type argument that is a `TypeReference`, not `*`), returns
/// that inner `TypeReference` node.
fn single_type_arg_ref(f: &KtFile, type_ref: u32) -> Option<u32> {
    let tree = f.tree;
    let ut = tree.child(type_ref, K::UserType)?;
    let list = tree.child(ut, K::TypeArgumentList)?;
    let mut projs = tree.children(list).filter(|&c| tree.k(c) == K::TypeProjection);
    let (Some(one), None) = (projs.next(), projs.next()) else { return None };
    tree.child(one, K::TypeReference)
}

/// If `expr` is `Foo<T>(...)` (a `Call` with a single explicit type argument), returns that
/// `TypeReference` node.
fn call_single_type_arg_ref(f: &KtFile, expr: u32) -> Option<u32> {
    let tree = f.tree;
    let e = deparenthesize(f, expr);
    let call = match tree.k(e) {
        K::Call => e,
        K::DotQualified => tree.last_child(e).filter(|&c| tree.k(c) == K::Call)?,
        _ => return None,
    };
    let list = tree.child(call, K::TypeArgumentList)?;
    let mut projs = tree.children(list).filter(|&c| tree.k(c) == K::TypeProjection);
    let (Some(one), None) = (projs.next(), projs.next()) else { return None };
    tree.child(one, K::TypeReference)
}

fn check_null_safe_livedata(cx: &mut Typed, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let mut sites: Vec<(u32, bool)> = Vec::new(); // (node, is_property_assign)
    for n in 0..tree.len() {
        match tree.k(n) {
            K::Call if matches!(callee_name(f, n), Some(b"setValue" | b"postValue")) => {
                sites.push((n, false));
            }
            K::Binary if f.op_kind(n) == T::Eq => {
                if let Some(lhs) = tree.first_child(n) {
                    let is_value = match tree.k(lhs) {
                        K::DotQualified | K::SafeQualified => {
                            qualified_parts(f, lhs).is_some_and(|(_, sel)| tree.k(sel) == K::NameRef && f.text(sel) == b"value")
                        }
                        K::NameRef => f.text(lhs) == b"value",
                        _ => false,
                    };
                    if is_value {
                        sites.push((n, true));
                    }
                }
            }
            _ => {}
        }
    }
    if sites.is_empty() {
        return;
    }
    let types_map = collect_livedata_field_types(f);
    for (site, is_prop_assign) in sites {
        check_livedata_site(cx, site, is_prop_assign, &types_map, out);
    }
}

fn check_livedata_site(cx: &mut Typed, site: u32, is_prop_assign: bool, types_map: &HashMap<&[u8], u32>, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let (recv_expr, recv_ty, arg_expr) = if is_prop_assign {
        let Some(lhs) = tree.first_child(site) else { return };
        let Some(rhs) = tree.last_child(site) else { return };
        if rhs == lhs {
            return;
        }
        let (recv_opt, recv_ty) = match tree.k(lhs) {
            K::DotQualified | K::SafeQualified => {
                let Some((r, _)) = qualified_parts(f, lhs) else { return };
                (Some(r), cx.sem.type_of(r))
            }
            K::NameRef => (None, cx.sem.this_type(lhs)),
            _ => return,
        };
        let Some(fq) = ty::fq_of(&recv_ty) else { return };
        if !cx.is_subclass_of(fq, LIVE_DATA) {
            return;
        }
        // Make sure `setValue` exists in LiveData hierarchy (not a shadowed property on a custom subclass).
        let (mems, complete) = cx.sem.members(&recv_ty, "setValue");
        if !complete || !mems.iter().any(|m| m.sig.kind == SigKind::Fun && cx.is_subclass_of(&m.sig.owner, LIVE_DATA)) {
            return;
        }
        (recv_opt, recv_ty, rhs)
    } else {
        let Ok(callees) = cx.callees(site) else { return };
        if callees.is_empty()
            || !callees.iter().all(|c| {
                c.sig.member
                    && matches!(&*c.sig.name, "setValue" | "postValue")
                    && cx.is_subclass_of(&c.sig.owner, LIVE_DATA)
            })
        {
            return;
        }
        let Some(first_arg) = value_args(f, site).next().and_then(|a| arg_expression(f, a)) else {
            return;
        };
        let (recv_opt, recv_ty) = if let Some(r) = cx.sem.call_receiver(site) {
            (Some(r), cx.sem.type_of(r))
        } else {
            let Ok(cands) = cx.sem.call_cands(site) else { return };
            let Some(first_r) = cands.first().and_then(|c| c.recv.clone()) else { return };
            if !cands.iter().all(|c| c.recv.as_ref() == Some(&first_r)) {
                return;
            }
            (None, first_r)
        };
        (recv_opt, recv_ty, first_arg)
    };

    // Skip generic type definitions: walk nested single type arguments of `recv_ty`; if any is a
    // type parameter (`MutableLiveData<T>`, `MutableLiveData<List<T>>`), return.
    if has_nested_single_type_param(&recv_ty) {
        return;
    }

    // Determine whether the LiveData's type argument is non-nullable, mirroring
    // `NonNullableMutableLiveDataDetector`:
    // - When receiverType has type parameters (e.g. `MutableLiveData<String>`): check local
    //   variable's initializer `MutableLiveData<T>()` call first, then `types_map` (fields).
    // - When receiverType has no type parameters (e.g. `CustomStringLiveData`): walk Kotlin
    //   superclasses to find the first parameterized supertype's type argument.
    let live_data_is_nullable = match &recv_ty {
        Ty::Class { fq, args, .. } => {
            let class_has_tparams = !args.is_empty()
                || cx.sem.class(fq).is_some_and(|c| !cx.sem.class_tparams(&c).is_empty());
            if class_has_tparams {
                let Some(tr) = find_parameterized_livedata_type_ref(cx, recv_expr, types_map) else {
                    return;
                };
                is_nullable_type_ref(f, tr)
            } else {
                let Some(nullable) = superclass_livedata_type_nullable(cx, fq) else { return };
                nullable
            }
        }
        _ => return,
    };

    if live_data_is_nullable {
        return;
    }

    // Check the argument expression: `null` literal vs nullable expression.
    let bare_arg = deparenthesize(f, arg_expr);
    if tree.k(bare_arg) == K::Null {
        out.report(
            &NULL_SAFE_MUTABLE_LIVE_DATA,
            arg_expr,
            f.span(arg_expr).0,
            "Cannot set non-nullable LiveData value to `null`",
        );
        return;
    }

    if is_nullable_livedata_value(cx, arg_expr) {
        out.report(
            &NULL_SAFE_MUTABLE_LIVE_DATA,
            arg_expr,
            f.span(arg_expr).0,
            "Expected non-nullable value",
        );
    }
}

fn has_nested_single_type_param(ty: &Ty) -> bool {
    let mut cur = ty;
    while let Ty::Class { args, .. } = cur {
        if args.len() != 1 {
            break;
        }
        let inner = &args[0].ty;
        if matches!(inner, Ty::Param { .. }) {
            return true;
        }
        cur = inner;
    }
    false
}

fn find_parameterized_livedata_type_ref(cx: &mut Typed, recv_expr: Option<u32>, types_map: &HashMap<&[u8], u32>) -> Option<u32> {
    let f = cx.f;
    let recv = recv_expr.map(|r| deparenthesize(f, r))?;
    if f.tree.k(recv) == K::NameRef {
        let name = f.text(recv);
        if let Val::Local(Local::Var(prop)) = cx.sem.resolve_value(recv, name) {
            if let Some(tr) = initializer(f, prop).and_then(|init| call_single_type_arg_ref(f, init)) {
                return Some(tr);
            }
        }
        // Fallback: `typesMap[variableName]` (class/top-level fields).
        return types_map.get(name).copied();
    }
    // `this.field` or `obj.field`: `getVariableName` takes the selector's name in `typesMap`.
    if matches!(f.tree.k(recv), K::DotQualified | K::SafeQualified) {
        if let Some((_, sel)) = qualified_parts(f, recv) {
            if f.tree.k(sel) == K::NameRef {
                return types_map.get(f.text(sel)).copied();
            }
        }
    }
    None
}

fn is_nullable_type_ref(f: &KtFile, tr: u32) -> bool {
    f.tree.child(tr, K::NullableType).is_some()
}

/// Walks Kotlin superclasses of `fq` (matching `NonNullableMutableLiveDataDetector.getTypeArg`)
/// until it finds one whose superclass is parameterized, returning whether its 1st type argument
/// is nullable. Returns `None` if a non-Kotlin class is hit or the superclass chain is unknown.
fn superclass_livedata_type_nullable(cx: &mut Typed, fq: &str) -> Option<bool> {
    let mut cur = fq.to_string();
    for _ in 0..16 {
        let Cls::Proj(id) = cx.sem.class(&cur)? else { return None };
        let d = cx.sem.w.decl(id);
        if d.kind != DeclKind::Class {
            return None;
        }
        let sup = d.supers.first()?;
        let sup_ty = cx.sem.resolve_text(sup, &cx.sem.decl_ctx(id, false));
        let Ty::Class { fq: sup_fq, args, .. } = sup_ty else { return None };
        if !args.is_empty() {
            return match args[0].ty {
                Ty::Class { null, .. } => Some(null == Null::Nullable),
                Ty::Param { .. } => None,
                _ => None,
            };
        }
        cur = sup_fq.to_string();
    }
    None
}

/// Mirrors `NonNullableMutableLiveDataDetectorKt.isNullable`:
/// - Non-nullable expression type (or smart-cast non-nullable) => `false`.
/// - `UCallExpression`: Kotlin source function with `KtNullableType` return type => `true`;
///   non-suspend library/Java method with nullable return (`@Nullable`) => `true`.
/// - `UReferenceExpression`: local variable/parameter or private/`@JvmField` property whose
///   declared/inferred type is nullable => `true` (non-private Kotlin properties resolve to their
///   getter `PsiMethod`, which lint's `UReferenceExpression` branch does not mark nullable).
/// - All other expression kinds (`if`, `when`, safe-call `?.`, binary, etc.) => `false`.
fn is_nullable_livedata_value(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let expr_ty = cx.sem.type_of(expr);
    if matches!(expr_ty, Ty::Class { null: Null::NotNull, .. }) {
        return false;
    }
    if cx.sem.flow_type(expr).nn == Nn::NotNull {
        return false;
    }
    let bare = deparenthesize(f, expr);
    match tree.k(bare) {
        K::Call => is_nullable_call(cx, bare),
        K::DotQualified => {
            let Some((_, sel)) = qualified_parts(f, bare) else { return false };
            match tree.k(sel) {
                K::Call => is_nullable_call(cx, sel),
                K::NameRef => is_nullable_ref(cx, bare, sel),
                _ => false,
            }
        }
        K::NameRef => is_nullable_ref(cx, bare, bare),
        _ => false,
    }
}

fn is_nullable_call(cx: &mut Typed, call: u32) -> bool {
    let Ok(callees) = cx.callees(call) else { return false };
    if callees.is_empty() {
        return false;
    }
    callees.iter().all(|c| {
        if let Some(id) = c.sig.decl {
            // Kotlin source function: checks if written return type is `KtNullableType`.
            let fs = &cx.sem.w.files[id.0 as usize];
            let d = &fs.decls[id.1 as usize];
            if !matches!(d.ret, Hint::Text(_)) {
                return false;
            }
            matches!(c.sig.ret, Ty::Class { null: Null::Nullable, .. })
        } else {
            // Library/Java method: `!isSuspend && hasAnnotation("org.jetbrains.annotations.Nullable")`.
            if c.sig.flags & flag::SUSPEND != 0 {
                return false;
            }
            cx.own_method_anns(&c.sig)
                .is_some_and(|anns| anns.iter().any(|a| &*a.fq == "org.jetbrains.annotations.Nullable"))
        }
    })
}

fn is_nullable_ref(cx: &mut Typed, whole: u32, name_ref: u32) -> bool {
    let f = cx.f;
    if whole == name_ref {
        let v = cx.sem.resolve_value(name_ref, f.text(name_ref));
        return match v {
            Val::Local(Local::Var(_)) | Val::Local(Local::CtorParam(_)) => {
                let raw = cx.sem.val_type(&v);
                matches!(raw, Ty::Class { null: Null::Nullable, .. })
            }
            Val::Member(m) => {
                if let Some(id) = m.sig.decl {
                    is_nullable_backing_field(cx, id, &m.sig.ret)
                } else {
                    false
                }
            }
            Val::Top(sigs) => {
                sigs.len() == 1
                    && sigs[0].decl.is_some_and(|id| is_nullable_backing_field(cx, id, &sigs[0].ret))
            }
            _ => false,
        };
    }
    // Qualified property reference `obj.prop`
    let Some((recv, sel)) = qualified_parts(f, whole) else { return false };
    let recv_ty = cx.sem.type_of(recv);
    let prop_name = f.text_str(sel).trim_matches('`');
    let (mems, complete) = cx.sem.members(&recv_ty, prop_name);
    if !complete || mems.len() != 1 || mems[0].sig.kind != SigKind::Prop {
        return false;
    }
    mems[0].sig.decl.is_some_and(|id| is_nullable_backing_field(cx, id, &mems[0].sig.ret))
}

fn is_nullable_backing_field(cx: &mut Typed, id: DeclId, ret: &Ty) -> bool {
    if !matches!(ret, Ty::Class { null: Null::Nullable, .. }) {
        return false;
    }
    let flags = cx.sem.w.decl(id).flags;
    let is_field = flags & flag::PRIVATE != 0
        || cx.written_annotations(id).iter().any(|a| &**a == "JvmField" || &**a == "kotlin.jvm.JvmField");
    is_field
}

// --- LifecycleCurrentStateInComposition (ComposableLifecycleCurrentStateDetector) --------------

const LIFECYCLE_FQCN: &str = "androidx.lifecycle.Lifecycle";
const VIEW_MODEL_FQCN: &str = "androidx.lifecycle.ViewModel";

fn check_lifecycle_current_state(cx: &mut Typed, n: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if f.text_str(n).trim_matches('`') != "currentState" {
        return;
    }
    let Some(parent) = tree.parent_of(n) else { return };
    let mem = match tree.k(parent) {
        K::DotQualified | K::SafeQualified if tree.last_child(parent) == Some(n) => {
            let Some(recv) = tree.first_child(parent).filter(|&r| r != n) else { return };
            if tree.k(recv) == K::Super {
                let supers = if let Some(tr) = tree.child(recv, K::TypeReference) {
                    vec![cx.sem.type_of_ref(tr)]
                } else {
                    let Some(cls) = tree.ancestor(recv, &[K::Class, K::ObjectDeclaration]) else { return };
                    let (s, complete) = cx.sem.node_supers(cls);
                    if !complete {
                        return;
                    }
                    s
                };
                let mut found = None;
                for st in &supers {
                    if !matches!(st, Ty::Class { .. }) {
                        continue;
                    }
                    let (mems, complete) = cx.sem.members(st, "currentState");
                    if !complete {
                        return;
                    }
                    if let Some(m) = mems
                        .into_iter()
                        .find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0)
                    {
                        found = Some(m);
                        break;
                    }
                }
                let Some(m) = found else { return };
                m
            } else {
                if !matches!(cx.sem.qualifier(recv), crate::sem::infer::Qual::Value) {
                    return;
                }
                let t = cx.sem.type_of(recv);
                if !matches!(t, Ty::Class { .. }) {
                    return;
                }
                let (mems, complete) = cx.sem.members(&t, "currentState");
                if !complete {
                    return;
                }
                let Some(m) = mems
                    .into_iter()
                    .find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0)
                else {
                    return;
                };
                m
            }
        }
        K::DotQualified | K::SafeQualified | K::Call | K::CallableRef | K::ValueArgumentName => return,
        _ => match cx.sem.resolve_value(n, b"currentState") {
            Val::Member(m) if m.sig.kind == SigKind::Prop => m,
            _ => return,
        },
    };
    let sig = &mem.sig;
    if let Some(id) = sig.decl {
        // Primary constructor `val` parameter resolves to `KtParameter` in UAST, not `PsiMethod`.
        if cx.sem.w.decl(id).flags & flag::CTOR_PROP != 0 || !sig.member {
            return;
        }
    }
    let owner = sig.owner.clone();
    if !sig.member || super::composable_state_flow_value::inherits(cx, &owner, LIFECYCLE_FQCN) != Some(true) {
        return;
    }
    if super::composable::in_composition(cx, n) != Some(true) {
        return;
    }
    out.report(
        &LIFECYCLE_CURRENT_STATE_IN_COMPOSITION,
        n,
        f.span(n).0,
        "Lifecycle.currentState should not be called within composition",
    );
}

// --- ViewModelConstructorInComposable (ViewModelConstructorInComposableDetector) ---------------

fn check_viewmodel_constructor(cx: &mut Typed, call: u32, out: &mut Sink) {
    if !super::composable::may_be_in_composition(cx.f, call) {
        return;
    }
    let has_vm = match cx.shared().has_view_model.get() {
        Some(&b) => b,
        None => {
            let b = cx.sem.class(VIEW_MODEL_FQCN).is_some();
            let _ = cx.shared().has_view_model.set(b);
            b
        }
    };
    if !has_vm {
        return;
    }
    if super::composable::in_composition(cx, call) != Some(true) {
        return;
    }
    let is_vm_ctor = match cx.callees_rc(call) {
        Ok(callees) if !callees.is_empty() => callees.iter().all(|c| {
            if c.sig.kind != SigKind::Ctor {
                return false;
            }
            let owner = c.sig.owner.clone();
            super::composable_state_flow_value::inherits(cx, &owner, VIEW_MODEL_FQCN) == Some(true)
        }),
        Err(_) => is_inner_viewmodel_ctor(cx, call),
        _ => false,
    };
    if !is_vm_ctor {
        return;
    }
    let f = cx.f;
    let at = f
        .tree
        .first_child(call)
        .filter(|&c| f.tree.k(c) == K::NameRef)
        .map_or_else(|| f.span(call).0, |c| f.span(c).0);
    out.report(
        &VIEW_MODEL_CONSTRUCTOR_IN_COMPOSABLE,
        call,
        at,
        "Constructing a view model in a composable",
    );
}

/// Handles `outer.InnerVm()` where `InnerVm` is an `inner class` of `outer`'s class (`Sem::call_cands`
/// only looks up function/property members on value receivers, not `inner class` constructors).
fn is_inner_viewmodel_ctor(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let Some(recv) = cx.sem.call_receiver(call) else { return false };
    let Some(name_node) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return false };
    let name = f.text_str(name_node).trim_matches('`');
    let recv_ty = cx.sem.type_of(recv);
    let Some(outer_fq) = ty::fq_of(&recv_ty).map(str::to_string) else { return false };
    let (mems, complete) = cx.sem.members(&recv_ty, name);
    if !complete || !mems.is_empty() {
        return false;
    }
    let inner_fq = format!("{outer_fq}.{name}");
    let is_inner_class = match cx.sem.class(&inner_fq) {
        Some(Cls::Proj(id)) => {
            let d = cx.sem.w.decl(id);
            d.kind == DeclKind::Class && d.flags & flag::INNER != 0
        }
        Some(Cls::Lib(l)) => {
            l.kind == crate::classpath::ClassKind::Class && l.flags & crate::classpath::class_flags::INNER != 0
        }
        None => false,
    };
    is_inner_class && super::composable_state_flow_value::inherits(cx, &inner_fq, VIEW_MODEL_FQCN) == Some(true)
}
