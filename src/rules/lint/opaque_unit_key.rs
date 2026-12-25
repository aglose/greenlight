//! androidx Compose runtime lint's `OpaqueUnitKeyDetector`.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint/OpaqueUnitKeyDetector.kt
//! Issues:
//! - OpaqueUnitKey: Passing an expression which always returns `Unit` as a key argument
//!   (kotlin-semantic)
//!
//! A call of `remember`, `DisposableEffect`, `LaunchedEffect`, `produceState`, `ReusableContent`
//! or `key` that resolves to a top-level function of the package `androidx.compose.runtime`
//! itself (so not `rememberSaveable`, which is in `…runtime.saveable`; an aliased import counts,
//! a function of the same name elsewhere does not). Each argument passed for a parameter of type
//! `Any?`, or for a `vararg` parameter of `Any?`, is reported when its type is `Unit` (nullable
//! or not; a Java method's `void` too) and it is not the `Unit` object written by its simple name
//! (in parentheses or not; `kotlin.Unit` written in full is reported, as in lint). An argument
//! of type `Nothing` is not `Unit`.
//!
//! Where lint puts the finding: at the argument's expression; around an annotated expression
//! (`@Suppress("X") f()`), at the expression without the annotation (UAST has no node for it);
//! parentheses and labels are part of it.
//!
//! Choosing the overload: the resolver may leave a call to several of the runtime's overloads.
//! Those that certainly cannot be called so are dropped (an argument named for a parameter they
//! lack, a spread passed for a parameter that is not `vararg`, a required parameter left without
//! an argument or given two, a `Unit` argument for a parameter of a class other than `Any` and
//! `Unit`, such as `produceState`'s `policy`); of the rest, those that need no `vararg` win, as in
//! Kotlin (their key parameters are all `Any?`, as equally specific as the `vararg`'s). The
//! remaining ones must all report the same arguments under the same parameter names.
//!
//! Where lint crashes: on a finding in a top-level or member property's initializer or delegate,
//! a parameter's default value or an enum entry's arguments, the detector's
//! `resolveRootExpression` throws (`lint_crashes`); lint reports a `LintError` for the file and
//! visits none of the file after it. What its visitor reached before is kept (`visited_before`:
//! the facade class's fields, then its methods in source order, then the classes in source
//! order); a call there that greenlight cannot decide counts as a crash.
//!
//! Not ported (left to lint, counted in the fixtures' `missed.txt`): an argument whose type the
//! resolver cannot infer (`kotlin.Unit` written in full, `this@label` on a `Unit` receiver, a call
//! of a property of function type, an anonymous function's call, a delegated property, an
//! `invoke` operator, a smart cast after an assignment), a call the resolver cannot resolve, such
//! as one that a function of the same name in the file's own package (preferred over a `*` import)
//! may or may not mean, findings in a file that imports `kotlin.Unit` under another name (which
//! hides `Unit`: lint cannot resolve what the file declares with it, the resolver can), and what
//! lint reports before a crash within the same top-level declaration.

use super::types::Typed;
use crate::rules::android::imports;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::ty::{self, Ty};
use crate::sem::SigKind;
use crate::classpath::Null;

pub const IMPLEMENTED: bool = true;

/// `Category.CORRECTNESS`, priority 3, `Severity.WARNING`; scope `JAVA_FILE` and test sources.
pub static OPAQUE_UNIT_KEY: RuleMeta = RuleMeta {
    id: "OpaqueUnitKey",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&OPAQUE_UNIT_KEY];

pub static UNPORTED: &[(&str, &str)] = &[];

const RUNTIME: &str = "androidx.compose.runtime";

/// `getApplicableMethodNames()` without `rememberSaveable`, which is never in the runtime's own
/// package and so is never reported.
const NAMES: &[&[u8]] = &[b"remember", b"DisposableEffect", b"LaunchedEffect", b"produceState", b"ReusableContent", b"key"];

#[derive(Default)]
pub struct Check;

/// `Any?` (`isNullableAny`), or, for a `vararg` parameter, `Any`/`Any?` elements
/// (`isPotentiallyVarArgs`: an `Object[]`).
fn is_key_param(ty: &Ty, vararg: bool) -> bool {
    match ty {
        Ty::Class { fq, null, .. } if &**fq == "kotlin.Any" => vararg || *null == Null::Nullable,
        _ => false,
    }
}

/// What a call passes as opaque `Unit` keys: the expressions to report with their parameter's
/// name. `None`: undecided (the resolver could not say).
type Keys = Option<Vec<(u32, Box<str>)>>;

