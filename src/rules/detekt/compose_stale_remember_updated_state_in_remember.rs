//! compose-rules' `StaleRememberUpdatedStateInRemember` (io.nlopez.compose.rules 0.6.10, the
//! detekt flavour).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.10,
//! rules/detekt/src/main/kotlin/io/nlopez/compose/rules/detekt/StaleRememberUpdatedStateInRememberCheck.kt
//! and the `*.analysis.kt` helpers beside it. Configured under `Compose:` in a detekt
//! configuration, as the plugin is. No options.
//!
//! The rule implements `RequiresAnalysisApi`: detekt runs it only with `--analysis-mode full`,
//! so here it is a rule of the second pass. It walks the file as the original's visitor does:
//! every function, accessor and lambda opens a scope; a local `val x = rememberUpdatedState(…)`
//! (or `by rememberUpdatedState(…)`) in a composable scope, outside any `remember` calculation,
//! joins the innermost one. At every call that resolves to `remember`, `rememberSaveable` or
//! `retain` in a composable scope, the calculation lambda is searched (entering only lambdas
//! given to eager scope functions or to inline parameters, not local functions nor accessors)
//! for reads of those properties (`x`, or `x.value` for an undelegated one) that the call is not
//! keyed on, and each read is reported. A call is keyed on a property when a key is the
//! property itself (`x` delegated, `x.value` otherwise) or resolves to the same value as one of
//! the `rememberUpdatedState` arguments; `arrayOf(…)` keys, spread arrays and `keys =`/`inputs =`
//! arrays held in a local `val` not mutated before the call are looked into.
//!
//! Every resolution has three answers here and only certain ones report: a call that may be a
//! `remember` the resolver cannot place, a scope that may be composable, a key that may be the
//! source, a key array that may have been mutated, a lambda that may be eager, all keep the read
//! unreported (they are misses at worst). Properties of classes are not collected (only local
//! ones are), so reads of them are never reported.
//!
//! Measured: compose-rules 0.6.8 reports the same as 0.6.10 on the fixture.

use super::compose_condition_hoist::{decl_is_composable, lambda_composable};
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::{Exp, Val};
use crate::sem::stub::flag;
use crate::sem::{Local, Sem};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "StaleRememberUpdatedStateInRemember",
    origin: Origin::Detekt,
    set: "Compose",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const MSG: &str = "Reading a `rememberUpdatedState` value directly inside `remember { }`, `rememberSaveable { }`, or `retain { }` captures the initial value only.\n\
Key the call on the source value or defer the read in a lambda.\n\n\
See https://mrmans0n.github.io/compose-rules/rules/#stale-rememberupdatedstate-in-remember for more information.";

const REMEMBER: &str = "androidx.compose.runtime.remember";
const REMEMBER_SAVEABLE: &str = "androidx.compose.runtime.saveable.rememberSaveable";
const RETAIN: &str = "androidx.compose.runtime.retain.retain";
const REMEMBER_UPDATED_STATE: &str = "androidx.compose.runtime.rememberUpdatedState";

