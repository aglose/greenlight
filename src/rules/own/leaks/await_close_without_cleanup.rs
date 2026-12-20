//! A `callbackFlow`/`channelFlow` block that registers a callback on a long-lived service (the
//! table in `own::pairs`) and then waits in an empty `awaitClose()` / `awaitClose { }`: when the
//! collector cancels, the block ends and the callback stays registered.
//!
//! Reports only where every declaration the builder call can mean is
//! `kotlinx.coroutines.flow.callbackFlow` or `channelFlow`; every `awaitClose` in the block is the
//! library's and empty; the block itself runs a register call of the table (not in a listener
//! object, a local function or a launched coroutine; `let`/`run`/`with`/`apply`/`also`/
//! `withContext` run in place); none of the pair's undo names appears anywhere in the file; the
//! block calls no `invokeOnClose` or `invokeOnCompletion` (a hook that may undo it), and no
//! `finally` in it calls a function of the project or one the resolver does not know; and the
//! callback and the receiver are not handed off (below).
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
//! Deviations from the specification: a callback that is a parameter of the enclosing function
//! is silent (its owner, the caller, may unregister it in another file). `Context.registerReceiver`
//! without `RECEIVER_EXPORTED`/`RECEIVER_NOT_EXPORTED` is silent: lint's on-by-default
//! `UnspecifiedRegisterReceiverFlag` may report that call. `LocalBroadcastManager` and
//! `FusedLocationProviderClient` are not in the table (their libraries are not on the
//! fixtures' classpath, so the pairs could not be checked).
//!
//! The suggested edit (shown, never applied) replaces the only `awaitClose` with
//! `awaitClose { <receiver>.<unregister>(<callback>) }` when the receiver and the callback are
//! plain names of parameters or local `val`s and the call holds no comment. A registration made
//! with a safe call keeps it (`cm?.unregister…`); otherwise both must be known not to be
//! nullable (a smart cast at the registration need not hold in `awaitClose`), or no edit.

use crate::rules::own::pairs;
use crate::rules::own::prelude::*;

