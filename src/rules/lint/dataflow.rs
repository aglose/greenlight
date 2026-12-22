//! Intra-procedural data-flow analyzer matching Android lint's `DataFlowAnalyzer`,
//! `EscapeCheckingDataFlowAnalyzer`, and `TargetMethodDataFlowAnalyzer` over `Typed` / `Sem`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/DataFlowAnalyzer.kt`.
//!
//! Tracks values created by one or more seed expressions (usually `K::Call`s) through local
//! variables, assignments, scope functions (`apply`, `also`, `let`, `run`, `with`, `takeIf`,
//! `takeUnless`), chained self-returning calls (`returnsSelf`), control-flow expressions (`if`,
//! `when`, `try`, `?:`), and wrapper expressions (`(...)`, `!!`, `as`, `label@`, `a.b`), while
//! reporting escapes (`field`, `array`, `argument`, `returns`), receiver calls (`receiver`), and
//! callable references (`method_reference`).
//!
//! Follows greenlight's "unknown is silent" discipline: when resolution fails (`Why::*`) on a
//! tracked value, receiver, or potential target call, `state.uncertain` / `state.failed_resolve`
//! is set so callers never over-report where lint resolves.

use super::types::{LambdaResult, Typed};
use crate::kotlin::{KtFile, Soft, K, T};
use crate::rules::psi;
use crate::sem::infer::{Cand, Val};
use crate::sem::ty::{self, Ty};
use crate::sem::{Local, SigKind};
use std::collections::{HashMap, HashSet};

/// A tracked variable or implicit lambda parameter/receiver inside the analyzed method.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum VarId {
    /// A local `K::Property`, `K::ValueParameter`, or `K::DestructuringEntry` node.
    Node(u32),
    /// The implicit `it` parameter of a `K::Lambda` node.
    It(u32),
    /// The implicit `this` receiver of a scope-function `K::Lambda` node (`apply`, `run`, `with`).
    LambdaThis(u32),
}

/// Resolution result for a `K::NameRef` or `K::This`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResolvedRef {
    Local(VarId),
    Field,
    Other,
    Unknown,
}

/// Mutable tracking state maintained during a `DataFlowAnalyzer` walk.
pub struct FlowState {
    pub initial: Vec<u32>,
    pub instances: HashSet<u32>,
    pub references: HashSet<VarId>,
    pub failed_resolve: bool,
    /// Set when `Sem` could not resolve a tracked expression/call or encountered an unmodeled
    /// construct on a tracked path, so callers stay silent instead of over-reporting.
    pub uncertain: bool,
    /// Scope-function lambdas (`let`, `run`, `with`) whose return value flows back to the call.
    lambda_result_calls: HashMap<u32, u32>,
    /// Scope-function lambdas (`apply`, `also`, `takeIf`, `takeUnless`) whose implicit last
    /// expression returns `Unit` and must NOT be treated as a `returns` escape.
    scope_unit_lambdas: HashSet<u32>,
    /// Scope-function calls already handled by `handle_scope_function_call` (skipped in
    /// `after_visit_call`).
    handled_scope_calls: HashSet<u32>,
    /// Receiver types of tracked `VarId::LambdaThis(lambda)` entries, used to check unqualified
    /// calls inside scope-function lambdas.
    lambda_this_types: HashMap<u32, Ty>,
    /// Simple names of local variables currently in `references`, for quick uncertainty checks.
    tracked_var_names: HashSet<Box<[u8]>>,
}

impl FlowState {
    pub fn new(f: &KtFile, initial: &[u32], initial_vars: &[VarId]) -> Self {
        let mut state = FlowState {
            initial: initial.to_vec(),
            instances: HashSet::new(),
            references: HashSet::new(),
            failed_resolve: false,
            uncertain: false,
            lambda_result_calls: HashMap::new(),
            scope_unit_lambdas: HashSet::new(),
            handled_scope_calls: HashSet::new(),
            lambda_this_types: HashMap::new(),
            tracked_var_names: HashSet::new(),
        };
        for &v in initial_vars {
            state.add_var(f, v);
        }
        for &init in initial {
            state.instances.insert(init);
            match f.tree.k(init) {
                K::Call => {
                    if let Some(p) = skip_parens_up(f, init) {
                        if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && qualified_selector(f, p) == Some(init) {
                            state.instances.insert(p);
                        }
                    }
                }
                K::Property | K::ValueParameter | K::DestructuringEntry => {
                    state.add_var(f, VarId::Node(init));
                }
                _ => {}
            }
        }
        state
    }

    pub fn track_instance(&mut self, node: u32) -> bool {
        self.instances.insert(node)
    }

    pub fn add_var(&mut self, f: &KtFile, var: VarId) -> bool {
        if let VarId::Node(n) = var {
            if let Some(nm) = f.name(n) {
                self.tracked_var_names.insert(unquote(nm).into());
            }
        }
        self.references.insert(var)
    }

    /// Whether `node` is in lint's `instances`: a tracked expression other than a bare reference
    /// (`x`, `this`) to a tracked variable. lint's `if`-block, `when`-branch and `try` handling
    /// look the value up there only.
    pub fn is_tracked_instance(&mut self, cx: &mut Typed, node: u32) -> bool {
        if matches!(cx.f.tree.k(node), K::NameRef | K::This) {
            return self.instances.contains(&node);
        }
        self.is_tracked_expr(cx, node)
    }

    pub fn is_tracked_expr(&mut self, cx: &mut Typed, node: u32) -> bool {
        if self.instances.contains(&node) {
            return true;
        }
        let k = cx.f.tree.k(node);
        if matches!(k, K::NameRef | K::This) {
            match resolve_ref(cx, node) {
                ResolvedRef::Local(v) => return self.references.contains(&v),
                ResolvedRef::Unknown => {
                    if k == K::NameRef {
                        if self.tracked_var_names.contains(unquote(cx.f.text(node))) {
                            self.uncertain = true;
                        }
                    } else if !self.lambda_this_types.is_empty() {
                        self.uncertain = true;
                    }
                }
                ResolvedRef::Field | ResolvedRef::Other => {}
            }
        }
        false
    }
}

/// Callbacks matching lint's `DataFlowAnalyzer` overridable methods.
pub trait DataFlowHandler {
    /// Checked before visiting each node; returning `true` stops the walk (e.g., `targetReached`).
    fn stop(&self) -> bool {
        false
    }

    /// Invoked for every call (other than `initial`) on a tracked receiver.
    fn receiver(&mut self, _cx: &mut Typed, _call: u32) {}

    /// Invoked when a callable reference (`tracked::foo`) has a tracked qualifier.
    fn method_reference(&mut self, _cx: &mut Typed, _callable_ref: u32) {}

    /// Invoked when a tracked value is returned from the enclosing function or non-Unit lambda.
    fn returns(&mut self, _cx: &mut Typed, _ret: u32) {}

    /// Invoked when a tracked value is stored in a field/property or parameter default.
    fn field(&mut self, _cx: &mut Typed, _expr: u32) {}

    /// Invoked when a tracked value is stored into an array element (`arr[i] = tracked`).
    fn array(&mut self, _cx: &mut Typed, _array_access: u32) {}

    /// Invoked when a tracked value is passed as a call argument (or as the receiver of a
    /// non-scope extension function call).
    fn argument(&mut self, _cx: &mut Typed, _call: u32, _arg: u32) {}

    /// Invoked when a property access (`recv.prop`) occurs on a tracked receiver (e.g. a
    /// synthetic Java getter).
    fn property_access(&mut self, _cx: &mut Typed, _qual: u32, _recv: u32, _sel: u32, _state: &mut FlowState) {}

    /// Invoked (after the children are visited) for every assignment `lhs = rhs` or compound
    /// assignment (`lhs += rhs`, ...) in the walk, so a handler can see Kotlin property setters
    /// (`tracked.prop = v`, or `prop = v` inside a scope-function lambda) that UAST models as
    /// synthetic setter calls.
    fn assignment(&mut self, _cx: &mut Typed, _bin: u32, _lhs: u32, _rhs: u32, _state: &mut FlowState) {}

    /// Whether passing tracked `arg` to `call` makes the call's result tracked instead of being
    /// an `argument` (lint's `track(call, reference)` from an overridden `argument`).
    fn argument_tracks(&mut self, _cx: &mut Typed, _call: u32, _arg: u32) -> bool {
        false
    }

    /// Whether passing `arg` to `call` should be ignored rather than triggering `argument`.
    fn ignore_argument(&mut self, cx: &mut Typed, call: u32, _arg: u32) -> bool {
        default_ignore_argument(cx, call)
    }

    /// Whether `returns_self` should ignore `copy`, `clone`, and `to[A-Z]*` methods.
    fn ignore_copies(&self) -> bool {
        true
    }

