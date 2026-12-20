//! A backwards write that loops: a `@Composable` function reads a state it remembers, then, in
//! the same straight-line body, changes it (`count++`, `on = !on`). Every run records the read and
//! invalidates it with a different value, so the function recomposes on every frame, endlessly.
//!
//! Reports where, in a `@Composable` named function's block body:
//! - a statement of the body declares a holder: `val h = remember { F(…) }` or `var h by remember
//!   { F(…) }` (`rememberSaveable` too, any keys), where every declaration `remember` can mean is
//!   `androidx.compose.runtime`'s (`rememberSaveable`: `androidx.compose.runtime.saveable`'s) and
//!   the calculation is one call `F` meaning `mutableStateOf`, `mutableIntStateOf`,
//!   `mutableLongStateOf`, `mutableFloatStateOf` or `mutableDoubleStateOf` (the delegate is
//!   resolved through its call, since a delegated property's type is unknown to the type layer);
//! - a later statement of the body reads it (`h`, or `h.value` / `h.intValue` / …), where it is
//!   always evaluated: not in a lambda, an object or an anonymous function, not in a branch of an
//!   `if`/`when`, not right of `&&`, `||`, `?:`, not after `?.`;
//! - a statement after that one is exactly a write that always changes the value: `h++`, `h--`,
//!   `++h`, `--h`, `h += L`, `h -= L`, `h = h + L`, `h = h - L`, `h = L + h` (`L` a non-zero number
//!   literal), or `h = !h` for `mutableStateOf` of a `Boolean` literal; the same on `h.<property>`;
//! - no statement of the body before the write is a `return`, a `throw` or a call returning
//!   `Nothing`, the flow analysis does not find the write unreachable, and no loop statement lies
//!   between the read and the write.
//!
//! A write in a lambda (an event handler, an effect, `remember { }`, a content lambda), a write
//! before the read, a conditional write and a write of a constant are silent. No fix: the write
//! belongs to the event that drives it.
//!
//! Deviations from the specification: `h = L - h` is not a trigger (it keeps the value when `h`
//! is `L / 2`); a call returning `Nothing` that the resolver cannot pin down is not seen (as the
//! specification has it), but code the flow analysis knows to be dead is silent.

use crate::rules::own::prelude::*;
use crate::rules::lint::composable;
use crate::sem::flow::Reach;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "BackwardsStateIncrement",
    origin: Origin::Greenlight,
    set: "compose-performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Don't write a state in composition after reading it.",
    rationale: "Writing to a state the same composition already read invalidates that scope again, so Compose recomposes it on every frame, endlessly (Android's Compose performance best practices, \"Avoid backwards writes\"; skill `deferring-state-reads`: never write to a `MutableState` already read in the same composition pass).",
    how_to_fix: "Find the event that should change this value and move the write into that event's lambda (`onClick`, `onValueChange`), or into `LaunchedEffect(key)` / `SideEffect { }` if it must follow composition. If the value is derived from other state, compute it as a local or with `derivedStateOf` instead of storing and incrementing it. Remove the write from the composable body; do not just move it above the read.",
    before: "import androidx.compose.material3.Text\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.getValue\nimport androidx.compose.runtime.mutableIntStateOf\nimport androidx.compose.runtime.remember\nimport androidx.compose.runtime.setValue\n\n@Composable\nfun Counter() {\n    var count by remember { mutableIntStateOf(0) }\n    Text(\"$count\")\n    count++\n}\n",
    after: "import androidx.compose.material3.Button\nimport androidx.compose.material3.Text\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.getValue\nimport androidx.compose.runtime.mutableIntStateOf\nimport androidx.compose.runtime.remember\nimport androidx.compose.runtime.setValue\n\n@Composable\nfun Counter() {\n    var count by remember { mutableIntStateOf(0) }\n    Button(onClick = { count++ }) { Text(\"$count\") }\n}\n",
    autofix: Autofix::None,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// The snapshot state factories, with the property of the holder each makes.
const FACTORIES: &[(&str, &str)] = &[
    ("mutableStateOf", "value"),
    ("mutableIntStateOf", "intValue"),
    ("mutableLongStateOf", "longValue"),
    ("mutableFloatStateOf", "floatValue"),
    ("mutableDoubleStateOf", "doubleValue"),
];

