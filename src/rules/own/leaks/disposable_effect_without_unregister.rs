//! A `DisposableEffect` that registers a callback on something that outlives it (the table in
//! `own::pairs`) and whose every `onDispose { }` is empty: when the composable leaves, or a key
//! changes and the effect restarts, the callback stays registered, and each restart adds one.
//!
//! Reports only where every declaration the call can mean is
//! `androidx.compose.runtime.DisposableEffect`; every `onDispose` in the block is
//! `DisposableEffectScope.onDispose` with an empty lambda (and there is one); the effect itself
//! runs a register call of the table (not in a listener object, a local function or another
//! lambda; `let`/`run`/`with`/`apply`/`also` run in place); none of the pair's undo names
//! appears anywhere in the file; the object registered on outlives the effect; and the callback
//! and the receiver are not handed off (below).
//!
//! Hand-offs are silent: anything that could undo the registration out of sight. The callback
//! must be made at the registration or in a local `val` initialized there (a lambda, an object
//! literal of library supertypes, a library class's constructor, a SAM conversion; not an alias
//! of something made elsewhere, not a project class, which may unregister itself), and every
//! other use of it must be in a library call on it: an argument of any call, the receiver of a
//! call of the project's (`cb.detach(cm)`, also inside a hook or a stored lambda) or of a scope
//! function is a hand-off. An object literal that hands `this` on, or calls a project extension
//! on its implicit `this`, hands itself off. The object registered on (a parameter or a local)
//! must not be given to code of the project's either (`release(cm)`).
//!
//! The object registered on outlives the effect when it is reached, through property reads and
//! getters (`owner.lifecycle`, `ctx.getSystemService(…)`), from a parameter of the enclosing
//! function, from a `CompositionLocal`'s `current`, or from a local `val` (of the function or
//! of the effect) whose initializer is one of those. A `remember { … }`, a constructor call (in
//! the effect or not), an implicit receiver or a property: silent.
//!
//! Deviations from the specification: a callback that is a parameter is silent (its owner, the
//! caller, may unregister it elsewhere); so is a receiver that is a property of a class or an
//! object, or an implicit receiver (the rule cannot tell who owns it). `Context.registerReceiver`
//! without `RECEIVER_EXPORTED`/`RECEIVER_NOT_EXPORTED` is silent: lint's on-by-default
//! `UnspecifiedRegisterReceiverFlag` may report that call. The suggested edit is offered only
//! when the receiver and the callback are names (a callback passed as a literal is not extracted
//! into a `val`). A local of the effect initialized from an outliving object
//! (`val sm = context.getSystemService(…)`) counts as outliving, where the specification refused
//! every local of the effect: the initializer, not the place, says who owns it.
//!
//! The suggested edit (shown, never applied) replaces the only `onDispose { }` with
//! `onDispose { <receiver>.<unregister>(<callback>) }`, for one registration, names of parameters
//! or local `val`s, a safe call kept (`cm?.unregister…`), and otherwise types known not to be
//! nullable.

