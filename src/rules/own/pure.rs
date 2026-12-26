//! Shared deterministic analysis helpers for own rules:
//! - syntax helpers (`unparen`, `dot_call`, `chained_call`, `arg_count`, `single_arg`, `is_plain_string`)
//! - stable value references (`StableTarget`, `stable_target`, `is_assigned_in`)
//! - evaluation-order effect checks (`no_effect_before`, `is_effect_free_expr`)
//! - collection allocation & mutation checks (`is_fresh_collection`, `has_no_map_mutation`)

use crate::rules::lint::types::Typed;
use crate::rules::own::ask;
use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::{flag, DeclId};
use crate::sem::{Local, Sig, SigKind};

/// Strip surrounding parentheses from an expression.
pub fn unparen(f: &KtFile, mut n: u32) -> u32 {
    while f.tree.k(n) == K::Parenthesized {
        match f.tree.first_child(n) {
            Some(c) => n = c,
            None => break,
        }
    }
    n
}

/// The receiver and call of `receiver.call(…)`, excluding safe calls and explicit type arguments.
pub fn dot_call(f: &KtFile, expr: u32) -> Option<(u32, u32)> {
    if f.tree.k(expr) != K::DotQualified {
        return None;
    }
    let (recv, call) = qualified_parts(f, expr)?;
    (f.tree.k(call) == K::Call && f.tree.child(call, K::TypeArgumentList).is_none()).then_some((recv, call))
}

/// Given `first` in `receiver.first(…).second(…)`, return `receiver` and the `second` call.
pub fn chained_call(f: &KtFile, first: u32) -> Option<(u32, u32)> {
    let inner = f.tree.parent_of(first)?;
    let (recv, call) = dot_call(f, inner)?;
    let (left, second) = dot_call(f, f.tree.parent_of(inner)?)?;
    (call == first && left == inner).then_some((recv, second))
}

/// How many arguments a call passes (value arguments plus trailing lambda).
pub fn arg_count(f: &KtFile, call: u32) -> usize {
    f.tree
        .children(call)
        .map(|c| match f.tree.k(c) {
            K::ValueArgumentList => f.tree.children(c).filter(|&a| f.tree.k(a) == K::ValueArgument).count(),
            K::LambdaArgument => 1,
            _ => 0,
        })
        .sum()
}

/// The single argument expression of a 1-argument call (either value arg or trailing lambda).
pub fn single_arg(f: &KtFile, call: u32) -> Option<u32> {
    if arg_count(f, call) != 1 {
        return None;
    }
    for c in f.tree.children(call) {
        match f.tree.k(c) {
            K::ValueArgumentList => {
                if let Some(a) = f.tree.children(c).find(|&a| f.tree.k(a) == K::ValueArgument) {
                    return arg_expression(f, a);
                }
            }
            K::LambdaArgument => {
                return f.tree.first_child(c);
            }
            _ => {}
        }
    }
    None
}

/// Whether a `StringTemplate` has no `${...}` or `$name` interpolation entries.
pub fn is_plain_string(f: &KtFile, n: u32) -> bool {
    let n = unparen(f, n);
    f.tree.k(n) == K::StringTemplate
        && !f.tree.children(n).any(|c| matches!(f.tree.k(c), K::ShortTemplateEntry | K::LongTemplateEntry))
}

/// A stable reference to a value (local variable, parameter, file-local getter-free `val`
/// property, enum entry, `const val`, or literal constant) that evaluates to the same value
/// without side effects on repeated reads.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StableTarget {
    Local(u32),
    It(u32),
    Prop(DeclId),
    NodeProp(u32),
    Const { owner: Box<str>, name: Box<str> },
    EnumEntry { owner: Box<str>, name: Box<str> },
    Literal(K, Vec<u8>),
}

