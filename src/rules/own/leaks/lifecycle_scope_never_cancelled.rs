//! A lifecycle component (Activity, Fragment, View, Service, Dialog, ViewModel) that makes its
//! own root scope (`MainScope()`, `CoroutineScope(SupervisorJob() + Dispatchers.Main)`), never
//! cancels it, and starts in it a coroutine that may run for good (it collects a flow, consumes a
//! channel, waits for cancellation, loops `while (true)`, or is a `launchIn`). Nothing cancels such
//! a scope: the coroutine outlives the component and keeps it reachable. Heuristic (the flow may
//! complete; the cycle may be garbage itself), so it runs only when named.
//!
//! Reports a `private val` in the body of a class (not an object, a companion or an anonymous
//! object; not `lateinit`, delegated or `override`) initialized with `kotlinx.coroutines`'
//! `MainScope()` or `CoroutineScope(…)` of a context made only of `Job()`/`SupervisorJob()` with no
//! parent, `Dispatchers.Main`/`Main.immediate`/`Default`/`IO`/`Unconfined`, `CoroutineName(…)` and
//! `CoroutineExceptionHandler(…)`, joined with `+`; where the class is certainly one of those
//! components; and where every reference to the property in the file is the receiver of
//! `launch`/`async`/`produce` or the argument of `launchIn` whose `Job` is thrown away (a kept
//! `Job` may be cancelled: `task = scope.launch { … }` then `task.cancel()`), one of them starting
//! work that may not end (a `while (true)` counts only with no `break`, `return` or `throw` in
//! it). Any other use (`cancel()`, `coroutineContext`, passing it on, a reference through another
//! receiver, one the resolver cannot place) is silent, as are test sources. Names are compared
//! without backticks.
//!
//! Deviations from the reviewed specification:
//! - The message proposes a lifecycle-owned scope only where the class has one: `lifecycleScope`
//!   for an Activity or Dialog that is a `LifecycleOwner` (not `android.app.Activity` itself),
//!   `viewLifecycleOwner.lifecycleScope` for an AndroidX Fragment, `viewModelScope` for a
//!   ViewModel, `findViewTreeLifecycleOwner()?.lifecycleScope` for a View; a Service that is not a
//!   `LifecycleService` and a framework `android.app.Fragment` are told to cancel the scope.
//! - A `Dispatchers` property counts only where `Dispatchers` is `kotlinx.coroutines.Dispatchers`
//!   (a project object of that name is silent).
//! - `Job()` does not resolve (an interface and a function share the name), so a context with
//!   `Job()` is not known and silent; `SupervisorJob()` is. The specification's `PollingService`
//!   positive uses `SupervisorJob()` here, and a `Job()` case is among the negatives.
//! - detekt's `InjectDispatcher` (on by default) may report the `Dispatchers.IO`/`Default` token of
//!   the same initializer: another finding at another column, as the specification notes.

use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::name_b;