/// `EagerScopeFunctions` of `KtLambdaExpressions.analysis.kt`.
const EAGER: &[&str] = &[
    "kotlin.run", "kotlin.with", "kotlin.let", "kotlin.also", "kotlin.apply", "kotlin.takeIf", "kotlin.takeUnless", "kotlin.repeat",
    "kotlin.collections.forEach", "kotlin.collections.forEachIndexed", "kotlin.collections.map", "kotlin.collections.mapIndexed",
    "kotlin.collections.mapNotNull", "kotlin.collections.mapIndexedNotNull", "kotlin.collections.associate",
    "kotlin.collections.associateBy", "kotlin.collections.associateWith", "kotlin.collections.groupBy",
    "kotlin.collections.partition", "kotlin.collections.filter", "kotlin.collections.filterNot",
    "kotlin.collections.filterNotNull", "kotlin.collections.flatMap", "kotlin.collections.flatMapIndexed",
    "kotlin.collections.fold", "kotlin.collections.foldIndexed", "kotlin.collections.reduce", "kotlin.collections.reduceIndexed",
    "kotlin.collections.reduceOrNull", "kotlin.collections.reduceIndexedOrNull", "kotlin.collections.runningFold",
    "kotlin.collections.runningFoldIndexed", "kotlin.collections.runningReduce", "kotlin.collections.runningReduceIndexed",
    "kotlin.collections.onEach", "kotlin.collections.onEachIndexed", "kotlin.collections.any", "kotlin.collections.all",
    "kotlin.collections.none", "kotlin.collections.zip", "kotlin.collections.windowed", "kotlin.collections.chunked",
    "kotlin.collections.joinToString", "kotlin.collections.count", "kotlin.collections.sumOf", "kotlin.sequences.forEach",
    "kotlin.sequences.associate", "kotlin.sequences.associateBy", "kotlin.sequences.associateWith", "kotlin.sequences.groupBy",
    "kotlin.sequences.fold", "kotlin.sequences.reduce", "kotlin.sequences.reduceOrNull", "kotlin.sequences.any",
    "kotlin.sequences.all", "kotlin.sequences.none", "kotlin.sequences.count", "kotlin.sequences.sumOf",
    "kotlin.text.buildString", "kotlin.collections.buildList", "kotlin.collections.buildSet", "kotlin.collections.buildMap",
    "androidx.compose.ui.text.buildAnnotatedString", "androidx.compose.ui.text.withAnnotation", "androidx.compose.ui.text.withLink",
    "androidx.compose.ui.text.withStyle", "androidx.compose.ui.util.fastForEach", "androidx.compose.ui.util.fastForEachIndexed",
    "androidx.compose.ui.util.fastMap", "androidx.compose.ui.util.fastMapNotNull", "androidx.compose.ui.util.fastFilter",
    "androidx.compose.ui.util.fastFirstOrNull", "androidx.compose.ui.util.fastFold", "androidx.compose.ui.util.fastFlatMap",
    "androidx.compose.ui.util.fastAny", "androidx.compose.ui.util.fastAll", "androidx.compose.ui.util.fastSumBy",
    "androidx.compose.ui.util.fastMaxOfOrNull",
];

#[derive(Default)]
pub struct Rule;

/// Three answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tri {
    Yes,
    No,
    Maybe,
}

fn tri(b: Option<bool>) -> Tri {
    match b {
        Some(true) => Tri::Yes,
        Some(false) => Tri::No,
        None => Tri::Maybe,
    }
}

/// A `rememberUpdatedState` property of a scope.
struct Prop {
    node: u32,
    name: Vec<u8>,
    delegated: bool,
    sources: Vec<u32>,
}

/// What a key is to `isSameResolvedValueAs`: the symbol a name means.
#[derive(Clone, PartialEq, Debug)]
enum Sym {
    Local(u32),
    Decl(Box<str>, Box<str>),
    Class(Box<str>),
}

#[derive(Clone, PartialEq, Debug)]
struct VKey {
    sym: Sym,
    recv: Option<Box<VKey>>,
}

/// A key expression, or a place where what the keys are is not known.
#[derive(Clone, Copy)]
enum Key {
    Expr(u32),
    Unknown,
}

/// The qualified name every candidate of a call agrees on (`callableId.asSingleFqName()`).
fn call_fq(cx: &mut Sem, call: u32) -> Option<String> {
    let cands = cx.call_cands(call).ok()?;
    let mut fq: Option<String> = None;
    for c in &cands {
        if c.sig.flags & flag::FN_INVOKE != 0 || c.sig.owner.is_empty() {
            return None;
        }
        let this = format!("{}.{}", c.sig.owner, c.sig.name);
        if fq.as_ref().is_some_and(|f| *f != this) {
            return None;
        }
        fq = Some(this);
    }
    fq
}

/// Whether a call resolves to one of `fqs`: yes, no, or not known.
fn call_is(cx: &mut Sem, call: u32, fqs: &[&str]) -> Tri {
    match call_fq(cx, call) {
        Some(fq) => {
            if fqs.contains(&fq.as_str()) {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        None => Tri::Maybe,
    }
}

fn callee_text<'a>(f: &KtFile<'a>, call: u32) -> Option<&'a [u8]> {
    f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef).map(|c| f.text(c))
}

