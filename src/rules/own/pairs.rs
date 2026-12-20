//! The register/unregister pairs the `leaks` rules share (`AwaitCloseWithoutCleanup`,
//! `DisposableEffectWithoutUnregister`, `RegisteredNeverUnregistered`), and what they ask of a
//! register call.
//!
//! Each pair names the class that declares the register method (a call's declaration must be a
//! method of that class or of a subclass), the types of its callback parameter, and the simple
//! names of the methods that undo it. Every pair was checked with `javap` against `android.jar`
//! 35, `androidx.core:core:1.19.1` and `androidx.lifecycle` 2.11. Left out, because those
//! libraries are not on the classpath the fixtures can use: `LocalBroadcastManager` and
//! play-services' `FusedLocationProviderClient`. Left out on purpose: `SharedPreferences`'
//! listeners (held weakly), `View`/`ViewTreeObserver` listeners (the view's lifetime),
//! `ConnectivityManager.requestNetwork` (may release itself), `TelephonyManager.listen` (undone
//! by the same name), `AudioManager.requestAudioFocus` and one-shot location requests.

use crate::rules::own::prelude::*;

/// One register method family and its undo.
pub struct Pair {
    /// The class declaring the register method; a callee's owner must be it or a subclass.
    pub owner: &'static str,
    /// The register methods' simple names (all overloads).
    pub register: &'static [&'static str],
    /// The callback parameter's types: the argument for the first parameter of one of these
    /// types is the callback.
    pub callback: &'static [&'static str],
    /// The undo methods' simple names; the first is the one to suggest.
    pub unregister: &'static [&'static str],
    /// Owners (and their subclasses) whose same-named method is not meant: their registration
    /// dies with them (`Activity.registerActivityLifecycleCallbacks`).
    pub not_owner: &'static [&'static str],
    /// Whether the pair applies to a class (`RegisteredNeverUnregistered`): `LiveData` and
    /// `Lifecycle` observers are not process-wide, so only an effect or a flow is.
    pub class_scope: bool,
    /// A static helper whose first argument is the object registered on (`ContextCompat`,
    /// `LocationManagerCompat`).
    pub is_static: bool,
}

