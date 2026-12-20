//! A `callbackFlow { … }` block that returns without closing its channel: kotlinx.coroutines'
//! `CallbackFlowBuilder.collectTo` runs the block and then, if it returned normally and
//! `!scope.isClosedForSend`, throws
//! `IllegalStateException("'awaitClose { yourCallbackOrListener.cancel() }' should be used in the
//! end of callbackFlow block…")` (a collector that cancels first, `take(1)` during a trailing
//! `delay`, does not see it). `channelFlow` has no such check and is not looked at.
//!
//! Definite: the rule proves that the block returns normally without closing, and is silent on
//! anything that could close the channel or suspend for good out of its sight:
//! - a name `awaitClose`, `close`, `cancel`, `awaitCancellation`, `invokeOnClose`,
//!   `suspendCancellableCoroutine`, `suspendCoroutine`, `close0` or `cancelAndJoin` anywhere in
//!   the block (nested lambdas, listener objects and local functions included; a callable
//!   reference too; backticks aside), or a call resolving to one of them under an import alias;
//! - in what the block runs itself (`if`/`when`/`try` and the lambdas of `let`, `run`, `with`,
//!   `apply`, `also`, `takeIf`, `takeUnless`, `repeat(<literal>)` and `withContext`): a loop, a
//!   call that does not resolve, a call through a function value, a lambda given to another
//!   inline function (it may suspend in place), or a suspend call other than `SendChannel.send`,
//!   `yield`, `withContext` and `delay` of a decimal literal below `Long.MAX_VALUE`
//!   (`delay(Long.MAX_VALUE)`, `delay(timeout)`, `join()`, `collect`, `awaitCancellation()`
//!   may never return);
//! - `this` (any label) or `channel` used other than as the receiver of a library call or of
//!   `isActive`/`isClosedForSend`/`coroutineContext`/`channel`: passed on, stored, given to a
//!   scope function or read through another property, the producer could be closed by whoever
//!   gets it;
//! - a call or a name read anywhere in the block (on the implicit receivers, `this` or
//!   `channel`) that does not resolve, or that means a project extension function or property
//!   (top-level or member) whose receiver the producer may be (a type parameter, `Any`,
//!   `CoroutineScope`, `SendChannel`, `ProducerScope`, …): its body or getter could close the
//!   channel; and any callable reference;
//! - a block whose last statement is a `throw` or of type `Nothing` (`error(…)`, `TODO()`), or an
//!   `if`/`when`/`try` with such a branch last;
//! - a block that is not a lambda literal, and code in a function annotated `@Test`.
//!
//! So what is reported: blocks that, after whatever they register, only send (`send`, `trySend`),
//! yield, wait a literal finite `delay`, or switch context to do the same, and then return.
//!
//! Deviations from the reviewed specification:
//! - The suggested fix inserts `awaitClose()` (and its import) after the last statement, on its
//!   own line; it does not write the unregister call from `RegisteredNeverUnregistered`'s pair
//!   table (that table is the other rule's). The remedy says what belongs in its block. No fix
//!   for a block on one line, an empty block, a block with a `return`, or a file without
//!   imports.
//! - The fixture uses project listener types instead of `ConnectivityManager` /
//!   `LocationManager`, so it needs only the coroutines library.
//! - A suspend operator (`a + b` with a `suspend operator fun plus`) is not a call node and is not
//!   seen; such operators are vanishingly rare and noted here.

use crate::rules::own::prelude::*;
use crate::sem::infer::Val;
use crate::sem::name_b;
use crate::sem::stub::flag;

