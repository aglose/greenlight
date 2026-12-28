//! compose-rules' `UnnecessaryLaunchedEffect` (io.nlopez.compose.rules 0.6.10, the detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10
//! (rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/UnnecessaryLaunchedEffectCheck.kt
//! and the `*.analysis.kt` helpers beside it). Configured under `Compose:` in a detekt
//! configuration, as the plugin is. Default options (the plugin's config/config.yml):
//!   allowedCallReceiverTypes: (empty)
//!   allowedCallNames: (empty)
//! v0.6.8 reports the same on this rule's fixture as v0.6.10.
//!
//! A rule of the second pass: the detekt flavour declares it `RequiresAnalysisApi`, so detekt
//! runs it only in `--analysis-mode full`. It visits every call that resolves to
//! `androidx.compose.runtime.LaunchedEffect`, when the classpath has a keyed `SideEffect` (a
//! top-level `androidx.compose.runtime.SideEffect` with a parameter whose name starts with `key`,
//! compose-runtime 1.13 and later; without one it reports nothing). It takes the lambda passed as
//! the parameter `block`, and reports the callee unless something in the lambda's body "requires
//! a coroutine". The candidates are every descendant of the body that is a call-like element
//! (a call, a unary expression, an indexing, a callable reference, a destructuring entry, a `for`,
//! a property delegate, a binary expression other than `=`, `&&`, `||`, `?:`, `===`, `!==`), a
//! name or a `this`. A call-like one is dropped when:
//!
//! - it is a callable reference that is not invoked (passed to a call that is not inline);
//! - it is inside a function declared in the body (an anonymous one included), and has no
//!   `CoroutineScope` receiver (dispatch or extension receiver when it has no explicit receiver
//!   and is not inside a lambda or function whose receiver is a `CoroutineScope`, or a context
//!   argument), and is not a configured call;
//! - it is inside a lambda that is not an inline argument, which is not invoked where it stands,
//!   and has no `CoroutineScope` receiver (as above; context arguments not counted inside such a
//!   receiver).
//!
//! What is left requires a coroutine when it is a call-like element that does not resolve to a
//! plain function call (`x!!`, `x++`, `x += 1` on a `var`, `-1`, which the compiler folds, all do
//! not), or resolves to a suspend function, a configured call (`allowedCallNames`) or a call one
//! of whose receivers has a configured type (`allowedCallReceiverTypes`), or one whose dispatch,
//! extension or context receiver is exactly `kotlinx.coroutines.CoroutineScope` (the effect's
//! own scope); and when it is a name or `this` that means the effect's scope, one of its
//! properties (`coroutineContext`, `isActive`), `kotlin.coroutines.coroutineContext`, or a
//! function with a `CoroutineScope` receiver.
//!
//! Here every candidate must be known not to require a coroutine, or the effect is not reported:
//! a call the resolver cannot resolve, a name it cannot tell, a callable reference other than
//! `x::name` or `::localFunction`, a property delegate, a compound assignment, a destructuring
//! without an initializer are taken to require one. A candidate is dropped only when it is
//! certain that compose-rules drops it (a lambda stored in a variable is taken to be invoked). A
//! project function declared with context parameters (`context(…)`) is taken to require a
//! coroutine, and so is a property, an operator or a local function whose name any project file
//! declares with `context(…)`. A library function's context parameters are not read (the
//! classpath reader does not keep them): an effect whose only use of its scope is a call of a
//! library function with a `context(CoroutineScope)` parameter would be reported, which none of
//! the libraries checked has. Where options are configured, only calls are followed, against
//! their resolved name and receiver types; operators and conventions are then taken to require a
//! coroutine.
//!
//! A local variable delegated to a `State` (`val latest by rememberUpdatedState(onDone)`,
//! `var n by remember { mutableStateOf(0) }`) or a `Lazy` has the type the delegate holds, where
//! the resolver leaves the type argument unknown: `rememberUpdatedState(x)` and `mutableStateOf(x)`
//! hold `x`'s type.
//!
//! Misses on the fixture (`missed.txt`), each needing what the resolver does not do: callable
//! references to functions that are not local, local extension functions called on a receiver, a
//! local function called before it is declared, the names inside a lambda passed where overloads
//! disagree on the parameter (`LaunchedEffect(key, { … })` fits the `vararg keys` overload too) or
//! assigned to a variable, the types of infix calls (`0 until n`, `a to b`) and of
//! `lazy { { … } }`, extension operators whose name some project function declares `suspend`,
//! properties whose name some project declaration takes context parameters with, and the cases
//! upstream runs with options configured (here with the defaults), which store and pass function
//! references. On Element X (compose-rules 0.6.10's run with full analysis, this rule alone):
//! 108 of 130 findings, none other.

use crate::classpath::param_flags as pf;
use crate::kotlin::KtWorkspace;
use crate::rules::prelude::*;
use crate::sem::infer::{Exp, Val};
use crate::sem::stub::flag;
use crate::sem::ty::{self, Ty};
use crate::sem::{Level, Local, Sem, SigKind};
use std::collections::HashSet;
use std::sync::OnceLock;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnnecessaryLaunchedEffect",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MESSAGE: &str = "LaunchedEffect is unnecessary when its body only calls non-suspending functions. Use keyed SideEffect instead.";
const CS: &str = "kotlinx.coroutines.CoroutineScope";
const RUNTIME: &str = "androidx.compose.runtime";

pub struct Rule {
    allowed_receiver_types: Vec<String>,
    allowed_call_names: Vec<String>,
    known: OnceLock<Known>,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { allowed_receiver_types: Vec::new(), allowed_call_names: Vec::new(), known: OnceLock::new() };
        r.configure(&RuleConfig::empty());
        r
    }
}

/// What is known of the project and its libraries, worked out when first asked.
struct Known {
    /// Whether `androidx.compose.runtime.SideEffect` has an overload with a `key…` parameter.
    keyed_side_effect: bool,
    /// The names of the properties and of the functions the project declares with context
    /// parameters or receivers (`context(…)`), the members of a class declared so included.
    context_props: HashSet<Box<str>>,
    context_funs: HashSet<Box<str>>,
    /// The names of the project's suspend declarations.
    suspend_names: HashSet<Box<str>>,
}

/// Yes, no, or cannot tell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tri {
    Yes,
    No,
    Unk,
}