pub static META: RuleMeta = RuleMeta {
    id: "LifecycleScopeNeverCancelled",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Cancel coroutine scopes created by lifecycle components, or use the lifecycle-owned scope.",
    rationale: "`CoroutineScope(...)` and `MainScope()` create a root `Job` that nothing cancels automatically. The kotlinx docs say: \"The key part of using a custom `CoroutineScope` is cancelling it at the end of the lifecycle. The `CoroutineScope.cancel` extension function shall be used when the entity launching coroutines is no longer needed.\" They also say: \"on Android, all entities with a lifecycle and all `ViewModel` instances expose a `CoroutineScope`\" (https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines/-coroutine-scope/). A collector started in such a scope keeps the component reachable and keeps running after `onDestroy`. `lifecycleScope` and `viewModelScope` are cancelled for you (https://developer.android.com/topic/libraries/architecture/coroutines).",
    how_to_fix: "In an Activity or Fragment, use `lifecycleScope` (`viewLifecycleOwner.lifecycleScope` for view work in a Fragment), and wrap UI collection in `repeatOnLifecycle(Lifecycle.State.STARTED)`. In a ViewModel, use `viewModelScope`, or pass your scope to the `ViewModel(viewModelScope)` constructor. In a Service, View or Dialog, keep the scope but call `scope.cancel()` in `onDestroy` / `onDetachedFromWindow` / `dismiss`.",
    before: "import android.os.Bundle\nimport android.widget.TextView\nimport androidx.activity.ComponentActivity\nimport kotlinx.coroutines.MainScope\nimport kotlinx.coroutines.flow.MutableStateFlow\nimport kotlinx.coroutines.launch\n\nclass ClockActivity : ComponentActivity() {\n    private val scope = MainScope()\n    private val ticker = MutableStateFlow(\"\")\n    private lateinit var label: TextView\n\n    override fun onCreate(savedInstanceState: Bundle?) {\n        super.onCreate(savedInstanceState)\n        scope.launch { ticker.collect { label.text = it } }\n    }\n}\n",
    after: "import android.os.Bundle\nimport android.widget.TextView\nimport androidx.activity.ComponentActivity\nimport androidx.lifecycle.Lifecycle\nimport androidx.lifecycle.lifecycleScope\nimport androidx.lifecycle.repeatOnLifecycle\nimport kotlinx.coroutines.flow.MutableStateFlow\nimport kotlinx.coroutines.launch\n\nclass ClockActivity : ComponentActivity() {\n    private val ticker = MutableStateFlow(\"\")\n    private lateinit var label: TextView\n\n    override fun onCreate(savedInstanceState: Bundle?) {\n        super.onCreate(savedInstanceState)\n        lifecycleScope.launch {\n            repeatOnLifecycle(Lifecycle.State.STARTED) {\n                ticker.collect { label.text = it }\n            }\n        }\n    }\n}\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const KX: &str = "kotlinx.coroutines";
const LIFECYCLE_OWNER: &str = "androidx.lifecycle.LifecycleOwner";

/// The components, what to call them, the lifecycle-owned scope to use instead (where the class
/// has one: `Some(owner)` names the supertype that gives it) and where to cancel.
struct Component {
    fq: &'static str,
    kind: &'static str,
    scope: &'static str,
    /// The scope is there only for a subtype of this (`""`: always).
    scope_if: &'static str,
    cancel_in: &'static str,
}

const COMPONENTS: &[Component] = &[
    Component { fq: "android.app.Activity", kind: "Activity", scope: "lifecycleScope", scope_if: LIFECYCLE_OWNER, cancel_in: "onDestroy" },
    Component { fq: "androidx.fragment.app.Fragment", kind: "Fragment", scope: "viewLifecycleOwner.lifecycleScope", scope_if: "", cancel_in: "onDestroyView" },
    Component { fq: "android.app.Fragment", kind: "Fragment", scope: "", scope_if: "", cancel_in: "onDestroyView" },
    Component { fq: "android.view.View", kind: "View", scope: "findViewTreeLifecycleOwner()?.lifecycleScope", scope_if: "", cancel_in: "onDetachedFromWindow" },
    Component { fq: "android.app.Service", kind: "Service", scope: "lifecycleScope", scope_if: LIFECYCLE_OWNER, cancel_in: "onDestroy" },
    Component { fq: "android.app.Dialog", kind: "Dialog", scope: "lifecycleScope", scope_if: LIFECYCLE_OWNER, cancel_in: "dismiss" },
    Component { fq: "androidx.lifecycle.ViewModel", kind: "ViewModel", scope: "viewModelScope", scope_if: "", cancel_in: "onCleared" },
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Property]
    }

    fn sem_node(&self, cx: &mut Typed, p: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        // A `private val` in a named class's body, with an initializer.
        let Some(class) = tree.parent_of(p).filter(|&b| tree.k(b) == K::ClassBody).and_then(|b| tree.parent_of(b)).filter(|&c| tree.k(c) == K::Class) else { return };
        if !f.has_modifier(p, Soft::Private) || f.has_modifier(p, Soft::Lateinit) || f.has_modifier(p, Soft::Override) {
            return;
        }
        if f.own_token(p, T::Val).is_none() || tree.child(p, K::PropertyDelegate).is_some() {
            return;
        }
        let Some(name_node) = f.name_node(p) else { return };
        let name = name_b(f.text(name_node));
        let Some(init) = initializer(f, p) else { return };
        let Some(make) = scope_call(f, init) else { return };
        if !is_root_scope(cx, make) || cx.is_test_source() {
            return;
        }
        let Some(class_fq) = cx.sem.class_fq_of_node(class) else { return };
        let class_ty = ty::cls(&class_fq);
        let mut component = None;
        for c in COMPONENTS {
            if ask::is_subtype(cx, &class_ty, c.fq) == Some(true) {
                component = Some(c);
                break;
            }
        }
        let Some(component) = component else { return };
        // Every reference to the property in the class starts a coroutine in it; one may not
        // end.
        let mut forever = false;
        // A private member is seen only in its class (nested classes included).
        for r in tree.descendants(class) {
            if tree.k(r) != K::NameRef || name_b(f.text(r)) != name {
                continue;
            }
            match reference(cx, r, p, class) {
                Ref::Other => continue,
                Ref::Unknown => return,
                Ref::It(e) => match use_of(cx, e) {
                    Some(runs_forever) => forever |= runs_forever,
                    None => return,
                },
            }
        }
        if !forever {
            return;
        }
        let name = String::from_utf8_lossy(name);
        let scope = if component.scope.is_empty() || (!component.scope_if.is_empty() && ask::is_subtype(cx, &class_ty, component.scope_if) != Some(true)) {
            None
        } else {
            Some(component.scope)
        };
        let msg = match scope {
            Some(s) => format!("Scope `{name}` is never cancelled; coroutines it starts outlive this {}. Use `{s}`, or cancel `{name}` in `{}`", component.kind, component.cancel_in),
            None => format!("Scope `{name}` is never cancelled; coroutines it starts outlive this {}. Cancel `{name}` in `{}`", component.kind, component.cancel_in),
        };
        out.report(&META, p, f.span(name_node).0, msg);
    }
}