/// `KtNamedFunction.isComposable()` / `KtPropertyAccessor.isComposable()`: yes when an entry says
/// so, no when every entry is known to be something else.
fn decl_composable(cx: &mut Sem, n: u32) -> Tri {
    if decl_is_composable(cx, n) {
        return Tri::Yes;
    }
    let f = cx.f;
    let entries: Vec<u32> = f.annotations(n).collect();
    for a in entries {
        let Some(t) = f.tree.child(a, K::TypeReference) else { return Tri::Maybe };
        if !matches!(cx.type_of_ref(t), crate::sem::ty::Ty::Class { .. }) {
            return Tri::Maybe;
        }
    }
    Tri::No
}

/// `KtElement.isInsideComposableScope()`.
fn in_composable_scope(cx: &mut Sem, n: u32) -> Tri {
    let f = cx.f;
    let mut maybe = false;
    let mut cur = f.tree.parent_of(n);
    while let Some(p) = cur {
        match f.tree.k(p) {
            K::Fun | K::PropertyAccessor => {
                return match decl_composable(cx, p) {
                    Tri::Yes => Tri::Yes,
                    _ if maybe => Tri::Maybe,
                    t => t,
                };
            }
            K::Lambda => match lambda_composable(cx, p) {
                Some(true) => return Tri::Yes,
                Some(false) => {}
                None => maybe = true,
            },
            _ => {}
        }
        cur = f.tree.parent_of(p);
    }
    if maybe {
        Tri::Maybe
    } else {
        Tri::No
    }
}

/// `isResolvedReadOf(property)`.
fn reads(cx: &mut Sem, n: u32, prop: u32) -> Tri {
    let f = cx.f;
    if f.tree.k(n) != K::NameRef {
        return Tri::No;
    }
    // A local is read by its plain name only: not as a member after a dot, not as the name of
    // an argument or a type; a callable reference to it is not read here.
    match f.tree.parent_of(n).map(|p| (p, f.tree.k(p))) {
        Some((p, K::DotQualified | K::SafeQualified)) if f.tree.first_child(p) != Some(n) => return Tri::No,
        Some((p, K::Call)) if f.tree.first_child(p) == Some(n) && cx.call_receiver(p).is_some() => return Tri::No,
        Some((_, K::ValueArgumentName | K::UserType)) => return Tri::No,
        Some((_, K::CallableRef)) => return Tri::Maybe,
        None => return Tri::Maybe,
        _ => {}
    }
    match cx.resolve_value(n, f.text(n)) {
        Val::Local(Local::Var(p)) if p == prop => Tri::Yes,
        Val::Unknown(_) => Tri::Maybe,
        _ => Tri::No,
    }
}

fn sym_of(cx: &mut Sem, n: u32) -> Result<Sym, ()> {
    let f = cx.f;
    match cx.resolve_value(n, f.text(n)) {
        Val::Local(Local::Var(p)) | Val::Local(Local::CtorParam(p)) => Ok(Sym::Local(p)),
        Val::Member(m) => Ok(Sym::Decl(m.sig.owner.clone(), m.sig.name.clone())),
        Val::Top(sigs) => match sigs.as_slice() {
            [s] => Ok(Sym::Decl(s.owner.clone(), s.name.clone())),
            _ => Err(()),
        },
        Val::Classifier(c) => Ok(Sym::Class(c)),
        _ => Err(()),
    }
}

