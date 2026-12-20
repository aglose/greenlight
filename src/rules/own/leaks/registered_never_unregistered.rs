//! A component with a finite lifetime (an Activity, a Fragment, a View, a Service, a Dialog, a
//! ViewModel) registers a callback on a process-wide service (the table in `own::pairs`) and the
//! file never names the method that undoes it. Heuristic: the undo may live in a helper that is
//! given the callback, or the registration may be meant to last for the process, so it runs only
//! when named.
//!
//! Reports only where every declaration the call can mean is a register method of the table (not
//! `LiveData.observeForever` or `Lifecycle.addObserver`, whose owners are not process-wide); the
//! call is not in a `callbackFlow`/`channelFlow`/`DisposableEffect` lambda (the sibling rules'
//! scopes) nor in composition; the first class around it is a `class` (not an object, an
//! interface, nor `open`, `abstract` or `sealed`) certainly a subclass of one of the components
//! above, whose supertypes are all known and none of them the project's (its code may undo the
//! registration); none of the pair's undo names appears anywhere in the file; the source is not a
//! test; and the callback is the class itself (`this`), a lambda, an object literal of library
//! supertypes, a library class's constructor call, a local `val` or a `private val` of the class
//! initialized with one of those, that the class hands to no code of the project's.
//!
//! Handing off, anywhere in the class, makes it silent: the callback (or `this`) as an argument
//! of any call, as the receiver of a call of the project's (`cb.detach(cm)` in `onStop`, in a
//! stored lambda) or of a scope function; for `this`, any call of a project extension on the
//! implicit `this`; the object registered on (a local) given to code of the project's. What
//! remains detectable: a component that registers a callback it made itself and only ever uses
//! it in the registration and in library calls (`cb.toString()`), with no undo name in the
//! file: no code of the project's could reach the callback to undo it.
//!
//! Deviations from the specification: a class with any supertype of the project's is silent
//! (the specification looked into those supertypes' files for the undo name; one rule cannot read
//! another file). `Context.registerReceiver` without `RECEIVER_EXPORTED`/`RECEIVER_NOT_EXPORTED`
//! is silent: lint's on-by-default `UnspecifiedRegisterReceiverFlag` may report that call.
//! `LocalBroadcastManager` and `FusedLocationProviderClient` are not in the table (their
//! libraries are not on the fixtures' classpath, so the pairs could not be checked).

use crate::rules::own::pairs;
use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::Cls;

pub static META: RuleMeta = RuleMeta {
    id: "RegisteredNeverUnregistered",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Undo every service registration when the component that made it goes away.",
    rationale: "System services such as `ConnectivityManager`, `SensorManager` and `LocationManager`, and the `Application`, live as long as the process. A callback registered there keeps the component it captures reachable after it is destroyed, and keeps receiving events. Android requires the pair: for `ConnectivityManager.registerNetworkCallback`, \"the callback must be unregistered with `unregisterNetworkCallback`\", and an app may hold at most 100 callbacks.",
    how_to_fix: "Keep the callback in a `private val` (or the same local you registered). Call the paired method (`unregisterReceiver`, `unregisterNetworkCallback`, `unregisterListener`, `removeUpdates`, …) with the same callback in the lifecycle method mirroring the registration: `onStart`/`onStop`, `onResume`/`onPause`, `onCreate`/`onDestroy`, `onAttachedToWindow`/`onDetachedFromWindow`, `init`/`onCleared`. If the registration must last for the process, move it to an application-scoped singleton.",
    before: "import android.net.ConnectivityManager\nimport android.net.Network\nimport androidx.activity.ComponentActivity\n\nclass NetActivity : ComponentActivity() {\n    private val cb = object : ConnectivityManager.NetworkCallback() {\n        override fun onAvailable(network: Network) = refresh()\n    }\n\n    override fun onStart() {\n        super.onStart()\n        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb)\n    }\n\n    private fun refresh() {}\n}\n",
    after: "import android.net.ConnectivityManager\nimport android.net.Network\nimport androidx.activity.ComponentActivity\n\nclass NetActivity : ComponentActivity() {\n    private val cb = object : ConnectivityManager.NetworkCallback() {\n        override fun onAvailable(network: Network) = refresh()\n    }\n\n    override fun onStart() {\n        super.onStart()\n        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb)\n    }\n\n    override fun onStop() {\n        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(cb)\n        super.onStop()\n    }\n\n    private fun refresh() {}\n}\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The components with a finite lifetime, and what the message calls each.
const COMPONENTS: &[(&str, &str)] = &[
    ("android.app.Activity", "Activity"),
    ("androidx.fragment.app.Fragment", "Fragment"),
    ("android.app.Fragment", "Fragment"),
    ("android.view.View", "View"),
    ("android.app.Service", "Service"),
    ("android.app.Dialog", "Dialog"),
    ("androidx.lifecycle.ViewModel", "ViewModel"),
];

/// The calls whose lambda is a sibling rule's scope.
const SIBLING_SCOPES: &[&[u8]] = &[b"callbackFlow", b"channelFlow", b"DisposableEffect"];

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
        if !callee_name(f, n).is_some_and(pairs::is_register_name) {
            return;
        }
        // The first class around the call, not through an object or a sibling rule's lambda.
        let mut class = None;
        let mut cur = n;
        while let Some(p) = tree.parent_of(cur) {
            match tree.k(p) {
                K::Lambda => {
                    let call = tree.parent_of(p).filter(|&a| matches!(tree.k(a), K::LambdaArgument | K::ValueArgument)).and_then(|a| {
                        let c = if tree.k(a) == K::LambdaArgument { tree.parent_of(a) } else { tree.parent_of(a).and_then(|l| tree.parent_of(l)) };
                        c.filter(|&c| tree.k(c) == K::Call)
                    });
                    if call.and_then(|c| callee_name(f, c)).is_some_and(|name| SIBLING_SCOPES.contains(&name)) {
                        return;
                    }
                }
                K::ObjectLiteral | K::ObjectDeclaration | K::File => return,
                K::Class => {
                    class = Some(p);
                    break;
                }
                _ => {}
            }
            cur = p;
        }
        let Some(class) = class else { return };
        if is_interface(f, class) || [Soft::Open, Soft::Abstract, Soft::Sealed].iter().any(|&m| f.has_modifier(class, m)) {
            return;
        }
        let Some(reg) = pairs::registration(cx, n, true) else { return };
        if pairs::file_mentions(f, reg.pair.unregister) || cx.is_test_source() {
            return;
        }
        if ask::in_composition(cx, n) != Some(false) {
            return;
        }
        let Some(fq) = cx.sem.class_fq_of_node(class) else { return };
        let Some(supers) = ask::supertypes(cx, &fq) else { return };
        let Some(kind) = COMPONENTS.iter().find(|(c, _)| supers.iter().any(|s| s == c)).map(|(_, k)| *k) else { return };
        // A supertype of the project's may undo the registration in its own file.
        for s in supers.iter().filter(|s| **s != fq) {
            if !matches!(cx.sem.class(s), Some(Cls::Lib(_))) {
                return;
            }
        }
        if !callback_is_owned(cx, reg.callback, class, &fq) || !reg.receiver.is_none_or(|recv| pairs::receiver_kept(cx, recv)) {
            return;
        }
        let name = f.name(class).map(|nm| String::from_utf8_lossy(nm).into_owned()).unwrap_or_else(|| "This class".into());
        let at = tree.first_child(n).unwrap_or(n);
        out.report(&META, n, f.span(at).0, format!("{name} calls `{}` but never `{}`; the registration outlives this {kind}", reg.name, reg.pair.unregister[0]));
    }
}