pub static META: RuleMeta = RuleMeta {
    id: "CallbackFlowWithoutAwaitClose",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "End every `callbackFlow` block with `awaitClose { … }`.",
    rationale: "`callbackFlow` checks, when its block returns normally, that the channel is closed. If it is not, collection fails with `IllegalStateException(\"'awaitClose { yourCallbackOrListener.cancel() }' should be used in the end of callbackFlow block…\")` (kotlinx.coroutines `Builders.kt`, `CallbackFlowBuilder.collectTo`; https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.flow/callback-flow.html). `awaitClose` keeps the producer alive until the collector cancels and runs the cleanup that unregisters the callback.",
    how_to_fix: "Make `awaitClose { … }` the last statement of the `callbackFlow` block. Inside its lambda, undo every registration the block made (`unregisterNetworkCallback(cb)`, `removeUpdates(listener)`, `listener.remove()`). If the producer is finite instead (it emits a known set of values and stops), call `close()` after the last `send`/`trySend`, or replace `callbackFlow` with `flow { }` / `flowOf(…)`.",
    before: "import kotlinx.coroutines.flow.Flow\nimport kotlinx.coroutines.flow.callbackFlow\n\ninterface Listener { fun onValue(v: Int) }\nclass Source { fun add(l: Listener) {}; fun remove(l: Listener) {} }\n\nfun values(src: Source): Flow<Int> = callbackFlow {\n    val l = object : Listener {\n        override fun onValue(v: Int) { trySend(v) }\n    }\n    src.add(l)\n}\n",
    after: "import kotlinx.coroutines.channels.awaitClose\nimport kotlinx.coroutines.flow.Flow\nimport kotlinx.coroutines.flow.callbackFlow\n\ninterface Listener { fun onValue(v: Int) }\nclass Source { fun add(l: Listener) {}; fun remove(l: Listener) {} }\n\nfun values(src: Source): Flow<Int> = callbackFlow {\n    val l = object : Listener {\n        override fun onValue(v: Int) { trySend(v) }\n    }\n    src.add(l)\n    awaitClose { src.remove(l) }\n}\n",
    autofix: Autofix::Suggested,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// Names that close the channel or wait: any of them in the block makes the rule silent.
const CLOSING: &[&[u8]] = &[b"awaitCancellation", b"awaitClose", b"cancel", b"cancelAndJoin", b"close", b"close0", b"invokeOnClose", b"suspendCancellableCoroutine", b"suspendCoroutine"];

/// Standard library functions whose lambda the block runs in place, once.
/// The producer's own properties, read on `this` or `channel`.
const PRODUCER_PROPERTIES: &[&[u8]] = &[b"channel", b"coroutineContext", b"isActive", b"isClosedForSend"];

const IN_PLACE: &[&str] = &["also", "apply", "let", "run", "takeIf", "takeUnless", "with"];

/// Types the producer (`ProducerScope<T>`) is: a project extension on one of them may close it.
const PRODUCER: &str = "kotlinx.coroutines.channels.ProducerScope";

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
        if callee_name(f, n) != Some(b"callbackFlow") {
            return;
        }
        // The block: a trailing lambda literal, or the only value argument's.
        let Some(lambda) = block_lambda(f, n) else { return };
        let Some(body) = tree.child(lambda, K::FunctionLiteral).and_then(|l| tree.child(l, K::Block)) else { return };
        // Cheap syntax first: a closing or waiting name anywhere in the block.
        if tree.descendants(lambda).any(|d| tree.k(d) == K::NameRef && CLOSING.contains(&name_b(f.text(d)))) {
            return;
        }
        if in_test_fun(f, n) || abrupt_end(cx, body) {
            return;
        }
        if ask::calls_fun_in(cx, n, "callbackFlow", &["kotlinx.coroutines.flow"]) != Some(true) {
            return;
        }
        if hands_off_producer(cx, lambda) || !runs_through(cx, body) {
            return;
        }
        let name = tree.first_child(n).unwrap_or(n);
        out.report(
            &META,
            n,
            f.span(name).0,
            "This `callbackFlow` block can return without `awaitClose` or `close()`: when it returns with the channel open, collection fails with `IllegalStateException`, and any callback it registered stays registered",
        );
        for e in fix(f, body) {
            out.fix(e);
        }
    }
}

/// The lambda literal a `callbackFlow` call passes as its block.
fn block_lambda(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    let mut lambdas = tree.children(call).filter(|&c| tree.k(c) == K::LambdaArgument);
    let args: Vec<u32> = value_args(f, call).collect();
    let arg = match (lambdas.next(), args.as_slice()) {
        (Some(l), []) => tree.child(l, K::Lambda),
        (None, [a]) => tree.last_child(*a).filter(|&e| tree.k(e) == K::Lambda),
        _ => None,
    }?;
    lambdas.next().is_none().then_some(arg)
}

/// Whether node `n` is in a function annotated `@Test` (a deliberate crash test).
fn in_test_fun(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let mut cur = n;
    while let Some(p) = tree.ancestor(cur, &[K::Fun]) {
        if f.annotations(p).any(|a| name_b(f.annotation_name(a)) == b"Test") {
            return true;
        }
        cur = p;
    }
    false
}

/// The statements of a block, in order.
fn statements<'a>(f: &'a KtFile, block: u32) -> impl Iterator<Item = u32> + 'a {
    f.tree.children(block)
}

