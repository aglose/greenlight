//! Where a smart cast may give a call another function than the resolver says.
//!
//! The compiler takes the members of the type a value is known to have where it stands, before
//! every extension. The resolver follows that for a plain name; not for a chain (`if (x.y is T)
//! x.y.f()`), an implicit receiver (`if (this is T) f()`), a `var` after an assignment, nor every
//! way of asking (`(x is T).not()`, `when (x is T) { true -> … }`). So a check that goes by the
//! function a call means asks here whether another type the code before the call checks for has
//! one of that name.

use super::types::Typed;
use crate::classpath::{class_flags, ClassKind};
use crate::kotlin::{KtFile, K, T};
use crate::rules::psi;
use crate::sem::infer::{Cand, Qual, Val};
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{self, Null, Ty, Variance};
use crate::sem::{name_str, Cls, Level, Sig, SigKind};

/// A place that says a value has another type than its declared one.
#[derive(Clone)]
pub struct Checked {
    /// The type the value has without it.
    pub value: Ty,
    /// The type it says the value has. `Unknown`: not known.
    pub ty: Ty,
}

/// The outermost function around `at`; outside of any, the declaration of the file.
fn root(f: &KtFile, at: u32) -> u32 {
    let tree = f.tree;
    let (mut root, mut cur) = (at, at);
    let mut in_function = false;
    while let Some(p) = tree.parent_of(cur).filter(|&p| tree.k(p) != K::File) {
        let function = matches!(tree.k(p), K::PropertyAccessor | K::SecondaryConstructor) || (tree.k(p) == K::Fun && f.name(p).is_some());
        if function || !in_function {
            root = p;
        }
        in_function |= function;
        cur = p;
    }
    root
}

/// The value a condition of `when (value) { … }` is about.
fn subject(f: &KtFile, condition: u32) -> Option<u32> {
    let tree = f.tree;
    let first = tree.parent_of(condition).and_then(|entry| tree.parent_of(entry)).and_then(|when| tree.first_child(when))?;
    match tree.k(first) {
        K::WhenEntry => None,
        K::Property => psi::initializer(f, first),
        _ => Some(first),
    }
}

/// What the code before `at` says of values, in `root` around it: it asks for a type with `is`,
/// casts to one with `as` or `as?`, compares with `==` or `===`, assigns, or calls a function with
/// a contract. A type's arguments are types of values it leads to.
pub fn checked(cx: &mut Typed, at: u32) -> Vec<Checked> {
    let f = cx.f;
    let tree = f.tree;
    let root = root(f, at);
    let is_value = |n: u32| matches!(tree.k(psi::deparenthesize(f, n)), K::NameRef | K::This | K::DotQualified | K::SafeQualified | K::Call | K::BinaryWithType | K::Postfix);
    // A lambda or an object no name stands for.
    let is_new = |n: u32| {
        let n = psi::deparenthesize(f, n);
        let n = if tree.k(n) == K::Annotated { tree.last_child(n).unwrap_or(n) } else { n };
        matches!(tree.k(n), K::Lambda | K::ObjectLiteral)
    };
    // What a call returns: no name stands for it either (the subject of a `when` may give it one).
    let is_result = |n: u32| {
        let n = psi::deparenthesize(f, n);
        let last = if matches!(tree.k(n), K::DotQualified | K::SafeQualified) { tree.last_child(n) } else { Some(n) };
        last.is_some_and(|n| tree.k(n) == K::Call)
    };
    let mut out = Vec::new();
    for n in tree.descendants(root).take_while(|&n| n < at) {
        let sides = match tree.k(n) {
            K::IsExpr | K::BinaryWithType | K::WhenConditionIsPattern => {
                let value = if tree.k(n) == K::WhenConditionIsPattern { subject(f, n) } else { tree.first_child(n) };
                if value.is_some_and(is_new) || (tree.k(n) != K::WhenConditionIsPattern && value.is_some_and(is_result)) {
                    continue;
                }
                let value = value.map_or(Ty::Unknown, |v| cx.sem.type_of(v));
                let ty = tree.child(n, K::TypeReference).map_or(Ty::Unknown, |t| cx.sem.type_of_ref(t));
                push_arguments(&ty, &mut out);
                out.push(Checked { value, ty });
                continue;
            }
            K::Call => {
                if may_imply_type(cx, n) {
                    let mut values: Vec<u32> = psi::value_args(f, n).filter_map(|a| psi::arg_expression(f, a)).collect();
                    values.extend(cx.sem.call_receiver(n));
                    let implicit = cx.sem.call_receiver(n).is_none();
                    out.extend(values.into_iter().map(|v| Checked { value: cx.sem.type_of(v), ty: Ty::Unknown }));
                    if implicit {
                        let receivers = implicit_receivers(cx, n);
                        out.extend(receivers.into_iter().map(|value| Checked { value, ty: Ty::Unknown }));
                    }
                }
                continue;
            }
            K::Binary if matches!(f.op_kind(n), T::EqEq | T::EqEqEq | T::ExclEq | T::ExclEqEq | T::Eq) => (tree.first_child(n), tree.last_child(n)),
            K::WhenConditionExpr => (subject(f, n), tree.first_child(n)),
            _ => continue,
        };
        let (Some(a), Some(b)) = sides else { continue };
        if is_value(a) && is_value(b) {
            let (a, b) = (cx.sem.type_of(a), cx.sem.type_of(b));
            out.push(Checked { value: a.clone(), ty: b.clone() });
            out.push(Checked { value: b, ty: a });
        }
    }
    out
}