pub static META: RuleMeta = RuleMeta {
    id: "AwaitCloseWithoutCleanup",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Undo the registration inside `awaitClose { }`.",
    rationale: "`awaitClose`'s block runs when the flow's collector cancels: it is the only place a `callbackFlow` can release the callback it registered. Without it the callback, and the producer it captures, stay registered on a process-wide service after collection ends, and every new collection adds another registration (`ConnectivityManager` allows 100). The kotlinx.coroutines documentation of `callbackFlow`: \"[awaitClose] … is typically used to cleanup the resources after the completion, e.g. unregister a callback\".",
    how_to_fix: "In the `awaitClose { }` block of this flow, call the method that undoes the registration (`unregisterNetworkCallback`, `unregisterReceiver`, `unregisterListener`, `removeUpdates`, `removeObserver`, …) on the same receiver with the same callback object. Keep the callback in a local `val` so the same instance is passed to both calls.",
    before: "import android.net.ConnectivityManager\nimport android.net.Network\nimport kotlinx.coroutines.channels.awaitClose\nimport kotlinx.coroutines.flow.Flow\nimport kotlinx.coroutines.flow.callbackFlow\n\nfun changes(cm: ConnectivityManager): Flow<Network> = callbackFlow {\n    val cb = object : ConnectivityManager.NetworkCallback() {\n        override fun onAvailable(network: Network) {\n            trySend(network)\n        }\n    }\n    cm.registerDefaultNetworkCallback(cb)\n    awaitClose()\n}\n",
    after: "import android.net.ConnectivityManager\nimport android.net.Network\nimport kotlinx.coroutines.channels.awaitClose\nimport kotlinx.coroutines.flow.Flow\nimport kotlinx.coroutines.flow.callbackFlow\n\nfun changes(cm: ConnectivityManager): Flow<Network> = callbackFlow {\n    val cb = object : ConnectivityManager.NetworkCallback() {\n        override fun onAvailable(network: Network) {\n            trySend(network)\n        }\n    }\n    cm.registerDefaultNetworkCallback(cb)\n    awaitClose { cm.unregisterNetworkCallback(cb) }\n}\n",
    autofix: Autofix::Suggested,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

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
        let builder = match callee_name(f, n) {
            Some(b"callbackFlow") => "callbackFlow",
            Some(b"channelFlow") => "channelFlow",
            _ => return,
        };
        let Some(block) = pairs::block_of(f, n) else { return };
        // Syntax first: an `awaitClose`, a register name, no `invokeOnClose` or
        // `invokeOnCompletion` (a hook that may undo the registration).
        let calls: Vec<u32> = (block..tree.end[block as usize]).filter(|&c| tree.k(c) == K::Call).collect();
        let named = |c: u32, name: &[u8]| callee_name(f, c) == Some(name);
        let awaits: Vec<u32> = calls.iter().copied().filter(|&c| named(c, b"awaitClose")).collect();
        if awaits.is_empty() || !calls.iter().any(|&c| callee_name(f, c).is_some_and(pairs::is_register_name)) || pairs::file_mentions_in(f, block, &["invokeOnClose", "invokeOnCompletion"]) {
            return;
        }
        if !awaits.iter().all(|&a| is_empty_await(f, a)) {
            return;
        }
        if ask::calls_fun_in(cx, n, builder, &["kotlinx.coroutines.flow"]) != Some(true) {
            return;
        }
        for &a in &awaits {
            if ask::calls_fun_in(cx, a, "awaitClose", &["kotlinx.coroutines.channels"]) != Some(true) {
                return;
            }
        }
        // A `finally` that calls the project's code (or code not known) may unregister.
        for &c in &calls {
            if tree.ancestor(c, &[K::Finally]).is_some_and(|fin| fin > block) && ask::callees(cx, c, |_, k| Some(k.sig.decl.is_none())) != Some(true) {
                return;
            }
        }
        let Some(in_place) = pairs::calls_in_place(cx, block, true) else { return };
        for r in in_place {
            let Some(reg) = pairs::registration(cx, r, false) else { continue };
            if pairs::file_mentions(f, reg.pair.unregister) || !callback_is_owned(cx, reg.callback) || !reg.receiver.is_none_or(|recv| pairs::receiver_kept(cx, recv)) {
                continue;
            }
            let last = *awaits.last().unwrap();
            let at = tree.first_child(last).unwrap_or(last);
            let unregister = reg.pair.unregister[0];
            let cb = if tree.k(reg.callback) == K::NameRef { f.text_str(reg.callback) } else { "…" };
            out.report(&META, last, f.span(at).0, format!("`awaitClose` does not undo `{}`: call `{unregister}({cb})` in its block, or the callback stays registered after collection stops", reg.name));
            if awaits.len() == 1 {
                if let Some(text) = pairs::undo_text(cx, r, &reg, last) {
                    let (start, end) = f.span(last);
                    if !f.text(last).windows(2).any(|w| w == b"//" || w == b"/*") {
                        out.fix(Edit { start, end, text: format!("awaitClose {{ {text} }}") });
                    }
                }
            }
            return;
        }
    }
}

/// `awaitClose()` or `awaitClose { }` (comments only).
fn is_empty_await(f: &KtFile, call: u32) -> bool {
    let args = value_args(f, call).count();
    match (args, f.tree.child(call, K::LambdaArgument)) {
        (0, None) => true,
        (0, Some(_)) => pairs::block_of(f, call).is_some_and(|l| pairs::is_empty_lambda(f, l)),
        _ => false,
    }
}

/// Whether the callback is made at the registration, or is a local `val` made where it is
/// declared that is given to no code of the project's.
fn callback_is_owned(cx: &mut Typed, cb: u32) -> bool {
    pairs::is_fresh(cx, cb) || pairs::owned_local(cx, cb)
}