/// Whether lint crashes on reporting a finding of `call`: `resolveRootExpression` walks up from
/// the call through its parent expressions, and casts the parent of every `UVariable` it meets to
/// `UDeclarationsExpression`, which only a local variable's is. So a call in the initializer or
/// delegate of a property that is not local, in a parameter's default value or in an enum entry's
/// arguments throws a `ClassCastException`, and lint reports a `LintError` instead and visits
/// nothing more of the file. The walk stops at a block (a function's expression body has a virtual
/// one), and at an element that is neither an expression nor a variable (a supertype's
/// constructor call). Unknown ground counts as a crash.
fn lint_crashes(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    let mut n = call;
    while let Some(p) = tree.parent_of(n) {
        let k = tree.k(p);
        match k {
            K::Block | K::Fun | K::PropertyAccessor | K::SuperTypeCallEntry => return false,
            K::Property | K::DestructuringDeclaration if psi::is_local(f, p) => {}
            K::PropertyDelegate => {}
            _ if k > K::Block && k <= K::CollectionLiteral => {}
            _ => return true,
        }
        n = p;
    }
    true
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    /// The whole file at once: where lint crashes (`lint_crashes`) it reports nothing of what its
    /// visitor would reach later in the file (`visited_before`).
    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        // `import kotlin.Unit as X` hides the default import's `Unit`: lint leaves the type of what
        // the file declares with `Unit` unresolved, and the resolver does not.
        if imports(f).any(|i| i.alias.is_some_and(|a| a != b"Unit") && i.path == b"kotlin.Unit") {
            return;
        }
        let aliases: Vec<&[u8]> = imports(f).filter(|i| i.alias.is_some()).map(|i| i.local_name()).collect();
        let mut found: Vec<(u32, Box<str>, Place)> = Vec::new();
        let mut crashes: Vec<Place> = Vec::new();
        for call in 0..tree.len() {
            if tree.k(call) != K::Call {
                continue;
            }
            let Some(name) = psi::callee_name(f, call) else { continue };
            if !NAMES.contains(&name) && !aliases.contains(&name) {
                continue;
            }
            if tree.child(call, K::ValueArgumentList).is_none() {
                continue;
            }
            let keys = opaque_keys(cx, call);
            if keys.as_ref().map_or(true, |k| !k.is_empty()) && lint_crashes(f, call) {
                crashes.push(place(f, call));
                continue;
            }
            for (at, param) in keys.into_iter().flatten() {
                found.push((at, param, place(f, call)));
            }
        }
        for (at, param, p) in found {
            if crashes.iter().all(|&c| visited_before(p, c)) {
                out.report(&OPAQUE_UNIT_KEY, at, f.span(at).0, format!("Implicitly passing `Unit` as argument to {param}"));
            }
        }
    }
}

/// Where a call is, for the order lint's visitor reaches it in: the file's facade class first
/// (its fields, the top-level properties, and then its methods, the top-level functions, in source
/// order), then each top-level class in source order.
#[derive(Clone, Copy)]
enum Place {
    /// In the initializer or delegate of a top-level property.
    Field,
    /// In the top-level function declared at this node.
    Method(u32),
    /// In a top-level property's accessor: a method, in an order not modelled.
    Accessor,
    /// In the top-level class or object declared at this node.
    Class(u32),
    /// Anywhere else (a script): not modelled.
    Other,
}

fn place(f: &KtFile, n: u32) -> Place {
    let tree = f.tree;
    let (mut n, mut accessor) = (n, false);
    while let Some(p) = tree.parent_of(n) {
        if tree.k(p) == K::File {
            return match tree.k(n) {
                K::Class | K::ObjectDeclaration => Place::Class(n),
                K::Fun => Place::Method(n),
                K::Property if accessor => Place::Accessor,
                K::Property => Place::Field,
                _ => Place::Other,
            };
        }
        accessor |= tree.k(p) == K::PropertyAccessor;
        n = p;
    }
    Place::Other
}

/// Whether lint certainly reports a finding at `p` before it crashes at `crash` and visits no
/// more of the file. Not modelled, so not kept: what comes before a crash within one top-level
/// function, property or class.
fn visited_before(p: Place, crash: Place) -> bool {
    match crash {
        Place::Class(c) => match p {
            Place::Field | Place::Method(_) | Place::Accessor => true,
            Place::Class(k) => k < c,
            Place::Other => false,
        },
        Place::Method(m) => match p {
            Place::Field => true,
            Place::Method(k) => k < m,
            _ => false,
        },
        _ => false,
    }
}