fn push_arguments(t: &Ty, out: &mut Vec<Checked>) {
    let Ty::Class { args, .. } = t else { return };
    for a in args.iter().filter(|a| a.variance != Variance::Star) {
        push_arguments(&a.ty, out);
        out.push(Checked { value: Ty::Unknown, ty: a.ty.clone() });
    }
}

/// Whether `call` may be of a function whose contract says that a value has a type (`returns()
/// implies (value is T)`). The contracts of the standard library are of nulls and of lambdas
/// called in place, but for `kotlin.test`'s; a library function that takes a lambda has it for that.
fn may_imply_type(cx: &mut Typed, call: u32) -> bool {
    let Ok(candidates) = cx.sem.call_cands_rc(call) else { return false };
    candidates.iter().any(|c| {
        let sig = &c.sig;
        let library = sig.decl.is_none();
        let standard = library && sig.owner.starts_with("kotlin") && !sig.owner.starts_with("kotlin.test");
        let in_place = library && sig.params.iter().any(|p| ty::fn_parts(&p.ty).is_some());
        sig.flags & flag::CONTRACT != 0 && !standard && !in_place
    })
}

/// Whether one value may be of both types, by their classes: one is a subclass of the other, or
/// one is an interface and the other is not final.
pub fn overlap(cx: &mut Typed, a: &Ty, b: &Ty) -> bool {
    let (Some(x), Some(y)) = (ty::fq_of(a).map(str::to_string), ty::fq_of(b).map(str::to_string)) else { return true };
    if cx.sem.as_super(a, &y) != Err(()) || cx.sem.as_super(b, &x) != Err(()) {
        return true;
    }
    match (kind(cx, &x), kind(cx, &y)) {
        (Some(Kind::Final), _) | (_, Some(Kind::Final)) => false,
        (Some(Kind::Class), Some(Kind::Class)) => false,
        _ => true,
    }
}

enum Kind {
    Interface,
    Final,
    Class,
}

/// `None`: not known.
fn kind(cx: &mut Typed, fq: &str) -> Option<Kind> {
    let (interface, last) = match cx.sem.class(fq)? {
        Cls::Proj(id) => {
            let d = cx.sem.w.decl(id);
            (d.kind == DeclKind::Interface, d.kind != DeclKind::EnumClass && d.flags & (flag::OPEN | flag::ABSTRACT | flag::SEALED) == 0)
        }
        Cls::Lib(l) => (matches!(l.kind, ClassKind::Interface | ClassKind::AnnotationClass), l.flags & class_flags::FINAL != 0),
    };
    Some(if interface {
        Kind::Interface
    } else if last {
        Kind::Final
    } else {
        Kind::Class
    })
}

/// The type of each `this` around `at`, by its declaration.
pub fn implicit_receivers(cx: &mut Typed, at: u32) -> Vec<Ty> {
    let mut out = Vec::new();
    let mut cursor = cx.sem.recv_cursor(at);
    while let Some(level) = cx.sem.next_level(&mut cursor, b"this") {
        match level {
            Level::Recv(r) if r.outer => {}
            Level::Recv(r) => out.push(r.ty),
            Level::Unknown(_) => out.push(Ty::Unknown),
            Level::File => break,
            Level::Locals(_) => {}
        }
    }
    out
}