    /// Whether `call` invoked on a tracked receiver returns the receiver itself (for chaining).
    fn returns_self(&mut self, cx: &mut Typed, call: u32, state: &mut FlowState) -> bool {
        default_returns_self(cx, call, self.ignore_copies(), state)
    }

    /// Invoked when resolution fails on a call or expression in a chain/assignment.
    fn failed_resolve(&mut self, cx: &mut Typed, node: u32, state: &mut FlowState) {
        default_failed_resolve(cx, node, state);
    }
}

/// Equivalent to lint's `EscapeCheckingDataFlowAnalyzer`.
#[derive(Default)]
pub struct EscapeTracker {
    pub escaped: bool,
}

impl DataFlowHandler for EscapeTracker {
    fn field(&mut self, _cx: &mut Typed, _expr: u32) {
        self.escaped = true;
    }

    fn argument(&mut self, _cx: &mut Typed, _call: u32, _arg: u32) {
        self.escaped = true;
    }

    fn returns(&mut self, _cx: &mut Typed, _ret: u32) {
        self.escaped = true;
    }

    fn array(&mut self, _cx: &mut Typed, _array_access: u32) {
        self.escaped = true;
    }
}

/// Specification trait for `TargetMethodTracker` (matching `TargetMethodDataFlowAnalyzer`).
pub trait TargetMethodSpec {
    fn is_target_method_name(&self, name: &[u8]) -> bool;

    /// Returns `Some(true)` if the call or callable ref is definitely a target method, `Some(false)`
    /// if definitely not, or `None` if unresolved/ambiguous.
    fn is_target_method(&self, cx: &mut Typed, name: &[u8], call: Option<u32>, callable_ref: Option<u32>) -> Option<bool>;

    fn ignore_argument(&mut self, cx: &mut Typed, call: u32, arg: u32) -> bool {
        default_ignore_argument(cx, call) || let_unused(arg)
    }

    fn ignore_copies(&self) -> bool {
        true
    }

    fn returns_self(&mut self, cx: &mut Typed, call: u32, state: &mut FlowState) -> bool {
        default_returns_self(cx, call, self.ignore_copies(), state)
    }

    fn property_access(&mut self, _cx: &mut Typed, _qual: u32, _recv: u32, _sel: u32, _state: &mut FlowState) {}

    /// Override to suppress specific `argument` escapes (e.g. `Surface(surfaceTexture)`).
    /// Returns `true` if handled/suppressed, `false` to propagate as a normal escape.
    fn suppress_argument(&mut self, _cx: &mut Typed, _call: u32, _arg: u32) -> bool {
        false
    }
}

fn let_unused(_arg: u32) -> bool {
    false
}

/// Equivalent to lint's `TargetMethodDataFlowAnalyzer`.
pub struct TargetMethodTracker<'s, S: TargetMethodSpec> {
    pub scope: u32,
    pub escape: EscapeTracker,
    pub target_reached: bool,
    pub target_reference: Option<u32>,
    pub unresolved_target: bool,
    pub spec: &'s mut S,
}

impl<'s, S: TargetMethodSpec> TargetMethodTracker<'s, S> {
    pub fn new(scope: u32, spec: &'s mut S) -> Self {
        Self { scope, escape: EscapeTracker::default(), target_reached: false, target_reference: None, unresolved_target: false, spec }
    }
}

impl<S: TargetMethodSpec> DataFlowHandler for TargetMethodTracker<'_, S> {
    fn stop(&self) -> bool {
        self.target_reached
    }

    fn field(&mut self, cx: &mut Typed, expr: u32) {
        self.escape.field(cx, expr);
    }

    fn array(&mut self, cx: &mut Typed, array_access: u32) {
        self.escape.array(cx, array_access);
    }

    fn returns(&mut self, cx: &mut Typed, ret: u32) {
        self.escape.returns(cx, ret);
    }

    fn argument(&mut self, cx: &mut Typed, call: u32, arg: u32) {
        if !self.spec.suppress_argument(cx, call, arg) {
            self.escape.argument(cx, call, arg);
        }
    }

    fn ignore_argument(&mut self, cx: &mut Typed, call: u32, arg: u32) -> bool {
        self.spec.ignore_argument(cx, call, arg)
    }

    fn ignore_copies(&self) -> bool {
        self.spec.ignore_copies()
    }

    fn returns_self(&mut self, cx: &mut Typed, call: u32, state: &mut FlowState) -> bool {
        self.spec.returns_self(cx, call, state)
    }

    fn property_access(&mut self, cx: &mut Typed, qual: u32, recv: u32, sel: u32, state: &mut FlowState) {
        self.spec.property_access(cx, qual, recv, sel, state);
    }

    fn receiver(&mut self, cx: &mut Typed, call: u32) {
        if self.target_reached {
            return;
        }
        let Some(name) = psi::callee_name(cx.f, call) else { return };
        let name = unquote(name);
        if !self.spec.is_target_method_name(name) {
            return;
        }
        match self.spec.is_target_method(cx, name, Some(call), None) {
            Some(true) => {
                self.target_reached = true;
                self.target_reference = Some(call);
            }
            Some(false) => {}
            None => {
                self.unresolved_target = true;
            }
        }
    }

    fn method_reference(&mut self, cx: &mut Typed, callable_ref: u32) {
        if self.target_reached {
            return;
        }
        let Some(name) = callable_ref_name(cx.f, callable_ref) else { return };
        let name = unquote(name);
        if !self.spec.is_target_method_name(name) {
            return;
        }
        match self.spec.is_target_method(cx, name, None, Some(callable_ref)) {
            Some(true) => {
                struct RefCallTracker<'a> {
                    target_reached: &'a mut bool,
                    target_reference: &'a mut Option<u32>,
                    escape: EscapeTracker,
                }
                impl DataFlowHandler for RefCallTracker<'_> {
                    fn stop(&self) -> bool {
                        *self.target_reached
                    }
                    fn receiver(&mut self, _cx: &mut Typed, call: u32) {
                        *self.target_reference = Some(call);
                        *self.target_reached = true;
                    }
                    fn field(&mut self, cx: &mut Typed, expr: u32) {
                        self.escape.field(cx, expr);
                    }
                    fn array(&mut self, cx: &mut Typed, arr: u32) {
                        self.escape.array(cx, arr);
                    }
                    fn returns(&mut self, cx: &mut Typed, ret: u32) {
                        self.escape.returns(cx, ret);
                    }
                    fn argument(&mut self, cx: &mut Typed, call: u32, arg: u32) {
                        self.escape.argument(cx, call, arg);
                    }
                }
                let mut tracker = RefCallTracker {
                    target_reached: &mut self.target_reached,
                    target_reference: &mut self.target_reference,
                    escape: EscapeTracker::default(),
                };
                let sub = analyze(cx, self.scope, &[callable_ref], &mut tracker);
                if tracker.escape.escaped {
                    self.escape.escaped = true;
                }
                if sub.failed_resolve || sub.uncertain {
                    self.unresolved_target = true;
                }
            }
            Some(false) => {}
            None => {
                self.unresolved_target = true;
            }
        }
    }
}

/// Outcome of `is_missing_target`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetResult {
    pub missing: bool,
    pub target_reference: Option<u32>,
    pub escaped: bool,
}

/// Runs `TargetMethodTracker` over `scope` (normally `enclosing_method(f, initial)`).
/// Returns `None` if resolution failed/was uncertain so callers stay silent (no over-reports).
pub fn is_missing_target<S: TargetMethodSpec>(cx: &mut Typed, scope: u32, initial: u32, allow_escape: bool, spec: &mut S) -> Option<TargetResult> {
    let mut tracker = TargetMethodTracker::new(scope, spec);
    let state = analyze(cx, scope, &[initial], &mut tracker);
    if tracker.target_reached {
        return Some(TargetResult { missing: false, target_reference: tracker.target_reference, escaped: tracker.escape.escaped });
    }
    if tracker.escape.escaped && !allow_escape {
        return Some(TargetResult { missing: false, target_reference: None, escaped: true });
    }
    if state.uncertain || tracker.unresolved_target {
        return None;
    }
    if state.failed_resolve && any_possible_target_in_scope(cx, scope, tracker.spec) {
        return Some(TargetResult { missing: false, target_reference: None, escaped: tracker.escape.escaped });
    }
    Some(TargetResult { missing: true, target_reference: None, escaped: tracker.escape.escaped })
}