fn opaque_keys(cx: &mut Typed, call: u32) -> Keys {
    let f = cx.f;
    let tree = f.tree;
    // The declarations the call can mean: all of them the runtime's, or nothing is reported.
    let callees = cx.callees(call).ok()?;
    if callees.is_empty() {
        return None;
    }
    let runtime = |c: &super::types::Callee| {
        let sig = &c.sig;
        sig.kind == SigKind::Fun && !sig.member && &*sig.owner == RUNTIME && NAMES.contains(&sig.name.as_bytes())
    };
    if !callees.iter().all(runtime) {
        return if callees.iter().any(runtime) { None } else { Some(Vec::new()) };
    }
    let named: Vec<&str> = psi::value_args(f, call).filter_map(|a| tree.child(a, K::ValueArgumentName)).map(|n| f.text_str(n).trim_matches('`')).collect();
    // The expressions passed with `*`: only a `vararg` parameter takes them.
    let spread: Vec<u32> = psi::value_args(f, call)
        .filter(|&a| f.tok(tree.tok_start[a as usize]).kind == T::Mul || (psi::is_named_arg(f, a) && f.own_token(a, T::Mul).is_some()))
        .filter_map(|a| psi::arg_expression(f, a))
        .collect();
    // The type of each argument, asked once.
    let mut types: Vec<(u32, Ty)> = Vec::new();
    // For each declaration that can be called so: whether it takes arguments through its
    // `vararg` parameter, and the arguments passed for key parameters with the parameter's
    // name.
    let mut each: Vec<(bool, Vec<(u32, Box<str>)>)> = Vec::new();
    'callees: for c in &callees {
        let sig = &c.sig;
        // Certainly not applicable: an argument named for a parameter it does not have.
        if named.iter().any(|n| !sig.params.iter().any(|p| &*p.name == *n)) {
            continue;
        }
        let args = cx.arguments(call, c)?;
        let mut given = vec![0usize; sig.params.len()];
        let mut keys: Vec<(u32, Box<str>)> = Vec::new();
        let mut uses_vararg = false;
        for &(e, i) in &args {
            let p = sig.params.get(i)?;
            if !p.vararg && spread.contains(&e) {
                continue 'callees;
            }
            given[i] += 1;
            uses_vararg |= p.vararg;
            if is_key_param(&p.ty, p.vararg) {
                keys.push((e, p.name.clone()));
            }
            // Certainly not applicable: a `Unit` argument for a parameter of a class `Unit`
            // does not inherit from (`produceState(0, policy, …)` for `produceState(0, f())`).
            if let Ty::Class { fq, .. } = &p.ty {
                if !matches!(&**fq, "kotlin.Any" | "kotlin.Unit") {
                    let t = match types.iter().find(|(x, _)| *x == e) {
                        Some((_, t)) => t.clone(),
                        None => {
                            let t = cx.sem.type_of(e);
                            types.push((e, t.clone()));
                            t
                        }
                    };
                    if ty::is_class(&t, "kotlin.Unit") {
                        continue 'callees;
                    }
                }
            }
        }
        // Certainly not applicable: a parameter without a default given no argument, or one
        // that is not a `vararg` given several.
        if sig.params.iter().zip(&given).any(|(p, &n)| !p.vararg && (n > 1 || (n == 0 && !p.has_default))) {
            continue;
        }
        each.push((uses_vararg, keys));
    }
    // The resolver may leave `remember(k1) { }` to both `remember(key1, …)` and
    // `remember(vararg keys, …)`: their key parameters are all `Any?`, and Kotlin prefers the
    // overload that does not need the `vararg`.
    if each.iter().any(|(v, _)| !v) {
        each.retain(|(v, _)| !v);
    }
    let (_, keys) = each.first().cloned()?;
    if each.iter().any(|(_, k)| *k != keys) {
        return None;
    }
    let mut found = Vec::new();
    let mut unknown = false;
    for (e, param) in keys {
        // UAST has no node for an annotated expression: the expression stands for it.
        let mut at = e;
        while tree.k(at) == K::Annotated {
            at = tree.last_child(at)?;
        }
        // The `Unit` literal (`isUnitLiteral`): a simple name that resolves to a class. Any
        // other class or object a simple name may name is not known to be `Unit`. Only parentheses
        // (`skipParenthesizedExprDown`) and annotations (no UAST node) are looked through: a
        // labeled `label@ Unit` is not the literal.
        let mut bare = at;
        while matches!(tree.k(bare), K::Parenthesized | K::Annotated) {
            bare = tree.last_child(bare)?;
        }
        if tree.k(bare) == K::NameRef {
            match cx.sem.resolve_value(bare, f.text(bare)) {
                Val::Classifier(fq) => {
                    // `Unit` itself is the literal; another name of it (a type alias) is not
                    // known to be one.
                    unknown |= !(&*fq == "kotlin.Unit" && f.text(bare) == b"Unit");
                    continue;
                }
                Val::Unknown(_) => {
                    unknown = true;
                    continue;
                }
                _ => {}
            }
        }
        match cx.sem.type_of(at) {
            t if ty::is_class(&t, "kotlin.Unit") => found.push((at, param)),
            Ty::Class { .. } | Ty::Param { .. } => {}
            Ty::Unknown => {
                if expr_is_known_unit(cx, bare) {
                    found.push((at, param));
                } else {
                    unknown = true;
                }
            }
        }
    }
    // What lint would report is undecided where an argument's type is: an empty list is only
    // known to be empty without such arguments.
    if found.is_empty() && unknown {
        return None;
    }
    Some(found)
}