/// A remembered state of the function's body.
struct Holder {
    decl: u32,
    /// `var h by remember { … }`: read and written as `h`.
    delegated: bool,
    /// The holder's primitive property (`intValue`), besides `value`.
    prop: &'static str,
    /// `mutableStateOf(true)` / `(false)`: `h = !h` changes it.
    boolean: bool,
}

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Fun]
    }

    fn sem_node(&self, cx: &mut Typed, fun: u32, out: &mut Sink) {
        let f = cx.f;
        if f.name(fun).is_none() || !composable::has_composable_annotation(f, fun) {
            return;
        }
        let Some(body) = body_block(f, fun) else { return };
        let statements: Vec<u32> = f.tree.children(body).collect();
        for (i, &s) in statements.iter().enumerate() {
            let Some(h) = holder(cx, s) else { continue };
            let Some(read) = statements[i + 1..].iter().position(|&s1| reads(cx, &h, s1)).map(|p| i + 1 + p) else { continue };
            for (k, &s2) in statements.iter().enumerate().skip(read + 1) {
                if matches!(f.tree.k(s2), K::For | K::While | K::DoWhile) {
                    break;
                }
                let Some(at) = changing_write(cx, &h, s2) else { continue };
                if cx.sem.reach(s2) == Reach::Dead || statements[..k].iter().any(|&b| exits(cx, b)) {
                    break;
                }
                let name = String::from_utf8_lossy(f.name(h.decl).unwrap_or_default()).into_owned();
                out.report(&META, s2, f.span(at).0, &format!("Backwards write: `{name}` is changed in composition after this composable read it, so it recomposes again on every frame"));
                break;
            }
        }
    }
}

/// Whether a statement of the body ends it: `return`, `throw`, or a call every declaration of
/// which returns `Nothing` (`error(…)`, `TODO()`).
fn exits(cx: &mut Typed, s: u32) -> bool {
    let f = cx.f;
    let s = deparenthesize(f, s);
    match f.tree.k(s) {
        K::Return | K::Throw => true,
        K::Call | K::DotQualified | K::SafeQualified => {
            let call = if f.tree.k(s) == K::Call { Some(s) } else { f.tree.last_child(s).filter(|&c| f.tree.k(c) == K::Call) };
            call.is_some_and(|c| ask::callees(cx, c, |_, c| Some(ty::fq_of(&c.sig.ret) == Some("kotlin.Nothing"))) == Some(true))
        }
        _ => false,
    }
}

/// A statement declaring a remembered snapshot state.
fn holder(cx: &mut Typed, s: u32) -> Option<Holder> {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(s) != K::Property {
        return None;
    }
    let delegate = tree.child(s, K::PropertyDelegate);
    let delegated = delegate.is_some();
    // `val h = remember { … }` or `var h by remember { … }`.
    let (init, ok) = match delegate {
        Some(d) => (tree.first_child(d)?, f.own_token(s, T::Var).is_some()),
        None => (initializer(f, s)?, f.own_token(s, T::Val).is_some()),
    };
    if !ok {
        return None;
    }
    let call = deparenthesize(f, init);
    let (name, package) = match callee_name(f, call) {
        Some(b"remember") => ("remember", "androidx.compose.runtime"),
        Some(b"rememberSaveable") => ("rememberSaveable", "androidx.compose.runtime.saveable"),
        _ => return None,
    };
    if tree.k(call) != K::Call {
        return None;
    }
    let lambda = tree.child(call, K::LambdaArgument).and_then(|a| tree.first_child(a)).map(|l| deparenthesize(f, l)).filter(|&l| tree.k(l) == K::Lambda)?;
    let block = tree.child(tree.child(lambda, K::FunctionLiteral)?, K::Block)?;
    let mut only = tree.children(block);
    let factory = only.next().map(|e| deparenthesize(f, e)).filter(|&e| tree.k(e) == K::Call)?;
    if only.next().is_some() || ask::calls_fun_in(cx, call, name, &[package]) != Some(true) {
        return None;
    }
    let prop = ask::callees(cx, factory, |_, c| {
        let found = FACTORIES.iter().find(|(n, _)| *n == &*c.sig.name).filter(|_| ask::is_fun_in(c, &c.sig.name, &["androidx.compose.runtime"]));
        Some(found.map(|(_, p)| *p))
    })??;
    let boolean = prop == "value" && value_args(f, factory).next().and_then(|a| arg_expression(f, a)).is_some_and(|e| f.tree.k(deparenthesize(f, e)) == K::BoolConst);
    Some(Holder { decl: s, delegated, prop, boolean })
}

/// Whether `e` is the holder itself as read or written: `h` (delegated) or `h.value` /
/// `h.<prop>` (holder), with `h` resolving to it.
fn is_target(cx: &mut Typed, h: &Holder, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, e);
    let name = if h.delegated {
        e
    } else {
        let Some((recv, sel)) = qualified_parts(f, e).filter(|_| tree.k(e) == K::DotQualified) else { return false };
        if tree.k(sel) != K::NameRef || !(f.text(sel) == b"value" || f.text(sel) == h.prop.as_bytes()) {
            return false;
        }
        recv
    };
    tree.k(name) == K::NameRef && names(cx, h, name)
}

/// Whether a name resolves to the holder's declaration.
fn names(cx: &mut Typed, h: &Holder, n: u32) -> bool {
    let f = cx.f;
    f.name(h.decl) == Some(f.text(n)) && matches!(cx.sem.resolve_value(n, f.text(n)), Val::Local(Local::Var(d)) if d == h.decl)
}