/// The names in `e`, in what the variables it names are initialized with, and in the generic calls
/// whose lambdas `at` is in (their receivers and arguments may be its `this`, `it` and other
/// parameters).
fn names_behind(cx: &mut Typed, at: u32, e: Option<u32>) -> Vec<u32> {
    let f = cx.f;
    let tree = f.tree;
    let root = root(f, at);
    let mut queue: Vec<u32> = e.into_iter().collect();
    let mut cur = at;
    while cur != root {
        let Some(p) = tree.parent_of(cur) else { break };
        if tree.k(p) == K::Call && tree.first_child(p) != Some(cur) {
            let generic = |c: &Cand| !c.sig.tparams.is_empty() || !c.env.is_empty() || c.sig.member;
            if cx.sem.call_cands_rc(p).map_or(true, |c| c.iter().any(generic)) {
                let arguments = psi::value_args(f, p).filter(|&a| a > at || f.span(a).1 <= f.span(at).0);
                queue.extend(arguments.chain(tree.first_child(p)).chain(cx.sem.call_receiver(p)));
            }
        }
        cur = p;
    }
    // A variable's name, and what gives it its value.
    let mut variables: Vec<(u32, u32)> = Vec::new();
    for n in tree.descendants(root) {
        match tree.k(n) {
            K::Property | K::DestructuringDeclaration => {
                let Some(value) = tree.last_child(n).filter(|&v| tree.k(v) != K::Name) else { continue };
                let entries = tree.children(n).filter(|&c| tree.k(c) == K::DestructuringEntry);
                variables.extend(entries.chain((tree.k(n) == K::Property).then_some(n)).map(|v| (v, value)));
            }
            K::For => {
                let Some(range) = tree.child(n, K::LoopRange) else { continue };
                variables.extend(tree.children(n).filter(|&c| tree.k(c) == K::ValueParameter).flat_map(|p| std::iter::once(p).chain(tree.descendants(p))).filter(|&v| f.name(v).is_some()).map(|v| (v, range)));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    while let Some(e) = queue.pop() {
        for n in std::iter::once(e).chain(tree.descendants(e)).filter(|&n| tree.k(n) == K::NameRef) {
            out.push(n);
            variables.retain(|&(v, value)| {
                let named = f.name(v).is_some_and(|name| name_str(name) == name_str(f.text(n)));
                if named {
                    queue.push(value);
                }
                !named
            });
        }
    }
    out
}

/// Whether a value of type `declared` may be a `checked.ty` too, where the resolver does not say so.
pub fn is_news(cx: &mut Typed, declared: &Ty, checked: &Checked) -> bool {
    let said = |cx: &mut Typed| ty::fq_of(&checked.ty).is_some_and(|fq| matches!(cx.sem.as_super(declared, fq), Ok(Some(_))));
    overlap(cx, declared, &checked.value) && overlap(cx, declared, &checked.ty) && !said(cx)
}

/// Whether `e` where `at` is (or, without one, a `this` around it) may have another type than the
/// resolver says, because a name behind it is read of a value that is one of the types `checked`:
/// `if (this is Impl)` and then `owner`.
pub fn may_be_retyped(cx: &mut Typed, at: u32, e: Option<u32>, checked: &[Checked]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if checked.is_empty() {
        return false;
    }
    for n in names_behind(cx, at, e) {
        let parent = |n: u32, last: bool, kinds: &[K]| {
            let p = tree.parent_of(n).filter(|&p| kinds.contains(&tree.k(p)))?;
            (if last { tree.last_child(p) } else { tree.first_child(p) } == Some(n)).then_some(p)
        };
        let call = parent(n, false, &[K::Call]);
        let selector = call.unwrap_or(n);
        let whole = parent(selector, true, &[K::DotQualified, K::SafeQualified]).unwrap_or(selector);
        // The values the name may be read of.
        let of = if whole != selector {
            let Some(qualifier) = tree.first_child(whole) else { continue };
            if !matches!(cx.sem.qualifier(qualifier), Qual::Value) {
                continue;
            }
            vec![cx.sem.type_of(qualifier)]
        } else if call.is_none() && matches!(cx.sem.resolve_value(n, f.text(n)), Val::Local(_) | Val::Classifier(_) | Val::Package(_)) {
            continue;
        } else {
            implicit_receivers(cx, n)
        };
        let name = name_str(f.text(n));
        let member = |cx: &mut Typed, t: &Ty| cx.sem.members(t, name).0.iter().any(|m| m.sig.recv.is_none());
        for c in checked {
            if !of.iter().any(|t| is_news(cx, t, c)) {
                continue;
            }
            // Not known without the cast: nothing goes by it.
            let ty = cx.sem.type_of(whole);
            if ty == Ty::Unknown {
                break;
            }
            // An extension may have another for the type; a member comes before any.
            let extension = match call {
                Some(call) if whole == selector => cx.sem.call_cands_rc(call).map_or(true, |c| c.iter().any(|c| c.sig.recv.is_some())),
                _ => !of.iter().any(|t| member(cx, t)),
            };
            if extension || ty::fq_of(&c.ty).is_none() {
                return true;
            }
            let (members, complete) = cx.sem.members(&c.ty, name);
            if !complete || members.iter().any(|m| ty::subst(&m.sig.ret, &m.env) != ty) {
                return true;
            }
        }
    }
    false
}

/// The two sides of a comparison or an assignment, and of a condition of a `when` with a subject.
fn sides(f: &KtFile, n: u32) -> Option<(u32, u32)> {
    let tree = f.tree;
    match tree.k(n) {
        K::Binary if matches!(f.op_kind(n), T::EqEq | T::EqEqEq | T::ExclEq | T::ExclEqEq | T::Eq) => Some((tree.first_child(n)?, tree.last_child(n)?)),
        K::WhenConditionExpr => Some((subject(f, n)?, tree.first_child(n)?)),
        _ => None,
    }
}

/// Whether the type of `e` at `at` may go by a value the code before gives a variable, or compares
/// one with, that `checked` leaves out: the one of an `if`, an operator or an object expression
/// (`c = a + b`, `c += b`, `c++`).
pub fn may_be_assigned(cx: &mut Typed, at: u32, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let is_open = |n: u32| {
        let kind = tree.k(psi::deparenthesize(f, n));
        matches!(kind, K::ObjectLiteral | K::If | K::When | K::Try | K::Annotated | K::Labeled | K::Binary | K::Prefix | K::ArrayAccess)
    };
    let mut names = Vec::new();
    for n in tree.descendants(root(f, at)).take_while(|&n| n < at) {
        let variable = match tree.k(n) {
            K::Binary if matches!(f.op_kind(n), T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq) => tree.first_child(n),
            K::Prefix if matches!(f.op_kind(n), T::PlusPlus | T::MinusMinus) => tree.last_child(n),
            K::Postfix if matches!(f.op_kind(n), T::PlusPlus | T::MinusMinus) => tree.first_child(n),
            _ => sides(f, n).and_then(|(a, b)| if is_open(b) { Some(a) } else { is_open(a).then_some(b) }),
        };
        let Some(variable) = variable else { continue };
        let variable = psi::deparenthesize(f, variable);
        let name = psi::qualified_parts(f, variable).map_or(variable, |(_, selector)| selector);
        // Of what is assigned to, only a local variable has a smart cast.
        let compared = tree.k(n) == K::WhenConditionExpr || (tree.k(n) == K::Binary && matches!(f.op_kind(n), T::EqEq | T::EqEqEq | T::ExclEq | T::ExclEqEq));
        if tree.k(name) == K::NameRef && (compared || (name == variable && matches!(cx.sem.resolve_value(name, f.text(name)), Val::Local(_)))) {
            names.push(name_str(f.text(name)));
        }
    }
    !names.is_empty() && names_behind(cx, at, Some(e)).into_iter().any(|n| names.contains(&name_str(f.text(n))))
}

/// Whether the type of `e` at `at` may go by a value the code before says is `null`: there, `x ?: y`
/// is of the type of `y` alone, and `x!!` and `requireNotNull(x)` are a `Nothing`; as is an `x` that
/// never is.
pub fn may_be_null(cx: &mut Typed, at: u32, e: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let is_null = |n: u32| tree.k(psi::deparenthesize(f, n)) == K::Null;
    let compared: Vec<(u32, u32)> = tree.descendants(root(f, at)).take_while(|&n| n < at).filter_map(|n| sides(f, n)).collect();
    let nulls: Vec<u32> = compared.iter().filter_map(|&(a, b)| if is_null(b) { Some(a) } else { is_null(a).then_some(b) }).collect();
    if nulls.is_empty() {
        return false;
    }
    for n in names_behind(cx, at, Some(e)) {
        let mut operand = n;
        while let Some(p) = tree.parent_of(operand) {
            let whole = matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(operand);
            if !whole && tree.k(p) != K::Parenthesized {
                break;
            }
            operand = p;
        }
        let Some(p) = tree.parent_of(operand) else { continue };
        let decides = match tree.k(p) {
            K::Binary => f.op_kind(p) == T::Elvis && tree.first_child(p) == Some(operand),
            K::Postfix => f.op_kind(p) == T::ExclExcl,
            K::ValueArgument => {
                let call = std::iter::successors(Some(p), |&p| tree.parent_of(p)).find(|&p| tree.k(p) == K::Call);
                call.is_some_and(|c| cx.sem.call_cands_rc(c).map_or(true, |c| c.iter().any(|c| !c.sig.tparams.is_empty())))
            }
            _ => false,
        };
        let value = psi::deparenthesize(f, operand);
        // A `var` of a class has no smart cast.
        let is_var = match psi::qualified_parts(f, value) {
            Some((receiver, selector)) => tree.k(selector) == K::NameRef && cx.sem.selector_props(receiver, selector).is_ok_and(|s| s.iter().any(|s| s.flags & flag::VAR != 0)),
            None => matches!(cx.sem.resolve_value(n, f.text(n)), Val::Member(m) if m.sig.flags & flag::VAR != 0),
        };
        if is_var {
            continue;
        }
        let t = cx.sem.type_of(value);
        for &null in &nulls {
            // What it is equal to, or assigned to, is `null` as well.
            let equal = compared.iter().any(|&(a, b)| {
                let assigned = tree.parent_of(b).is_some_and(|p| tree.k(p) == K::Binary && f.op_kind(p) == T::Eq);
                a != null && b != null && (f.text(b) == f.text(null) || (!assigned && f.text(a) == f.text(null)))
            });
            let is_same = f.text(null) == f.text(value);
            let null = cx.sem.type_of(null);
            let never = matches!(null, Ty::Class { null: Null::NotNull, .. }) && (is_same || ty::fq_of(&null) == ty::fq_of(&t));
            if (never || equal || decides) && overlap(cx, &t, &null) {
                return true;
            }
        }
    }
    false
}

/// Whether the code before `e` gives the value it names to a variable, whose smart casts are the
/// value's too: `val c: Context = activity`, `if (c is Impl)`, and then `activity`.
pub fn may_be_aliased(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    tree.descendants(root(f, e)).take_while(|&n| n < e).any(|n| {
        let value = match tree.k(n) {
            K::Property => psi::initializer(f, n),
            K::Binary if f.op_kind(n) == T::Eq => tree.last_child(n),
            _ => None,
        };
        value.is_some_and(|v| tree.end[v as usize] <= e && f.text(psi::deparenthesize(f, v)) == f.text(e))
    })
}

fn same_function(a: &Sig, b: &Sig) -> bool {
    a.owner == b.owner && a.recv == b.recv && a.params.len() == b.params.len() && a.params.iter().zip(&b.params).all(|(x, y)| x.ty == y.ty)
}

/// Whether `call` may mean a function the resolver did not take for a candidate, by a smart cast
/// of its receiver, explicit or not: a type the code before it checks for, which the receiver may
/// be, has a function of that name that the call's arguments fit.
pub fn may_rebind(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return false };
    let checked = checked(cx, call);
    if checked.is_empty() {
        return false;
    }
    let explicit = cx.sem.call_receiver(call);
    if may_be_retyped(cx, call, explicit, &checked) {
        return true;
    }
    let receiver = explicit.filter(|&r| matches!(cx.sem.qualifier(r), Qual::Value)).map(|r| cx.sem.type_of(r));
    let around = implicit_receivers(cx, call);
    let Some(known) = cx.sem.call_fitting(call) else { return true };
    let shape = cx.sem.arg_shape(call);
    let name = f.text(callee);
    let is_known = |s: &Sig| known.iter().any(|c| same_function(&c.sig, s));
    for c in checked {
        let is_receiver = receiver.as_ref().is_some_and(|r| is_news(cx, r, &c));
        let is_around = around.iter().any(|r| is_news(cx, r, &c));
        let t = c.ty;
        if !is_receiver && !is_around {
            continue;
        }
        if ty::fq_of(&t).is_none() {
            return true;
        }
        let (members, complete) = cx.sem.members(&t, name_str(name));
        if !complete {
            return true;
        }
        // `r.f()` is an `f` of `r`, or an extension a `this` around it declares.
        let fits = |cx: &mut Typed, s: &Sig| s.kind != SigKind::Fun || (cx.sem.fits(s, &shape) && !is_known(s));
        if members.iter().any(|m| if m.sig.recv.is_some() { is_around } else { is_receiver || explicit.is_none() } && fits(cx, &m.sig)) {
            return true;
        }
        if !is_receiver && explicit.is_some() {
            continue;
        }
        let Ok(extensions) = cx.sem.receiver_exts(call, name, &t) else { return true };
        // One on any type at all is a candidate without the cast.
        let special = |c: &Cand| match &c.sig.recv {
            Some(Ty::Class { fq, .. }) => &**fq != "kotlin.Any",
            Some(Ty::Param { .. }) => !c.sig.bounds.is_empty(),
            _ => true,
        };
        if extensions.iter().any(|c| special(c) && !is_known(&c.sig) && cx.sem.fits(&c.sig, &shape)) {
            return true;
        }
    }
    false
}