fn any_possible_target_in_scope<S: TargetMethodSpec>(cx: &mut Typed, scope: u32, spec: &S) -> bool {
    for n in cx.f.tree.descendants(scope) {
        match cx.f.tree.k(n) {
            K::Call => {
                if let Some(name) = psi::callee_name(cx.f, n) {
                    let name = unquote(name);
                    if spec.is_target_method_name(name) && spec.is_target_method(cx, name, Some(n), None) != Some(false) {
                        return true;
                    }
                }
            }
            K::CallableRef => {
                if let Some(name) = callable_ref_name(cx.f, n) {
                    let name = unquote(name);
                    if spec.is_target_method_name(name) && spec.is_target_method(cx, name, None, Some(n)) != Some(false) {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// Runs the data-flow analyzer over `scope` (typically the enclosing `UMethod` node).
pub fn analyze(cx: &mut Typed, scope: u32, initial: &[u32], handler: &mut impl DataFlowHandler) -> FlowState {
    analyze_with_vars(cx, scope, initial, &[], handler)
}

/// Runs the data-flow analyzer over `scope` with explicit initial tracked variable IDs.
pub fn analyze_with_vars(cx: &mut Typed, scope: u32, initial: &[u32], initial_vars: &[VarId], handler: &mut impl DataFlowHandler) -> FlowState {
    let mut state = FlowState::new(cx.f, initial, initial_vars);
    visit_node(cx, scope, scope, handler, &mut state);
    state
}

/// UAST's `getParentOfType(UMethod)`: the nearest non-local function, property accessor, secondary
/// constructor, or non-value-class `init` block. Returns `None` inside non-local property
/// initializers, parameter defaults, or supertype lists.
pub fn enclosing_method(f: &KtFile, n: u32) -> Option<u32> {
    let mut p = Some(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Fun if !psi::is_local(f, a) && f.name(a).is_some() => return Some(a),
            K::PropertyAccessor | K::SecondaryConstructor => return Some(a),
            K::ClassInitializer => {
                let class = f.tree.ancestor(a, &[K::Class, K::ObjectDeclaration])?;
                return (!f.has_modifier(class, Soft::Value)).then_some(a);
            }
            K::Property if !psi::is_local(f, a) => return None,
            K::ValueParameter | K::SuperTypeList | K::File => return None,
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    None
}

// --- Core AST traversal -------------------------------------------------------------------------

fn visit_node(cx: &mut Typed, n: u32, root: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    if h.stop() {
        return;
    }
    let k = cx.f.tree.k(n);
    match k {
        K::Call => {
            visit_call(cx, n, root, h, st);
            return;
        }
        K::CallableRef => {
            if let Some(recv) = callable_ref_receiver(cx.f, n) {
                // Visit children after checking, or visit receiver first so chained expressions work:
                // in `a.b()::foo`, `a.b()` is child 0 and needs post-order first!
                visit_children(cx, n, root, h, st);
                if h.stop() {
                    return;
                }
                if st.is_tracked_expr(cx, recv) {
                    h.method_reference(cx, n);
                }
                return;
            }
        }
        _ => {}
    }

    visit_children(cx, n, root, h, st);
    if h.stop() {
        return;
    }

    match k {
        K::DotQualified | K::SafeQualified => after_qualified(cx, n, h, st),
        K::Parenthesized | K::Labeled | K::Annotated => {
            if let Some(inner) = cx.f.tree.last_child(n).filter(|&c| psi::is_expression(cx.f.tree.k(c))) {
                if st.is_tracked_expr(cx, inner) {
                    st.track_instance(n);
                }
            }
        }
        K::Postfix => {
            if cx.f.op_kind(n) == T::ExclExcl {
                if let Some(op) = cx.f.tree.first_child(n) {
                    if st.is_tracked_expr(cx, op) {
                        st.track_instance(n);
                    }
                }
            }
        }
        K::BinaryWithType => {
            if let Some(op) = cx.f.tree.first_child(n).filter(|&c| psi::is_expression(cx.f.tree.k(c))) {
                if st.is_tracked_expr(cx, op) {
                    st.track_instance(n);
                }
            }
        }
        K::Property => {
            if psi::is_local(cx.f, n) {
                if let Some(init) = psi::initializer(cx.f, n) {
                    let inner = skip_parens_down(cx.f, init);
                    if st.is_tracked_expr(cx, inner) {
                        st.add_var(cx.f, VarId::Node(n));
                    }
                }
            }
        }
        K::Binary => after_binary(cx, n, h, st),
        K::If => after_if(cx, n, st),
        K::When => after_when(cx, n, st),
        K::Try => after_try(cx, n, st),
        K::Return => after_return(cx, n, h, st),
        K::Fun | K::PropertyAccessor => after_expression_body(cx, n, h, st),
        K::Lambda => after_lambda(cx, n, h, st),
        K::ValueParameter => {
            // Parameter default value (`fun f(x: T = make())`): UAST `visitMethod` treats tracked
            // parameter defaults as escaping to a field.
            if let Some(def) = value_param_default(cx.f, n) {
                let inner = skip_parens_down(cx.f, def);
                if st.is_tracked_expr(cx, inner) {
                    h.field(cx, inner);
                }
            }
        }
        K::ConstructorDelegationCall => {
            for va in psi::value_args(cx.f, n) {
                if let Some(arg) = psi::arg_expression(cx.f, va) {
                    if st.is_tracked_expr(cx, arg) && !h.ignore_argument(cx, n, arg) {
                        h.argument(cx, n, arg);
                    }
                }
            }
        }
        _ => {}
    }
}

fn visit_children(cx: &mut Typed, n: u32, root: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    let children: Vec<u32> = cx.f.tree.children(n).collect();
    for c in children {
        visit_node(cx, c, root, h, st);
        if h.stop() {
            return;
        }
    }
}

fn visit_call(cx: &mut Typed, call: u32, root: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    // Visit value arguments before checking scope functions so `with(make().setA()) { ... }` sees
    // `make().setA()` already tracked before entering the lambda!
    let children: Vec<u32> = cx.f.tree.children(call).collect();

    let is_scope = is_potential_scope_call(cx.f, call);
    if !is_scope {
        handle_visit_call(cx, call, h, st);
        if h.stop() {
            return;
        }
        for c in children {
            visit_node(cx, c, root, h, st);
            if h.stop() {
                return;
            }
        }
    } else {
        let lam_node = last_lambda_arg(cx.f, call);
        let lam_arg_root = lam_node.and_then(|l| {
            let mut cur = l;
            while let Some(p) = cx.f.tree.parent_of(cur) {
                if p == call || cx.f.tree.k(p) == K::ValueArgumentList {
                    return Some(cur);
                }
                cur = p;
            }
            None
        });
        for &c in &children {
            if Some(c) == lam_arg_root {
                continue;
            }
            if cx.f.tree.k(c) == K::ValueArgumentList {
                for vc in cx.f.tree.children(c).collect::<Vec<_>>() {
                    if Some(vc) != lam_arg_root {
                        visit_node(cx, vc, root, h, st);
                        if h.stop() {
                            return;
                        }
                    }
                }
            } else {
                visit_node(cx, c, root, h, st);
                if h.stop() {
                    return;
                }
            }
        }
        if handle_scope_function_call(cx, call, h, st) {
            st.handled_scope_calls.insert(call);
        } else {
            handle_visit_call(cx, call, h, st);
            if h.stop() {
                return;
            }
        }
        if let Some(la) = lam_arg_root {
            visit_node(cx, la, root, h, st);
            if h.stop() {
                return;
            }
        }
    }

    if h.stop() {
        return;
    }
    after_call(cx, call, h, st);
}

fn handle_visit_call(cx: &mut Typed, call: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    match tracked_receiver(cx, call, st) {
        TrackedRecv::Tracked(explicit_recv) => {
            if !st.initial.contains(&call) {
                h.receiver(cx, call);
                if h.stop() {
                    return;
                }
            }
            if h.returns_self(cx, call, st) {
                st.track_instance(call);
            }
            match is_extension_call(cx, call) {
                Some(true) => {
                    let arg_node = explicit_recv.unwrap_or(call);
                    h.argument(cx, call, arg_node);
                }
                Some(false) => {}
                None => {
                    st.uncertain = true;
                }
            }
        }
        TrackedRecv::Unknown => {
            st.uncertain = true;
        }
        TrackedRecv::None => {}
    }
}

fn after_call(cx: &mut Typed, call: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    if st.handled_scope_calls.contains(&call) {
        return;
    }
    for va in psi::value_args(cx.f, call) {
        if let Some(arg) = psi::arg_expression(cx.f, va) {
            if st.is_tracked_expr(cx, arg) && !h.ignore_argument(cx, call, arg) {
                if h.argument_tracks(cx, call, arg) {
                    st.track_instance(call);
                    continue;
                }
                h.argument(cx, call, arg);
                if h.stop() {
                    return;
                }
            }
        }
    }
    // Note: trailing lambda arguments are `K::Lambda`s; they don't carry a tracked value directly
    // unless a reference/instance was somehow tracked, which cannot happen for a lambda literal.
}

fn after_qualified(cx: &mut Typed, qual: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    let Some((recv, sel)) = psi::qualified_parts(cx.f, qual) else { return };
    if st.is_tracked_expr(cx, sel) {
        st.track_instance(qual);
    } else if cx.f.tree.k(sel) == K::NameRef && st.is_tracked_expr(cx, recv) && !is_assignment_lhs(cx.f, qual) {
        h.property_access(cx, qual, recv, sel, st);
    }
}

fn after_binary(cx: &mut Typed, bin: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    let op = cx.f.op_kind(bin);
    if op == T::Elvis {
        let mut kids = cx.f.tree.children(bin).filter(|&c| cx.f.tree.k(c) != K::OperationRef);
        if let (Some(l), Some(r)) = (kids.next(), kids.next()) {
            if st.is_tracked_expr(cx, l) || st.is_tracked_expr(cx, r) {
                st.track_instance(bin);
            }
        }
        return;
    }
    if matches!(op, T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq) {
        if let (Some(lhs), Some(rhs)) = (cx.f.tree.first_child(bin), cx.f.tree.last_child(bin)) {
            h.assignment(cx, bin, lhs, rhs, st);
        }
    }
    if op != T::Eq {
        return;
    }
    let Some(lhs) = cx.f.tree.first_child(bin) else { return };
    let Some(rhs) = cx.f.tree.last_child(bin) else { return };
    clear_lhs_variable(cx, bin, lhs, st);
    if st.is_tracked_expr(cx, rhs) {
        add_assignment_references(cx, lhs, rhs, h, st);
    }
}

/// Clears `lhs` from `st.references` when reassigned in the same block as `initial` (after it),
/// or inside a nested block without any subsequent reference in `initial`'s enclosing block/if.
fn clear_lhs_variable(cx: &mut Typed, bin: u32, lhs: u32, st: &mut FlowState) {
    let lhs_down = skip_parens_down(cx.f, lhs);
    if cx.f.tree.k(lhs_down) != K::NameRef {
        return;
    }
    let ResolvedRef::Local(lhs_var) = resolve_ref(cx, lhs_down) else { return };
    if !st.references.contains(&lhs_var) {
        return;
    }
    if let VarId::Node(n) = lhs_var {
        if st.initial.contains(&n) {
            return;
        }
    }
    let Some(assign_parent) = skip_parens_up(cx.f, bin) else { return };
    if cx.f.tree.k(assign_parent) != K::Block {
        return;
    }
    if st.initial.len() != 1 {
        return;
    }
    let seed = skip_parens_down(cx.f, st.initial[0]);
    if cx.f.span(bin).0 < cx.f.span(seed).0 {
        return;
    }
    // Find enclosing Block or If of `seed`.
    let Some(seed_scope) = cx.f.tree.ancestor(seed, &[K::Block, K::If]) else { return };
    if seed_scope == assign_parent {
        st.references.remove(&lhs_var);
    } else if is_strict_descendant(cx.f, assign_parent, seed_scope) {
        // Check if `lhs_var` is referenced anywhere inside `seed_scope` after `bin`.
        let after_pos = cx.f.span(bin).1;
        let mut referenced_later = false;
        for d in cx.f.tree.descendants(seed_scope) {
            if cx.f.span(d).0 > after_pos && cx.f.tree.k(d) == K::NameRef {
                if resolve_ref(cx, d) == ResolvedRef::Local(lhs_var) {
                    referenced_later = true;
                    break;
                }
            }
        }
        if !referenced_later {
            st.references.remove(&lhs_var);
        }
    }
}

fn add_assignment_references(cx: &mut Typed, lhs: u32, rhs: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    let lhs = skip_parens_down(cx.f, lhs);
    match cx.f.tree.k(lhs) {
        K::ArrayAccess => h.array(cx, lhs),
        K::NameRef => match resolve_ref(cx, lhs) {
            ResolvedRef::Local(v) => {
                st.add_var(cx.f, v);
            }
            ResolvedRef::Field => h.field(cx, rhs),
            ResolvedRef::Unknown => st.uncertain = true,
            ResolvedRef::Other => {}
        },
        K::DotQualified | K::SafeQualified => {
            // In an `init`, lint takes `this.m` for the constructor's parameter `m`.
            let sel = qualified_selector(cx.f, lhs);
            if sel.is_some_and(|sel| matches!(resolve_ref(cx, sel), ResolvedRef::Local(_))) {
                st.uncertain = true;
            }
            h.field(cx, rhs);
        }
        _ => {}
    }
}

fn after_if(cx: &mut Typed, if_node: u32, st: &mut FlowState) {
    for kind in [K::Then, K::Else] {
        let Some(branch) = cx.f.tree.child(if_node, kind) else { continue };
        let Some(expr) = cx.f.tree.last_child(branch) else { continue };
        // lint's `afterVisitIfExpression`: a bare branch may be a tracked instance or a simple name
        // referencing a tracked variable (not `this`); a block's last expression must be an instance.
        let tracked = if cx.f.tree.k(expr) == K::Block {
            cx.f.tree.last_child(expr).is_some_and(|last| st.is_tracked_instance(cx, last))
        } else if cx.f.tree.k(expr) == K::This {
            st.is_tracked_instance(cx, expr)
        } else {
            st.is_tracked_expr(cx, expr)
        };
        if tracked {
            st.track_instance(if_node);
            return;
        }
    }
}

fn after_when(cx: &mut Typed, when_node: u32, st: &mut FlowState) {
    for entry in cx.f.tree.children(when_node).filter(|&c| cx.f.tree.k(c) == K::WhenEntry) {
        let Some(body) = when_body(cx.f, entry) else { continue };
        let value = if cx.f.tree.k(body) == K::Block { cx.f.tree.last_child(body) } else { Some(body) };
        // lint's `afterVisitYieldExpression` / `afterVisitSwitchClauseExpression` look the branch
        // value up in `instances` only (see `is_tracked_instance`).
        let tracked = value.is_some_and(|v| st.is_tracked_instance(cx, v));
        if tracked {
            st.track_instance(when_node);
            return;
        }
    }
}

fn after_try(cx: &mut Typed, try_node: u32, st: &mut FlowState) {
    let check_block = |cx: &mut Typed, b: u32, st: &mut FlowState| {
        cx.f.tree.last_child(b).is_some_and(|last| st.is_tracked_instance(cx, last))
    };
    if let Some(try_block) = cx.f.tree.child(try_node, K::Block) {
        if check_block(cx, try_block, st) {
            st.track_instance(try_node);
            return;
        }
    }
    for c in cx.f.tree.children(try_node).filter(|&c| cx.f.tree.k(c) == K::Catch) {
        if let Some(cb) = cx.f.tree.child(c, K::Block) {
            if check_block(cx, cb, st) {
                st.track_instance(try_node);
                return;
            }
        }
    }
}

fn after_return(cx: &mut Typed, ret: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    let Some(expr) = cx.f.tree.children(ret).find(|&c| psi::is_expression(cx.f.tree.k(c))) else { return };
    let expr = skip_parens_down(cx.f, expr);
    if !st.is_tracked_expr(cx, expr) {
        return;
    }
    if let Some(q) = cx.f.tree.child(ret, K::LabelQualifier) {
        let label = unquote(cx.f.text(q).strip_prefix(b"@").unwrap_or(cx.f.text(q)));
        if let Some(target_lam) = find_labelled_lambda(cx.f, ret, label) {
            if let Some(&scope_call) = st.lambda_result_calls.get(&target_lam) {
                st.track_instance(scope_call);
                return;
            }
            if st.scope_unit_lambdas.contains(&target_lam) {
                return;
            }
        }
    }
    h.returns(cx, ret);
}

/// An expression body (`fun f() = make()`, `get() = make()`): UAST wraps it in an implicit
/// `UReturnExpression` whatever the function's type, so a tracked body value is returned.
fn after_expression_body(cx: &mut Typed, fun: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    if psi::body_block(cx.f, fun).is_some() {
        return;
    }
    let Some(body) = psi::body_expression(cx.f, fun) else { return };
    let body = skip_parens_down(cx.f, body);
    if st.is_tracked_expr(cx, body) {
        h.returns(cx, body);
    }
}

fn after_lambda(cx: &mut Typed, lam: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) {
    let Some(lit) = cx.f.tree.child(lam, K::FunctionLiteral) else { return };
    let Some(block) = cx.f.tree.child(lit, K::Block) else { return };
    let Some(last) = cx.f.tree.last_child(block) else { return };
    if cx.f.tree.k(last) == K::Return || !psi::is_expression(cx.f.tree.k(last)) {
        return;
    }
    // Non-expression statements in Kotlin (`val`, `for`, `while`, `=`) are Unit, not values.
    let last_down = skip_parens_down(cx.f, last);
    if matches!(cx.f.tree.k(last_down), K::Property | K::For | K::While | K::DoWhile)
        || (cx.f.tree.k(last_down) == K::Binary && cx.f.op_kind(last_down) == T::Eq)
    {
        return;
    }
    if !st.is_tracked_expr(cx, last_down) {
        return;
    }
    if let Some(&scope_call) = st.lambda_result_calls.get(&lam) {
        st.track_instance(scope_call);
        return;
    }
    if st.scope_unit_lambdas.contains(&lam) {
        return;
    }
    match cx.lambda_result(lam) {
        Some(LambdaResult::Unit) => {}
        Some(LambdaResult::Value) => h.returns(cx, last),
        Some(LambdaResult::SamConstructor) => match sam_ctor_lambda_result(cx, lam) {
            Some(true) => {}
            Some(false) => h.returns(cx, last),
            None => st.uncertain = true,
        },
        Some(LambdaResult::Suspend) | None => st.uncertain = true,
    }
}

/// Checks if a `SamConstructor` lambda returns `Unit` (`Some(true)`), a value (`Some(false)`),
/// or unknown (`None`).
fn sam_ctor_lambda_result(cx: &mut Typed, lam: u32) -> Option<bool> {
    let p = skip_parens_up(cx.f, lam)?;
    let call = match cx.f.tree.k(p) {
        K::LambdaArgument => cx.f.tree.parent_of(p)?,
        K::ValueArgument => cx.f.tree.parent_of(cx.f.tree.parent_of(p)?)?,
        _ => return None,
    };
    if cx.f.tree.k(call) != K::Call {
        return None;
    }
    let cands = cx.sem.call_cands(call).ok()?;
    if cands.is_empty() {
        return None;
    }
    let mut agreed: Option<bool> = None;
    for c in &cands {
        let p0 = c.sig.params.first()?;
        let (_, _, ret) = ty::fn_parts(&p0.ty)?;
        let is_unit = ty::is_class(ret, "kotlin.Unit");
        match agreed {
            None => agreed = Some(is_unit),
            Some(prev) if prev != is_unit => return None,
            _ => {}
        }
    }
    agreed
}

// --- Scope functions ----------------------------------------------------------------------------

fn is_potential_scope_call(f: &KtFile, call: u32) -> bool {
    matches!(
        psi::callee_name(f, call).map(unquote),
        Some(b"apply" | b"also" | b"let" | b"run" | b"with" | b"takeIf" | b"takeUnless")
    )
}

fn is_kotlin_stdlib_scope_fn(cx: &mut Typed, call: u32) -> Option<bool> {
    let Ok(cands) = cx.sem.call_cands(call) else { return None };
    if cands.is_empty() {
        return None;
    }
    let all_stdlib = cands.iter().all(|c| !c.sig.member && &*c.sig.owner == "kotlin" && c.sig.decl.is_none());
    if all_stdlib {
        return Some(true);
    }
    let none_stdlib = cands.iter().all(|c| c.sig.member || &*c.sig.owner != "kotlin" || c.sig.decl.is_some());
    if none_stdlib {
        Some(false)
    } else {
        None
    }
}

fn handle_scope_function_call(cx: &mut Typed, call: u32, h: &mut impl DataFlowHandler, st: &mut FlowState) -> bool {
    let Some(name) = psi::callee_name(cx.f, call).map(unquote) else { return false };
    let is_it = matches!(name, b"let" | b"also" | b"takeIf" | b"takeUnless");
    let is_this = matches!(name, b"with" | b"apply" | b"run");
    if !is_it && !is_this {
        return false;
    }
    match is_kotlin_stdlib_scope_fn(cx, call) {
        Some(true) => {}
        Some(false) => return false,
        None => {
            let subject = psi::value_args(cx.f, call).next().filter(|_| name == b"with").and_then(|a| psi::arg_expression(cx.f, a));
            let given = subject.is_some_and(|e| {
                let e = skip_parens_down(cx.f, e);
                st.is_tracked_expr(cx, e)
            });
            if given || matches!(tracked_receiver(cx, call, st), TrackedRecv::Tracked(_) | TrackedRecv::Unknown) {
                st.uncertain = true;
            }
            return false;
        }
    }

    let returns_context = matches!(name, b"apply" | b"also" | b"takeIf" | b"takeUnless");
    let returns_lambda_result = matches!(name, b"with" | b"let" | b"run");

    // `x.let(::foo)` / `x.also(::foo)`
    if is_it {
        let vargs: Vec<u32> = psi::value_args(cx.f, call).collect();
        if vargs.len() == 1 && cx.f.tree.child(call, K::LambdaArgument).is_none() {
            if let Some(arg_expr) = psi::arg_expression(cx.f, vargs[0]).map(|e| skip_parens_down(cx.f, e)) {
                if cx.f.tree.k(arg_expr) == K::CallableRef {
                    match tracked_receiver(cx, call, st) {
                        TrackedRecv::Tracked(recv) => {
                            h.argument(cx, call, recv.unwrap_or(arg_expr));
                            if returns_context {
                                st.track_instance(call);
                            }
                            return true;
                        }
                        TrackedRecv::Unknown => {
                            st.uncertain = true;
                            return true;
                        }
                        TrackedRecv::None => return true,
                    }
                }
            }
        }
    }

    let Some(lambda) = last_lambda_arg(cx.f, call) else { return false };

    let mut track_it = false;
    let mut track_this = false;
    let mut recv_ty: Option<Ty> = None;

    if cx.sem.call_receiver(call).is_none() && name == b"with" {
        let vargs: Vec<u32> = psi::value_args(cx.f, call).collect();
        if !vargs.is_empty() {
            if let Some(arg0) = psi::arg_expression(cx.f, vargs[0]).map(|e| skip_parens_down(cx.f, e)) {
                if st.is_tracked_expr(cx, arg0) {
                    track_this = true;
                    recv_ty = Some(cx.sem.type_of(arg0));
                }
            }
        }
    } else if cx.sem.call_receiver(call).is_none() && name == b"run" && is_extension_call(cx, call) == Some(false) {
        // Top-level `run { ... }`: no receiver, only `returns_lambda_result`.
    } else {
        // No explicit receiver and an implicit receiver that is not a lambda's (a class's or an
        // extension function's `this`, as for `run { }` / `let { }` in a method): lint's
        // `getTrackedReceiver` is null, so the call is not handled as a scope function.
        if cx.sem.call_receiver(call).is_none() {
            let lambda_recv = if name == b"run" && is_extension_call(cx, call) != Some(true) { None } else { implicit_receiver_is_lambda(cx, call) };
            match lambda_recv {
                Some(true) => {}
                Some(false) => return false,
                None => {
                    st.uncertain = true;
                    return false;
                }
            }
        }
        match tracked_receiver(cx, call, st) {
            TrackedRecv::Tracked(explicit_recv) => {
                if is_this {
                    track_this = true;
                    recv_ty = explicit_recv.map(|r| cx.sem.type_of(r)).or_else(|| {
                        let sig = cx.sem.lambda_sig(lambda);
                        if sig.known { sig.recv.clone() } else { None }
                    });
                } else {
                    track_it = true;
                }
            }
            TrackedRecv::Unknown => {
                st.uncertain = true;
            }
            TrackedRecv::None => {}
        }
    }

    if track_it {
        if let Some(lit) = cx.f.tree.child(lambda, K::FunctionLiteral) {
            let has_explicit_params = cx.f.tree.child(lit, K::ValueParameterList).is_some() || cx.f.own_token(lit, T::Arrow).is_some();
            if has_explicit_params {
                if let Some(p) = psi::value_params(cx.f, lit).next() {
                    if cx.f.tree.child(p, K::DestructuringDeclaration).is_some() {
                        st.uncertain = true;
                    } else {
                        st.add_var(cx.f, VarId::Node(p));
                    }
                }
            } else {
                st.add_var(cx.f, VarId::It(lambda));
            }
        }
    }

    if track_this {
        st.add_var(cx.f, VarId::LambdaThis(lambda));
        let lam_ty = cx.sem.lambda_sig(lambda);
        let ty = if lam_ty.known { lam_ty.recv.clone().unwrap_or(Ty::Unknown) } else { recv_ty.unwrap_or(Ty::Unknown) };
        if matches!(ty, Ty::Unknown) {
            st.uncertain = true;
        }
        st.lambda_this_types.insert(lambda, ty);
    }

    if returns_lambda_result {
        st.lambda_result_calls.insert(lambda, call);
    } else if returns_context {
        st.scope_unit_lambdas.insert(lambda);
        if track_it || track_this {
            st.track_instance(call);
        }
    }
    true
}

// --- Receiver & resolution helpers --------------------------------------------------------------

enum TrackedRecv {
    Tracked(Option<u32>),
    None,
    Unknown,
}

fn tracked_receiver(cx: &mut Typed, call: u32, st: &mut FlowState) -> TrackedRecv {
    if let Some(recv) = cx.sem.call_receiver(call) {
        return if st.is_tracked_expr(cx, recv) { TrackedRecv::Tracked(Some(recv)) } else { TrackedRecv::None };
    }
    // Kotlin implicit `invoke()` call on a tracked local variable (e.g. `val f = p::recycle; f()`):
    // UAST represents this as a `UCallExpression` with receiver `f` and method `invoke`.
    if let Some(callee) = cx.f.tree.first_child(call).filter(|&c| cx.f.tree.k(c) == K::NameRef) {
        if st.is_tracked_expr(cx, callee) {
            return TrackedRecv::Tracked(Some(callee));
        }
    }
    if st.lambda_this_types.is_empty() {
        return TrackedRecv::None;
    }
    // Quick check: is `call` lexically inside any tracked `LambdaThis`?
    let mut has_tracked_around = false;
    let mut p = cx.f.tree.parent_of(call);
    while let Some(a) = p {
        if cx.f.tree.k(a) == K::Lambda && st.lambda_this_types.contains_key(&a) {
            has_tracked_around = true;
            break;
        }
        p = cx.f.tree.parent_of(a);
    }
    if !has_tracked_around {
        return TrackedRecv::None;
    }
    let Ok(cands) = cx.sem.call_cands(call) else { return TrackedRecv::Unknown };
    if cands.is_empty() {
        return TrackedRecv::Unknown;
    }
    let Some(first_recv) = &cands[0].recv else {
        return if cands.iter().all(|c| c.recv.is_none()) { TrackedRecv::None } else { TrackedRecv::Unknown };
    };
    if !cands.iter().all(|c| c.recv.as_ref() == Some(first_recv)) || matches!(first_recv, Ty::Unknown) {
        return TrackedRecv::Unknown;
    }
    let cand_recv = first_recv.clone();
    // Walk enclosing implicit receiver scopes from innermost out. The first scope whose receiver
    // type matches `cand_recv` is the one Kotlin chose.
    let mut cur = cx.f.tree.parent_of(call);
    while let Some(a) = cur {
        match cx.f.tree.k(a) {
            K::Lambda => {
                let sig = cx.sem.lambda_sig(a);
                if !sig.known {
                    return TrackedRecv::Unknown;
                }
                if let Some(ref r_ty) = sig.recv {
                    if *r_ty == cand_recv {
                        return if st.references.contains(&VarId::LambdaThis(a)) {
                            TrackedRecv::Tracked(None)
                        } else {
                            TrackedRecv::None
                        };
                    }
                }
            }
            K::Fun => {
                if let Some(tr) = psi::receiver_type(cx.f, a) {
                    let r_ty = cx.sem.type_of_ref(tr);
                    if matches!(r_ty, Ty::Unknown) || r_ty == cand_recv {
                        return if matches!(r_ty, Ty::Unknown) { TrackedRecv::Unknown } else { TrackedRecv::None };
                    }
                }
            }
            K::Class | K::ObjectDeclaration | K::EnumEntry => {
                let r = cx.sem.class_recv(a);
                if matches!(r.ty, Ty::Unknown) {
                    return TrackedRecv::Unknown;
                }
                if r.ty == cand_recv {
                    return TrackedRecv::None;
                }
                // Check companion object receiver (Kotlin puts companion members in class scope).
                if let Some(body) = cx.f.tree.child(a, K::ClassBody) {
                    if let Some(comp) = cx.f.tree.children(body).find(|&c| cx.f.tree.k(c) == K::ObjectDeclaration && psi::is_companion(cx.f, c)) {
                        let cr = cx.sem.class_recv(comp);
                        if cr.ty == cand_recv {
                            return TrackedRecv::None;
                        }
                    }
                }
            }
            _ => {}
        }
        cur = cx.f.tree.parent_of(a);
    }
    TrackedRecv::None
}

/// Whether the innermost implicit receiver around `call` (the one a generic `T.scope { }` call
/// binds) is a receiver lambda's `this`; `None` where greenlight cannot tell.
fn implicit_receiver_is_lambda(cx: &mut Typed, call: u32) -> Option<bool> {
    let mut cur = cx.f.tree.parent_of(call);
    while let Some(a) = cur {
        match cx.f.tree.k(a) {
            K::Lambda => {
                let sig = cx.sem.lambda_sig(a);
                if !sig.known {
                    return None;
                }
                if sig.recv.is_some() {
                    return Some(true);
                }
            }
            K::Fun if psi::receiver_type(cx.f, a).is_some() => return Some(false),
            K::Class | K::ObjectDeclaration | K::ObjectLiteral | K::EnumEntry => return Some(false),
            _ => {}
        }
        cur = cx.f.tree.parent_of(a);
    }
    None
}

fn is_extension_call(cx: &mut Typed, call: u32) -> Option<bool> {
    let Ok(cands) = cx.sem.call_cands(call) else { return None };
    if cands.is_empty() {
        return None;
    }
    let all_ext = cands.iter().all(|c| c.sig.recv.is_some());
    if all_ext {
        return Some(true);
    }
    let none_ext = cands.iter().all(|c| c.sig.recv.is_none());
    if none_ext {
        return Some(false);
    }
    // Mixed member + extension candidates (e.g. `kotlin.Any.toString` and `kotlin.Any?.toString`):
    // in Kotlin, a member wins on a non-null receiver (`?.` safe call or `Null::NotNull` receiver),
    // while a direct `.` call on a `Null::Nullable` receiver can only invoke the nullable extension.
    if let Some(p) = skip_parens_up(cx.f, call) {
        if cx.f.tree.k(p) == K::SafeQualified && qualified_selector(cx.f, p) == Some(call) {
            return Some(false);
        }
        if cx.f.tree.k(p) == K::DotQualified && qualified_selector(cx.f, p) == Some(call) {
            if let Some((recv, _)) = psi::qualified_parts(cx.f, p) {
                match cx.sem.type_of(recv) {
                    Ty::Class { null: ty::Null::NotNull, .. } => return Some(false),
                    Ty::Class { null: ty::Null::Nullable, .. } => return Some(true),
                    _ => {}
                }
            }
        }
    }
    None
}

pub fn default_ignore_argument(cx: &mut Typed, call: u32) -> bool {
    let Some(name) = psi::callee_name(cx.f, call).map(unquote) else { return false };
    if matches!(name, b"print" | b"println" | b"log") {
        return true;
    }
    if name.len() == 1 {
        if let Some(recv) = cx.sem.call_receiver(call) {
            let recv_down = skip_parens_down(cx.f, recv);
            if cx.f.tree.k(recv_down) == K::NameRef && unquote(cx.f.text(recv_down)) == b"Log" {
                return true;
            }
        }
        if let Ok(cands) = cx.sem.call_cands(call) {
            if !cands.is_empty() && cands.iter().all(|c| c.sig.owner.rsplit('.').next() == Some("Log")) {
                return true;
            }
        }
    }
    false
}

pub fn default_returns_self(cx: &mut Typed, call: u32, ignore_copies: bool, state: &mut FlowState) -> bool {
    let Ok(cands) = cx.sem.call_cands(call) else {
        default_failed_resolve(cx, call, state);
        return false;
    };
    if cands.is_empty() {
        default_failed_resolve(cx, call, state);
        return false;
    }
    if ignore_copies {
        if let Some(name) = psi::callee_name(cx.f, call).map(unquote) {
            if name == b"copy" || name == b"clone" || (name.len() > 2 && name.starts_with(b"to") && name[2].is_ascii_uppercase()) {
                return false;
            }
        }
    }
    let call_ret = cx.sem.type_of(call);
    let mut agreed: Option<bool> = None;
    for cand in &cands {
        let ans = cand_returns_self(cx, cand, &call_ret);
        let Some(b) = ans else {
            state.uncertain = true;
            return false;
        };
        match agreed {
            None => agreed = Some(b),
            Some(prev) if prev != b => {
                state.uncertain = true;
                return false;
            }
            _ => {}
        }
    }
    agreed.unwrap_or(false)
}

fn cand_returns_self(cx: &mut Typed, cand: &Cand, call_ret: &Ty) -> Option<bool> {
    if cand.sig.kind != SigKind::Fun {
        return Some(false);
    }
    // Primitive / Unit / Nothing return types never return `self`.
    let ret_ty = if matches!(cand.sig.ret, Ty::Unknown) || !cand.sig.tparams.is_empty() {
        call_ret.clone()
    } else {
        ty::subst(&cand.sig.ret, &cand.env)
    };
    if let Some(fq) = ty::fq_of(&ret_ty) {
        if matches!(
            fq,
            "kotlin.Boolean"
                | "kotlin.Byte"
                | "kotlin.Short"
                | "kotlin.Int"
                | "kotlin.Long"
                | "kotlin.Char"
                | "kotlin.Float"
                | "kotlin.Double"
                | "kotlin.Unit"
                | "kotlin.Nothing"
        ) {
            return Some(false);
        }
    }

    // Extension function returning its own type parameter (e.g. `fun <T> T.apply(...): T`).
    if let (Some(Ty::Param { name: rn, .. }), Ty::Param { name: rtn, .. }) = (&cand.sig.recv, &cand.sig.ret) {
        if rn == rtn {
            return Some(true);
        }
    }

    let recv_fq: &str = if let Some(recv) = &cand.sig.recv {
        match ty::fq_of(recv) {
            Some(fq) => fq,
            None => {
                // `fun <T : Bound> T.foo(): R` — only returns self if `ret_ty` is the receiver type
                // (or a subtype of it, when `cand.recv` is known).
                if matches!(ret_ty, Ty::Unknown) {
                    return None;
                }
                let Some(c_recv) = cand.recv.as_ref().and_then(ty::fq_of) else { return None };
                let Some(ret_fq) = ty::fq_of(&ret_ty) else { return Some(false) };
                if c_recv == ret_fq {
                    return Some(true);
                }
                if !matches!(c_recv, "java.lang.Object" | "kotlin.Any") {
                    match cx.sem.as_super(&ret_ty, c_recv) {
                        Ok(Some(_)) => return Some(true),
                        Ok(None) => return None,
                        Err(()) => {}
                    }
                }
                return Some(false);
            }
        }
    } else if cand.sig.member {
        &cand.sig.owner
    } else {
        return Some(false);
    };

    if matches!(ret_ty, Ty::Unknown) {
        return None;
    }
    let Some(ret_fq) = ty::fq_of(&ret_ty) else { return Some(false) };
    if ret_fq == recv_fq {
        return Some(true);
    }
    if !matches!(recv_fq, "java.lang.Object" | "kotlin.Any") {
        match cx.sem.as_super(&ret_ty, recv_fq) {
            Ok(Some(_)) => return Some(true),
            Ok(None) => return None,
            Err(()) => {}
        }
    }
    Some(false)
}

pub fn default_failed_resolve(cx: &mut Typed, node: u32, state: &mut FlowState) {
    let f = cx.f;
    let Some(mut cur) = skip_parens_up(f, node) else { return };
    if matches!(f.tree.k(cur), K::DotQualified | K::SafeQualified) {
        if let Some(gp) = skip_parens_up(f, cur) {
            if matches!(f.tree.k(gp), K::DotQualified | K::SafeQualified) {
                state.failed_resolve = true;
                state.uncertain = true;
                return;
            }
        }
    }
    loop {
        match f.tree.k(cur) {
            K::Fun if !psi::is_local(f, cur) && f.name(cur).is_some() => return,
            K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer | K::File => return,
            K::Property => {
                state.failed_resolve = true;
                state.uncertain = true;
                return;
            }
            K::Binary if f.op_kind(cur) == T::Eq => {
                state.failed_resolve = true;
                state.uncertain = true;
                return;
            }
            _ => {}
        }
        let Some(p) = f.tree.parent_of(cur) else { return };
        cur = p;
    }
}

/// Resolves a `K::NameRef` or `K::This` node to a `ResolvedRef`.
pub fn resolve_ref(cx: &mut Typed, node: u32) -> ResolvedRef {
    let f = cx.f;
    match f.tree.k(node) {
        K::NameRef => match cx.sem.resolve_value(node, f.text(node)) {
            // The `m` of `this.m` is no local variable, though one may have that name.
            Val::Local(Local::Var(_) | Local::It(_)) if is_qualified_selector(f, node) => ResolvedRef::Other,
            Val::Local(Local::Var(d) | Local::CtorParam(d)) => ResolvedRef::Local(VarId::Node(d)),
            Val::Local(Local::It(lam)) => ResolvedRef::Local(VarId::It(lam)),
            Val::Local(Local::Field) | Val::Member(_) | Val::NodeMember(_) | Val::Top(_) => ResolvedRef::Field,
            Val::Unknown(_) => ResolvedRef::Unknown,
            _ => ResolvedRef::Other,
        },
        K::This => {
            if let Some(q) = f.tree.child(node, K::LabelQualifier) {
                let label = unquote(f.text(q).strip_prefix(b"@").unwrap_or(f.text(q)));
                return match find_labelled_lambda(f, node, label) {
                    Some(lam) => ResolvedRef::Local(VarId::LambdaThis(lam)),
                    None => ResolvedRef::Other,
                };
            }
            let mut cur = f.tree.parent_of(node);
            while let Some(a) = cur {
                match f.tree.k(a) {
                    K::Lambda => {
                        let sig = cx.sem.lambda_sig(a);
                        if !sig.known {
                            return ResolvedRef::Unknown;
                        }
                        if sig.recv.is_some() {
                            return ResolvedRef::Local(VarId::LambdaThis(a));
                        }
                    }
                    K::Fun if psi::receiver_type(f, a).is_some() => return ResolvedRef::Other,
                    K::Class | K::ObjectDeclaration | K::EnumEntry => return ResolvedRef::Other,
                    _ => {}
                }
                cur = f.tree.parent_of(a);
            }
            ResolvedRef::Other
        }
        _ => ResolvedRef::Other,
    }
}

// --- Small syntax helpers -----------------------------------------------------------------------

fn is_qualified_selector(f: &KtFile, n: u32) -> bool {
    f.tree.parent_of(n).is_some_and(|p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && qualified_selector(f, p) == Some(n))
}

fn unquote(b: &[u8]) -> &[u8] {
    if b.len() >= 2 && b[0] == b'`' && b[b.len() - 1] == b'`' {
        &b[1..b.len() - 1]
    } else {
        b
    }
}

pub fn skip_parens_down(f: &KtFile, mut n: u32) -> u32 {
    while matches!(f.tree.k(n), K::Parenthesized | K::Labeled | K::Annotated) {
        match f.tree.last_child(n).filter(|&c| psi::is_expression(f.tree.k(c))) {
            Some(c) => n = c,
            None => break,
        }
    }
    n
}

fn skip_parens_up(f: &KtFile, mut n: u32) -> Option<u32> {
    loop {
        let p = f.tree.parent_of(n)?;
        if matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated) {
            n = p;
        } else {
            return Some(p);
        }
    }
}

fn qualified_selector(f: &KtFile, qual: u32) -> Option<u32> {
    psi::qualified_parts(f, qual).map(|(_, s)| s)
}

fn is_assignment_lhs(f: &KtFile, node: u32) -> bool {
    let mut cur = node;
    while let Some(p) = f.tree.parent_of(cur) {
        if matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated) {
            cur = p;
        } else {
            return f.tree.k(p) == K::Binary && f.op_kind(p) == T::Eq && f.tree.first_child(p) == Some(cur);
        }
    }
    false
}

fn is_strict_descendant(f: &KtFile, node: u32, ancestor: u32) -> bool {
    let mut cur = f.tree.parent_of(node);
    while let Some(p) = cur {
        if p == ancestor {
            return true;
        }
        cur = f.tree.parent_of(p);
    }
    false
}

fn when_body(f: &KtFile, entry: u32) -> Option<u32> {
    let arrow = f.own_token(entry, T::Arrow)?;
    f.tree.children(entry).find(|&c| f.tree.tok_start[c as usize] > arrow)
}

fn value_param_default(f: &KtFile, param: u32) -> Option<u32> {
    let eq = f.own_token(param, T::Eq)?;
    f.tree.children(param).find(|&c| f.tree.tok_start[c as usize] > eq && psi::is_expression(f.tree.k(c)))
}

fn last_lambda_arg(f: &KtFile, call: u32) -> Option<u32> {
    if let Some(la) = f.tree.child(call, K::LambdaArgument) {
        let e = f.tree.children(la).find(|&c| psi::is_expression(f.tree.k(c)))?;
        let d = skip_parens_down(f, e);
        if f.tree.k(d) == K::Lambda {
            return Some(d);
        }
    }
    let last_arg = psi::value_args(f, call).last().and_then(|a| psi::arg_expression(f, a))?;
    let d = skip_parens_down(f, last_arg);
    (f.tree.k(d) == K::Lambda).then_some(d)
}

fn callable_ref_receiver(f: &KtFile, cref: u32) -> Option<u32> {
    let colon2 = f.own_token(cref, T::ColonColon)?;
    f.tree.children(cref).find(|&c| f.tree.tok_end[c as usize] <= colon2 && psi::is_expression(f.tree.k(c)))
}

fn callable_ref_name<'a>(f: &KtFile<'a>, cref: u32) -> Option<&'a [u8]> {
    let colon2 = f.own_token(cref, T::ColonColon)?;
    f.tree.children(cref).find(|&c| f.tree.tok_start[c as usize] > colon2 && f.tree.k(c) == K::NameRef).map(|c| f.text(c))
}

fn find_labelled_lambda(f: &KtFile, at: u32, label: &[u8]) -> Option<u32> {
    let mut p = f.tree.parent_of(at);
    let mut lambda = None;
    while let Some(a) = p {
        p = f.tree.parent_of(a);
        match f.tree.k(a) {
            K::Class | K::ObjectDeclaration | K::EnumEntry | K::Fun if f.name(a).map(unquote) == Some(label) => return None,
            K::Lambda => lambda = Some(a),
            K::Labeled => {
                let t = f.text(a);
                if t.len() > label.len() && t.starts_with(label) && t[label.len()] == b'@' {
                    return f.tree.last_child(a).filter(|&l| f.tree.k(l) == K::Lambda && Some(l) == lambda);
                }
            }
            K::Call => {
                if let Some(callee) = f.tree.first_child(a) {
                    let t = f.text(callee);
                    let last = unquote(t.rsplit(|&b| b == b'.').next().unwrap_or(t));
                    if last == label {
                        return lambda.filter(|&l| f.tree.parent_of(l).is_some_and(|lp| matches!(f.tree.k(lp), K::LambdaArgument | K::ValueArgument)));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classpath::Classpath;
    use crate::config::Config;
    use crate::kotlin::KtWorkspace;
    use crate::sem::stub::{extract, World};
    use crate::sem::{Cache, Sem};
    use std::path::Path;

    struct DummyTarget {
        target: &'static [u8],
    }

    impl TargetMethodSpec for DummyTarget {
        fn is_target_method_name(&self, name: &[u8]) -> bool {
            name == self.target
        }

        fn is_target_method(&self, cx: &mut Typed, name: &[u8], call: Option<u32>, callable_ref: Option<u32>) -> Option<bool> {
            if name != self.target {
                return Some(false);
            }
            if let Some(call) = call {
                let cands = cx.sem.call_cands(call).ok()?;
                return Some(cands.iter().all(|c| &*c.sig.owner == "test.Builder"));
            }
            if let Some(cref) = callable_ref {
                let recv = callable_ref_receiver(cx.f, cref)?;
                return Some(ty::fq_of(&cx.sem.type_of(recv)) == Some("test.Builder"));
            }
            None
        }
    }

    fn run_target_test(src: &str) -> Option<TargetResult> {
        let cp_path = std::env::var_os("GREENLIGHT_TEST_CLASSPATH").or_else(|| std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH"));
        let entries: Vec<_> = cp_path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| Path::new(l).to_path_buf()).collect())
            .unwrap_or_default();
        let cp = Classpath::open(&entries);
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("Test.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let stub = extract(&f, 0);
        let world = World::build(vec![stub], cp, true);
        let mut sem_cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[0], &mut sem_cache);
        let shared = crate::rules::lint::types::Shared::new(false);
        let cfg = Config::new(".".into());
        let mut lcache = crate::rules::lint::types::Cache::default();
        let mut cx = Typed::new(&mut sem, &shared, &cfg, &mut lcache);

        let make_call = (0..f.tree.len() as u32)
            .find(|&n| f.tree.k(n) == K::Call && psi::callee_name(&f, n) == Some(b"make"))
            .expect("make() call");
        let method = enclosing_method(&f, make_call).expect("enclosing method");
        let mut spec = DummyTarget { target: b"commit" };
        is_missing_target(&mut cx, method, make_call, false, &mut spec)
    }

    const PREAMBLE: &str = "package test
class Builder {
    fun set(x: Int): Builder = this
    fun copy(): Builder = this
    fun toOther(): Builder = this
    fun commit() {}
}
fun interface MyRun { fun run() }
fun make(): Builder = Builder()
fun sink(b: Builder) {}
fun Builder.customExt() {}
";

    #[test]
    fn tracks_direct_and_chained_and_variables() {
        let cases = [
            ("fun f() { make() }", true),
            ("fun f() { make().commit() }", false),
            ("fun f() { make().set(1).commit() }", false),
            ("fun f() { val b = make(); b.set(1).commit() }", false),
            ("fun f() { val b = make().set(1); b.commit() }", false),
            ("fun f() { val b = make().copy(); b.commit() }", true),
            ("fun f() { val b = make().toOther(); b.commit() }", true),
            ("fun f() { var b = make(); b = Builder(); b.commit() }", true),
            ("fun f() { var b: Builder? = null; b = make(); b?.commit() }", false),
            ("fun f(c: Boolean) { var b = make(); if (c) { b = Builder() }; b.commit() }", false),
            ("fun f() { sink(make()) }", false),
            ("fun f() { println(make()) }", true),
            ("fun f(): Builder { return make() }", false),
            ("fun f() { val r = MyRun { make() } }", true),
            ("fun f(cond: Boolean) { val b = if (cond) make() else Builder(); b.commit() }", false),
            // lint looks an `if` block's, a `when` branch's and a `try` block's value up in its
            // `instances` only: a bare reference to a tracked variable does not carry it
            // (lint 9.6 oracle: cleanup/branch_refs, implicit_uri_grant/adversarial).
            ("fun f(cond: Boolean) { val b = if (cond) { val x = make(); x } else Builder(); b.commit() }", true),
            ("fun f(cond: Boolean) { val x = make(); val b = if (cond) x else Builder(); b.commit() }", false),
            ("fun f(cond: Boolean) { val b = when (cond) { true -> make(); false -> Builder() }; b.commit() }", false),
            ("fun f(cond: Boolean) { val x = make(); val b = when (cond) { true -> x; false -> Builder() }; b.commit() }", true),
            ("fun f(cond: Boolean) { val x = make(); val b = when (cond) { true -> (x); false -> Builder() }; b.commit() }", false),
            ("fun f() { val b = try { make() } catch (e: Throwable) { Builder() }; b.commit() }", false),
            ("fun f() { val b = try { val x = make(); x } catch (e: Throwable) { Builder() }; b.commit() }", true),
            ("fun f(a: Builder?) { val b = a ?: make(); b.commit() }", false),
            ("fun f() { make().customExt() }", false),
            ("fun f() { val b = make(); val fnRef = b::commit; fnRef() }", false),
            ("fun f() { val b = make(); val fnRef = b::commit }", true),
            ("fun f() { val b = make(); val fnRef = b::set; fnRef(1) }", true),
        ];
        for (code, expected_missing) in cases {
            let src = format!("{PREAMBLE}\n{code}\n");
            let res = run_target_test(&src).unwrap_or_else(|| panic!("uncertain on: {code}"));
            assert_eq!(res.missing, expected_missing, "failed on: {code} -> {res:?}");
        }
    }

    #[test]
    fn tracks_scope_functions_when_stdlib_present() {
        if std::env::var_os("GREENLIGHT_TEST_CLASSPATH").is_none() && std::env::var_os("GREENLIGHT_TEST_LINT_CLASSPATH").is_none() {
            return;
        }
        let cases = [
            ("fun f() { val r = Runnable { make() } }", true),
            ("fun f() { make().apply { commit() } }", false),
            ("fun f() { make().apply { set(1) } }", true),
            ("fun f() { make().apply { set(1) }.commit() }", false),
            ("fun f() { make().also { it.commit() } }", false),
            ("fun f() { make().also { b -> b.commit() } }", false),
            ("fun f() { make().also { println(it) } }", true),
            ("fun f() { make().let { it.commit() } }", false),
            ("fun f() { val b = make().let { it }; b.commit() }", false),
            ("fun f() { val b = make().run { this }; b.commit() }", false),
            ("fun f() { with(make()) { commit() } }", false),
            ("fun f() { with(make(), { commit() }) }", false),
            ("fun f() { val b = run { make() }; b.commit() }", false),
            ("fun f() { val b: Builder = make().let { return@let it }; b.commit() }", false),
            ("fun f() { val b: Builder = make().let { return@let it } }", true),
            ("fun f() { val b = make(); b.toString() }", true),
            ("fun f() { val b: Builder? = make(); b?.toString() }", true),
            ("fun f() { val b: Builder? = make(); b.toString() }", false),
        ];
        for (code, expected_missing) in cases {
            let src = format!("{PREAMBLE}\n{code}\n");
            let res = run_target_test(&src).unwrap_or_else(|| panic!("uncertain on: {code}"));
            assert_eq!(res.missing, expected_missing, "failed on: {code} -> {res:?}");
        }
        // Unannotated `return@let` leaves `R` unknown in `Sem` (`Value::Nothing`), so `TargetMethodTracker`
        // stays safely silent (`None`) rather than over-reporting.
        let unannotated = format!("{PREAMBLE}\nfun f() {{ val b = make().let {{ return@let it }}; b.commit() }}\n");
        assert!(run_target_test(&unannotated).is_none());
    }
}