impl Tri {
    fn or(self, o: Tri) -> Tri {
        match (self, o) {
            (Tri::Yes, _) | (_, Tri::Yes) => Tri::Yes,
            (Tri::No, Tri::No) => Tri::No,
            _ => Tri::Unk,
        }
    }
    fn and(self, o: Tri) -> Tri {
        match (self, o) {
            (Tri::No, _) | (_, Tri::No) => Tri::No,
            (Tri::Yes, Tri::Yes) => Tri::Yes,
            _ => Tri::Unk,
        }
    }
    fn not(self) -> Tri {
        match self {
            Tri::Yes => Tri::No,
            Tri::No => Tri::Yes,
            Tri::Unk => Tri::Unk,
        }
    }
    fn of(b: bool) -> Tri {
        if b {
            Tri::Yes
        } else {
            Tri::No
        }
    }
}

fn unquote(b: &[u8]) -> &[u8] {
    if b.len() >= 2 && b[0] == b'`' && b[b.len() - 1] == b'`' {
        &b[1..b.len() - 1]
    } else {
        b
    }
}

fn name_of(b: &[u8]) -> &str {
    std::str::from_utf8(unquote(b)).unwrap_or("")
}

/// The names a parsed file declares with `context(…)`.
fn collect_context_names(f: &KtFile, props: &mut HashSet<Box<str>>, funs: &mut HashSet<Box<str>>) {
    let has_context = |n: u32| f.tree.child(n, K::ModifierList).is_some_and(|m| f.tree.child(m, K::ContextReceiverList).is_some());
    let mut add = |d: u32| {
        if let Some(nm) = f.name(d) {
            match f.tree.k(d) {
                K::Fun => funs.insert(name_of(nm).into()),
                _ => props.insert(name_of(nm).into()),
            };
        }
    };
    for n in 0..f.tree.len() as u32 {
        match f.tree.k(n) {
            K::Fun | K::Property if has_context(n) => add(n),
            K::Class | K::ObjectDeclaration if has_context(n) => {
                for d in f.tree.descendants(n) {
                    if matches!(f.tree.k(d), K::Fun | K::Property) {
                        add(d);
                    }
                }
            }
            _ => {}
        }
    }
}

fn compute_known(cx: &Sem) -> Known {
    let w = cx.w;
    let mut keyed = w.top_level(RUNTIME, "SideEffect").iter().any(|&id| w.decl(id).params.iter().any(|p| p.name.starts_with("key")));
    if !keyed && w.has_cp {
        keyed = w.cp.callables(RUNTIME, "SideEffect").iter().any(|c| c.params.iter().any(|p| p.name.starts_with("key")));
    }
    let mut context_props = HashSet::new();
    let mut context_funs = HashSet::new();
    let mut suspend_names = HashSet::new();
    let mut ws = KtWorkspace::default();
    for file in &w.files {
        for d in &file.decls {
            if d.flags & flag::SUSPEND != 0 {
                suspend_names.insert(d.name.clone());
            }
        }
        if file.src.windows(8).any(|x| x == b"context(") {
            if let Some(pk) = w.parsed.get(file.file as usize).and_then(|p| p.as_ref()) {
                let f = KtFile::new("", &file.src, &pk.lexed, &pk.tree);
                collect_context_names(&f, &mut context_props, &mut context_funs);
            } else {
                if file.script {
                    ws.parse_script(&file.src);
                } else {
                    ws.parse(&file.src);
                }
                let f = KtFile::new("", &file.src, &ws.lexed, &ws.tree);
                collect_context_names(&f, &mut context_props, &mut context_funs);
            }
        }
    }
    Known { keyed_side_effect: keyed, context_props, context_funs, suspend_names }
}

/// What one `LaunchedEffect` is checked with.
struct Effect<'r> {
    rule: &'r Rule,
    known: &'r Known,
    /// The block of the effect's lambda.
    body: u32,
    /// The effect's lambda.
    lambda: u32,
    /// The text of the effect's callee (`LaunchedEffect`, or an import alias).
    call_name: Vec<u8>,
    /// The names of the file's suspend functions, local ones included.
    file_suspend: HashSet<Vec<u8>>,
    /// The names of the functions declared in blocks of the file, and of those of them with a
    /// receiver.
    local_funs: HashSet<Vec<u8>>,
    local_ext_funs: HashSet<Vec<u8>>,
    configured: bool,
}