/// The `MainScope()` / `CoroutineScope(…)` call an initializer is (`kotlinx.coroutines.MainScope()`
/// written out too).
fn scope_call(f: &KtFile, init: u32) -> Option<u32> {
    let tree = f.tree;
    let call = match tree.k(init) {
        K::Call => init,
        K::DotQualified => tree.last_child(init).filter(|&c| tree.k(c) == K::Call)?,
        _ => return None,
    };
    matches!(callee_name(f, call), Some(b"MainScope" | b"CoroutineScope")).then_some(call)
}

/// Whether the call makes a scope with a root job of its own: `MainScope()`, or
/// `CoroutineScope(ctx)` of the known elements only.
fn is_root_scope(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let args: Vec<u32> = value_args(f, call).collect();
    if tree.child(call, K::LambdaArgument).is_some() {
        return false;
    }
    match callee_name(f, call) {
        Some(b"MainScope") => args.is_empty() && ask::calls_fun_in(cx, call, "MainScope", &[KX]) == Some(true),
        Some(b"CoroutineScope") => {
            let [arg] = args.as_slice() else { return false };
            if tree.child(*arg, K::ValueArgumentName).is_some() && ident(f, tree.child(*arg, K::ValueArgumentName).unwrap_or(*arg)) != b"context" {
                return false;
            }
            let Some(ctx) = tree.last_child(*arg) else { return false };
            ask::calls_fun_in(cx, call, "CoroutineScope", &[KX]) == Some(true) && known_context(cx, ctx)
        }
        _ => false,
    }
}

/// Whether a context expression is built, with `+`, only of parentless jobs, `Dispatchers`'
/// properties, `CoroutineName(…)` and `CoroutineExceptionHandler(…)`.
fn known_context(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(e) {
        K::Parenthesized => tree.first_child(e).is_some_and(|c| known_context(cx, c)),
        K::Binary => {
            let (Some(l), Some(op), Some(r)) = (tree.first_child(e), tree.child(e, K::OperationRef), tree.last_child(e)) else { return false };
            ident(f, op) == b"+" && known_context(cx, l) && known_context(cx, r)
        }
        K::Call => match callee_name(f, e) {
            Some(name @ (b"Job" | b"SupervisorJob")) => {
                let name = if name == b"Job" { "Job" } else { "SupervisorJob" };
                value_args(f, e).next().is_none() && tree.child(e, K::LambdaArgument).is_none() && ask::calls_fun_in(cx, e, name, &[KX]) == Some(true)
            }
            Some(b"CoroutineName") => ask::constructs(cx, e, "kotlinx.coroutines.CoroutineName") == Some(true),
            Some(b"CoroutineExceptionHandler") => ask::calls_fun_in(cx, e, "CoroutineExceptionHandler", &[KX]) == Some(true),
            _ => false,
        },
        K::DotQualified => dispatcher(cx, e),
        _ => false,
    }
}