/// Whether a local variable `decl` is assigned (`=`, `+=`, `++`, `--`, etc.) anywhere inside
/// `scope`.
pub fn is_assigned_in(cx: &mut Typed, scope: u32, decl: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(decl_name) = f.name(decl).map(crate::sem::name_b) else { return true };
    for x in scope..tree.end[scope as usize] {
        if tree.k(x) != K::NameRef || crate::sem::name_b(f.text(x)) != decl_name {
            continue;
        }
        if !is_assignment_target(f, x) {
            continue;
        }
        if matches!(cx.sem.resolve_value(x, f.text(x)), Val::Local(Local::Var(d)) if d == decl) {
            return true;
        }
    }
    false
}

/// Whether node `x` is the target of an assignment (`x = …`, `x += …`, `++x`, `x++`).
pub fn is_assignment_target(f: &KtFile, x: u32) -> bool {
    let tree = f.tree;
    let mut cur = x;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Parenthesized => cur = p,
            K::Binary => {
                if tree.first_child(p) == Some(cur) && f.op(p).is_some_and(|op| is_assign_op(op.kind)) {
                    return true;
                }
                return false;
            }
            K::Prefix | K::Postfix => {
                return f.op(p).is_some_and(|op| matches!(op.kind, T::PlusPlus | T::MinusMinus));
            }
            _ => return false,
        }
    }
    false
}

pub fn is_assign_op(k: T) -> bool {
    matches!(k, T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq)
}

/// Whether a property signature `sig` is guaranteed to be a getter-free, non-overridable,
/// non-delegated `val` (or `const val`). For project properties, checks it is declared in this
/// file (so no external subclass/accessor can surprise us).
fn is_stable_sig(cx: &Typed, sig: &Sig) -> bool {
    if sig.kind != SigKind::Prop {
        return false;
    }
    if sig.flags & flag::CONST != 0 {
        return true;
    }
    if sig.flags & (flag::VAR | flag::GETTER | flag::DELEGATED | flag::OPEN | flag::ABSTRACT | flag::OVERRIDE) != 0 {
        return false;
    }
    // Must be a project declaration in the current file (or a `const val` handled above).
    let Some(id) = sig.decl else { return false };
    id.0 == cx.sem.fs.file
}