impl Effect<'_> {
    /// Whether a property of this name may take context arguments.
    fn ctx(&self, name: &str) -> bool {
        self.known.context_props.contains(name)
    }

    /// Whether a function of this name (an operator, a local function) may take context arguments.
    fn ctx_fun(&self, name: &str) -> bool {
        self.known.context_funs.contains(name)
    }

    /// `KtElement.canResolveToFunctionCall()`.
    fn call_like(&self, f: &KtFile, n: u32) -> bool {
        match f.tree.k(n) {
            K::Binary => !matches!(f.op_text(n), b"=" | b"&&" | b"||" | b"?:" | b"===" | b"!=="),
            K::Call | K::Prefix | K::Postfix | K::ArrayAccess | K::CallableRef | K::DestructuringEntry | K::For | K::PropertyDelegate => true,
            _ => false,
        }
    }

    /// The ancestors of `n` below the effect's body, innermost first.
    fn ancestors(&self, f: &KtFile, n: u32) -> Vec<u32> {
        let mut v = Vec::new();
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            if a == self.body {
                break;
            }
            v.push(a);
            p = f.tree.parent_of(a);
        }
        v
    }

    /// `isInsideNestedExternalReceiverLambda`: a lambda or function between `n` and the body whose
    /// receiver is a `CoroutineScope` (or a subtype) that is not nullable.
    fn nested(&self, cx: &mut Sem, n: u32) -> Tri {
        let f = cx.f;
        let mut r = Tri::No;
        for a in self.ancestors(f, n) {
            let t = match f.tree.k(a) {
                K::Lambda => {
                    let sig = cx.lambda_sig(a);
                    if !sig.known {
                        Tri::Unk
                    } else {
                        match sig.recv.clone() {
                            None => Tri::No,
                            Some(t) => scope_or_sub(cx, &t),
                        }
                    }
                }
                K::Fun => match receiver_type(f, a) {
                    None => Tri::No,
                    Some(tr) => {
                        let t = cx.type_of_ref(tr);
                        scope_or_sub(cx, &t)
                    }
                },
                _ => continue,
            };
            r = r.or(t);
            if r == Tri::Yes {
                return r;
            }
        }
        r
    }

    /// `isResolvedInlineArgument` of the call an expression is an argument of.
    fn inline_arg(&self, cx: &mut Sem, e: u32) -> Tri {
        let f = cx.f;
        let mut top = e;
        while let Some(p) = f.tree.parent_of(top).filter(|&p| matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated)) {
            top = p;
        }
        match f.tree.parent_of(top).map(|p| f.tree.k(p)) {
            Some(K::LambdaArgument | K::ValueArgument) => {}
            // Not an argument: the mapping of the call around holds no argument that is it.
            _ => return Tri::No,
        }
        let (call, pos) = match cx.expected(e) {
            Exp::Arg(call, pos) => (call, pos),
            _ => return Tri::Unk,
        };
        let Ok(cands) = cx.call_cands(call) else { return Tri::Unk };
        if cands.is_empty() {
            return Tri::Unk;
        }
        let mut r: Option<Tri> = None;
        for c in &cands {
            let inline = c.sig.kind == SigKind::Fun
                && c.sig.flags & flag::INLINE != 0
                && Sem::param_at(&c.sig, &pos).is_some_and(|p| p.flags & (pf::NOINLINE | pf::CROSSINLINE) == 0);
            let t = Tri::of(inline);
            r = match r {
                None => Some(t),
                Some(prev) if prev == t => Some(prev),
                Some(_) => return Tri::Unk,
            };
        }
        r.unwrap_or(Tri::Unk)
    }

    /// `isInsideDeferredLambda`, and `isInsideInvokedLocalLambda` (whether the nearest lambda that
    /// is not an inline argument is invoked where it stands).
    fn deferred(&self, cx: &mut Sem, n: u32) -> (Tri, Tri) {
        let f = cx.f;
        let mut deferred = Tri::No;
        let mut invoked: Option<Tri> = None;
        for a in self.ancestors(f, n) {
            if f.tree.k(a) != K::Lambda {
                continue;
            }
            let inline = self.inline_arg(cx, a);
            deferred = deferred.or(inline.not());
            if invoked.is_none() {
                match inline {
                    Tri::Yes => {}
                    Tri::Unk => invoked = Some(Tri::Unk),
                    Tri::No => invoked = Some(self.invoked_here(f, a)),
                }
            }
        }
        (deferred, invoked.unwrap_or(Tri::No))
    }

    /// Whether a lambda is invoked where it stands: called directly (`{ … }()`), or stored in a
    /// local variable that may be called (not followed here).
    fn invoked_here(&self, f: &KtFile, lambda: u32) -> Tri {
        // `isDirectlyInvoked`.
        let mut prev = lambda;
        let mut through_arg = false;
        let mut p = f.tree.parent_of(lambda);
        while let Some(a) = p {
            if a == self.body || f.tree.k(a) == K::Property {
                break;
            }
            match f.tree.k(a) {
                K::ValueArgument | K::LambdaArgument => through_arg = true,
                K::Call if !through_arg && f.tree.first_child(a) == Some(prev) => return Tri::Yes,
                _ => {}
            }
            prev = a;
            p = f.tree.parent_of(a);
        }
        // `localLambdaProperty`: the nearest property's initializer.
        let mut p = f.tree.parent_of(lambda);
        while let Some(a) = p {
            if f.tree.k(a) == K::Property {
                if initializer(f, a).map(|i| deparenthesize(f, i)) == Some(lambda) {
                    return Tri::Unk;
                }
                break;
            }
            p = f.tree.parent_of(a);
        }
        // `assignedLocalProperty`: the nearest binary expression, an assignment of it.
        let mut p = f.tree.parent_of(lambda);
        while let Some(a) = p {
            if f.tree.k(a) == K::Binary {
                if f.op_text(a) == b"=" && f.tree.last_child(a).map(|r| deparenthesize(f, r)) == Some(lambda) {
                    return Tri::Unk;
                }
                break;
            }
            p = f.tree.parent_of(a);
        }
        Tri::No
    }

    /// Whether a callable reference is certainly not invoked (`isInvokedCallableReference` is
    /// false): an argument of a call that does not inline it.
    fn reference_not_invoked(&self, cx: &mut Sem, r: u32) -> bool {
        let f = cx.f;
        let mut top = r;
        while let Some(p) = f.tree.parent_of(top).filter(|&p| matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated)) {
            top = p;
        }
        if f.tree.parent_of(top).map(|p| f.tree.k(p)) != Some(K::ValueArgument) {
            return false;
        }
        self.inline_arg(cx, r) == Tri::No
    }

    /// `hasCoroutineScopeReceiver(effectBody, includeNestedReceiverContextArguments)` of a
    /// call-like element.
    fn has_scope_receiver(&self, cx: &mut Sem, n: u32, include_nested_ctx: bool) -> Tri {
        let f = cx.f;
        let ex = explicit(f, n);
        let nested = if ex && include_nested_ctx { Tri::No } else { self.nested(cx, n) };
        let include_fn = if ex { Tri::No } else { nested.not() };
        let include_ctx = if include_nested_ctx { Tri::Yes } else { nested.not() };
        match f.tree.k(n) {
            K::Call => {
                if lambda_literal_call(f, n) {
                    return Tri::No;
                }
                let Some(name) = callee_name(f, n) else { return Tri::Unk };
                let name = name_of(name).to_string();
                let Ok(cands) = cx.call_cands(n) else { return Tri::Unk };
                if cands.is_empty() {
                    return Tri::Unk;
                }
                let mut r = Tri::No;
                for c in &cands {
                    let fn_scope = if c.sig.flags & flag::FN_INVOKE != 0 {
                        Tri::No
                    } else if c.sig.member && c.sig.recv.is_some() {
                        Tri::Unk
                    } else {
                        match &c.recv {
                            None => Tri::No,
                            Some(Ty::Class { fq, .. }) => Tri::of(&**fq == CS),
                            Some(_) => Tri::Unk,
                        }
                    };
                    let local_fun = c.sig.flags & flag::FN_INVOKE == 0 && c.sig.owner.is_empty() && c.sig.decl.is_none();
                    let ctx_scope = if c.sig.flags & flag::CONTEXT != 0 || (c.sig.flags & flag::FN_INVOKE != 0 && self.ctx(&name)) || (local_fun && self.ctx_fun(&name)) { Tri::Unk } else { Tri::No };
                    r = r.or(include_fn.and(fn_scope)).or(include_ctx.and(ctx_scope));
                }
                r
            }
            K::PropertyDelegate => Tri::No,
            K::Binary | K::Prefix | K::Postfix | K::ArrayAccess | K::For => {
                // An explicit receiver: only context arguments count.
                if self.known.context_funs.is_empty() {
                    Tri::No
                } else {
                    include_ctx.and(Tri::Unk)
                }
            }
            K::DestructuringEntry if ex => {
                if self.known.context_funs.is_empty() {
                    Tri::No
                } else {
                    include_ctx.and(Tri::Unk)
                }
            }
            K::CallableRef if self.local_fun_ref(cx, n).is_some() => Tri::No,
            _ => Tri::Unk,
        }
    }

    /// Whether compose-rules certainly drops a call-like candidate before asking about it.
    fn dropped(&self, cx: &mut Sem, n: u32) -> bool {
        let f = cx.f;
        if f.tree.k(n) == K::CallableRef && self.reference_not_invoked(cx, n) {
            return true;
        }
        // Inside a function declared in the body.
        if self.ancestors(f, n).iter().any(|&a| f.tree.k(a) == K::Fun) && !self.configured && self.has_scope_receiver(cx, n, true) == Tri::No {
            return true;
        }
        let (deferred, invoked) = self.deferred(cx, n);
        deferred == Tri::Yes && invoked == Tri::No && self.has_scope_receiver(cx, n, false) == Tri::No
    }

    /// Whether a function-like candidate certainly does not require a coroutine.
    fn call_like_ok(&self, cx: &mut Sem, n: u32) -> bool {
        let f = cx.f;
        match f.tree.k(n) {
            K::Call => self.call_ok(cx, n),
            _ if self.configured => false,
            K::Binary => {
                let op = f.op_text(n);
                let mut kids = f.tree.children(n).filter(|&c| f.tree.k(c) != K::OperationRef);
                let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return false };
                let (recv, names): (u32, &[&str]) = match op {
                    b"==" | b"!=" => return !self.ctx_fun("equals"),
                    b"+" => (l, &["plus"]),
                    b"-" => (l, &["minus"]),
                    b"*" => (l, &["times"]),
                    b"/" => (l, &["div"]),
                    b"%" => (l, &["rem"]),
                    b".." => (l, &["rangeTo"]),
                    b"..<" => (l, &["rangeUntil"]),
                    b"<" | b">" | b"<=" | b">=" => (l, &["compareTo"]),
                    b"in" | b"!in" => (r, &["contains"]),
                    // Compound assignments: on a `var`, the compiler's call is no plain function call.
                    b"+=" | b"-=" | b"*=" | b"/=" | b"%=" => return false,
                    // An infix function's name.
                    _ => {
                        if !op.first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_' || *b == b'`') {
                            return false;
                        }
                        let name = name_of(op).to_string();
                        let t = operand_type(cx, l);
                        return self.op_ok(cx, &t, &name, 1);
                    }
                };
                let t = operand_type(cx, recv);
                names.iter().all(|nm| self.op_ok(cx, &t, nm, 1))
            }
            K::Prefix => {
                let Some(e) = f.tree.children(n).find(|&c| f.tree.k(c) != K::OperationRef) else { return false };
                let name = match f.op_text(n) {
                    b"!" => "not",
                    b"-" => "unaryMinus",
                    b"+" => "unaryPlus",
                    _ => return false,
                };
                // `-1`: a constant, no call.
                if matches!(f.tree.k(deparenthesize(f, e)), K::IntConst | K::FloatConst) {
                    return false;
                }
                let t = operand_type(cx, e);
                self.op_ok(cx, &t, name, 0)
            }
            K::ArrayAccess => {
                let Some(array) = f.tree.first_child(n) else { return false };
                let Some(indices) = f.tree.child(n, K::Indices) else { return false };
                let count = f.tree.children(indices).count();
                let mut set = false;
                if let Some(p) = f.tree.parent_of(n) {
                    match f.tree.k(p) {
                        K::Binary if f.tree.first_child(p) == Some(n) => match f.op_text(p) {
                            b"=" => set = true,
                            b"+=" | b"-=" | b"*=" | b"/=" | b"%=" => return false,
                            _ => {}
                        },
                        K::Prefix | K::Postfix if matches!(f.op_text(p), b"++" | b"--") => return false,
                        _ => {}
                    }
                }
                let t = operand_type(cx, array);
                if set {
                    self.op_ok(cx, &t, "set", count + 1)
                } else {
                    self.op_ok(cx, &t, "get", count)
                }
            }
            K::For => self.for_ok(cx, n),
            K::DestructuringEntry => {
                let Some(d) = f.tree.parent_of(n) else { return false };
                let Some(init) = initializer(f, d) else { return false };
                let index = f.tree.children(d).filter(|&c| f.tree.k(c) == K::DestructuringEntry).position(|c| c == n).unwrap_or(0);
                let t = operand_type(cx, init);
                self.op_ok(cx, &t, &format!("component{}", index + 1), 0)
            }
            // `::local`: a reference to a local function without a receiver that is not suspend.
            K::CallableRef => self.local_fun_ref(cx, n).is_some_and(|fun| !f.has_modifier(fun, Soft::Suspend)),
            _ => false,
        }
    }

    /// The local function a callable reference without a receiver (`::name`) means: the nearest
    /// local declaration of that name, when it is a function without a receiver.
    fn local_fun_ref(&self, cx: &mut Sem, r: u32) -> Option<u32> {
        let f = cx.f;
        if f.tree.children(r).count() != 1 {
            return None;
        }
        let name_ref = f.tree.first_child(r).filter(|&c| f.tree.k(c) == K::NameRef)?;
        let name = f.text(name_ref);
        if self.ctx_fun(name_of(name)) {
            return None;
        }
        let mut cur = cx.cursor(name_ref);
        while let Some(level) = cx.next_level(&mut cur, name) {
            match level {
                Level::Locals(ls) if ls.is_empty() => {}
                Level::Locals(ls) => {
                    return match ls.as_slice() {
                        [Local::Fun(fun)] if receiver_type(f, *fun).is_none() => Some(*fun),
                        _ => None,
                    };
                }
                _ => return None,
            }
        }
        None
    }

    /// Whether a function or operator of this name may be suspend: one of the project's, one of
    /// this file's, or one that the file's imports and package offer, or one it cannot tell.
    fn name_may_suspend(&self, cx: &mut Sem, name: &str) -> bool {
        if self.known.suspend_names.contains(name) || self.file_suspend.contains(name.as_bytes()) {
            return true;
        }
        let fs = cx.fs;
        let sc = cx.scan_scopes(fs, name);
        sc.unknown_explicit || sc.unknown_star || sc.levels.iter().any(|l| l.iter().any(|s| s.flags & flag::SUSPEND != 0))
    }

    /// Whether the operator `name` applied to a value of type `t` (with `arity` arguments) is a
    /// call of a function that is certainly not suspend: its members that fit say so, or, where
    /// it has none (an extension), the file sees extensions of that name and none of that name
    /// may be suspend.
    fn op_ok(&self, cx: &mut Sem, t: &Ty, name: &str, arity: usize) -> bool {
        if self.ctx_fun(name) || !matches!(t, Ty::Class { .. }) {
            return false;
        }
        let (mems, complete) = cx.members(t, name);
        if !complete {
            return false;
        }
        let fitting: Vec<_> = mems.iter().filter(|m| m.sig.kind == SigKind::Fun && m.sig.recv.is_none() && m.sig.params.len() == arity).collect();
        if !fitting.is_empty() {
            return fitting.iter().all(|m| m.sig.flags & (flag::SUSPEND | flag::CONTEXT) == 0);
        }
        if mems.iter().any(|m| m.sig.kind != SigKind::Fun) || self.name_may_suspend(cx, name) {
            return false;
        }
        let fs = cx.fs;
        let sc = cx.scan_scopes(fs, name);
        sc.exts.iter().any(|s| s.kind == SigKind::Fun)
    }

    /// Whether a `for` loop's `iterator`, `hasNext` and `next` are certainly not suspend.
    fn for_ok(&self, cx: &mut Sem, lp: u32) -> bool {
        let f = cx.f;
        if ["iterator", "hasNext", "next"].iter().any(|n| self.ctx_fun(n)) {
            return false;
        }
        let Some(range) = f.tree.child(lp, K::LoopRange).and_then(|r| f.tree.first_child(r)) else { return false };
        let t = operand_type(cx, range);
        let Ty::Class { fq, .. } = &t else { return false };
        // The extensions of the standard library that make a map or a text iterable are not suspend.
        let ext = matches!(cx.as_super(&ty::cls(fq), "kotlin.collections.Map"), Ok(Some(_))) || matches!(cx.as_super(&ty::cls(fq), "kotlin.CharSequence"), Ok(Some(_)));
        if ext {
            return !self.file_suspend.contains(&b"iterator"[..]) && !self.known.suspend_names.contains("iterator");
        }
        let (mems, complete) = cx.members(&t, "iterator");
        if !complete {
            return false;
        }
        let its: Vec<_> = mems.iter().filter(|m| m.sig.kind == SigKind::Fun && m.sig.recv.is_none() && m.sig.params.is_empty()).collect();
        if its.is_empty() || its.iter().any(|m| m.sig.flags & flag::SUSPEND != 0) {
            return false;
        }
        let mut ret: Option<Ty> = None;
        for m in &its {
            let r = ty::subst(&m.sig.ret, &m.env);
            match &ret {
                None => ret = Some(r),
                Some(p) if *p == r => {}
                Some(_) => return false,
            }
        }
        let Some(it) = ret else { return false };
        if !matches!(it, Ty::Class { .. }) {
            return false;
        }
        for name in ["hasNext", "next"] {
            let (mems, complete) = cx.members(&it, name);
            let fits: Vec<_> = mems.iter().filter(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty()).collect();
            if !complete || fits.is_empty() || fits.iter().any(|m| m.sig.flags & flag::SUSPEND != 0) {
                return false;
            }
        }
        true
    }

    /// Whether a function-typed value called as a function is certainly not a suspend call (and
    /// has no receiver the effect's scope could be).
    fn value_invoke_ok(&self, cx: &mut Sem, call: u32, name: &[u8]) -> bool {
        let plain = |t: &Ty| matches!(t, Ty::Class { suspend_fn: false, ext_fn: false, .. }) && ty::fn_parts(t).is_some();
        // `state.eventSink(…)`: a property of the receiver's type, of a function type.
        if let Some(recv) = cx.call_receiver(call) {
            let t = cx.type_of(recv);
            if !matches!(t, Ty::Class { .. }) {
                return false;
            }
            let (mems, complete) = cx.members(&t, name_of(name));
            return complete && !mems.is_empty() && mems.iter().all(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && plain(&ty::subst(&m.sig.ret, &m.env)));
        }
        match cx.resolve_value(call, name) {
            Val::Local(l @ (Local::Var(_) | Local::CtorParam(_) | Local::It(_))) => {
                let t = cx.local_type(l);
                plain(&t)
            }
            Val::Member(m) => plain(&ty::subst(&m.sig.ret, &m.env)),
            Val::Top(sigs) => !sigs.is_empty() && sigs.iter().all(|s| s.kind == SigKind::Prop && s.recv.is_none() && plain(&s.ret)),
            _ => false,
        }
    }

    /// `name(…)` without a receiver, where the name is a local variable initialized with a lambda
    /// and without a declared type: a call of the lambda's type's `invoke`, a function type that
    /// is neither suspend nor with a receiver.
    fn lambda_local_call(&self, cx: &mut Sem, call: u32, name: &[u8]) -> bool {
        let f = cx.f;
        if cx.call_receiver(call).is_some() || self.local_funs.contains(name) {
            return false;
        }
        let Val::Local(Local::Var(v)) = cx.resolve_value(call, name) else { return false };
        if f.tree.k(v) != K::Property {
            return false;
        }
        if f.tree.child(v, K::PropertyDelegate).is_some() {
            let t = delegated_type(cx, v);
            return matches!(t, Ty::Class { suspend_fn: false, ext_fn: false, .. }) && ty::fn_parts(&t).is_some();
        }
        if declared_type(f, v).is_some() {
            return false;
        }
        let Some(init) = initializer(f, v).map(|i| deparenthesize(f, i)) else { return false };
        match f.tree.k(init) {
            K::Lambda => true,
            // An anonymous function without a receiver, not suspend.
            K::Fun => f.name(init).is_none() && receiver_type(f, init).is_none() && !f.has_modifier(init, Soft::Suspend),
            _ => false,
        }
    }

    /// Whether a call certainly does not require a coroutine (`isSuspendOrUnresolvedCall` is
    /// false).
    fn call_ok(&self, cx: &mut Sem, call: u32) -> bool {
        let f = cx.f;
        if lambda_literal_call(f, call) {
            return !self.configured;
        }
        let Some(name) = callee_name(f, call) else { return false };
        let name = unquote(name);
        let name_s = name_of(name).to_string();
        if self.file_suspend.contains(name) {
            return false;
        }
        if !self.configured && self.lambda_local_call(cx, call, name) {
            return true;
        }
        // `block.invoke()` of a suspend function type: the type's `invoke` is not marked suspend.
        if let Some(recv) = cx.call_receiver(call) {
            if matches!(cx.type_of(recv), Ty::Class { suspend_fn: true, .. }) {
                return false;
            }
        }
        let Ok(cands) = cx.call_cands(call) else { return false };
        if cands.is_empty() {
            return false;
        }
        let ex = explicit(f, call);
        let mut nested: Option<Tri> = None;
        for c in &cands {
            if c.sig.flags & (flag::SUSPEND | flag::CONTEXT) != 0 {
                return false;
            }
            let value_invoke = c.sig.flags & flag::FN_INVOKE != 0;
            let local_fun = !value_invoke && c.sig.kind == SigKind::Fun && c.sig.owner.is_empty() && c.sig.decl.is_none();
            if (value_invoke && self.ctx(&name_s)) || (local_fun && self.ctx_fun(&name_s)) {
                return false;
            }
            if value_invoke {
                if !self.value_invoke_ok(cx, call, name) {
                    return false;
                }
            } else if local_fun && !self.local_funs.contains(name) {
                return false;
            }
            // `isConfiguredCall` and `hasConfiguredReceiverType`.
            if !self.rule.allowed_call_names.is_empty() {
                let fq = format!("{}.{}", c.sig.owner, c.sig.name);
                let tail = format!(".{}", c.sig.name);
                if self.rule.allowed_call_names.iter().any(|a| *a == fq || (c.sig.member && a.ends_with(&tail))) {
                    return false;
                }
            }
            if !self.rule.allowed_receiver_types.is_empty() && c.sig.kind != SigKind::Ctor {
                match &c.recv {
                    None if c.sig.member || value_invoke => return false,
                    None => {}
                    Some(Ty::Class { fq, .. }) => {
                        if self.rule.allowed_receiver_types.iter().any(|a| **a == **fq) {
                            return false;
                        }
                    }
                    Some(_) => return false,
                }
            }
            // A dispatch or extension receiver that is the effect's scope.
            if !ex {
                let fn_scope = if value_invoke || local_fun || c.sig.kind == SigKind::Ctor {
                    Tri::No
                } else if c.sig.member && c.sig.recv.is_some() {
                    Tri::Unk
                } else {
                    match &c.recv {
                        // A Java static, or the `invoke` of a value's class (no `CoroutineScope`
                        // has one): no receiver that is the effect's scope.
                        None => Tri::of(c.sig.member && c.sig.flags & flag::STATIC == 0 && &*c.sig.name != "invoke"),
                        Some(Ty::Class { fq, .. }) => Tri::of(&**fq == CS),
                        Some(_) => Tri::Unk,
                    }
                };
                if fn_scope != Tri::No {
                    let nt = *nested.get_or_insert_with(|| self.nested(cx, call));
                    if nt != Tri::Yes {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whether a name or `this` certainly does not mean the effect's scope (`usesCoroutineScope`
    /// is false).
    fn name_ok(&self, cx: &mut Sem, n: u32) -> bool {
        let f = cx.f;
        if f.tree.k(n) == K::This {
            return self.this_ok(cx, n);
        }
        let text = f.text(n);
        let name_s = name_of(text).to_string();
        let Some(p) = f.tree.parent_of(n) else { return false };
        match f.tree.k(p) {
            // A type's name, an argument's name.
            K::UserType | K::ValueArgumentName => return true,
            K::CallableRef if f.tree.last_child(p) == Some(n) => {
                // `x::name`: an explicit receiver, so only context arguments count. `::name`: a
                // local function without a receiver is followed.
                return if f.tree.children(p).count() == 2 { !self.ctx(&name_s) } else { self.local_fun_ref(cx, p).is_some() };
            }
            K::DotQualified | K::SafeQualified if f.tree.last_child(p) == Some(n) && f.tree.first_child(p) != Some(n) => {
                return !self.ctx(&name_s);
            }
            K::Call if f.tree.first_child(p) == Some(n) => return self.callee_ok(cx, p, n),
            _ => {}
        }
        self.value_ok(cx, n, text)
    }

    /// A name used as a value, without an explicit receiver.
    fn value_ok(&self, cx: &mut Sem, n: u32, text: &[u8]) -> bool {
        let name_s = name_of(text).to_string();
        if self.ctx(&name_s) {
            return false;
        }
        let needs_nested = match cx.resolve_value(n, text) {
            Val::Local(_) | Val::NodeMember(_) | Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => false,
            Val::Member(m) => &*m.sig.owner == CS,
            Val::Top(sigs) => {
                let mut any = false;
                for s in &sigs {
                    if self.ctx(&s.name) {
                        return false;
                    }
                    any |= match &s.recv {
                        // An extension property: the receiver it is read on may be the effect's
                        // scope where its type is the scope's or a supertype's.
                        Some(Ty::Class { fq, .. }) => &**fq == CS || &**fq == "kotlin.Any",
                        Some(_) => true,
                        None => &*s.owner == "kotlin.coroutines" && &*s.name == "coroutineContext",
                    };
                }
                any
            }
            Val::Unknown(_) => return false,
        };
        !needs_nested || self.nested(cx, n) == Tri::Yes
    }

    /// The callee of a call, as a name: the function it means must not take a `CoroutineScope`
    /// receiver (nor be a property that does).
    fn callee_ok(&self, cx: &mut Sem, call: u32, callee: u32) -> bool {
        let f = cx.f;
        let text = f.text(callee);
        let name = unquote(text);
        let name_s = name_of(text).to_string();
        if self.ctx(&name_s) {
            return false;
        }
        if explicit(f, callee) || self.lambda_local_call(cx, call, name) {
            return true;
        }
        let Ok(cands) = cx.call_cands(call) else { return false };
        if cands.is_empty() {
            return false;
        }
        let mut needs_nested = false;
        for c in &cands {
            if c.sig.flags & flag::FN_INVOKE != 0 || &*c.sig.name != name_s {
                // A value called through `invoke`: the name means the value.
                if !self.value_ok(cx, callee, text) {
                    return false;
                }
                continue;
            }
            if c.sig.kind == SigKind::Fun && c.sig.owner.is_empty() && c.sig.decl.is_none() {
                // A local function: its receiver is not in its signature here.
                if self.local_ext_funs.contains(name) {
                    needs_nested = true;
                }
                continue;
            }
            needs_nested |= match &c.sig.recv {
                Some(Ty::Class { fq, .. }) => &**fq == CS,
                Some(Ty::Param { .. }) | None => false,
                Some(_) => true,
            };
            needs_nested |= c.sig.member && &*c.sig.owner == CS;
        }
        !needs_nested || self.nested(cx, callee) == Tri::Yes
    }

    /// `this`: it must not be the effect's scope.
    fn this_ok(&self, cx: &mut Sem, n: u32) -> bool {
        let f = cx.f;
        let label = f.tree.child(n, K::LabelQualifier).map(|q| {
            let t = f.text(q);
            unquote(t.strip_prefix(b"@").unwrap_or(t)).to_vec()
        });
        let refs_effect = match &label {
            None => true,
            Some(l) => self.label_is_effect(f, n, l),
        };
        if !refs_effect {
            return true;
        }
        if label.is_none() && self.nested(cx, n) == Tri::Yes {
            return true;
        }
        let t = cx.this_type(n);
        matches!(&t, Ty::Class { fq, .. } if &**fq != CS)
    }

    /// `referencesEffectReceiver` for a labelled `this`.
    fn label_is_effect(&self, f: &KtFile, n: u32, label: &[u8]) -> bool {
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            if f.tree.k(a) == K::Labeled {
                let q = f.tree.child(a, K::LabelQualifier).map(|q| f.text(q)).unwrap_or(b"");
                let q = unquote(q.strip_suffix(b"@").unwrap_or(q));
                if q == label {
                    return f.tree.last_child(a).map(|b| deparenthesize(f, b)) == Some(self.lambda);
                }
            }
            p = f.tree.parent_of(a);
        }
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            if f.tree.k(a) == K::Lambda {
                // The lambda's nearest call, by its callee's text.
                let mut q = f.tree.parent_of(a);
                while let Some(c) = q {
                    if f.tree.k(c) == K::Call {
                        break;
                    }
                    q = f.tree.parent_of(c);
                }
                if let Some(c) = q {
                    if f.tree.first_child(c).map(|e| f.text(e)) == Some(label) {
                        return a == self.lambda;
                    }
                }
            }
            p = f.tree.parent_of(a);
        }
        label == unquote(&self.call_name)
    }

    /// Whether nothing in the effect's body certainly or possibly requires a coroutine.
    fn nothing_requires_coroutine(&self, cx: &mut Sem) -> bool {
        let f = cx.f;
        for n in self.body + 1..f.tree.end[self.body as usize] {
            let k = f.tree.k(n);
            let call_like = self.call_like(f, n);
            if !call_like && !matches!(k, K::NameRef | K::This) {
                continue;
            }
            if call_like {
                if self.dropped(cx, n) {
                    continue;
                }
                if !self.call_like_ok(cx, n) {
                    return false;
                }
            } else if !self.name_ok(cx, n) {
                return false;
            }
        }
        true
    }
}

/// Whether a type is a `CoroutineScope` or one of its subtypes, not nullable.
fn scope_or_sub(cx: &mut Sem, t: &Ty) -> Tri {
    match t {
        Ty::Class { null: crate::classpath::Null::Nullable, .. } => Tri::No,
        Ty::Class { fq, .. } if &**fq == CS => Tri::Yes,
        Ty::Class { .. } => match cx.as_super(t, CS) {
            Ok(Some(_)) => Tri::Yes,
            Err(()) => Tri::No,
            Ok(None) => Tri::Unk,
        },
        _ => Tri::Unk,
    }
}

/// The type of a local variable delegated to a compose `State` (`by rememberUpdatedState(x)`,
/// `by remember { mutableStateOf(x) }`) or a `Lazy`, without a declared type: the delegate's
/// value type, which its `getValue` returns. `Unknown` otherwise.
fn delegated_type(cx: &mut Sem, v: u32) -> Ty {
    let f = cx.f;
    if declared_type(f, v).is_some() {
        return Ty::Unknown;
    }
    let Some(d) = f.tree.child(v, K::PropertyDelegate).and_then(|d| f.tree.first_child(d)) else { return Ty::Unknown };
    held_type(cx, d, 0)
}

/// The value a `State` or `Lazy` expression holds. Where `Sem::type_of` leaves the type argument
/// unknown, the calls composables write are followed: `rememberUpdatedState(x)` and
/// `mutableStateOf(x)` hold `x`'s type (their `T` has nothing else to be inferred from), and
/// `remember { … }` / `rememberSaveable { … }` give what their lambda's last expression is.
fn held_type(cx: &mut Sem, e: u32, depth: u32) -> Ty {
    let f = cx.f;
    let e = deparenthesize(f, e);
    let t = cx.type_of(e);
    if matches!(t, Ty::Class { .. }) {
        for holder in ["androidx.compose.runtime.State", "kotlin.Lazy"] {
            if let Ok(Some(Ty::Class { args, .. })) = cx.as_super(&t, holder) {
                if let Some(a @ Ty::Class { .. }) = args.first().map(|a| &a.ty) {
                    return a.clone();
                }
                break;
            }
        }
    }
    if f.tree.k(e) != K::Call || depth > 2 {
        return Ty::Unknown;
    }
    let Ok(cands) = cx.call_cands(e) else { return Ty::Unknown };
    let Some(first) = cands.first() else { return Ty::Unknown };
    let name = first.sig.name.clone();
    if !cands.iter().all(|c| c.sig.name == name && !c.sig.member && matches!(&*c.sig.owner, "androidx.compose.runtime" | "androidx.compose.runtime.saveable")) {
        return Ty::Unknown;
    }
    match &*name {
        "rememberUpdatedState" | "mutableStateOf" => {
            // The value argument, the first one.
            let Some(arg) = value_args(f, e).next().filter(|&a| f.tree.child(a, K::ValueArgumentName).is_none()).and_then(|a| arg_expression(f, a)) else { return Ty::Unknown };
            match cx.type_of(arg) {
                t @ Ty::Class { .. } => t,
                _ => Ty::Unknown,
            }
        }
        "remember" | "rememberSaveable" => {
            let Some(lambda) = f.tree.children(e).filter(|&c| f.tree.k(c) == K::LambdaArgument).last().and_then(|a| f.tree.first_child(a)).map(|l| deparenthesize(f, l)) else { return Ty::Unknown };
            let Some(last) = f.tree.child(lambda, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::Block)).and_then(|b| f.tree.last_child(b)) else { return Ty::Unknown };
            if !is_expression(f.tree.k(last)) {
                return Ty::Unknown;
            }
            held_type(cx, last, depth + 1)
        }
        _ => Ty::Unknown,
    }
}

/// The type of an operand: `Sem::type_of`, and for a local variable delegated to a `State` or a
/// `Lazy` that it does not type, the delegate's value type.
fn operand_type(cx: &mut Sem, e: u32) -> Ty {
    let f = cx.f;
    let t = cx.type_of(e);
    if !matches!(t, Ty::Unknown) {
        return t;
    }
    let e = deparenthesize(f, e);
    if f.tree.k(e) != K::NameRef {
        return t;
    }
    match cx.resolve_value(e, f.text(e)) {
        Val::Local(Local::Var(v)) if f.tree.k(v) == K::Property && f.tree.child(v, K::PropertyDelegate).is_some() => delegated_type(cx, v),
        _ => t,
    }
}

/// `{ … }()` or `({ … })()`: the `invoke` of a lambda literal's own type, a function type that is
/// neither suspend nor with a receiver.
fn lambda_literal_call(f: &KtFile, call: u32) -> bool {
    f.tree.first_child(call).is_some_and(|c| matches!(f.tree.k(c), K::Parenthesized | K::Lambda) && f.tree.k(deparenthesize(f, c)) == K::Lambda)
}

/// `hasExplicitReceiver()`.
fn explicit(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::Binary | K::Prefix | K::Postfix | K::ArrayAccess | K::PropertyDelegate => true,
        K::For => f.tree.child(n, K::LoopRange).is_some(),
        K::DestructuringEntry => f.tree.parent_of(n).is_some_and(|d| initializer(f, d).is_some()),
        _ => {
            let Some(p) = f.tree.parent_of(n) else { return false };
            match f.tree.k(p) {
                K::DotQualified | K::SafeQualified => f.tree.last_child(p) == Some(n) && f.tree.first_child(p) != Some(n),
                K::Call => {
                    f.tree.first_child(p) == Some(n)
                        && f.tree.parent_of(p).is_some_and(|q| matches!(f.tree.k(q), K::DotQualified | K::SafeQualified) && f.tree.last_child(q) == Some(p) && f.tree.first_child(q) != Some(p))
                }
                K::CallableRef => f.tree.last_child(p) == Some(n) && f.tree.children(p).count() == 2,
                _ => false,
            }
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.allowed_receiver_types = super::compose_common::cfg_set(cfg, "allowedCallReceiverTypes");
        self.allowed_call_names = super::compose_common::cfg_set(cfg, "allowedCallNames");
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Sem, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return };
        let callee_text = unquote(f.text(callee));
        if callee_text != b"LaunchedEffect" && !cx.fs.imports.iter().any(|i| i.aliased && i.path.ends_with(".LaunchedEffect") && i.name.as_bytes() == callee_text) {
            return;
        }
        // `isResolvedCallToAnyOf(LaunchedEffect)`.
        let Ok(mut cands) = cx.call_cands(call) else { return };
        if cands.is_empty() || !cands.iter().all(|c| c.sig.kind == SigKind::Fun && !c.sig.member && c.sig.recv.is_none() && &*c.sig.owner == RUNTIME && &*c.sig.name == "LaunchedEffect") {
            return;
        }
        let known = self.known.get_or_init(|| compute_known(cx));
        if !known.keyed_side_effect {
            return;
        }
        // `lambdaArgumentMappedTo("block")`: the first lambda, value arguments before trailing
        // ones, that the call passes as `block`.
        let mut lambdas: Vec<u32> = value_args(f, call).filter_map(|a| arg_expression(f, a)).map(|e| deparenthesize(f, e)).filter(|&e| f.tree.k(e) == K::Lambda).collect();
        lambdas.extend(f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).filter_map(|a| f.tree.first_child(a)).map(|e| deparenthesize(f, e)).filter(|&e| f.tree.k(e) == K::Lambda));
        // Of the overloads that fit, one without a `vararg` parameter is the one the compiler
        // chooses over one with.
        if cands.len() > 1 && cands.iter().any(|c| !c.sig.params.iter().any(|p| p.vararg)) {
            cands.retain(|c| !c.sig.params.iter().any(|p| p.vararg));
        }
        let mut lambda = None;
        for l in lambdas {
            let Exp::Arg(c, pos) = cx.expected(l) else { return };
            if c != call {
                return;
            }
            let mut block = None;
            for cand in &cands {
                let is_block = Sem::param_at(&cand.sig, &pos).is_some_and(|p| &*p.name == "block");
                match block {
                    None => block = Some(is_block),
                    Some(b) if b == is_block => {}
                    Some(_) => return,
                }
            }
            if block == Some(true) {
                lambda = Some(l);
                break;
            }
        }
        let Some(lambda) = lambda else { return };
        let Some(body) = f.tree.child(lambda, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::Block)) else { return };
        let mut file_suspend = HashSet::new();
        let mut local_funs = HashSet::new();
        let mut local_ext_funs = HashSet::new();
        for n in 0..f.tree.len() as u32 {
            if f.tree.k(n) != K::Fun {
                continue;
            }
            let Some(nm) = f.name(n) else { continue };
            let nm = unquote(nm).to_vec();
            if f.has_modifier(n, Soft::Suspend) {
                file_suspend.insert(nm.clone());
            }
            if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::Block) {
                if receiver_type(f, n).is_some() {
                    local_ext_funs.insert(nm.clone());
                }
                local_funs.insert(nm);
            }
        }
        let effect = Effect {
            rule: self,
            known,
            body,
            lambda,
            call_name: f.text(callee).to_vec(),
            file_suspend,
            local_funs,
            local_ext_funs,
            configured: !self.allowed_call_names.is_empty() || !self.allowed_receiver_types.is_empty(),
        };
        if effect.nothing_requires_coroutine(cx) {
            out.node(f, callee, MESSAGE);
        }
    }
}