/// Whether a block cannot (or may not) return normally from its last statement: a `throw`, an
/// expression of type `Nothing`, or an `if`/`when`/`try` one of whose branches ends so. Unknown
/// types count as normal (the other checks need the calls resolved anyway).
fn abrupt_end(cx: &mut Typed, block: u32) -> bool {
    let f = cx.f;
    match statements(f, block).last() {
        Some(last) => abrupt(cx, last),
        None => false,
    }
}

fn abrupt(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    match tree.k(e) {
        K::Throw | K::Return | K::Break | K::Continue => tree.k(e) == K::Throw,
        K::Block => abrupt_end(cx, e),
        K::Parenthesized | K::Labeled | K::Annotated => tree.last_child(e).is_some_and(|c| abrupt(cx, c)),
        K::If => tree.children(e).filter(|&c| matches!(tree.k(c), K::Then | K::Else)).any(|c| tree.first_child(c).is_some_and(|b| abrupt(cx, b))),
        K::When => tree.children(e).filter(|&c| tree.k(c) == K::WhenEntry).any(|w| tree.last_child(w).is_some_and(|b| abrupt(cx, b))),
        K::Try => tree.children(e).any(|c| match tree.k(c) {
            K::Block => abrupt_end(cx, c),
            K::Catch | K::Finally => tree.child(c, K::Block).is_some_and(|b| abrupt_end(cx, b)),
            _ => false,
        }),
        _ => ask::type_of(cx, e).is_some_and(|t| ty::is_class(&t, "kotlin.Nothing")),
    }
}

/// The producer itself, as an expression: `this` (any label), `channel` not after a `.`, and
/// `this.channel`. `None` for anything else, and for the `this` of `this.channel` (the whole is
/// looked at).
fn producer_ref(f: &KtFile, n: u32) -> Option<u32> {
    let tree = f.tree;
    let q = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified));
    match tree.k(n) {
        K::This => {
            let channel = q.filter(|&q| tree.first_child(q) == Some(n)).and_then(|q| tree.last_child(q)).is_some_and(|s| tree.k(s) == K::NameRef && name_b(f.text(s)) == b"channel");
            (!channel).then_some(n)
        }
        K::NameRef if name_b(f.text(n)) == b"channel" => match q {
            None => Some(n),
            Some(q) if tree.first_child(q) == Some(n) => Some(n),
            // `this.channel`, or `x.channel` (someone else's).
            Some(q) => tree.first_child(q).filter(|&r| tree.k(r) == K::This).map(|_| q),
        },
        _ => None,
    }
}

/// Whether the block may hand its producer to code that could close it: `this` or `channel`
/// other than as the receiver of a library call or property, or a call (on the implicit
/// receiver, on `this` or on `channel`) that does not resolve or may be a project extension
/// on the producer.
fn hands_off_producer(cx: &mut Typed, lambda: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    for d in tree.descendants(lambda) {
        if let Some(e) = producer_ref(f, d) {
            // Only as the receiver of a property or a library call: `this.isActive`,
            // `channel.trySend(x)`.
            let Some(q) = tree.parent_of(e).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.first_child(q) == Some(e)) else {
                return true;
            };
            let Some(sel) = tree.last_child(q).filter(|&s| s != e) else { return true };
            match tree.k(sel) {
                // The producer's own properties; any other (a project extension property's
                // getter) could close it.
                K::NameRef => {
                    if !PRODUCER_PROPERTIES.contains(&name_b(f.text(sel))) {
                        return true;
                    }
                }
                K::Call => {
                    if callee_name(f, sel).is_some_and(|c| IN_PLACE.iter().any(|s| s.as_bytes() == name_b(c))) || !library_or_unrelated(cx, sel) {
                        return true;
                    }
                }
                _ => return true,
            }
            continue;
        }
        match tree.k(d) {
            K::Call if !is_selector(f, d) && !library_or_unrelated(cx, d) => return true,
            // A reference (`::finished`, `this::close`) may be called by whoever gets it.
            K::CallableRef => return true,
            K::NameRef if plain_read(f, d) && !value_unrelated(cx, d) => return true,
            _ => {}
        }
    }
    false
}

/// Whether a name reference reads a value by its simple name, on the implicit receivers or in
/// scope (not a call's callee, a selector, a label, a type, an argument's name).
fn plain_read(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let Some(p) = tree.parent_of(n) else { return false };
    match tree.k(p) {
        K::Call => tree.first_child(p) != Some(n),
        K::DotQualified | K::SafeQualified => tree.first_child(p) == Some(n),
        K::LabelQualifier | K::UserType | K::ValueArgumentName | K::CallableRef | K::TypeReference => false,
        _ => true,
    }
}