/// `resolvedValueKey()`: `Ok(None)` where the original has none, `Err` where it cannot be told.
fn value_key(cx: &mut Sem, e: u32) -> Result<Option<VKey>, ()> {
    let f = cx.f;
    match f.tree.k(e) {
        K::NameRef => Ok(Some(VKey { sym: sym_of(cx, e)?, recv: None })),
        K::DotQualified | K::SafeQualified => {
            let (r, s) = psi::qualified_parts(f, e).ok_or(())?;
            if f.tree.k(s) != K::NameRef {
                return Ok(None);
            }
            let sigs = cx.selector_props(r, s).map_err(|_| ())?;
            let sym = match sigs.as_slice() {
                [one] => Sym::Decl(one.owner.clone(), one.name.clone()),
                _ => return Err(()),
            };
            let recv = match f.tree.k(r) {
                K::NameRef => VKey { sym: sym_of(cx, r)?, recv: None },
                K::DotQualified | K::SafeQualified => match value_key(cx, r)? {
                    Some(k) => k,
                    None => return Ok(None),
                },
                _ => return Ok(None),
            };
            Ok(Some(VKey { sym, recv: Some(Box::new(recv)) }))
        }
        // Not a variable access: a call (an operator's too), a literal, `this`, a lambda.
        K::Call | K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null | K::StringTemplate | K::This | K::Lambda | K::ObjectLiteral => Ok(None),
        K::Binary => match f.op_text(e) {
            b"=" | b"+=" | b"-=" | b"*=" | b"/=" | b"%=" => Err(()),
            _ => Ok(None),
        },
        _ => Err(()),
    }
}