/// Conservative fallback for expressions whose type `sem.type_of` currently leaves `Unknown`
/// even though their Kotlin type is certainly `kotlin.Unit`:
/// - qualified `kotlin.Unit` object expression (not the bare `Unit` literal);
/// - `this` / `this@Label` when the enclosing receiver is `kotlin.Unit`;
/// - a delegated property `val x by delegate` whose delegate's `getValue` (or `Lazy<Unit>` /
///   `State<Unit>`) yields `Unit`;
/// - a call to a variable/property of function type `(...) -> Unit` or `operator fun invoke(): Unit`.
fn expr_is_known_unit(cx: &mut Typed, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = psi::deparenthesize(f, e);
    match tree.k(e) {
        K::DotQualified => {
            if matches!(cx.sem.qualifier(e), crate::sem::infer::Qual::Class(ref c) if &**c == "kotlin.Unit") {
                return true;
            }
            // `lazyUnit.value` where `lazyUnit` is `Lazy<Unit>`.
            if let Some((recv, sel)) = psi::qualified_parts(f, e) {
                if tree.k(sel) == K::NameRef && f.text(sel) == b"value" {
                    if let Some(Ty::Class { fq, args, .. }) = delegate_expr_type(cx, recv) {
                        if matches!(&*fq, "kotlin.Lazy" | "androidx.compose.runtime.State" | "androidx.compose.runtime.MutableState")
                            && args.first().is_some_and(|a| ty::is_class(&a.ty, "kotlin.Unit"))
                        {
                            return true;
                        }
                    }
                }
            }
            false
        }
        K::This => {
            if let Some(lbl) = tree.child(e, K::LabelQualifier) {
                let label = f.text(lbl).strip_prefix(b"@").unwrap_or(f.text(lbl));
                // `fun Unit.Self() { remember(this@Self) { 1 } }`
                let mut cur = tree.parent_of(e);
                while let Some(a) = cur {
                    if tree.k(a) == K::Fun && f.name(a) == Some(label) {
                        if let Some(rt) = psi::receiver_type(f, a) {
                            return ty::is_class(&cx.sem.type_of_ref(rt), "kotlin.Unit");
                        }
                    }
                    cur = tree.parent_of(a);
                }
                return false;
            }
            // `with(kotlin.Unit) { remember(this) { 1 } }`
            let mut cur = tree.parent_of(e);
            while let Some(a) = cur {
                if tree.k(a) == K::FunctionLiteral {
                    if let Some(lam) = tree.parent_of(a).filter(|&g| tree.k(g) == K::Lambda) {
                        if let Some(call) = tree.parent_of(lam).and_then(|p| if tree.k(p) == K::LambdaArgument { tree.parent_of(p) } else { tree.parent_of(p).and_then(|al| tree.parent_of(al)) }).filter(|&c| tree.k(c) == K::Call) {
                            if psi::callee_name(f, call) == Some(b"with") {
                                if let Some(first) = psi::value_args(f, call).next().and_then(|va| psi::arg_expression(f, va)) {
                                    let first = psi::deparenthesize(f, first);
                                    if matches!(cx.sem.qualifier(first), crate::sem::infer::Qual::Class(ref c) if &**c == "kotlin.Unit")
                                        || ty::is_class(&cx.sem.type_of(first), "kotlin.Unit")
                                    {
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                    break;
                }
                cur = tree.parent_of(a);
            }
            false
        }
        K::NameRef => {
            // Delegated local or top-level property without explicit type: `val x by lazy { doSomething() }` / `by UnitDelegate()` / `by st`.
            let name = f.text(e);
            // Local delegated property in enclosing blocks.
            let mut cur = tree.parent_of(e);
            while let Some(a) = cur {
                if tree.k(a) == K::Block {
                    for s in psi::statements(f, a) {
                        if s >= e {
                            break;
                        }
                        if tree.k(s) == K::Property && f.name(s) == Some(name) && psi::declared_type(f, s).is_none() {
                            if let Some(del) = tree.child(s, K::PropertyDelegate).and_then(|d| tree.first_child(d)) {
                                return delegate_yields_unit(cx, del);
                            }
                            return false;
                        }
                    }
                }
                cur = tree.parent_of(a);
            }
            // Same-file top-level delegated property.
            for s in tree.children(0) {
                if tree.k(s) == K::Property && f.name(s) == Some(name) && psi::declared_type(f, s).is_none() {
                    if let Some(del) = tree.child(s, K::PropertyDelegate).and_then(|d| tree.first_child(d)) {
                        return delegate_yields_unit(cx, del);
                    }
                }
            }
            false
        }
        K::Call => {
            // Calling a variable/property of function type `(...) -> Unit`, or an `operator fun invoke(): Unit`.
            let Some(callee) = tree.first_child(e).filter(|&c| tree.k(c) == K::NameRef) else {
                return false;
            };
            let t = cx.sem.type_of(callee);
            if let Ty::Class { fq, args, .. } = &t {
                if fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines.SuspendFunction") {
                    return args.last().is_some_and(|a| ty::is_class(&a.ty, "kotlin.Unit"));
                }
                let (mems, complete) = cx.sem.members(&t, "invoke");
                if complete {
                    let invokes: Vec<_> = mems
                        .into_iter()
                        .filter(|m| m.sig.kind == SigKind::Fun && m.sig.flags & crate::sem::stub::flag::OPERATOR != 0)
                        .collect();
                    if !invokes.is_empty() && invokes.iter().all(|m| ty::is_class(&m.sig.ret, "kotlin.Unit")) {
                        return true;
                    }
                }
            }
            false
        }
        _ => false,
    }
}

fn delegate_expr_type(cx: &mut Typed, e: u32) -> Option<Ty> {
    let t = cx.sem.type_of(e);
    if !matches!(t, Ty::Unknown) {
        return Some(t);
    }
    let f = cx.f;
    let tree = f.tree;
    let e = psi::deparenthesize(f, e);
    if tree.k(e) == K::NameRef {
        let name = f.text(e);
        for s in tree.children(0) {
            if tree.k(s) == K::Property && f.name(s) == Some(name) {
                if let Some(init) = psi::initializer(f, s) {
                    return delegate_expr_type(cx, init);
                }
            }
        }
    }
    if tree.k(e) == K::Call && psi::callee_name(f, e) == Some(b"lazy") {
        let lam = tree.child(e, K::LambdaArgument).and_then(|la| tree.first_child(la));
        if let Some(lam) = lam {
            let lit = tree.child(lam, K::FunctionLiteral).unwrap_or(lam);
            if let Some(block) = tree.child(lit, K::Block) {
                let last = psi::statements(f, block).last();
                let is_unit = match last {
                    None => true,
                    Some(st) => ty::is_class(&cx.sem.type_of(st), "kotlin.Unit"),
                };
                if is_unit {
                    return Some(Ty::Class {
                        fq: "kotlin.Lazy".into(),
                        args: vec![crate::classpath::TyArg { variance: crate::classpath::Variance::Inv, ty: ty::cls("kotlin.Unit") }],
                        null: Null::NotNull,
                        suspend_fn: false,
                        ext_fn: false,
                        flex_mut: false,
                    });
                }
            }
        }
    }
    None
}

fn delegate_yields_unit(cx: &mut Typed, del: u32) -> bool {
    let Some(t) = delegate_expr_type(cx, del) else { return false };
    if let Ty::Class { fq, args, .. } = &t {
        if matches!(&**fq, "kotlin.Lazy" | "androidx.compose.runtime.State" | "androidx.compose.runtime.MutableState") {
            return args.first().is_some_and(|a| ty::is_class(&a.ty, "kotlin.Unit"));
        }
        let (mems, complete) = cx.sem.members(&t, "getValue");
        if complete {
            let getters: Vec<_> = mems
                .into_iter()
                .filter(|m| m.sig.kind == SigKind::Fun && m.sig.flags & crate::sem::stub::flag::OPERATOR != 0)
                .collect();
            if !getters.is_empty() && getters.iter().all(|m| ty::is_class(&m.sig.ret, "kotlin.Unit")) {
                return true;
            }
        }
    }
    false
}