/// Whether a name read means a local, a class, or a property that is not a project extension
/// the producer could be the receiver of (its getter could close the channel).
fn value_unrelated(cx: &mut Typed, n: u32) -> bool {
    let f = cx.f;
    match cx.sem.resolve_value(n, f.text(n)) {
        Val::Member(m) => !producer_extension(cx, &m.sig),
        Val::Top(sigs) => sigs.iter().all(|s| !producer_extension(cx, s)),
        Val::Unknown(_) => false,
        Val::Local(_) | Val::NodeMember(_) | Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => true,
    }
}

/// Whether a declaration is a project extension (function or property, member or top-level)
/// whose receiver the producer (`ProducerScope<T>`) may be.
fn producer_extension(cx: &mut Typed, sig: &Sig) -> bool {
    if sig.decl.is_none() {
        return false;
    }
    let Some(recv) = &sig.recv else { return false };
    let Some(fq) = ty::fq_of(recv) else { return true };
    !matches!(cx.sem.as_super(&ty::cls(PRODUCER), fq), Err(()))
}

/// Whether a call is the selector of a qualified expression (`x.call()`).
fn is_selector(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    tree.parent_of(call).is_some_and(|q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call))
}

/// Whether a call resolves, and no declaration it can mean is a project extension the producer
/// could be the receiver of.
fn library_or_unrelated(cx: &mut Typed, call: u32) -> bool {
    let Ok(callees) = cx.callees_rc(call) else { return false };
    if callees.is_empty() {
        return false;
    }
    // `ProducerScope<T>` is a subtype of the receiver (or may be): it may be the producer. A
    // closing function under an import alias (`import kotlinx.coroutines.cancel as stop`).
    callees.iter().all(|c| !producer_extension(cx, &c.sig) && !CLOSING.contains(&c.sig.name.as_bytes()))
}

/// Whether what the block runs itself certainly returns: every call resolves, no loop, every
/// suspend call is one that returns (`send`, `delay`, `yield`, `withContext` with a block that
/// does too), and no lambda given to an inline function other than those run in place.
fn runs_through(cx: &mut Typed, block: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut i = block + 1;
    let end = tree.end[block as usize];
    while i < end {
        match tree.k(i) {
            K::For | K::While | K::DoWhile => return false,
            // Not run by the block itself (or only through a call, which is looked at).
            K::ObjectLiteral | K::Class | K::ObjectDeclaration => {
                i = tree.end[i as usize];
                continue;
            }
            K::Fun if f.name(i).is_some() => {
                i = tree.end[i as usize];
                continue;
            }
            K::Lambda | K::Fun => {
                if !lambda_ok(cx, i) {
                    return false;
                }
                // `lambda_ok` checked the lambda's own code where it runs in place.
                i = tree.end[i as usize];
                continue;
            }
            K::Call => {
                if !call_ok(cx, i) {
                    return false;
                }
            }
            _ => {}
        }
        i += 1;
    }
    true
}

/// A call the block makes: resolved, not through a function value, and suspend only if it is
/// one that returns.
fn call_ok(cx: &mut Typed, call: u32) -> bool {
    let Ok(callees) = cx.callees_rc(call) else { return false };
    if callees.is_empty() {
        return false;
    }
    let finite_delay = finite_literal(cx.f, call);
    callees.iter().all(|c| {
        let sig = &c.sig;
        if sig.flags & flag::FN_INVOKE != 0 {
            return false;
        }
        if sig.flags & flag::SUSPEND == 0 {
            return true;
        }
        match &*sig.name {
            "send" => sig.member && matches!(&*sig.owner, "kotlinx.coroutines.channels.SendChannel" | "kotlinx.coroutines.channels.ProducerScope" | "kotlinx.coroutines.channels.Channel"),
            // `delay(Long.MAX_VALUE)` waits for cancellation: only a literal that is less.
            "delay" => !sig.member && &*sig.owner == "kotlinx.coroutines" && finite_delay,
            "yield" | "withContext" => !sig.member && &*sig.owner == "kotlinx.coroutines",
            _ => false,
        }
    })
}

/// Whether a call's only argument is a decimal integer literal below `Long.MAX_VALUE`
/// (`delay(10)`, `delay(1_000L)`): a duration that certainly ends.
fn finite_literal(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    let args: Vec<u32> = value_args(f, call).collect();
    let [a] = args.as_slice() else { return false };
    if tree.child(call, K::LambdaArgument).is_some() || tree.child(*a, K::ValueArgumentName).is_some() {
        return false;
    }
    let Some(e) = tree.last_child(*a).filter(|&e| tree.k(e) == K::IntConst) else { return false };
    let digits: String = f.text(e).iter().filter(|&&b| b != b'_').map(|&b| b as char).collect();
    let digits = digits.strip_suffix(['L', 'l']).unwrap_or(&digits);
    digits.bytes().all(|b| b.is_ascii_digit()) && digits.parse::<i64>().is_ok_and(|v| v < i64::MAX)
}