/// Whether the callback belongs to the class and nobody else is given it: `this` (or
/// `this@Class`) that the class hands to no code of the project's, a lambda, a library object or
/// constructor call, a local `val` made where it is declared, or a `private` property of the class
/// initialized with one, that no code of the project's is given (every other use is in a call of
/// the library's on it).
fn callback_is_owned(cx: &mut Typed, cb: u32, class: u32, fq: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if pairs::is_fresh(cx, cb) {
        return true;
    }
    match tree.k(cb) {
        K::This => {
            if !ask::type_of(cx, cb).is_some_and(|t| ty::fq_of(&t) == Some(fq)) {
                return false;
            }
            // Every other `this` in the class (of whatever it is) is the receiver of a library call.
            let end = tree.end[class as usize];
            let thises: Vec<u32> = (class..end).filter(|&t| t != cb && tree.k(t) == K::This).collect();
            if !thises.into_iter().all(|t| pairs::use_is_harmless(cx, t, false)) {
                return false;
            }
            // And no call on the implicit `this` is an extension of the project's (`detach()`).
            pairs::no_project_extension_on_implicit_receiver(cx, class)
        }
        K::NameRef => pairs::owned_local(cx, cb) || private_property_kept(cx, cb, cb, class),
        // `this.cb`
        K::DotQualified => {
            let (Some(r), Some(s)) = (tree.first_child(cb), tree.last_child(cb)) else { return false };
            tree.k(r) == K::This && tree.child(r, K::LabelQualifier).is_none() && tree.k(s) == K::NameRef && private_property_kept(cx, s, cb, class)
        }
        _ => false,
    }
}

/// Whether `name` (the argument `arg`: the name, or `this.name`) means a `private` property
/// declared in the body of `class` whose initializer makes the callback (`pairs::is_fresh`), and
/// every other use of that name in the class is in a library call on it.
fn private_property_kept(cx: &mut Typed, name: u32, arg: u32, class: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let text = ident(f, name);
    if !matches!(cx.sem.resolve_value(name, f.text(name)), Val::Member(_)) {
        return false;
    }
    let mut props = members(f, class).filter(|&m| tree.k(m) == K::Property && f.name(m) == Some(text));
    let (Some(prop), None) = (props.next(), props.next()) else { return false };
    if !f.has_modifier(prop, Soft::Private) || f.own_token(prop, T::Var).is_some() {
        return false;
    }
    let Some(init) = initializer(f, prop) else { return false };
    if !pairs::is_fresh(cx, deparenthesize(f, init)) {
        return false;
    }
    pairs::only_library_uses(cx, class, text, arg, false)
}