/// Resolve an expression to a `StableTarget`. If `scope` is `Some(s)`, a local `var` is accepted
/// only if it is never assigned anywhere in `s`. If `scope` is `None`, local `var`s are rejected.
pub fn stable_target(cx: &mut Typed, expr: u32, scope: Option<u32>) -> Option<StableTarget> {
    let f = cx.f;
    let tree = f.tree;
    let e = unparen(f, expr);
    match tree.k(e) {
        K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null => {
            return Some(StableTarget::Literal(tree.k(e), f.text(e).to_vec()));
        }
        K::StringTemplate if is_plain_string(f, e) => {
            return Some(StableTarget::Literal(K::StringTemplate, f.text(e).to_vec()));
        }
        K::NameRef => resolve_stable_name(cx, e, scope),
        K::DotQualified => {
            let recv = unparen(f, tree.first_child(e)?);
            let sel = tree.last_child(e)?;
            if tree.k(sel) != K::NameRef {
                return None;
            }
            if tree.k(recv) == K::This {
                return resolve_stable_this_prop(cx, e, sel);
            }
            // Enum entry `MyEnum.FOO` or companion const `Foo.BAR`.
            if let Ok(cands) = cx.callees_rc(e) {
                if cands.len() == 1 && is_stable_sig(cx, &cands[0].sig) {
                    let s = &cands[0].sig;
                    if let Some(id) = s.decl {
                        return Some(StableTarget::Prop(id));
                    }
                    if s.flags & flag::CONST != 0 {
                        return Some(StableTarget::Const { owner: s.owner.clone(), name: s.name.clone() });
                    }
                }
            }
            // Enum entry resolved via `sem.resolve_value` on receiver classifier.
            if tree.k(recv) == K::NameRef {
                if let Val::Classifier(fq) = cx.sem.resolve_value(recv, f.text(recv)) {
                    let sel_name = crate::sem::name_str(f.text(sel));
                    match cx.sem.class(&fq) {
                        Some(crate::sem::Cls::Lib(c)) => {
                            if c.kind == crate::classpath::ClassKind::EnumClass && c.enum_entries.iter().any(|en| &**en == sel_name) {
                                return Some(StableTarget::EnumEntry { owner: fq, name: sel_name.into() });
                            }
                        }
                        Some(crate::sem::Cls::Proj(id)) => {
                            let fs = &cx.sem.w.files[id.0 as usize];
                            let d = &fs.decls[id.1 as usize];
                            if d.kind == crate::sem::stub::DeclKind::EnumClass
                                && d.children.iter().any(|&ci| fs.decls[ci as usize].kind == crate::sem::stub::DeclKind::EnumEntry && &*fs.decls[ci as usize].name == sel_name)
                            {
                                return Some(StableTarget::EnumEntry { owner: fq, name: sel_name.into() });
                            }
                        }
                        None => {}
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn resolve_stable_name(cx: &mut Typed, n: u32, scope: Option<u32>) -> Option<StableTarget> {
    let f = cx.f;
    let tree = f.tree;
    match cx.sem.resolve_value(n, f.text(n)) {
        Val::Local(Local::It(lam)) => Some(StableTarget::It(lam)),
        Val::Local(Local::Var(decl)) => match tree.k(decl) {
            K::ValueParameter | K::For => Some(StableTarget::Local(decl)),
            K::Property => {
                if tree.child(decl, K::PropertyDelegate).is_some() {
                    return None;
                }
                if f.own_token(decl, T::Var).is_some() {
                    let s = scope?;
                    if is_assigned_in(cx, s, decl) {
                        return None;
                    }
                }
                Some(StableTarget::Local(decl))
            }
            K::DestructuringEntry => {
                // Destructuring entries are always read-only vals unless inside var destructuring (not valid in Kotlin).
                Some(StableTarget::Local(decl))
            }
            _ => None,
        },
        Val::Member(mem) => {
            if is_stable_sig(cx, &mem.sig) {
                mem.sig.decl.map(StableTarget::Prop).or_else(|| {
                    (mem.sig.flags & flag::CONST != 0).then(|| StableTarget::Const { owner: mem.sig.owner.clone(), name: mem.sig.name.clone() })
                })
            } else {
                None
            }
        }
        Val::Top(sigs) if sigs.len() == 1 => {
            let s = &sigs[0];
            if is_stable_sig(cx, s) {
                s.decl.map(StableTarget::Prop).or_else(|| {
                    (s.flags & flag::CONST != 0).then(|| StableTarget::Const { owner: s.owner.clone(), name: s.name.clone() })
                })
            } else {
                None
            }
        }
        Val::NodeMember(decl) => {
            if tree.k(decl) == K::Property
                && f.own_token(decl, T::Var).is_none()
                && tree.child(decl, K::PropertyDelegate).is_none()
                && !tree.children(decl).any(|c| tree.k(c) == K::PropertyAccessor)
                && !f.has_modifier(decl, Soft::Open)
                && !f.has_modifier(decl, Soft::Abstract)
                && !f.has_modifier(decl, Soft::Override)
            {
                Some(StableTarget::NodeProp(decl))
            } else {
                None
            }
        }
        Val::EnumEntry(owner) => Some(StableTarget::EnumEntry { owner, name: crate::sem::name_str(f.text(n)).into() }),
        _ => None,
    }
}

fn resolve_stable_this_prop(cx: &mut Typed, dot: u32, sel: u32) -> Option<StableTarget> {
    if let Ok(cands) = cx.callees_rc(dot) {
        if cands.len() == 1 && is_stable_sig(cx, &cands[0].sig) {
            if let Some(id) = cands[0].sig.decl {
                return Some(StableTarget::Prop(id));
            }
        }
    }
    // Fall back to resolving `sel` on the enclosing class if `this` is unlabelled.
    let f = cx.f;
    if f.tree.first_child(dot).is_some_and(|t| f.tree.child(t, K::LabelQualifier).is_none()) {
        if let Val::Member(mem) = cx.sem.resolve_value(sel, f.text(sel)) {
            if is_stable_sig(cx, &mem.sig) {
                return mem.sig.decl.map(StableTarget::Prop);
            }
        }
    }
    None
}

/// Whether `target` is reached in evaluation order inside `root` before any expression that may
/// have a side effect (a call, an assignment, `++`/`--`, an index operation other than `target`,
/// a `throw`/`return`/`break`/`continue`, or a non-taken control-flow construct before `target`).
///
/// Arguments are evaluated before the call that receives them, so `println(m[k])` and
/// `val v = m[k]` return `true`, whereas `foo(); m[k]` and `f(g(), m[k])` return `false`.
pub fn no_effect_before(cx: &mut Typed, root: u32, target: u32) -> bool {
    matches!(walk_for_target(cx, root, target), Ok(true))
}

/// Returns `Ok(true)` if `target` was found without any prior effect, `Ok(false)` if `target` is
/// not in `n` and `n` itself had no effect, or `Err(())` if an effect occurred before `target`.
fn walk_for_target(cx: &mut Typed, n: u32, target: u32) -> Result<bool, ()> {
    let f = cx.f;
    let tree = f.tree;
    if n == target {
        // Walk children of target? No — target itself is the read we are looking for; its own
        // subexpressions (M and K) are already checked as stable/pure by the caller.
        return Ok(true);
    }
    match tree.k(n) {
        K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null | K::This | K::Super => Ok(false),
        K::NameRef => {
            // Reading a local/param/const/getter-free val is pure; delegated locals (e.g. `by lazy`)
            // and unknown property getters can execute side effects on read.
            if matches!(stable_target(cx, n, None), Some(_)) {
                Ok(false)
            } else {
                match cx.sem.resolve_value(n, f.text(n)) {
                    Val::Local(Local::Var(decl)) => {
                        if tree.k(decl) == K::Property && tree.child(decl, K::PropertyDelegate).is_some() {
                            Err(())
                        } else {
                            Ok(false)
                        }
                    }
                    Val::Local(_) | Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => Ok(false),
                    _ => Err(()),
                }
            }
        }
        K::StringTemplate => {
            for c in tree.children(n) {
                if matches!(tree.k(c), K::ShortTemplateEntry | K::LongTemplateEntry) {
                    for sub in tree.children(c) {
                        if walk_for_target(cx, sub, target)? {
                            return Ok(true);
                        }
                    }
                }
            }
            Ok(false)
        }
        K::Parenthesized | K::Labeled | K::Annotated | K::Body | K::Block | K::Then | K::Else | K::ValueArgument | K::LambdaArgument => {
            for c in tree.children(n) {
                if walk_for_target(cx, c, target)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        K::Property => {
            // Local `val x = <init>` — only the initializer is evaluated.
            if let Some(init) = crate::rules::psi::initializer(f, n) {
                if walk_for_target(cx, init, target)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        K::Return => {
            // `return <expr>`: `<expr>` evaluates before returning.
            for c in tree.children(n) {
                if tree.k(c) != K::LabelQualifier && walk_for_target(cx, c, target)? {
                    return Ok(true);
                }
            }
            Err(())
        }
        K::Throw | K::Break | K::Continue => Err(()),
        K::Binary => {
            let op = f.op(n).map(|o| o.kind);
            let mut kids = tree.children(n).filter(|&c| tree.k(c) != K::OperationRef);
            let lhs = kids.next();
            let rhs = kids.next();
            if op.is_some_and(is_assign_op) {
                // `x = <rhs>`: if target is in `<rhs>` and LHS is a simple NameRef, `<rhs>` evaluates first.
                if let (Some(l), Some(r)) = (lhs, rhs) {
                    if tree.k(l) == K::NameRef && walk_for_target(cx, r, target)? {
                        return Ok(true);
                    }
                }
                return Err(());
            }
            if let Some(l) = lhs {
                if walk_for_target(cx, l, target)? {
                    return Ok(true);
                }
            }
            // Short-circuiting `&&`, `||`, `?:`: if target is in RHS, LHS already evaluated cleanly above.
            if let Some(r) = rhs {
                if walk_for_target(cx, r, target)? {
                    return Ok(true);
                }
            }
            // Non-primitive binary operators may invoke overloaded methods with side effects, unless
            // primitive/boolean/identity/elvis.
            let pure_op = matches!(op, Some(T::AndAnd | T::OrOr | T::Elvis | T::EqEqEq | T::ExclEqEq))
                || (matches!(op, Some(T::EqEq | T::ExclEq | T::Lt | T::LtEq | T::Gt | T::GtEq | T::Plus | T::Minus | T::Mul | T::Div | T::Perc))
                    && lhs.is_some_and(|l| is_primitive_or_string_ty(cx, l))
                    && rhs.is_some_and(|r| is_primitive_or_string_ty(cx, r)));
            if pure_op { Ok(false) } else { Err(()) }
        }
        K::Prefix | K::Postfix => {
            let op = f.op(n).map(|o| o.kind);
            if op.is_some_and(|k| matches!(k, T::PlusPlus | T::MinusMinus)) {
                return Err(());
            }
            for c in tree.children(n) {
                if tree.k(c) != K::OperationRef && walk_for_target(cx, c, target)? {
                    return Ok(true);
                }
            }
            // `!!` or primitive `!`/`-`/`+`
            if matches!(op, Some(T::ExclExcl)) || tree.children(n).any(|c| tree.k(c) != K::OperationRef && is_primitive_or_string_ty(cx, c)) {
                Ok(false)
            } else {
                Err(())
            }
        }
        K::IsExpr | K::BinaryWithType => {
            if let Some(first) = tree.first_child(n) {
                if walk_for_target(cx, first, target)? {
                    return Ok(true);
                }
            }
            // `as` can throw; `is`/`as?` are effect-free.
            if tree.k(n) == K::IsExpr || f.op(n).is_some_and(|o| o.kind == T::AsSafe) {
                Ok(false)
            } else {
                Err(())
            }
        }
        K::DotQualified | K::SafeQualified => {
            let Some(recv) = tree.first_child(n) else { return Err(()) };
            let Some(sel) = tree.last_child(n) else { return Err(()) };
            if walk_for_target(cx, recv, target)? {
                return Ok(true);
            }
            if sel != recv && walk_for_target(cx, sel, target)? {
                return Ok(true);
            }
            // Property read on receiver: pure only if it's a known getter-free val or stdlib pure property.
            if tree.k(sel) == K::NameRef && is_pure_dot_prop(cx, recv, sel) {
                Ok(false)
            } else {
                Err(())
            }
        }
        K::Call => {
            // Receiver (already walked if inside DotQualified) and value arguments evaluate before the call!
            if let Some(args) = tree.child(n, K::ValueArgumentList) {
                for a in tree.children(args).filter(|&a| tree.k(a) == K::ValueArgument) {
                    if let Some(expr) = arg_expression(f, a) {
                        if walk_for_target(cx, expr, target)? {
                            return Ok(true);
                        }
                    }
                }
            }
            // The call itself executes after its arguments.
            Err(())
        }
        K::ArrayAccess => {
            // Receiver and index expressions evaluate before the `get` call.
            for c in tree.children(n) {
                if tree.k(c) == K::Indices {
                    for idx in tree.children(c) {
                        if walk_for_target(cx, idx, target)? {
                            return Ok(true);
                        }
                    }
                } else if walk_for_target(cx, c, target)? {
                    return Ok(true);
                }
            }
            Err(())
        }
        K::If => {
            // Condition evaluates first; if target is in condition, that's clean.
            if let Some(cond) = tree.child(n, K::Condition) {
                for c in tree.children(cond) {
                    if walk_for_target(cx, c, target)? {
                        return Ok(true);
                    }
                }
            }
            // If target is inside `then` or `else` (only reached if condition was pure above),
            // check that branch!
            for b in tree.children(n).filter(|&c| matches!(tree.k(c), K::Then | K::Else)) {
                if (b..tree.end[b as usize]).contains(&target) {
                    for sub in tree.children(b) {
                        if walk_for_target(cx, sub, target)? {
                            return Ok(true);
                        }
                    }
                    return Err(());
                }
            }
            Err(())
        }
        K::When => {
            // Subject evaluates first.
            if let Some(subj) = tree.children(n).find(|&c| tree.k(c) != K::WhenEntry) {
                if walk_for_target(cx, subj, target)? {
                    return Ok(true);
                }
            }
            Err(())
        }
        // Lambdas / local classes / loops / try: conservative stop.
        _ => Err(()),
    }
}

fn is_primitive_or_string_ty(cx: &mut Typed, e: u32) -> bool {
    let Some(t) = ask::type_of(cx, e) else { return false };
    let Some(fq) = crate::sem::ty::fq_of(&t) else { return false };
    matches!(
        fq,
        "kotlin.Boolean"
            | "kotlin.Byte"
            | "kotlin.Short"
            | "kotlin.Int"
            | "kotlin.Long"
            | "kotlin.Float"
            | "kotlin.Double"
            | "kotlin.Char"
            | "kotlin.String"
    )
}

fn is_pure_dot_prop(cx: &mut Typed, recv: u32, sel: u32) -> bool {
    if let Ok(props) = cx.sem.selector_props(recv, sel) {
        if !props.is_empty()
            && props.iter().all(|s| {
                is_stable_sig(cx, s)
                    || matches!(
                        (&*s.owner, &*s.name),
                        ("kotlin.String" | "kotlin.CharSequence", "length")
                            | ("kotlin.collections.Collection" | "kotlin.collections.List" | "kotlin.collections.Set" | "kotlin.collections.Map", "size")
                            | (
                                "kotlin.Array"
                                    | "kotlin.IntArray"
                                    | "kotlin.LongArray"
                                    | "kotlin.ByteArray"
                                    | "kotlin.CharArray"
                                    | "kotlin.DoubleArray"
                                    | "kotlin.FloatArray"
                                    | "kotlin.BooleanArray"
                                    | "kotlin.ShortArray",
                                "size"
                            )
                            | ("kotlin.Pair", "first" | "second")
                            | ("kotlin.Triple", "first" | "second" | "third")
                            | ("kotlin.Enum", "name" | "ordinal")
                            | ("kotlin.collections.Map.Entry", "key" | "value")
                    )
            })
        {
            return true;
        }
    }
    false
}

/// Whether an expression is conservatively effect-free (contains no calls to unknown/impure
/// functions, no assignments, no throws/returns, no property reads with custom getters).
pub fn is_effect_free_expr(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = unparen(f, expr);
    match tree.k(e) {
        K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null | K::This => true,
        K::NameRef => match cx.sem.resolve_value(e, f.text(e)) {
            Val::Local(Local::Var(decl)) => !(tree.k(decl) == K::Property && tree.child(decl, K::PropertyDelegate).is_some()),
            Val::Local(_) | Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => true,
            Val::Member(m) => is_stable_sig(cx, &m.sig),
            Val::Top(sigs) => sigs.len() == 1 && is_stable_sig(cx, &sigs[0]),
            Val::NodeMember(d) => stable_target(cx, e, None).is_some() || tree.k(d) == K::ValueParameter,
            _ => false,
        },
        K::StringTemplate => tree.children(e).all(|c| match tree.k(c) {
            K::LiteralStringEntry | K::EscapeStringEntry => true,
            K::ShortTemplateEntry | K::LongTemplateEntry => tree.children(c).all(|sub| is_effect_free_expr(cx, sub)),
            _ => false,
        }),
        K::DotQualified | K::SafeQualified => {
            let Some(recv) = tree.first_child(e) else { return false };
            let Some(sel) = tree.last_child(e) else { return false };
            if !is_effect_free_expr(cx, recv) {
                return false;
            }
            if tree.k(sel) == K::NameRef {
                is_pure_dot_prop(cx, recv, sel)
            } else if tree.k(sel) == K::Call {
                is_pure_call(cx, sel)
            } else {
                false
            }
        }
        K::Binary => {
            let op = f.op(e).map(|o| o.kind);
            if op.is_some_and(is_assign_op) {
                return false;
            }
            let mut kids = tree.children(e).filter(|&c| tree.k(c) != K::OperationRef);
            let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return false };
            if !is_effect_free_expr(cx, l) || !is_effect_free_expr(cx, r) {
                return false;
            }
            matches!(op, Some(T::AndAnd | T::OrOr | T::Elvis | T::EqEqEq | T::ExclEqEq))
                || (matches!(op, Some(T::EqEq | T::ExclEq | T::Lt | T::LtEq | T::Gt | T::GtEq | T::Plus | T::Minus | T::Mul | T::Div | T::Perc))
                    && is_primitive_or_string_ty(cx, l)
                    && is_primitive_or_string_ty(cx, r))
        }
        K::Prefix => {
            let op = f.op(e).map(|o| o.kind);
            if !matches!(op, Some(T::Excl | T::Minus | T::Plus)) {
                return false;
            }
            tree.children(e)
                .find(|&c| tree.k(c) != K::OperationRef)
                .is_some_and(|c| is_effect_free_expr(cx, c) && is_primitive_or_string_ty(cx, c))
        }
        K::IsExpr => tree.first_child(e).is_some_and(|c| is_effect_free_expr(cx, c)),
        K::Call => is_pure_call(cx, e),
        _ => false,
    }
}

/// Calls to known pure stdlib functions with pure arguments.
fn is_pure_call(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if tree.child(call, K::LambdaArgument).is_some() {
        return false;
    }
    if let Some(args) = tree.child(call, K::ValueArgumentList) {
        for a in tree.children(args).filter(|&a| tree.k(a) == K::ValueArgument) {
            let Some(expr) = arg_expression(f, a) else { return false };
            if !is_effect_free_expr(cx, expr) {
                return false;
            }
        }
    }
    ask::callees(cx, call, |_, c| {
        let ok = c.sig.kind == SigKind::Fun
            && matches!(
                (&*c.sig.owner, &*c.sig.name),
                (
                    "kotlin.text",
                    "isEmpty" | "isNotEmpty" | "isBlank" | "isNotBlank" | "isNullOrEmpty" | "isNullOrBlank"
                        | "startsWith" | "endsWith" | "contains" | "trim" | "trimStart" | "trimEnd"
                        | "lowercase" | "uppercase" | "toIntOrNull" | "toLongOrNull" | "toDoubleOrNull"
                ) | (
                    "kotlin.collections",
                    "isEmpty" | "isNotEmpty" | "isNullOrEmpty" | "listOf" | "emptyList" | "setOf" | "emptySet" | "mapOf" | "emptyMap"
                ) | (
                    "kotlin.collections.Collection" | "kotlin.collections.List" | "kotlin.collections.Set" | "kotlin.collections.Map",
                    "isEmpty" | "contains" | "containsKey"
                )
            );
        Some(ok)
    }) == Some(true)
}

/// Whether `expr` constructs a fresh (non-aliased) stdlib collection.
/// Excludes guaranteed-singleton builders (`emptyList`, `emptySet`, `emptyMap`, 0-arg `listOf()`,
/// `setOf()`, `mapOf()`, `listOfNotNull()`) and `.toList()`/`.toSet()` on an empty singleton.
pub fn is_fresh_collection(cx: &mut Typed, expr: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = unparen(f, expr);
    let (call, dot_recv) = match tree.k(e) {
        K::Call => (e, None),
        K::DotQualified | K::SafeQualified => match tree.last_child(e) {
            Some(c) if tree.k(c) == K::Call => (c, tree.first_child(e)),
            _ => return false,
        },
        _ => return false,
    };
    // Exclude `emptyList().toList()` / `listOf().toList()` (returns singleton `EmptyList`).
    if let Some(r) = dot_recv {
        let r = unparen(f, r);
        if tree.k(r) == K::Call {
            if let Some(rcn) = crate::rules::psi::callee_name(f, r).map(crate::sem::name_b) {
                if matches!(rcn, b"emptyList" | b"emptySet" | b"emptyMap")
                    || (arg_count(f, r) == 0 && matches!(rcn, b"listOf" | b"setOf" | b"mapOf"))
                {
                    return false;
                }
            }
        }
    }
    const FRESH_FUNS: &[&str] = &[
        "arrayListOf",
        "buildList",
        "buildMap",
        "buildSet",
        "chunked",
        "distinct",
        "distinctBy",
        "drop",
        "dropLast",
        "filter",
        "filterIndexed",
        "filterIsInstance",
        "filterNot",
        "filterNotNull",
        "flatMap",
        "flatMapIndexed",
        "flatten",
        "hashMapOf",
        "hashSetOf",
        "linkedMapOf",
        "linkedSetOf",
        "listOf",
        "map",
        "mapIndexed",
        "mapIndexedNotNull",
        "mapNotNull",
        "mapOf",
        "minus",
        "mutableListOf",
        "mutableMapOf",
        "mutableSetOf",
        "plus",
        "reversed",
        "setOf",
        "sorted",
        "sortedBy",
        "sortedByDescending",
        "sortedDescending",
        "sortedWith",
        "take",
        "takeLast",
        "toHashSet",
        "toList",
        "toMap",
        "toMutableList",
        "toMutableMap",
        "toMutableSet",
        "toSet",
        "windowed",
        "zip",
    ];
    if arg_count(f, call) == 0
        && crate::rules::psi::callee_name(f, call)
            .map(crate::sem::name_b)
            .is_some_and(|n| matches!(n, b"listOf" | b"setOf" | b"mapOf"))
    {
        return false;
    }
    const FRESH_CTORS: &[&str] = &[
        "java.util.ArrayDeque",
        "java.util.ArrayList",
        "java.util.HashMap",
        "java.util.HashSet",
        "java.util.LinkedHashMap",
        "java.util.LinkedHashSet",
        "java.util.LinkedList",
        "kotlin.collections.ArrayDeque",
        "kotlin.collections.ArrayList",
        "kotlin.collections.HashMap",
        "kotlin.collections.HashSet",
        "kotlin.collections.LinkedHashMap",
        "kotlin.collections.LinkedHashSet",
    ];
    ask::callees(cx, call, |_, c| {
        if c.sig.kind == SigKind::Ctor && FRESH_CTORS.contains(&&*c.sig.owner) {
            return Some(true);
        }
        if c.sig.kind == SigKind::Fun && !c.sig.member {
            if c.sig.owner.as_ref() == "kotlin.collections" && FRESH_FUNS.binary_search(&&*c.sig.name).is_ok() {
                return Some(true);
            }
            if c.sig.owner.as_ref() == "kotlinx.collections.immutable"
                && matches!(&*c.sig.name, "persistentListOf" | "persistentSetOf" | "persistentMapOf" | "immutableListOf" | "immutableSetOf" | "immutableMapOf" | "toImmutableList" | "toPersistentList" | "toImmutableSet" | "toPersistentSet" | "toImmutableMap" | "toPersistentMap")
            {
                return Some(true);
            }
        }
        Some(false)
    }) == Some(true)
}