/// `isSameResolvedValueAs`.
fn same_value(cx: &mut Sem, a: u32, b: u32) -> Tri {
    match (value_key(cx, a), value_key(cx, b)) {
        (Ok(None), _) | (_, Ok(None)) => Tri::No,
        (Ok(Some(x)), Ok(Some(y))) => {
            if x == y {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        _ => Tri::Maybe,
    }
}

/// The lambda a lambda argument or value argument holds, through annotations, labels and
/// parentheses: `immediateLambdaArgumentCall`'s call, if any.
fn lambda_call(f: &KtFile, lambda: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(lambda)?;
    while matches!(f.tree.k(p), K::Annotated | K::Labeled | K::Parenthesized) {
        p = f.tree.parent_of(p)?;
    }
    match f.tree.k(p) {
        K::LambdaArgument => f.tree.parent_of(p).filter(|&c| f.tree.k(c) == K::Call),
        K::ValueArgument => f.tree.parent_of(p).and_then(|l| f.tree.parent_of(l)).filter(|&c| f.tree.k(c) == K::Call),
        _ => None,
    }
}

/// `isEagerScopeFunctionLambda()`.
fn eager(cx: &mut Sem, lambda: u32) -> Tri {
    let f = cx.f;
    let Some(call) = lambda_call(f, lambda) else { return Tri::No };
    let Ok(cands) = cx.call_cands(call) else { return Tri::Maybe };
    let pos = match cx.expected(lambda) {
        Exp::Arg(c, pos) if c == call => Some(pos),
        _ => None,
    };
    let mut agreed: Option<bool> = None;
    for c in &cands {
        let named = !c.sig.owner.is_empty() && c.sig.flags & flag::FN_INVOKE == 0 && EAGER.contains(&format!("{}.{}", c.sig.owner, c.sig.name).as_str());
        let v = if named {
            true
        } else if c.sig.flags & flag::INLINE == 0 || c.sig.kind != crate::sem::SigKind::Fun || c.sig.flags & flag::FN_INVOKE != 0 {
            false
        } else {
            let Some(pos) = pos.as_ref() else { return Tri::Maybe };
            let Some(p) = Sem::param_at(&c.sig, pos) else { return Tri::Maybe };
            use crate::classpath::param_flags as pf;
            p.flags & (pf::NOINLINE | pf::CROSSINLINE) == 0
        };
        if agreed.is_some_and(|a| a != v) {
            return Tri::Maybe;
        }
        agreed = Some(v);
    }
    tri(agreed)
}

fn or(a: Tri, b: Tri) -> Tri {
    match (a, b) {
        (Tri::Yes, _) | (_, Tri::Yes) => Tri::Yes,
        (Tri::Maybe, _) | (_, Tri::Maybe) => Tri::Maybe,
        _ => Tri::No,
    }
}

/// `isMutatedBefore(containingCall)` for the local `val` `prop` a key array names.
fn mutated_before(cx: &mut Sem, prop: u32, containing: u32) -> Tri {
    let f = cx.f;
    let Some(root) = f.tree.parent_of(prop) else { return Tri::Yes };
    let limit = f.span(containing).0;
    let mut found = Tri::No;
    // (node, whether a lambda that may not be eager is around it)
    let mut stack: Vec<(u32, bool)> = vec![(root, false)];
    while let Some((n, maybe)) = stack.pop() {
        let k = f.tree.k(n);
        let mut maybe = maybe;
        match k {
            K::Lambda => match eager(cx, n) {
                Tri::Yes => {}
                Tri::No => continue,
                Tri::Maybe => maybe = true,
            },
            K::Fun if n != root => continue,
            K::Call | K::Binary | K::DotQualified => {
                if f.span(n).0 >= limit {
                    continue;
                }
                let hit = match k {
                    K::Call => {
                        // `isSetCallOn`
                        if callee_text(f, n) == Some(b"set") {
                            match f.tree.parent_of(n).filter(|&p| f.tree.k(p) == K::DotQualified) {
                                Some(p) => match f.tree.first_child(p).filter(|&r| f.tree.k(r) == K::NameRef) {
                                    Some(r) if r != n => reads(cx, r, prop),
                                    _ => Tri::No,
                                },
                                None => Tri::No,
                            }
                        } else {
                            Tri::No
                        }
                    }
                    K::Binary => {
                        let left = f.tree.first_child(n).filter(|&l| f.tree.k(l) == K::ArrayAccess);
                        match left {
                            Some(l) if f.op_text(n) == b"=" => match f.tree.first_child(l).filter(|&a| f.tree.k(a) == K::NameRef) {
                                Some(a) => reads(cx, a, prop),
                                None => Tri::No,
                            },
                            _ => Tri::No,
                        }
                    }
                    _ => {
                        let (r, s) = psi::qualified_parts(f, n).unwrap_or((n, n));
                        if f.tree.k(r) == K::NameRef && f.tree.k(s) == K::Call && callee_text(f, s) == Some(b"set") {
                            reads(cx, r, prop)
                        } else {
                            Tri::No
                        }
                    }
                };
                match hit {
                    Tri::Yes if !maybe => return Tri::Yes,
                    Tri::No => {}
                    _ => found = Tri::Maybe,
                }
                if hit != Tri::No {
                    continue;
                }
            }
            _ => {}
        }
        let kids: Vec<u32> = f.tree.children(n).collect();
        for c in kids.into_iter().rev() {
            stack.push((c, maybe));
        }
    }
    found
}

/// `flattenKeyExpression`.
fn flatten(cx: &mut Sem, e: u32, containing: u32, spread: bool, out: &mut Vec<Key>) {
    let f = cx.f;
    if f.tree.k(e) == K::Call && callee_text(f, e) == Some(b"arrayOf") {
        for a in arg_exprs(f, e) {
            out.push(Key::Expr(a));
        }
        return;
    }
    if spread && f.tree.k(e) == K::NameRef {
        let v = cx.resolve_value(e, f.text(e));
        let prop = match v {
            Val::Local(Local::Var(p)) => Some(p),
            Val::Unknown(_) => {
                out.push(Key::Unknown);
                return;
            }
            _ => None,
        };
        // `resolvedLocalImmutableProperty()?.initializer`
        let init = prop.filter(|&p| f.tree.k(p) == K::Property && psi::is_local(f, p) && f.own_token(p, T::Val).is_some()).and_then(|p| psi::initializer(f, p).map(|i| (p, i)));
        if let Some((p, i)) = init {
            match mutated_before(cx, p, containing) {
                Tri::No => {
                    flatten(cx, i, containing, true, out);
                    return;
                }
                Tri::Maybe => {
                    out.push(Key::Unknown);
                    return;
                }
                Tri::Yes => {}
            }
        }
    }
    out.push(Key::Expr(e));
}

/// `valueArguments.mapNotNull { it.getArgumentExpression() }`: the arguments in parentheses,
/// then the trailing lambdas.
fn arg_exprs(f: &KtFile, call: u32) -> Vec<u32> {
    let mut v: Vec<u32> = psi::value_args(f, call).filter_map(|a| psi::arg_expression(f, a)).collect();
    v.extend(f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).filter_map(|l| f.tree.first_child(l)));
    v
}

/// `keyExpressions()` of a call known to be `remember`, `rememberSaveable` or `retain`.
fn keys(cx: &mut Sem, call: u32, saveable: bool) -> Vec<Key> {
    let f = cx.f;
    let mut out = Vec::new();
    for a in psi::value_args(f, call) {
        let Some(e) = psi::arg_expression(f, a) else { continue };
        if f.tree.k(e) == K::Lambda {
            continue;
        }
        let name = f.tree.child(a, K::ValueArgumentName).map(|n| crate::sem::name_str(f.text(n)).to_string());
        let take = if saveable { matches!(name.as_deref(), None | Some("inputs")) } else { name.as_deref() != Some("calculation") };
        if !take {
            continue;
        }
        let spread = f.own_token(a, T::Mul).is_some() || matches!(name.as_deref(), Some("keys" | "inputs"));
        flatten(cx, e, call, spread, &mut out);
    }
    // A trailing lambda behind an annotation or a label is a key too.
    for l in f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument) {
        if let Some(e) = f.tree.first_child(l).filter(|&e| f.tree.k(e) != K::Lambda) {
            out.push(Key::Expr(e));
        }
    }
    out
}