/// `Dispatchers.Main`, `Dispatchers.Main.immediate`, `Dispatchers.Default`, `Dispatchers.IO`,
/// `Dispatchers.Unconfined` (optionally `kotlinx.coroutines.Dispatchers.…`), with `Dispatchers`
/// kotlinx's object.
fn dispatcher(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let (Some(recv), Some(sel)) = (tree.first_child(e), tree.last_child(e)) else { return false };
    if tree.k(sel) != K::NameRef {
        return false;
    }
    // `….Main.immediate`
    if ident(f, sel) == b"immediate" {
        return tree.k(recv) == K::DotQualified && tree.last_child(recv).is_some_and(|m| ident(f, m) == b"Main") && dispatcher(cx, recv);
    }
    if !matches!(ident(f, sel), b"Main" | b"Default" | b"IO" | b"Unconfined") {
        return false;
    }
    let is_dispatchers = match tree.k(recv) {
        K::NameRef => ident(f, recv) == b"Dispatchers",
        K::DotQualified => tree.last_child(recv).is_some_and(|s| ident(f, s) == b"Dispatchers"),
        _ => false,
    };
    is_dispatchers && ask::type_of(cx, recv).is_some_and(|t| ty::is_class(&t, "kotlinx.coroutines.Dispatchers"))
}

enum Ref {
    /// The property, as this expression (the name, or `this.name`).
    It(u32),
    /// Something else of the same name.
    Other,
    /// Not known.
    Unknown,
}

/// What a name reference of the property's name means.
fn reference(cx: &mut Typed, r: u32, prop: u32, class: u32) -> Ref {
    let f = cx.f;
    let tree = f.tree;
    let q = tree.parent_of(r).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified));
    if let Some(q) = q.filter(|&q| tree.last_child(q) == Some(r) && tree.first_child(q) != Some(r)) {
        // `this.name` in the class itself (not in a nested or anonymous class); any other
        // receiver is not known to be this instance.
        let recv = tree.first_child(q).unwrap_or(q);
        if tree.k(recv) == K::This && tree.child(recv, K::LabelQualifier).is_none() && innermost_class(f, r) == Some(class) {
            return Ref::It(q);
        }
        return Ref::Unknown;
    }
    // A callable reference (`::name`), a named argument's name: not a read.
    if tree.parent_of(r).is_some_and(|p| tree.k(p) == K::CallableRef) {
        return Ref::Unknown;
    }
    if tree.parent_of(r).is_some_and(|p| tree.k(p) == K::ValueArgumentName) {
        return Ref::Other;
    }
    // A call of that name (`name()`) is not the property's read unless it is `invoke`d.
    if tree.parent_of(r).is_some_and(|p| tree.k(p) == K::Call && tree.first_child(p) == Some(r)) {
        return Ref::Unknown;
    }
    match cx.sem.resolve_value(r, f.text(r)) {
        // Another member of that name (a nested class's) is someone else's.
        Val::Member(m) => {
            if cx.sem.node_of_sig(&m.sig) == Some(prop) {
                Ref::It(r)
            } else {
                Ref::Other
            }
        }
        Val::Local(_) | Val::Top(_) | Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => Ref::Other,
        Val::NodeMember(n) => {
            if n == prop {
                Ref::It(r)
            } else {
                Ref::Other
            }
        }
        Val::Unknown(_) => Ref::Unknown,
    }
}

/// The class, object or object literal whose code node `n` is in.
fn innermost_class(f: &KtFile, n: u32) -> Option<u32> {
    f.tree.ancestor(n, &[K::Class, K::ObjectDeclaration, K::ObjectLiteral])
}

/// What a use of the property does: `Some(true)` starts a coroutine that may run for good,
/// `Some(false)` one that does not look so; `None`: another use (the scope may be cancelled,
/// handed on, read).
fn use_of(cx: &mut Typed, e: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let p = tree.parent_of(e)?;
    match tree.k(p) {
        // `name.launch { … }`, `name.async { … }`, `name.produce { … }`
        K::DotQualified if tree.first_child(p) == Some(e) => {
            let call = tree.last_child(p).filter(|&c| tree.k(c) == K::Call)?;
            let builder = ask::callees(cx, call, |_, c| {
                Some(c.sig.kind == SigKind::Fun && !c.sig.member && matches!((&*c.sig.owner, &*c.sig.name), (KX, "launch" | "async") | ("kotlinx.coroutines.channels", "produce")))
            })?;
            if !builder {
                return None;
            }
            // A kept `Job` may be cancelled (`task = scope.launch { … }; task.cancel()`).
            if !discarded(f, p) {
                return None;
            }
            let lambda = block_of(f, call)?;
            Some(runs_forever(cx, lambda))
        }
        // `flow.launchIn(name)`
        K::ValueArgument => {
            let list = tree.parent_of(p).filter(|&l| tree.k(l) == K::ValueArgumentList)?;
            let call = tree.parent_of(list).filter(|&c| tree.k(c) == K::Call)?;
            if value_args(f, call).count() != 1 || tree.child(p, K::ValueArgumentName).is_some() {
                return None;
            }
            let whole = tree.parent_of(call).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call)).unwrap_or(call);
            if !discarded(f, whole) {
                return None;
            }
            ask::calls_fun_in(cx, call, "launchIn", &["kotlinx.coroutines.flow"]).filter(|&b| b)
        }
        _ => None,
    }
}