/// Whether a statement reads the holder where it is always evaluated.
fn reads(cx: &mut Typed, h: &Holder, s: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(name) = f.name(h.decl) else { return false };
    for n in std::iter::once(s).chain(tree.descendants(s)) {
        if tree.k(n) != K::NameRef || f.text(n) != name {
            continue;
        }
        // The expression read: `h`, or `h.value`.
        let read = if h.delegated { n } else { tree.parent_of(n).filter(|&q| tree.k(q) == K::DotQualified && tree.first_child(q) == Some(n)).unwrap_or(n) };
        if !is_target(cx, h, read) || assigned(f, read) || !always_evaluated(f, read, s) {
            continue;
        }
        return true;
    }
    false
}

/// Whether an expression is the target of an assignment (`h = …`, `h += …`).
fn assigned(f: &KtFile, e: u32) -> bool {
    f.tree.parent_of(e).is_some_and(|b| f.tree.k(b) == K::Binary && f.tree.first_child(b) == Some(e) && matches!(f.op_kind(b), T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq))
}

/// Whether `e` is evaluated whenever statement `s` is: no lambda, object or function between,
/// not in a branch of `if`/`when`, not right of `&&`/`||`/`?:`, not after `?.`.
fn always_evaluated(f: &KtFile, e: u32, s: u32) -> bool {
    let tree = f.tree;
    let mut cur = e;
    while cur != s {
        let Some(p) = tree.parent_of(cur) else { return false };
        match tree.k(p) {
            K::Lambda | K::ObjectLiteral | K::Fun | K::Class | K::Then | K::Else | K::WhenEntry | K::Try => return false,
            K::Binary if tree.first_child(p) != Some(cur) && matches!(f.op_kind(p), T::AndAnd | T::OrOr | T::Elvis) => return false,
            K::SafeQualified if tree.first_child(p) != Some(cur) => return false,
            _ => {}
        }
        cur = p;
    }
    true
}

/// The name of the holder in a statement that always changes its value, or `None`.
fn changing_write(cx: &mut Typed, h: &Holder, s: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    let target = match tree.k(s) {
        K::Postfix | K::Prefix if matches!(f.op_kind(s), T::PlusPlus | T::MinusMinus) => tree.children(s).find(|&c| tree.k(c) != K::OperationRef)?,
        K::Binary => {
            let lhs = tree.first_child(s)?;
            let rhs = tree.last_child(s).filter(|&r| r != lhs && tree.k(r) != K::OperationRef)?;
            let changes = match f.op_kind(s) {
                T::PlusEq | T::MinusEq => non_zero_literal(f, rhs),
                T::Eq => {
                    let rhs = deparenthesize(f, rhs);
                    match tree.k(rhs) {
                        K::Binary => {
                            let a = tree.first_child(rhs)?;
                            let b = tree.last_child(rhs)?;
                            match f.op_kind(rhs) {
                                T::Plus => (same_target(cx, h, lhs, a) && non_zero_literal(f, b)) || (non_zero_literal(f, a) && same_target(cx, h, lhs, b)),
                                T::Minus => same_target(cx, h, lhs, a) && non_zero_literal(f, b),
                                _ => false,
                            }
                        }
                        K::Prefix if h.boolean && f.op_kind(rhs) == T::Excl => tree.children(rhs).find(|&c| tree.k(c) != K::OperationRef).is_some_and(|o| same_target(cx, h, lhs, o)),
                        _ => false,
                    }
                }
                _ => false,
            };
            if !changes {
                return None;
            }
            lhs
        }
        _ => return None,
    };
    if !is_target(cx, h, target) {
        return None;
    }
    let target = deparenthesize(f, target);
    Some(if h.delegated { target } else { tree.first_child(target)? })
}

/// Whether `b` reads the same holder property `a` writes (`h`, `h.value`).
fn same_target(cx: &mut Typed, h: &Holder, a: u32, b: u32) -> bool {
    let f = cx.f;
    is_target(cx, h, b) && f.text(deparenthesize(f, a)) == f.text(deparenthesize(f, b))
}

/// A number literal that is not zero (`1`, `0.5f`, `2L`, `-1`).
fn non_zero_literal(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    let mut e = deparenthesize(f, e);
    if tree.k(e) == K::Prefix && matches!(f.op_kind(e), T::Minus | T::Plus) {
        match tree.children(e).find(|&c| tree.k(c) != K::OperationRef) {
            Some(o) => e = deparenthesize(f, o),
            None => return false,
        }
    }
    if !matches!(tree.k(e), K::IntConst | K::FloatConst) {
        return false;
    }
    let text = f.text(e).to_ascii_lowercase();
    let digits: &[u8] = text.strip_prefix(b"0x").or_else(|| text.strip_prefix(b"0b")).unwrap_or(&text);
    // Any digit 1–9 (or a hexadecimal digit) before an exponent makes it non-zero.
    let mantissa = if text.starts_with(b"0x") { digits } else { digits.split(|&b| b == b'e').next().unwrap_or_default() };
    mantissa.iter().any(|&b| matches!(b, b'1'..=b'9') || (text.starts_with(b"0x") && matches!(b, b'a'..=b'f')))
}