const fn pair(owner: &'static str, register: &'static [&'static str], callback: &'static [&'static str], unregister: &'static [&'static str]) -> Pair {
    Pair { owner, register, callback, unregister, not_owner: &[], class_scope: true, is_static: false }
}

pub static PAIRS: &[Pair] = &[
    pair("android.content.Context", &["registerReceiver"], &["android.content.BroadcastReceiver"], &["unregisterReceiver"]),
    Pair { is_static: true, ..pair("androidx.core.content.ContextCompat", &["registerReceiver"], &["android.content.BroadcastReceiver"], &["unregisterReceiver"]) },
    pair(
        "android.net.ConnectivityManager",
        &["registerNetworkCallback", "registerDefaultNetworkCallback", "registerBestMatchingNetworkCallback"],
        &["android.net.ConnectivityManager.NetworkCallback", "android.app.PendingIntent"],
        &["unregisterNetworkCallback"],
    ),
    pair("android.hardware.SensorManager", &["registerListener"], &["android.hardware.SensorEventListener", "android.hardware.SensorListener"], &["unregisterListener"]),
    pair("android.location.LocationManager", &["requestLocationUpdates"], &["android.location.LocationListener", "android.app.PendingIntent"], &["removeUpdates"]),
    Pair { is_static: true, ..pair("androidx.core.location.LocationManagerCompat", &["requestLocationUpdates"], &["androidx.core.location.LocationListenerCompat"], &["removeUpdates"]) },
    pair("android.content.ContentResolver", &["registerContentObserver"], &["android.database.ContentObserver"], &["unregisterContentObserver"]),
    pair("android.app.Application", &["registerActivityLifecycleCallbacks"], &["android.app.Application.ActivityLifecycleCallbacks"], &["unregisterActivityLifecycleCallbacks"]),
    Pair { not_owner: &["android.app.Activity"], ..pair("android.content.Context", &["registerComponentCallbacks"], &["android.content.ComponentCallbacks"], &["unregisterComponentCallbacks"]) },
    pair("android.hardware.display.DisplayManager", &["registerDisplayListener"], &["android.hardware.display.DisplayManager.DisplayListener"], &["unregisterDisplayListener"]),
    pair("android.media.AudioManager", &["registerAudioDeviceCallback"], &["android.media.AudioDeviceCallback"], &["unregisterAudioDeviceCallback"]),
    pair("android.content.ClipboardManager", &["addPrimaryClipChangedListener"], &["android.content.ClipboardManager.OnPrimaryClipChangedListener"], &["removePrimaryClipChangedListener"]),
    pair(
        "android.view.accessibility.AccessibilityManager",
        &["addAccessibilityStateChangeListener"],
        &["android.view.accessibility.AccessibilityManager.AccessibilityStateChangeListener"],
        &["removeAccessibilityStateChangeListener"],
    ),
    pair(
        "android.view.accessibility.AccessibilityManager",
        &["addTouchExplorationStateChangeListener"],
        &["android.view.accessibility.AccessibilityManager.TouchExplorationStateChangeListener"],
        &["removeTouchExplorationStateChangeListener"],
    ),
    pair("android.hardware.camera2.CameraManager", &["registerAvailabilityCallback"], &["android.hardware.camera2.CameraManager.AvailabilityCallback"], &["unregisterAvailabilityCallback"]),
    pair("android.hardware.camera2.CameraManager", &["registerTorchCallback"], &["android.hardware.camera2.CameraManager.TorchCallback"], &["unregisterTorchCallback"]),
    pair("android.telephony.TelephonyManager", &["registerTelephonyCallback"], &["android.telephony.TelephonyCallback"], &["unregisterTelephonyCallback"]),
    pair("android.hardware.input.InputManager", &["registerInputDeviceListener"], &["android.hardware.input.InputManager.InputDeviceListener"], &["unregisterInputDeviceListener"]),
    Pair { class_scope: false, ..pair("androidx.lifecycle.LiveData", &["observeForever"], &["androidx.lifecycle.Observer"], &["removeObserver", "removeObservers"]) },
    Pair { class_scope: false, ..pair("androidx.lifecycle.Lifecycle", &["addObserver"], &["androidx.lifecycle.LifecycleObserver"], &["removeObserver"]) },
];

/// A register call of the table, certainly.
pub struct Registration {
    pub pair: &'static Pair,
    /// The register method's simple name, as called.
    pub name: &'static str,
    /// The callback argument's expression.
    pub callback: u32,
    /// What the callback is registered on: the call's explicit receiver (`cm` in
    /// `cm.register…(cb)`), or a static helper's first argument; `None` for an implicit receiver.
    pub receiver: Option<u32>,
}

/// Whether a simple name is a register method of the table (a cheap test before the types).
pub fn is_register_name(name: &[u8]) -> bool {
    PAIRS.iter().any(|p| p.register.iter().any(|r| r.as_bytes() == name))
}

/// The pair every declaration a call can mean belongs to, with the callback argument; `None`
/// unless that is certain (not a register call of the table, a declaration not known, overloads
/// that disagree, a `null` callback). `class_scope`: only the pairs that apply to a class.
pub fn registration(cx: &mut Typed, call: u32, class_scope: bool) -> Option<Registration> {
    let f = cx.f;
    let called = callee_name(f, call)?;
    if !is_register_name(called) {
        return None;
    }
    let (index, callback) = ask::callees(cx, call, |cx, c| {
        if c.sig.kind != SigKind::Fun {
            return Some(None);
        }
        for (i, p) in PAIRS.iter().enumerate() {
            if !p.register.contains(&&*c.sig.name) || (class_scope && !p.class_scope) {
                continue;
            }
            if ask::is_subtype(cx, &ty::cls(&c.sig.owner), p.owner)? && !p.not_owner.iter().any(|o| ask::is_subtype(cx, &ty::cls(&c.sig.owner), o) != Some(false)) {
                let param = c.sig.params.iter().position(|q| ty::fq_of(&q.ty).is_some_and(|t| p.callback.contains(&t)))?;
                let args = cx.arguments(call, c)?;
                let arg = args.iter().find(|(_, q)| *q == param).map(|(e, _)| *e)?;
                return Some(Some((i, arg)));
            }
        }
        Some(None)
    })??;
    let pair = &PAIRS[index];
    let callback = deparenthesize(f, callback);
    if f.tree.k(callback) == K::Null {
        return None;
    }
    let receiver = if pair.is_static {
        let first = value_args(f, call).next()?;
        Some(deparenthesize(f, arg_expression(f, first)?))
    } else {
        explicit_receiver(f, call)
    };
    // `Context.registerReceiver` without `RECEIVER_EXPORTED` or `RECEIVER_NOT_EXPORTED` is lint's
    // `UnspecifiedRegisterReceiverFlag`'s: leave the call to it.
    if index == 0 && !names_export_flag(f, call) {
        return None;
    }
    let name = pair.register.iter().find(|r| r.as_bytes() == called)?;
    Some(Registration { pair, name, callback, receiver })
}

/// The receiver a call is the selector of: `cm` in `cm.register…(cb)` or `cm?.register…(cb)`.
pub fn explicit_receiver(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    let q = tree.parent_of(call).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call))?;
    tree.first_child(q).map(|r| deparenthesize(f, r))
}

/// Whether one of a call's arguments is `RECEIVER_EXPORTED` or `RECEIVER_NOT_EXPORTED`
/// (qualified or not, alone or `or`-ed with other flags).
fn names_export_flag(f: &KtFile, call: u32) -> bool {
    fn flag(f: &KtFile, e: u32) -> bool {
        let e = deparenthesize(f, e);
        match f.tree.k(e) {
            K::NameRef => matches!(f.text(e), b"RECEIVER_EXPORTED" | b"RECEIVER_NOT_EXPORTED"),
            K::DotQualified => f.tree.last_child(e).is_some_and(|s| f.tree.k(s) == K::NameRef && flag(f, s)),
            K::Binary => {
                let Some(op) = f.tree.child(e, K::OperationRef) else { return false };
                f.text(op) == b"or" && f.tree.children(e).filter(|&c| c != op).any(|c| flag(f, c))
            }
            _ => false,
        }
    }
    value_args(f, call).filter_map(|a| arg_expression(f, a)).any(|e| flag(f, e))
}

/// Whether a name (a reference, a call, a callable reference) appears anywhere in the file: one
/// of the undo names is "present" whatever it resolves to.
pub fn file_mentions(f: &KtFile, names: &[&str]) -> bool {
    file_mentions_in(f, 0, names)
}

/// Whether a name appears in node `scope` (a reference, a call, a callable reference).
pub fn file_mentions_in(f: &KtFile, scope: u32, names: &[&str]) -> bool {
    let tree = f.tree;
    (scope..tree.end[scope as usize]).any(|n| {
        if tree.k(n) != K::NameRef {
            return false;
        }
        let t = f.text(n);
        let t = t.strip_prefix(b"`").and_then(|t| t.strip_suffix(b"`")).unwrap_or(t);
        names.iter().any(|m| m.as_bytes() == t)
    })
}

/// The call that undoes a registration, to put at node `at`, when its receiver is a plain name
/// of a stable local or parameter visible there (or a chain of property names on one:
/// `owner.lifecycle`) and its callback a plain name of one, so the same text means the same
/// where the undo goes: `cm.unregisterNetworkCallback(cb)`, `ctx.unregisterReceiver(r)` (for
/// `ContextCompat`), `LocationManagerCompat.removeUpdates(lm, l)`. A registration made with a
/// safe call on a plain name keeps it (`cm?.unregisterNetworkCallback(cb)`); otherwise the
/// receiver and the callback must be known not to be nullable (a smart cast where the
/// registration is need not hold where the undo goes). `None`: no edit.
pub fn undo_text(cx: &mut Typed, register: u32, reg: &Registration, at: u32) -> Option<String> {
    let f = cx.f;
    let tree = f.tree;
    let recv = reg.receiver?;
    let safe = !reg.pair.is_static && tree.parent_of(register).is_some_and(|q| tree.k(q) == K::SafeQualified);
    let mut root = recv;
    while tree.k(root) == K::DotQualified {
        if tree.last_child(root).is_none_or(|s| tree.k(s) != K::NameRef) {
            return None;
        }
        root = tree.first_child(root)?;
    }
    if (safe && root != recv) || !visible_local(cx, root, at) || !visible_local(cx, reg.callback, at) {
        return None;
    }
    if !(made_here(cx, reg.callback) || not_nullable(cx, reg.callback)) || (!safe && !not_nullable(cx, recv)) {
        return None;
    }
    let (recv, cb, undo) = (f.text_str(recv), f.text_str(reg.callback), reg.pair.unregister[0]);
    let dot = if safe { "?." } else { "." };
    Some(if reg.pair.is_static && undo == "removeUpdates" {
        let class = explicit_receiver(f, register)?;
        format!("{}.{undo}({recv}, {cb})", f.text_str(class))
    } else {
        format!("{recv}{dot}{undo}({cb})")
    })
}

/// Whether a name is of a local `val` whose initializer makes the object (`is_fresh`): never null.
fn made_here(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let crate::sem::infer::Val::Local(crate::sem::Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else { return false };
    tree.k(decl) == K::Property && declared_type(f, decl).is_none() && initializer(f, decl).is_some_and(|i| is_fresh(cx, deparenthesize(f, i)))
}

/// Whether an expression's type is known, and not nullable (a platform type is not either).
fn not_nullable(cx: &mut Typed, e: u32) -> bool {
    matches!(ask::type_of(cx, e), Some(Ty::Class { null, .. }) if null != crate::classpath::Null::Nullable)
}

/// Whether a name is of a parameter or a local `val` (not a `var`, not delegated) whose scope
/// holds node `at` too.
fn visible_local(cx: &mut Typed, e: u32, at: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(e) != K::NameRef {
        return false;
    }
    let crate::sem::infer::Val::Local(crate::sem::Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) else { return false };
    let stable = match tree.k(decl) {
        K::ValueParameter => true,
        K::Property => f.own_token(decl, T::Var).is_none() && tree.child(decl, K::PropertyDelegate).is_none(),
        _ => false,
    };
    let mut scope = tree.parent_of(decl);
    if scope.is_some_and(|s| tree.k(s) == K::ValueParameterList) {
        scope = scope.and_then(|s| tree.parent_of(s));
    }
    stable && scope.is_some_and(|s| s <= at && at < tree.end[s as usize])
}

/// Whether an expression is a plain name of a local variable or a parameter.
pub fn is_local_name(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    f.tree.k(e) == K::NameRef && matches!(cx.sem.resolve_value(e, f.text(e)), crate::sem::infer::Val::Local(crate::sem::Local::Var(_)))
}

/// Whether an expression names a local `val` made where it is declared (its initializer is
/// `is_fresh`: not an alias of something declared elsewhere) that is used nowhere in its block
/// but at `e` and in library calls on it (`only_library_uses`). A parameter, a property, a
/// `var`, an alias or anything the resolver does not know is not.
pub fn owned_local(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(e) != K::NameRef {
        return false;
    }
    let name = f.text(e);
    let crate::sem::infer::Val::Local(crate::sem::Local::Var(decl)) = cx.sem.resolve_value(e, name) else { return false };
    if tree.k(decl) != K::Property || !is_local(f, decl) || f.own_token(decl, T::Var).is_some() || tree.child(decl, K::PropertyDelegate).is_some() {
        return false;
    }
    let Some(init) = initializer(f, decl) else { return false };
    if !is_fresh(cx, deparenthesize(f, init)) {
        return false;
    }
    let Some(scope) = tree.parent_of(decl) else { return false };
    only_library_uses(cx, scope, name, e, false)
}

/// Whether the object a registration is made on (`e`, the receiver; for `owner.lifecycle`, its
/// root `owner`) is kept: a parameter or a local whose every other use in its scope (the
/// function, the block) is in a call of the library's, as its receiver or an argument. Handed
/// to code of the project's, that code could undo the registration. Not a plain name (a
/// property, a call): `true`, there is nothing to follow.
pub fn receiver_kept(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut r = e;
    while matches!(tree.k(r), K::DotQualified | K::SafeQualified) {
        match tree.first_child(r) {
            Some(c) => r = c,
            None => return false,
        }
    }
    if tree.k(r) != K::NameRef {
        return true;
    }
    let name = f.text(r);
    let decl = match cx.sem.resolve_value(r, name) {
        crate::sem::infer::Val::Local(crate::sem::Local::Var(decl)) => decl,
        _ => return true,
    };
    let mut scope = tree.parent_of(decl);
    if scope.is_some_and(|s| tree.k(s) == K::ValueParameterList) {
        scope = scope.and_then(|s| tree.parent_of(s));
    }
    let Some(scope) = scope else { return false };
    only_library_uses(cx, scope, name, r, true)
}

/// The lambda literal a call passes as its last argument (trailing, or the last value argument).
pub fn block_of(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    if let Some(l) = tree.child(call, K::LambdaArgument) {
        return tree.first_child(l).filter(|&x| tree.k(x) == K::Lambda);
    }
    let last = value_args(f, call).last()?;
    arg_expression(f, last).map(|e| deparenthesize(f, e)).filter(|&e| tree.k(e) == K::Lambda)
}

/// Whether a lambda literal's body has no statement (comments aside).
pub fn is_empty_lambda(f: &KtFile, lambda: u32) -> bool {
    let tree = f.tree;
    let Some(lit) = tree.child(lambda, K::FunctionLiteral) else { return false };
    tree.child(lit, K::ValueParameterList).is_none() && tree.child(lit, K::Block).is_none_or(|b| tree.children(b).next().is_none())
}

/// The calls a block runs itself, in place: its statements, and what `if`, `when`, `try` and
/// `catch` and the lambdas of the standard library's scope functions (and `withContext`, when
/// `with_context`) run. Not a listener object, a local function, a `launch`ed lambda or any other
/// lambda (it may run later, or never). `None` when a lambda's call is not resolved.
pub fn calls_in_place(cx: &mut Typed, lambda: u32, with_context: bool) -> Option<Vec<u32>> {
    let f = cx.f;
    let tree = f.tree;
    let mut out = Vec::new();
    let end = tree.end[lambda as usize];
    let mut n = lambda + 1;
    while n < end {
        match tree.k(n) {
            K::ObjectLiteral | K::Class | K::ObjectDeclaration | K::Fun => {
                n = tree.end[n as usize];
                continue;
            }
            K::Lambda => {
                if !runs_in_place(cx, n, with_context) {
                    n = tree.end[n as usize];
                    continue;
                }
            }
            K::Call => out.push(n),
            _ => {}
        }
        n += 1;
    }
    Some(out)
}

/// Whether a lambda literal is run in place by its call: `let`, `run`, `with`, `apply`, `also`
/// of the standard library (and `kotlinx.coroutines.withContext` when `with_context`).
fn runs_in_place(cx: &mut Typed, lambda: u32, with_context: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(arg) = tree.parent_of(lambda).filter(|&a| matches!(tree.k(a), K::LambdaArgument | K::ValueArgument)) else { return false };
    let call = if tree.k(arg) == K::LambdaArgument { tree.parent_of(arg) } else { tree.parent_of(arg).and_then(|l| tree.parent_of(l)) };
    let Some(call) = call.filter(|&c| tree.k(c) == K::Call) else { return false };
    let Some(name) = callee_name(f, call) else { return false };
    let wanted: &[&str] = match name {
        b"let" | b"run" | b"with" | b"apply" | b"also" => &["kotlin"],
        b"withContext" if with_context => &["kotlinx.coroutines"],
        _ => return false,
    };
    let name = std::str::from_utf8(name).unwrap_or("");
    ask::calls_fun_in(cx, call, name, wanted) == Some(true)
}

/// Whether an expression makes a callback here that nobody else holds: a lambda, an object
/// literal of library supertypes that hands `this` to no code of the project's, a library
/// class's constructor call, or a SAM conversion (`LifecycleEventObserver { … }`). A project
/// class's object may undo its own registration out of sight.
pub fn is_fresh(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    // `ConnectivityManager.NetworkCallback()`: the constructor call is the selector.
    let e = match tree.k(e) {
        K::DotQualified => match tree.last_child(e).filter(|&s| tree.k(s) == K::Call) {
            Some(s) => s,
            None => return false,
        },
        _ => e,
    };
    match tree.k(e) {
        K::Lambda => true,
        K::ObjectLiteral => object_keeps_itself(cx, e),
        K::Call => ask::callees(cx, e, |_, c| Some(c.sig.kind == SigKind::Ctor && c.sig.decl.is_none())) == Some(true) || is_sam_conversion(cx, e),
        _ => false,
    }
}

/// Whether an object literal's supertypes are all the library's and it hands `this` to no code
/// of the project's (`this` only as the receiver of library calls, no project extension called on
/// the implicit `this`).
fn object_keeps_itself(cx: &mut Typed, obj: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let end = tree.end[obj as usize];
    let refs: Vec<u32> = (obj..end)
        .filter(|&n| tree.k(n) == K::TypeReference && tree.parent_of(n).is_some_and(|p| matches!(tree.k(p), K::SuperTypeCallEntry | K::SuperTypeEntry | K::DelegatedSuperTypeEntry) && tree.parent_of(p).and_then(|l| tree.parent_of(l)) == f.tree.first_child(obj)))
        .collect();
    if refs.is_empty() {
        return false;
    }
    for r in refs {
        let Some(fq) = cx.sem.class_fq_of_ref(r) else { return false };
        if !matches!(cx.sem.class(&fq), Some(crate::sem::Cls::Lib(_))) {
            return false;
        }
    }
    let thises: Vec<u32> = (obj..end).filter(|&n| tree.k(n) == K::This && tree.child(n, K::LabelQualifier).is_none()).collect();
    if !thises.into_iter().all(|t| use_is_harmless(cx, t, false)) {
        return false;
    }
    no_project_extension_on_implicit_receiver(cx, obj)
}

/// Whether no call in node `scope` without an explicit receiver can be an extension of the
/// project's (`detach(cm)` on the implicit `this`): one could undo the registration.
pub fn no_project_extension_on_implicit_receiver(cx: &mut Typed, scope: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let calls: Vec<u32> = (scope..tree.end[scope as usize]).filter(|&c| tree.k(c) == K::Call && explicit_receiver(f, c).is_none()).collect();
    calls.into_iter().all(|c| ask::callees(cx, c, |_, k| Some(!(k.sig.decl.is_some() && !k.sig.member && k.sig.recv.is_some()))) == Some(true))
}

/// `Name { … }` where `Name` is a library's functional interface: a SAM conversion.
fn is_sam_conversion(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if tree.child(call, K::ValueArgumentList).is_some() || tree.child(call, K::LambdaArgument).is_none() {
        return false;
    }
    let Some(name) = callee_name(f, call) else { return false };
    let Ok(name) = std::str::from_utf8(name) else { return false };
    match ask::type_of(cx, call) {
        Some(t) => ty::fq_of(&t).is_some_and(|fq| fq.rsplit('.').next() == Some(name) && fq.starts_with("android")),
        None => false,
    }
}

/// Whether every use of a name in `scope`, other than at `except`, is in a call of the
/// library's: as its receiver (`cb.foo()`), or, with `library_args`, as its argument. Any other
/// use (an argument of a call of the project's or one not known, an assignment, a return, a
/// receiver of a scope function's lambda) may hand the object to code that undoes the
/// registration. Conservative: every same-named reference counts.
pub fn only_library_uses(cx: &mut Typed, scope: u32, name: &[u8], except: u32, library_args: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let end = tree.end[scope as usize];
    let mut uses = Vec::new();
    for n in (scope..end).filter(|&n| n != except && tree.k(n) == K::NameRef && f.text(n) == name) {
        // `this.cb` is the reference.
        let mut e = n;
        if let Some(p) = tree.parent_of(n).filter(|&p| tree.k(p) == K::DotQualified && tree.last_child(p) == Some(n)) {
            if tree.first_child(p).is_some_and(|r| tree.k(r) == K::This) {
                if p == except {
                    continue;
                }
                e = p;
            } else {
                // A member of something else named alike (`other.cb`): not this one.
                continue;
            }
        }
        // A call's callee (`cb()`) or a named argument's name is no use of the value.
        if tree.parent_of(e).is_some_and(|p| matches!(tree.k(p), K::Call | K::ValueArgumentName) && tree.first_child(p) == Some(e)) {
            continue;
        }
        uses.push(e);
    }
    uses.into_iter().all(|e| use_is_harmless(cx, e, library_args))
}

/// Whether a use of an object (a name, `this`) hands it to no code of the project's: it is the
/// receiver of a property read or of a call of the library's with no lambda (`cb.foo()`), or,
/// with `library_args`, an argument of a call of the library's with no lambda.
pub fn use_is_harmless(cx: &mut Typed, e: u32, library_args: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(p) = tree.parent_of(e) else { return false };
    // A comparison (`cm != null`) hands nothing on.
    if tree.k(p) == K::Binary && tree.child(p, K::OperationRef).is_some_and(|o| matches!(f.text(o), b"==" | b"!=" | b"===" | b"!==")) {
        return true;
    }
    if matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.first_child(p) == Some(e) {
        return match tree.last_child(p) {
            Some(s) if tree.k(s) == K::Call => library_call(cx, s),
            Some(s) => tree.k(s) == K::NameRef,
            None => false,
        };
    }
    if library_args && tree.k(p) == K::ValueArgument {
        let call = tree.parent_of(p).and_then(|l| tree.parent_of(l)).filter(|&c| tree.k(c) == K::Call);
        let Some(call) = call else { return false };
        // A lambda the call is given must not be handed the object: no parameter, and a
        // receiver (`DisposableEffectScope`) of another type than the object's.
        let Some(Ty::Class { fq, .. }) = ask::type_of(cx, e) else { return false };
        for l in lambdas_of(f, call) {
            let sig = cx.sem.lambda_sig(l);
            if !sig.known || sig.arity != 0 || sig.recv.as_ref().is_some_and(|r| ty::fq_of(r).is_none_or(|r| r == &*fq || r == "kotlin.Any")) {
                return false;
            }
        }
        return ask::callees(cx, call, |_, c| Some(c.sig.decl.is_none())) == Some(true);
    }
    false
}

/// The lambda literals a call passes (trailing or as value arguments).
fn lambdas_of(f: &KtFile, call: u32) -> Vec<u32> {
    let tree = f.tree;
    let mut out: Vec<u32> = value_args(f, call).filter_map(|a| arg_expression(f, a)).map(|x| deparenthesize(f, x)).filter(|&x| tree.k(x) == K::Lambda).collect();
    out.extend(tree.children(call).filter(|&c| tree.k(c) == K::LambdaArgument).filter_map(|c| tree.first_child(c)).filter(|&x| tree.k(x) == K::Lambda));
    out
}

/// Whether every declaration a call can mean is the library's, and it passes no lambda (a scope
/// function's lambda could hand its receiver on).
fn library_call(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if tree.child(call, K::LambdaArgument).is_some() || value_args(f, call).filter_map(|a| arg_expression(f, a)).any(|x| matches!(tree.k(deparenthesize(f, x)), K::Lambda | K::CallableRef)) {
        return false;
    }
    ask::callees(cx, call, |_, c| Some(c.sig.decl.is_none())) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pair_is_well_formed() {
        for p in PAIRS {
            assert!(!p.register.is_empty() && !p.callback.is_empty() && !p.unregister.is_empty(), "{}", p.owner);
            assert!(p.register.iter().all(|r| !p.unregister.contains(r)), "{}", p.owner);
        }
        // `Context.registerReceiver` is first: it alone is left to lint's flag check.
        assert_eq!((PAIRS[0].owner, PAIRS[0].register), ("android.content.Context", &["registerReceiver"][..]));
        assert!(is_register_name(b"registerDefaultNetworkCallback") && !is_register_name(b"registerOnSharedPreferenceChangeListener"));
    }
}