/// Whether an expression's value (a coroutine's `Job`) is thrown away: a statement of a block,
/// not the last one of a block whose value is used (a lambda's, an `if` branch's). A function's,
/// an initializer's or an accessor's block body discards its last statement too.
fn discarded(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    let Some(block) = tree.parent_of(e).filter(|&b| tree.k(b) == K::Block) else { return false };
    if tree.last_child(block) != Some(e) {
        return true;
    }
    tree.parent_of(block).is_some_and(|q| matches!(tree.k(q), K::Fun | K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor))
}

/// The lambda literal a coroutine builder is given as its block (trailing, or the last value
/// argument).
fn block_of(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    if let Some(l) = tree.child(call, K::LambdaArgument) {
        return tree.child(l, K::Lambda);
    }
    value_args(f, call).last().and_then(|a| tree.last_child(a)).filter(|&e| tree.k(e) == K::Lambda)
}

/// Whether a coroutine's block itself (not a coroutine it launches, not a lambda kept or run
/// elsewhere) collects a flow, consumes a channel, waits for cancellation, loops `while (true)`
/// or iterates over a channel.
fn runs_forever(cx: &mut Typed, lambda: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut i = lambda + 1;
    let end = tree.end[lambda as usize];
    while i < end {
        match tree.k(i) {
            K::ObjectLiteral | K::Class | K::ObjectDeclaration | K::Fun => {
                i = tree.end[i as usize];
                continue;
            }
            K::Lambda => {
                if !runs_in_place(cx, i) {
                    i = tree.end[i as usize];
                    continue;
                }
            }
            K::While => {
                if tree.child(i, K::Condition).and_then(|c| tree.first_child(c)).is_some_and(|c| tree.k(c) == K::BoolConst && ident(f, c) == b"true")
                    && !tree.descendants(i).any(|d| matches!(tree.k(d), K::Break | K::Return | K::Throw))
                {
                    return true;
                }
            }
            K::For => {
                if let Some(range) = tree.child(i, K::LoopRange).and_then(|r| tree.first_child(r)) {
                    if ask::expr_is_subtype(cx, range, "kotlinx.coroutines.channels.ReceiveChannel") == Some(true) {
                        return true;
                    }
                }
            }
            K::Call => {
                let waits = ask::callees(cx, i, |_, c| {
                    let s = &c.sig;
                    Some(
                        s.kind == SigKind::Fun
                            && match (&*s.owner, &*s.name, s.member) {
                                ("kotlinx.coroutines.flow", "collect" | "collectLatest" | "collectIndexed", false) => true,
                                ("kotlinx.coroutines.flow.Flow" | "kotlinx.coroutines.flow.SharedFlow" | "kotlinx.coroutines.flow.StateFlow", "collect", true) => true,
                                ("kotlinx.coroutines.channels", "consumeEach", false) => true,
                                (KX, "awaitCancellation", false) => true,
                                _ => false,
                            },
                    )
                });
                if waits == Some(true) {
                    return true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    false
}

/// Whether a lambda runs in place, in the coroutine: the block of `let`, `run`, `with`, `apply`,
/// `also` or `withContext`.
fn runs_in_place(cx: &mut Typed, lambda: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(call) = tree.parent_of(lambda).filter(|&a| tree.k(a) == K::LambdaArgument).and_then(|a| tree.parent_of(a)).filter(|&c| tree.k(c) == K::Call) else { return false };
    ask::callees(cx, call, |_, c| {
        let s = &c.sig;
        Some(s.kind == SigKind::Fun && !s.member && ((&*s.owner == "kotlin" && matches!(&*s.name, "let" | "run" | "with" | "apply" | "also")) || (&*s.owner == KX && &*s.name == "withContext")))
    }) == Some(true)
}