/// A lambda (or anonymous function) in what the block runs: one run in place by a standard
/// library scope function, `repeat(<literal>)` or `withContext`, whose own code must then run
/// through; one given to a function that is not inline (`launch`, a listener's constructor),
/// which does not run in the block; anything else (another inline function, a lambda kept in a
/// value) is unknown.
fn lambda_ok(cx: &mut Typed, lambda: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(call) = call_of_lambda(f, lambda) else { return false };
    let Ok(callees) = cx.callees_rc(call) else { return false };
    if callees.is_empty() {
        return false;
    }
    let literal_count = || value_args(f, call).next().and_then(|a| tree.last_child(a)).is_some_and(|e| tree.k(e) == K::IntConst);
    let in_place = callees.iter().all(|c| {
        let s = &c.sig;
        s.kind == SigKind::Fun
            && !s.member
            && ((&*s.owner == "kotlin" && (IN_PLACE.contains(&&*s.name) || (&*s.name == "repeat" && literal_count()))) || (&*s.owner == "kotlinx.coroutines" && &*s.name == "withContext"))
    });
    if in_place {
        let body = if tree.k(lambda) == K::Lambda {
            tree.child(lambda, K::FunctionLiteral).and_then(|l| tree.child(l, K::Block))
        } else {
            tree.child(lambda, K::Block)
        };
        return body.is_none_or(|b| runs_through(cx, b));
    }
    // A function that is not inline runs the lambda elsewhere, or only after it returns: the
    // lambda's code is not the block's. An inline one may run it here, suspending.
    callees.iter().all(|c| c.sig.flags & (flag::INLINE | flag::INLINE_MIXED) == 0)
}

/// The call a lambda (or an anonymous function) is an argument of: `run { … }`,
/// `run(label@{ … })`, `withContext(d) { … }`.
fn call_of_lambda(f: &KtFile, lambda: u32) -> Option<u32> {
    let tree = f.tree;
    let mut cur = lambda;
    let mut p = tree.parent_of(cur)?;
    while matches!(tree.k(p), K::Labeled | K::Annotated | K::Parenthesized) {
        cur = p;
        p = tree.parent_of(cur)?;
    }
    match tree.k(p) {
        K::LambdaArgument => tree.parent_of(p).filter(|&c| tree.k(c) == K::Call),
        K::ValueArgument => {
            let list = tree.parent_of(p).filter(|&l| tree.k(l) == K::ValueArgumentList)?;
            tree.parent_of(list).filter(|&c| tree.k(c) == K::Call)
        }
        _ => None,
    }
}

/// The suggested fix: `awaitClose()` on a line of its own after the block's last statement, and
/// its import. None for an empty block, a block on one line, a block with a `return` (that path
/// would still miss it), or a file with no import list to add to.
fn fix(f: &KtFile, block: u32) -> Vec<Edit> {
    let tree = f.tree;
    if tree.descendants(block).any(|d| tree.k(d) == K::Return) {
        return Vec::new();
    }
    let Some(last) = statements(f, block).last() else { return Vec::new() };
    let (start, end) = f.span(last);
    // The last statement starts its own line: its indentation is the new line's.
    let line_start = f.src[..start as usize].iter().rposition(|&b| b == b'\n').map_or(0, |p| p + 1);
    let indent = &f.src[line_start..start as usize];
    if !indent.iter().all(|&b| b == b' ' || b == b'\t') || line_start == 0 {
        return Vec::new();
    }
    let indent = String::from_utf8_lossy(indent).into_owned();
    let mut edits = Vec::new();
    let imported = tree.descendants(0).any(|d| {
        tree.k(d) == K::ImportDirective && {
            let t = f.text(d);
            t.ends_with(b"kotlinx.coroutines.channels.awaitClose") || t.ends_with(b"kotlinx.coroutines.channels.*")
        }
    });
    if !imported {
        let Some(last_import) = tree.descendants(0).filter(|&d| tree.k(d) == K::ImportDirective).last() else { return Vec::new() };
        let at = f.span(last_import).1;
        edits.push(Edit { start: at, end: at, text: "\nimport kotlinx.coroutines.channels.awaitClose".to_string() });
    }
    edits.push(Edit { start: end, end, text: format!("\n{indent}awaitClose()") });
    edits
}