/// `isKeyedBy`.
fn keyed(cx: &mut Sem, p: &Prop, keys: &[Key]) -> Tri {
    let f = cx.f;
    let mut acc = Tri::No;
    for k in keys {
        let Key::Expr(k) = *k else {
            acc = or(acc, Tri::Maybe);
            continue;
        };
        let direct = if p.delegated {
            if f.tree.k(k) == K::NameRef {
                reads(cx, k, p.node)
            } else {
                Tri::No
            }
        } else {
            state_value_of(cx, k, p.node)
        };
        acc = or(acc, direct);
        for &s in &p.sources {
            acc = or(acc, same_value(cx, k, s));
        }
        if acc == Tri::Yes {
            return acc;
        }
    }
    acc
}

/// `isStateValueReadOf(property)`: `x.value` with `x` the property.
fn state_value_of(cx: &mut Sem, e: u32, prop: u32) -> Tri {
    let f = cx.f;
    if f.tree.k(e) != K::DotQualified {
        return Tri::No;
    }
    let Some((r, s)) = psi::qualified_parts(f, e) else { return Tri::No };
    if f.tree.k(r) != K::NameRef || f.text(s) != b"value" {
        return Tri::No;
    }
    reads(cx, r, prop)
}

/// `calculationLambda()`.
fn calculation(f: &KtFile, call: u32) -> Option<u32> {
    let named = psi::value_args(f, call).find(|&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|n| matches!(crate::sem::name_str(f.text(n)), "calculation" | "init")));
    if let Some(e) = named.and_then(|a| psi::arg_expression(f, a)).filter(|&e| f.tree.k(e) == K::Lambda) {
        return Some(e);
    }
    if let Some(l) = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).last() {
        // `getLambdaExpression()` unwraps labels and annotations.
        if let Some(e) = f.tree.first_child(l).map(|e| psi::deparenthesize(f, e)).filter(|&e| f.tree.k(e) == K::Lambda) {
            return Some(e);
        }
        return None;
    }
    let last = arg_exprs(f, call).last().copied()?;
    (f.tree.k(last) == K::Lambda).then_some(last)
}

struct Walk<'o> {
    scopes: Vec<Vec<Prop>>,
    depth: u32,
    out: &'o mut Sink,
}