use crate::rules::own::pairs;
use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "DisposableEffectWithoutUnregister",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Undo the registration in `onDispose`.",
    rationale: "`DisposableEffect`'s `onDispose` runs when a key changes and when the composable leaves composition: it is the teardown half of the effect. Registering a listener on a longer-lived object (a system service, a `Lifecycle`, a `LiveData`) and leaving `onDispose` empty leaks the listener and everything it captures, and every restart of the effect registers one more (https://developer.android.com/develop/ui/compose/side-effects#disposableeffect).",
    how_to_fix: "Keep the callback in a local `val` inside the effect. In `onDispose { }`, call the paired method (`removeObserver`, `unregisterReceiver`, `unregisterNetworkCallback`, `unregisterListener`, `removeUpdates`, …) on the same receiver with the same callback. Make the effect's keys include the receiver, so a new receiver re-registers and the old one is cleaned up.",
    before: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.DisposableEffect\nimport androidx.lifecycle.LifecycleEventObserver\nimport androidx.lifecycle.LifecycleOwner\nimport androidx.lifecycle.compose.LocalLifecycleOwner\n\n@Composable\nfun LifecycleLogger(owner: LifecycleOwner = LocalLifecycleOwner.current) {\n    DisposableEffect(owner) {\n        owner.lifecycle.addObserver(LifecycleEventObserver { _, e -> println(e) })\n        onDispose { }\n    }\n}\n",
    after: "import androidx.compose.runtime.Composable\nimport androidx.compose.runtime.DisposableEffect\nimport androidx.lifecycle.LifecycleEventObserver\nimport androidx.lifecycle.LifecycleOwner\nimport androidx.lifecycle.compose.LocalLifecycleOwner\n\n@Composable\nfun LifecycleLogger(owner: LifecycleOwner = LocalLifecycleOwner.current) {\n    DisposableEffect(owner) {\n        val observer = LifecycleEventObserver { _, e -> println(e) }\n        owner.lifecycle.addObserver(observer)\n        onDispose { owner.lifecycle.removeObserver(observer) }\n    }\n}\n",
    autofix: Autofix::Suggested,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const SCOPE: &str = "androidx.compose.runtime.DisposableEffectScope";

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
        let tree = f.tree;
        if callee_name(f, n) != Some(b"DisposableEffect") {
            return;
        }
        let Some(block) = pairs::block_of(f, n) else { return };
        // Syntax first: a register name, and only empty `onDispose`s.
        let calls: Vec<u32> = (block..tree.end[block as usize]).filter(|&c| tree.k(c) == K::Call).collect();
        let disposes: Vec<u32> = calls.iter().copied().filter(|&c| callee_name(f, c) == Some(b"onDispose")).collect();
        if disposes.is_empty() || !calls.iter().any(|&c| callee_name(f, c).is_some_and(pairs::is_register_name)) {
            return;
        }
        if !disposes.iter().all(|&d| value_args(f, d).next().is_none() && pairs::block_of(f, d).is_some_and(|l| pairs::is_empty_lambda(f, l))) {
            return;
        }
        if ask::calls_fun_in(cx, n, "DisposableEffect", &["androidx.compose.runtime"]) != Some(true) {
            return;
        }
        for &d in &disposes {
            if ask::callees(cx, d, |_, c| Some(c.sig.kind == SigKind::Fun && c.sig.member && &*c.sig.owner == SCOPE && &*c.sig.name == "onDispose")) != Some(true) {
                return;
            }
        }
        let Some(in_place) = pairs::calls_in_place(cx, block, false) else { return };
        let mut found = Vec::new();
        for r in in_place {
            let Some(reg) = pairs::registration(cx, r, false) else { continue };
            if pairs::file_mentions(f, reg.pair.unregister) {
                continue;
            }
            if !(pairs::is_fresh(cx, reg.callback) || pairs::owned_local(cx, reg.callback)) || !reg.receiver.is_some_and(|recv| pairs::receiver_kept(cx, recv)) {
                continue;
            }
            if !reg.receiver.is_some_and(|recv| outlives(cx, recv, 0)) {
                continue;
            }
            found.push((r, reg));
        }
        for (r, reg) in &found {
            let at = tree.first_child(*r).unwrap_or(*r);
            out.report(&META, *r, f.span(at).0, format!("`{}` in this `DisposableEffect` is never undone: `onDispose` is empty, so the callback stays registered after the composable leaves", reg.name));
            // One registration, one `onDispose`, no comment in it: the edit.
            if let ([(_, _)], [d]) = (&found[..], &disposes[..]) {
                if let Some(text) = pairs::undo_text(cx, *r, reg, *d) {
                    if !f.text(*d).windows(2).any(|w| w == b"//" || w == b"/*") {
                        let (start, end) = f.span(*d);
                        out.fix(Edit { start, end, text: format!("onDispose {{ {text} }}") });
                    }
                }
            }
        }
    }
}

/// Whether the object an expression reaches outlives the effect `block`: its chain of property
/// reads and getters (`get…`, `require…`) starts at a parameter of a function, at a `CompositionLocal`'s `current`,
/// or at a local `val` whose initializer is such an expression.
fn outlives(cx: &mut Typed, e: u32, depth: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if depth > 4 {
        return false;
    }
    let mut root = deparenthesize(f, e);
    let mut prev = None;
    while matches!(tree.k(root), K::DotQualified | K::SafeQualified) {
        // Property reads and getters only: another call may make a new object.
        let getter = |s: u32| match tree.k(s) {
            K::NameRef => true,
            K::Call => callee_name(f, s).is_some_and(|n| n.starts_with(b"get") || n.starts_with(b"require")),
            _ => false,
        };
        if !tree.last_child(root).is_some_and(getter) {
            return false;
        }
        prev = Some(root);
        let Some(r) = tree.first_child(root) else { return false };
        root = deparenthesize(f, r);
    }
    if tree.k(root) != K::NameRef {
        return false;
    }
    match cx.sem.resolve_value(root, f.text(root)) {
        Val::Local(Local::Var(decl)) => match tree.k(decl) {
            // A parameter of a named function (not a lambda's).
            K::ValueParameter => tree.parent_of(decl).and_then(|l| tree.parent_of(l)).is_some_and(|fun| tree.k(fun) == K::Fun && f.name(fun).is_some()),
            K::Property => {
                if !is_local(f, decl) || f.own_token(decl, T::Var).is_some() || tree.child(decl, K::PropertyDelegate).is_some() {
                    return false;
                }
                initializer(f, decl).is_some_and(|init| outlives(cx, init, depth + 1))
            }
            _ => false,
        },
        // `LocalContext.current`
        Val::Top(_) => {
            let Some(q) = prev else { return false };
            let current = tree.last_child(q).is_some_and(|s| tree.k(s) == K::NameRef && ident(f, s) == b"current");
            current && ask::expr_is_subtype(cx, root, "androidx.compose.runtime.CompositionLocal") == Some(true)
        }
        _ => false,
    }
}