impl Walk<'_> {
    fn visit(&mut self, cx: &mut Sem, n: u32) {
        let f = cx.f;
        let k = f.tree.k(n);
        let scope = matches!(k, K::Fun | K::PropertyAccessor | K::Lambda);
        if scope {
            self.scopes.push(Vec::new());
        }
        if k == K::Property && self.depth == 0 {
            if let Some(p) = self.rus_property(cx, n) {
                if let Some(s) = self.scopes.last_mut() {
                    s.push(p);
                }
            }
        }
        let mut memo = false;
        if k == K::Call {
            let name = callee_text(f, n);
            let candidate = name.is_some_and(|c| matches!(c, b"remember" | b"rememberSaveable" | b"retain"));
            let is = call_is(cx, n, &[REMEMBER, REMEMBER_SAVEABLE, RETAIN]);
            // An unresolved call may be one of them only under one of their names.
            let is = if is == Tri::Maybe && !candidate { Tri::No } else { is };
            if is != Tri::No {
                let scope = in_composable_scope(cx, n);
                if scope != Tri::No {
                    memo = true;
                    if is == Tri::Yes && scope == Tri::Yes {
                        self.report(cx, n);
                    }
                }
            }
        }
        if memo {
            self.depth += 1;
        }
        let kids: Vec<u32> = f.tree.children(n).collect();
        for c in kids {
            self.visit(cx, c);
        }
        if memo {
            self.depth -= 1;
        }
        if scope {
            self.scopes.pop();
        }
    }

    /// `toRememberUpdatedStateProperty()`, for a local property only.
    fn rus_property(&mut self, cx: &mut Sem, n: u32) -> Option<Prop> {
        let f = cx.f;
        if !psi::is_local(f, n) {
            return None;
        }
        let delegate = f.tree.child(n, K::PropertyDelegate);
        let e = match delegate {
            Some(d) => f.tree.first_child(d)?,
            None => psi::initializer(f, n)?,
        };
        let call = match f.tree.k(e) {
            K::Call => e,
            K::DotQualified => psi::qualified_parts(f, e).map(|(_, s)| s).filter(|&s| f.tree.k(s) == K::Call)?,
            _ => return None,
        };
        if call_is(cx, call, &[REMEMBER_UPDATED_STATE]) != Tri::Yes {
            return None;
        }
        if in_composable_scope(cx, n) != Tri::Yes {
            return None;
        }
        let name = crate::sem::name_b(f.name(n)?).to_vec();
        Some(Prop { node: n, name, delegated: delegate.is_some(), sources: arg_exprs(f, call) })
    }

    /// `reportStaleReads`.
    fn report(&mut self, cx: &mut Sem, call: u32) {
        let f = cx.f;
        if self.scopes.iter().all(|s| s.is_empty()) {
            return;
        }
        let saveable = call_is(cx, call, &[REMEMBER_SAVEABLE]) == Tri::Yes;
        let keys = keys(cx, call, saveable);
        let mut live: Vec<(u32, Vec<u8>, bool)> = Vec::new();
        for s in &self.scopes {
            for p in s {
                if keyed(cx, p, &keys) == Tri::No {
                    live.push((p.node, p.name.clone(), p.delegated));
                }
            }
        }
        if live.is_empty() {
            return;
        }
        let Some(lambda) = calculation(f, call) else { return };
        let Some(body) = f.tree.child(lambda, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::Block)) else { return };
        let mut stack = vec![body];
        let mut found: Vec<u32> = Vec::new();
        while let Some(n) = stack.pop() {
            match f.tree.k(n) {
                K::Lambda => {
                    if eager(cx, n) != Tri::Yes {
                        continue;
                    }
                }
                K::Fun | K::PropertyAccessor => continue,
                K::NameRef => {
                    let name = crate::sem::name_b(f.text(n));
                    let mut stale = false;
                    for (node, pname, delegated) in &live {
                        if pname.as_slice() != name {
                            continue;
                        }
                        if reads(cx, n, *node) != Tri::Yes {
                            continue;
                        }
                        // A state's own read: `x.value`.
                        let ok = *delegated || f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::DotQualified && f.tree.first_child(p) == Some(n) && f.tree.last_child(p).is_some_and(|s| f.text(s) == b"value"));
                        if ok {
                            stale = true;
                            break;
                        }
                    }
                    if stale {
                        found.push(n);
                    }
                }
                _ => {}
            }
            let kids: Vec<u32> = f.tree.children(n).collect();
            for c in kids.into_iter().rev() {
                stack.push(c);
            }
        }
        for n in found {
            self.out.node(f, n, MSG);
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        if !f.utf8.map_or_else(|| crate::classpath::contains(f.src, b"rememberUpdatedState"), |s| s.contains("rememberUpdatedState")) {
            return;
        }
        let mut w = Walk { scopes: Vec::new(), depth: 0, out };
        w.visit(cx, 0);
    }
}
