//! The type arguments a call does not write: what its receiver, its arguments and its lambdas'
//! results say about the function's own type parameters, solved as the compiler's constraint
//! system solves them, in the cases where that can be done exactly.
//!
//! Each type parameter collects constraints: equal to a type (an explicit type argument, an
//! invariant position), a lower bound (an argument passed where the parameter or a covariant
//! position of it is expected, a lambda's result), an upper bound (a contravariant position, a
//! declared bound naming another parameter). It is then fixed as the compiler fixes it: to the
//! equal type, else to the common supertype of its lower bounds. Where that answer is not
//! certain, the parameter stays unbound and whatever depends on it is unknown:
//!
//! - a constraint this code cannot read (an unknown type, a star projection, a function
//!   reference, a lambda passed where no function type is expected);
//! - lower bounds with no common supertype among them (`listOf(1, "a")`);
//! - an integer literal (`listOf(1)`), whose type an expected type can make `Long`, wherever an
//!   expected type may exist; or a parameter that appears in the result other than covariantly
//!   (`arrayOf(1)`'s `Array<T>`), where an expected type adds an equality;
//! - a parameter a lambda needs for its own parameters or receiver while another lambda's result
//!   may add to it (the order the compiler analyses lambdas in decides);
//! - nothing but `null` or upper bounds (builder inference, `emptyList()` with no expected type).
//!
//! Smart casts are not modelled: a value is typed as declared. `smart_cast_names` lists the
//! names the file checks with `is` or casts with `as`, and a use of such a name after the check
//! has no type (`type_of`).

use super::infer::{ArgPos, Cand};
use super::ty::{self, cls, subst, Env, Null, Ty, TyArg, Variance};
use super::{name_str, Cls, Sem, SigKind};
use crate::kotlin::{K, T};
use crate::rules::psi;
use std::rc::Rc;
use std::sync::Arc;

/// A lower bound of a type variable.
#[derive(Clone, Debug, PartialEq)]
enum Low {
    Ty(Ty),
    /// An integer literal: `Int`, unless something asks for `Long`, `Short` or `Byte`.
    Ilt,
    /// `null`: whatever it is fixed to is nullable.
    Null,
}

#[derive(Default)]
struct Var {
    name: Arc<str>,
    eq: Option<Ty>,
    low: Vec<Low>,
    up: Vec<Ty>,
    bad: bool,
}

struct Sys {
    vars: Vec<Var>,
}

impl Sys {
    fn find(&self, n: &str) -> Option<usize> {
        self.vars.iter().position(|v| &*v.name == n)
    }

    fn mentions(&self, t: &Ty) -> bool {
        match t {
            Ty::Param { name, .. } => self.find(name).is_some(),
            Ty::Class { args, .. } => args.iter().any(|a| self.mentions(&a.ty)),
            Ty::Unknown => false,
        }
    }

    fn mentions_var(&self, t: &Ty, i: usize) -> bool {
        match t {
            Ty::Param { name, .. } => *self.vars[i].name == **name,
            Ty::Class { args, .. } => args.iter().any(|a| self.mentions_var(&a.ty, i)),
            Ty::Unknown => false,
        }
    }

    /// Every variable `t` mentions can no longer be decided.
    fn spoil(&mut self, t: &Ty) {
        match t {
            Ty::Param { name, .. } => {
                if let Some(i) = self.find(name) {
                    self.vars[i].bad = true;
                }
            }
            Ty::Class { args, .. } => {
                for a in args {
                    self.spoil(&a.ty);
                }
            }
            Ty::Unknown => {}
        }
    }

    fn spoil_all(&mut self) {
        for v in &mut self.vars {
            v.bad = true;
        }
    }
}

/// What an expression gives where a value is expected: a type, or one of the values whose type
/// depends on where they stand.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Ty(Ty),
    /// An integer literal (or its negation) of type `Int` when nothing expects another.
    Ilt,
    Null,
    /// `return`, `throw`, `break`, `continue`, a call of a function that returns `Nothing`.
    Nothing,
    /// A statement that is not an expression (a declaration, an assignment, a loop), or a block
    /// with nothing in it.
    Unit,
    Unknown,
}

/// Where a type parameter appears in a type: nowhere, only in covariant positions, or elsewhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Occ {
    No,
    Cov,
    Other,
}

fn occ_join(a: Occ, b: Occ) -> Occ {
    match (a, b) {
        (Occ::Other, _) | (_, Occ::Other) => Occ::Other,
        (Occ::Cov, _) | (_, Occ::Cov) => Occ::Cov,
        _ => Occ::No,
    }
}

/// The variance of a position given the declaration-site and use-site variance; `None` when
/// they contradict, or for a star projection.
fn combine(decl: Variance, usev: Variance) -> Option<Variance> {
    match (decl, usev) {
        (_, Variance::Star) | (Variance::Star, _) => None,
        (d, Variance::Inv) => Some(d),
        (Variance::Inv, u) => Some(u),
        (d, u) if d == u => Some(d),
        _ => None,
    }
}

fn is_nothing(t: &Ty) -> bool {
    ty::is_class(t, "kotlin.Nothing")
}

fn null_of(t: &Ty) -> Null {
    match t {
        Ty::Class { null, .. } | Ty::Param { null, .. } => *null,
        Ty::Unknown => Null::NotNull,
    }
}

fn null_max(a: Null, b: Null) -> Null {
    match (a, b) {
        (Null::Nullable, _) | (_, Null::Nullable) => Null::Nullable,
        (Null::Platform, _) | (_, Null::Platform) => Null::Platform,
        _ => Null::NotNull,
    }
}

/// Whether a type mentions a type parameter.
pub(crate) fn mentions_param(t: &Ty) -> bool {
    match t {
        Ty::Param { .. } => true,
        Ty::Unknown => false,
        Ty::Class { args, .. } => args.iter().any(|a| mentions_param(&a.ty)),
    }
}

impl<'a> Sem<'a> {
    // --- types common to several ------------------------------------------------------------

    /// The declaration-site variance of the `i`-th type parameter of the class `fq` (of `n`).
    pub(crate) fn decl_variance(&mut self, fq: &str, i: usize, n: usize) -> Variance {
        if ty::is_fn_class(fq) {
            return if i + 1 == n { Variance::Out } else { Variance::In };
        }
        match self.class(fq) {
            Some(Cls::Lib(l)) => l.type_params.get(i).map_or(Variance::Inv, |p| p.variance),
            Some(Cls::Proj(id)) => self.w.decl(id).type_param_variance.get(i).copied().unwrap_or(Variance::Inv),
            None => Variance::Inv,
        }
    }

    /// The least common supertype of two types where it is one of them, or both are of one
    /// class (then the arguments they differ on are unknown). `Unknown` otherwise.
    pub fn join(&mut self, a: &Ty, b: &Ty) -> Ty {
        if matches!(a, Ty::Unknown) || matches!(b, Ty::Unknown) {
            return Ty::Unknown;
        }
        let n = null_max(null_of(a), null_of(b));
        let a0 = ty::with_null(a.clone(), Null::NotNull);
        let b0 = ty::with_null(b.clone(), Null::NotNull);
        if a0 == b0 {
            return ty::with_null(a0, n);
        }
        let (Ty::Class { fq: afq, .. }, Ty::Class { fq: bfq, .. }) = (&a0, &b0) else { return Ty::Unknown };
        if afq == bfq {
            return ty::with_null(merge_args(&a0, &b0), n);
        }
        let bfq = bfq.clone();
        if let Ok(Some(x)) = self.as_super(&a0, &bfq) {
            return ty::with_null(merge_args(&ty::with_null(x, Null::NotNull), &b0), n);
        }
        let afq = afq.clone();
        if let Ok(Some(x)) = self.as_super(&b0, &afq) {
            return ty::with_null(merge_args(&a0, &ty::with_null(x, Null::NotNull)), n);
        }
        Ty::Unknown
    }

    /// Whether `a` is certainly a subtype of `b`.
    fn is_subtype(&mut self, a: &Ty, b: &Ty) -> bool {
        if null_of(a) == Null::Nullable && null_of(b) == Null::NotNull {
            return false;
        }
        let a0 = ty::with_null(a.clone(), Null::NotNull);
        let b0 = ty::with_null(b.clone(), Null::NotNull);
        if matches!(a0, Ty::Unknown) || matches!(b0, Ty::Unknown) {
            return false;
        }
        if a0 == b0 {
            return true;
        }
        let Ty::Class { fq: bfq, args: bargs, .. } = &b0 else { return false };
        if ty::is_class(&b0, "kotlin.Any") {
            return true;
        }
        match self.as_super(&a0, bfq) {
            Ok(Some(Ty::Class { args, .. })) => args.len() == bargs.len() && args.iter().zip(bargs).all(|(x, y)| y.variance == Variance::Star || x.ty == y.ty),
            _ => false,
        }
    }

    /// What an expression gives as a value.
    pub fn value_of(&mut self, e: u32) -> Value {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        match f.tree.k(e) {
            K::IntConst => {
                if super::stub::hint_of(f, e) == super::stub::Hint::Int {
                    Value::Ilt
                } else {
                    self.ty_value(e)
                }
            }
            K::Prefix if matches!(f.op_kind(e), T::Minus | T::Plus) => match f.tree.last_child(e) {
                Some(c) if f.tree.k(c) == K::IntConst && super::stub::hint_of(f, c) == super::stub::Hint::Int => Value::Ilt,
                _ => self.ty_value(e),
            },
            K::Null => Value::Null,
            K::Return | K::Throw | K::Break | K::Continue => Value::Nothing,
            K::Property | K::Fun | K::Class | K::ObjectDeclaration | K::TypeAlias | K::DestructuringDeclaration | K::For | K::While | K::DoWhile => Value::Unit,
            K::Binary if is_assignment(f.op_kind(e)) => Value::Unit,
            K::If if f.tree.child(e, K::Else).is_none() => Value::Unit,
            K::Block => self.block_value(e),
            _ => self.ty_value(e),
        }
    }

    fn ty_value(&mut self, e: u32) -> Value {
        match self.type_of(e) {
            Ty::Unknown => Value::Unknown,
            t if is_nothing(&t) => match null_of(&t) {
                Null::NotNull => Value::Nothing,
                _ => Value::Null,
            },
            t => Value::Ty(t),
        }
    }

    /// What a block gives: its last statement.
    pub fn block_value(&mut self, b: u32) -> Value {
        match self.f.tree.last_child(b) {
            None => Value::Unit,
            Some(s) => {
                // A `when` without `else` as a statement need not be exhaustive.
                if self.f.tree.k(s) == K::When && !when_has_else(self.f, s) {
                    return Value::Unknown;
                }
                self.value_of(s)
            }
        }
    }

    /// The common type of the values an `if`, `when` or `try` (the node `e`) can give.
    pub(crate) fn branches_type(&mut self, e: u32, values: Vec<Value>) -> Ty {
        let mut tys: Vec<Ty> = Vec::new();
        let (mut ilt, mut null) = (false, false);
        for v in values {
            match v {
                Value::Ty(t) => tys.push(t),
                Value::Unit => tys.push(cls("kotlin.Unit")),
                Value::Ilt => ilt = true,
                Value::Null => null = true,
                Value::Nothing => {}
                Value::Unknown => return Ty::Unknown,
            }
        }
        if ilt {
            // `1` is an `Int` beside an `Int`; alone, unless an expected type makes it another.
            if tys.iter().any(|t| !ty::is_class(t, "kotlin.Int")) || (tys.is_empty() && self.may_expect(e)) {
                return Ty::Unknown;
            }
            tys.push(cls("kotlin.Int"));
        }
        let Some(first) = tys.first().cloned() else { return Ty::Unknown };
        let mut j = first;
        for t in &tys[1..] {
            j = self.join(&j, t);
            if matches!(j, Ty::Unknown) {
                return Ty::Unknown;
            }
        }
        if null {
            j = ty::with_null(j, Null::Nullable);
        }
        j
    }

    pub(crate) fn if_type(&mut self, e: u32) -> Ty {
        let f = self.f;
        let (Some(then), Some(els)) = (f.tree.child(e, K::Then), f.tree.child(e, K::Else)) else { return cls("kotlin.Unit") };
        let mut vals = Vec::new();
        for b in [then, els] {
            match f.tree.last_child(b) {
                Some(x) => vals.push(self.value_of(x)),
                None => vals.push(Value::Unit),
            }
        }
        self.branches_type(e, vals)
    }

    pub(crate) fn when_type(&mut self, e: u32) -> Ty {
        let f = self.f;
        let mut vals = Vec::new();
        for entry in f.tree.children(e).filter(|&c| f.tree.k(c) == K::WhenEntry) {
            match when_body(f, entry) {
                Some(b) => vals.push(self.value_of(b)),
                None => return Ty::Unknown,
            }
        }
        self.branches_type(e, vals)
    }

    pub(crate) fn try_type(&mut self, e: u32) -> Ty {
        let f = self.f;
        let mut vals = Vec::new();
        for c in f.tree.children(e) {
            match f.tree.k(c) {
                K::Block => vals.push(self.block_value(c)),
                K::Catch => match f.tree.child(c, K::Block) {
                    Some(b) => vals.push(self.block_value(b)),
                    None => return Ty::Unknown,
                },
                _ => {}
            }
        }
        self.branches_type(e, vals)
    }

    /// `a ?: b`.
    pub(crate) fn elvis_type(&mut self, l: u32, r: u32) -> Ty {
        let lt = ty::with_null(self.type_of(l), Null::NotNull);
        if matches!(lt, Ty::Unknown) {
            return Ty::Unknown;
        }
        match self.value_of(r) {
            Value::Nothing => lt,
            Value::Null => ty::with_null(lt, Null::Nullable),
            // `1` beside an `Int` or a `Long` is one of those.
            Value::Ilt if ty::is_class(&lt, "kotlin.Int") || ty::is_class(&lt, "kotlin.Long") => lt,
            Value::Ty(rt) => self.join(&lt, &rt),
            _ => Ty::Unknown,
        }
    }

    /// Whether the expression `e` may stand where a type is expected of it: anywhere but a
    /// statement, a receiver, or the initializer or expression body of a declaration without a
    /// declared type.
    pub fn may_expect(&self, mut e: u32) -> bool {
        let f = self.f;
        loop {
            let Some(p) = f.tree.parent_of(e) else { return true };
            match f.tree.k(p) {
                K::Parenthesized | K::Labeled | K::Annotated => e = p,
                K::DotQualified | K::SafeQualified => {
                    if f.tree.first_child(p) == Some(e) {
                        return false;
                    }
                    e = p;
                }
                K::Property => {
                    return !(psi::initializer(f, p) == Some(e) && super::stub::receiver_and_type(f, p).1.is_none());
                }
                // (What an anonymous function returns may be expected of it, as of a lambda.)
                K::Fun => {
                    return !(f.name(p).is_some() && psi::body_block(f, p).is_none() && psi::body_expression(f, p) == Some(e) && super::stub::receiver_and_type(f, p).1.is_none());
                }
                K::Block => {
                    if f.tree.last_child(p) != Some(e) {
                        return false;
                    }
                    let Some(owner) = f.tree.parent_of(p) else { return true };
                    match f.tree.k(owner) {
                        K::Fun | K::ClassInitializer | K::PropertyAccessor | K::SecondaryConstructor | K::Finally | K::Body | K::For | K::While | K::DoWhile => return false,
                        K::Then | K::Else => e = f.tree.parent_of(owner).unwrap_or(owner),
                        K::WhenEntry => e = f.tree.parent_of(owner).unwrap_or(owner),
                        K::Try => e = owner,
                        K::Catch => e = f.tree.parent_of(owner).unwrap_or(owner),
                        _ => return true,
                    }
                }
                K::Then | K::Else => e = f.tree.parent_of(p).unwrap_or(p),
                K::WhenEntry => {
                    if when_body(f, p) != Some(e) {
                        return true;
                    }
                    e = f.tree.parent_of(p).unwrap_or(p);
                }
                K::Body | K::For | K::While | K::DoWhile => return false,
                _ => return true,
            }
        }
    }

    /// The type expected of the expression `e` where it stands: `Ok(None)` when there is none
    /// (`may_expect` is false), `Ok(Some(t))` when it is written out (a declared type, a
    /// parameter's type all the candidates agree on), `Err` when there may be one that is not
    /// worked out.
    pub fn expected_type(&mut self, e: u32) -> Result<Option<Ty>, ()> {
        if !self.may_expect(e) {
            return Ok(None);
        }
        let f = self.f;
        let mut e = e;
        loop {
            let Some(p) = f.tree.parent_of(e) else { return Err(()) };
            match f.tree.k(p) {
                K::Parenthesized | K::Labeled | K::Annotated => e = p,
                K::DotQualified | K::SafeQualified if f.tree.first_child(p) != Some(e) => e = p,
                K::Property if psi::initializer(f, p) == Some(e) => {
                    let Some(tr) = super::stub::receiver_and_type(f, p).1 else { return Err(()) };
                    return self.known_expected(tr);
                }
                K::Fun if psi::body_block(f, p).is_none() && psi::body_expression(f, p) == Some(e) => {
                    let Some(tr) = super::stub::receiver_and_type(f, p).1 else { return Err(()) };
                    return self.known_expected(tr);
                }
                K::ValueParameter => {
                    let Some(tr) = f.tree.child(p, K::TypeReference) else { return Err(()) };
                    if f.has_modifier(p, crate::kotlin::Soft::Vararg) {
                        return Err(());
                    }
                    return self.known_expected(tr);
                }
                K::Return if f.tree.child(p, K::LabelQualifier).is_none() => {
                    let Some(fun) = f.tree.ancestor(p, &[K::Fun, K::PropertyAccessor]) else { return Err(()) };
                    if f.tree.k(fun) != K::Fun {
                        return Err(());
                    }
                    let Some(tr) = super::stub::receiver_and_type(f, fun).1 else { return Err(()) };
                    return self.known_expected(tr);
                }
                K::Block if f.tree.last_child(p) == Some(e) => {
                    let Some(lit) = f.tree.parent_of(p).filter(|&g| f.tree.k(g) == K::FunctionLiteral) else {
                        return Err(());
                    };
                    let Some(lam) = f.tree.parent_of(lit).filter(|&g| f.tree.k(g) == K::Lambda) else {
                        return Err(());
                    };
                    let Some(outer_call) = self.lambda_passthrough_call(lam) else {
                        return Err(());
                    };
                    let outer_expr = match f.tree.parent_of(outer_call) {
                        Some(q) if matches!(f.tree.k(q), K::DotQualified | K::SafeQualified) && f.tree.first_child(q) != Some(outer_call) => q,
                        _ => outer_call,
                    };
                    if !self.may_expect(outer_expr) {
                        return Ok(None);
                    }
                    e = outer_expr;
                }
                K::ValueArgument => return self.argument_expected(p),
                _ => return Err(()),
            }
        }
    }

    /// If `lam` is passed to an outer `K::Call` whose parameter is `(...) -> T` where `T` is
    /// the outer call's own return type parameter (unconstrained by other parameters, receiver,
    /// or explicit type arguments), return that outer `K::Call` so expected-type queries pass
    /// through it (`retain { mutableListOf(v) }`, `remember { ... }`, `run { ... }`).
    fn lambda_passthrough_call(&mut self, lam: u32) -> Option<u32> {
        let f = self.f;
        let mut cur = lam;
        let mut p = f.tree.parent_of(cur)?;
        while matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated) {
            cur = p;
            p = f.tree.parent_of(cur)?;
        }
        let (call, pos) = match f.tree.k(p) {
            K::LambdaArgument => {
                let call = f.tree.parent_of(p).filter(|&c| f.tree.k(c) == K::Call)?;
                (call, ArgPos::Trailing)
            }
            K::ValueArgument => {
                if f.own_token(p, T::Mul).is_some() {
                    return None;
                }
                let list = f.tree.parent_of(p)?;
                let call = f.tree.parent_of(list).filter(|&c| f.tree.k(c) == K::Call)?;
                let pos = match f.tree.child(p, K::ValueArgumentName) {
                    Some(n) => ArgPos::Named(name_str(f.text(n)).into()),
                    None => {
                        let mut i = 0;
                        for a in f.tree.children(list) {
                            if a == p {
                                break;
                            }
                            if f.tree.k(a) != K::ValueArgument {
                                continue;
                            }
                            if f.tree.child(a, K::ValueArgumentName).is_some() || f.own_token(a, T::Mul).is_some() {
                                return None;
                            }
                            i += 1;
                        }
                        ArgPos::Index(i)
                    }
                };
                (call, pos)
            }
            _ => return None,
        };
        if f.tree.child(call, K::TypeArgumentList).is_some() {
            return None;
        }
        let cands = self.call_cands(call).ok()?;
        if cands.is_empty() {
            return None;
        }
        for c in &cands {
            let param = Self::param_at(&c.sig, &pos)?;
            let (_, _, lam_ret) = ty::fn_parts(&param.ty)?;
            let Ty::Param { name, null } = lam_ret else { return None };
            if *null != Null::NotNull || !c.sig.tparams.iter().any(|tp| **tp == **name) {
                return None;
            }
            let Ty::Param { name: rname, null: rnull } = &c.sig.ret else { return None };
            if rname != name || *rnull != Null::NotNull {
                return None;
            }
            if c.sig.bounds.iter().any(|(b, _)| **b == **name) {
                return None;
            }
            let mentions_elsewhere = c.sig.recv.iter().any(|t| super::infer::names_param(t, name))
                || c.sig.params.iter().filter(|q| !std::ptr::eq(*q, param)).any(|q| super::infer::names_param(&q.ty, name));
            if mentions_elsewhere {
                return None;
            }
        }
        Some(call)
    }

    fn known_expected(&mut self, tr: u32) -> Result<Option<Ty>, ()> {
        match self.type_of_ref(tr) {
            Ty::Class { .. } if self.f.tree.descendants(tr).any(|n| self.f.tree.k(n) == K::FunctionType) => Err(()),
            t @ Ty::Class { .. } if !mentions_param(&t) && !ty::is_class(&t, "kotlin.Unit") => Ok(Some(t)),
            _ => Err(()),
        }
    }

    /// The type a call's parameter expects of the argument `arg`, when every candidate of the
    /// call agrees on it and it does not depend on the call's own type parameters.
    fn argument_expected(&mut self, arg: u32) -> Result<Option<Ty>, ()> {
        let f = self.f;
        let list = f.tree.parent_of(arg).ok_or(())?;
        let call = f.tree.parent_of(list).ok_or(())?;
        if f.tree.k(call) != K::Call || f.own_token(arg, T::Mul).is_some() {
            return Err(());
        }
        let pos = match f.tree.child(arg, K::ValueArgumentName) {
            Some(n) => ArgPos::Named(name_str(f.text(n)).into()),
            None => {
                let mut i = 0;
                for a in f.tree.children(list) {
                    if a == arg {
                        break;
                    }
                    if f.tree.k(a) != K::ValueArgument {
                        continue;
                    }
                    if f.tree.child(a, K::ValueArgumentName).is_some() || f.own_token(a, T::Mul).is_some() {
                        return Err(());
                    }
                    i += 1;
                }
                ArgPos::Index(i)
            }
        };
        let cands = self.call_cands(call).map_err(|_| ())?;
        let mut out: Option<Ty> = None;
        for c in &cands {
            let p = Self::param_at(&c.sig, &pos).ok_or(())?;
            let t = subst(&p.ty, &c.env);
            if mentions_param(&t) || !matches!(t, Ty::Class { .. }) || ty::fn_parts(&t).is_some() {
                return Err(());
            }
            match &out {
                None => out = Some(t),
                Some(o) if *o == t => {}
                _ => return Err(()),
            }
        }
        out.map(Some).ok_or(())
    }

    // --- constraints ------------------------------------------------------------------------

    /// `p <: a`, where `p` may mention the variables and `a` does not: the result of a call
    /// where `a` is expected.
    fn c_rev(&mut self, s: &mut Sys, p: &Ty, a: &Ty) {
        if !s.mentions(p) {
            return;
        }
        match p {
            Ty::Param { .. } => self.c_super(s, a, p),
            Ty::Class { fq: pfq, args: pargs, null: pnull, .. } => {
                let Ty::Class { fq: afq, args: aargs, null: anull, .. } = a else {
                    s.spoil(p);
                    return;
                };
                if *pnull == Null::Nullable && *anull == Null::NotNull {
                    s.spoil(p);
                    return;
                }
                if &**afq == "kotlin.Any" {
                    return;
                }
                let p0 = ty::with_null(p.clone(), Null::NotNull);
                if pargs.iter().any(|x| x.variance != Variance::Inv) {
                    s.spoil(p);
                    return;
                }
                let sup = if pfq == afq { Ok(Some(p0)) } else { self.as_super(&p0, afq) };
                let Ok(Some(Ty::Class { args: xargs, .. })) = sup else {
                    s.spoil(p);
                    return;
                };
                if xargs.len() != aargs.len() {
                    s.spoil(p);
                    return;
                }
                let n = aargs.len();
                for (i, (x, y)) in xargs.iter().zip(aargs.iter()).enumerate() {
                    if !s.mentions(&x.ty) {
                        continue;
                    }
                    if x.variance != Variance::Inv {
                        s.spoil(&x.ty);
                        continue;
                    }
                    if y.variance == Variance::Star {
                        continue;
                    }
                    let dv = self.decl_variance(afq, i, n);
                    match combine(dv, y.variance) {
                        Some(Variance::Out) => self.c_rev(s, &x.ty, &y.ty),
                        Some(Variance::In) => self.c_sub(s, &y.ty, &x.ty),
                        Some(Variance::Inv) => self.c_eq(s, &x.ty, &y.ty),
                        _ => s.spoil(&x.ty),
                    }
                }
            }
            Ty::Unknown => {}
        }
    }

    /// `a <: p`, where `p` may mention the variables.
    fn c_sub(&mut self, s: &mut Sys, a: &Ty, p: &Ty) {
        if !s.mentions(p) {
            return;
        }
        match p {
            Ty::Param { name, null } => {
                let Some(i) = s.find(name) else { return };
                match a {
                    Ty::Unknown => s.vars[i].bad = true,
                    _ if is_nothing(a) => {
                        if null_of(a) != Null::NotNull && *null != Null::Nullable {
                            s.vars[i].low.push(Low::Null);
                        }
                    }
                    _ => {
                        let a2 = if *null == Null::Nullable { ty::with_null(a.clone(), Null::NotNull) } else { a.clone() };
                        s.vars[i].low.push(Low::Ty(a2));
                    }
                }
            }
            Ty::Class { fq, args, null: pnull, .. } => {
                let Ty::Class { null: anull, .. } = a else {
                    s.spoil(p);
                    return;
                };
                if *anull == Null::Nullable && *pnull != Null::Nullable {
                    s.spoil(p);
                    return;
                }
                let a0 = ty::with_null(a.clone(), Null::NotNull);
                let sup = if ty::fq_of(&a0) == Some(&**fq) { Ok(Some(a0)) } else { self.as_super(&a0, fq) };
                let Ok(Some(Ty::Class { args: aargs, .. })) = sup else {
                    s.spoil(p);
                    return;
                };
                if aargs.len() != args.len() {
                    s.spoil(p);
                    return;
                }
                let n = args.len();
                for (i, (pa, aa)) in args.iter().zip(aargs.iter()).enumerate() {
                    if !s.mentions(&pa.ty) {
                        continue;
                    }
                    let dv = self.decl_variance(fq, i, n);
                    match (combine(dv, pa.variance), aa.variance) {
                        (_, Variance::Star) | (None, _) => s.spoil(&pa.ty),
                        (Some(Variance::Out), Variance::Inv | Variance::Out) => self.c_sub(s, &aa.ty, &pa.ty),
                        (Some(Variance::In), Variance::Inv | Variance::In) => self.c_super(s, &aa.ty, &pa.ty),
                        (Some(Variance::Inv), Variance::Inv) => self.c_eq(s, &pa.ty, &aa.ty),
                        _ => s.spoil(&pa.ty),
                    }
                }
            }
            Ty::Unknown => {}
        }
    }

    /// `p <: a`, where `p` may mention the variables.
    fn c_super(&mut self, s: &mut Sys, a: &Ty, p: &Ty) {
        if !s.mentions(p) {
            return;
        }
        match p {
            Ty::Param { name, null } => {
                let Some(i) = s.find(name) else { return };
                if matches!(a, Ty::Unknown) || (*null == Null::Nullable && null_of(a) == Null::NotNull) {
                    s.vars[i].bad = true;
                    return;
                }
                s.vars[i].up.push(a.clone());
            }
            _ => s.spoil(p),
        }
    }

    /// `p == a`, where `p` may mention the variables.
    fn c_eq(&mut self, s: &mut Sys, p: &Ty, a: &Ty) {
        if !s.mentions(p) {
            return;
        }
        match p {
            Ty::Param { name, null } => {
                let Some(i) = s.find(name) else { return };
                let a2 = match (null, null_of(a)) {
                    (_, _) if matches!(a, Ty::Unknown) => None,
                    (Null::Nullable, Null::Nullable) => Some(ty::with_null(a.clone(), Null::NotNull)),
                    (Null::Nullable, _) => None,
                    _ => Some(a.clone()),
                };
                let v = &mut s.vars[i];
                match (a2, &v.eq) {
                    (None, _) => v.bad = true,
                    (Some(t), None) => v.eq = Some(t),
                    (Some(t), Some(e)) if *e == t => {}
                    _ => v.bad = true,
                }
            }
            Ty::Class { fq, args, null, .. } => match a {
                Ty::Class { fq: afq, args: aargs, null: anull, .. } if afq == fq && aargs.len() == args.len() && anull == null => {
                    for (pa, aa) in args.iter().zip(aargs.iter()) {
                        if pa.variance != aa.variance || aa.variance == Variance::Star {
                            s.spoil(&pa.ty);
                        } else {
                            self.c_eq(s, &pa.ty, &aa.ty);
                        }
                    }
                }
                _ => s.spoil(p),
            },
            Ty::Unknown => {}
        }
    }

    /// The constraint an argument expression puts on a parameter of type `pt`. A lambda is kept
    /// for later.
    fn arg_constraint(&mut self, s: &mut Sys, e: u32, pt: &Ty, spread: bool, vararg: bool, lams: &mut Vec<(u32, Ty)>) {
        let f = self.f;
        let d = psi::deparenthesize(f, e);
        if f.tree.k(d) == K::Lambda {
            lams.push((d, pt.clone()));
            return;
        }
        if spread {
            if !vararg {
                s.spoil(pt);
                return;
            }
            let at = self.type_of(d);
            match self.as_super(&ty::with_null(at, Null::NotNull), "kotlin.Array") {
                Ok(Some(Ty::Class { args, .. })) if args.len() == 1 && args[0].variance != Variance::Star && args[0].variance != Variance::In => {
                    let el = args[0].ty.clone();
                    self.c_sub(s, &el, pt);
                }
                _ => s.spoil(pt),
            }
            return;
        }
        match self.value_of(d) {
            Value::Ilt | Value::Null => {
                let v = self.value_of(d);
                match pt {
                    Ty::Param { name, .. } if s.find(name).is_some() => {
                        let i = s.find(name).unwrap();
                        s.vars[i].low.push(if v == Value::Ilt { Low::Ilt } else { Low::Null });
                    }
                    _ => s.spoil(pt),
                }
            }
            Value::Nothing => {}
            Value::Unit => self.c_sub(s, &cls("kotlin.Unit"), pt),
            Value::Unknown => s.spoil(pt),
            Value::Ty(t) => self.c_sub(s, &t, pt),
        }
    }

    // --- solving ----------------------------------------------------------------------------

    /// Where the variable `i` appears in `t`, read in a position of variance `pol`.
    fn occ(&mut self, s: &Sys, i: usize, t: &Ty, pol: Variance) -> Occ {
        match t {
            Ty::Param { name, .. } => {
                if *s.vars[i].name == **name {
                    if pol == Variance::Out {
                        Occ::Cov
                    } else {
                        Occ::Other
                    }
                } else {
                    Occ::No
                }
            }
            Ty::Class { fq, args, .. } => {
                let mut o = Occ::No;
                let n = args.len();
                for (j, a) in args.iter().enumerate() {
                    if !s.mentions_var(&a.ty, i) {
                        continue;
                    }
                    let dv = self.decl_variance(fq, j, n);
                    let here = match combine(dv, a.variance) {
                        Some(Variance::Out) => pol,
                        Some(Variance::In) => match pol {
                            Variance::Out => Variance::In,
                            Variance::In => Variance::Out,
                            v => v,
                        },
                        _ => Variance::Inv,
                    };
                    o = occ_join(o, self.occ(s, i, &a.ty, here));
                }
                o
            }
            Ty::Unknown => Occ::No,
        }
    }

    /// The type a variable is fixed to, if that is certain.
    fn fix(&mut self, v: &Var, in_ret: Occ, expect: bool) -> Option<Ty> {
        if v.bad {
            return None;
        }
        if let Some(e) = &v.eq {
            return Some(e.clone());
        }
        let mut tys: Vec<Ty> = Vec::new();
        let (mut ilt, mut nullable) = (false, false);
        for l in &v.low {
            match l {
                Low::Ty(t) => tys.push(t.clone()),
                Low::Ilt => ilt = true,
                Low::Null => nullable = true,
            }
        }
        if ilt {
            if (expect && in_ret != Occ::No) || tys.iter().any(|t| !ty::is_class(t, "kotlin.Int")) {
                return None;
            }
            // An upper bound of another integer type makes the literal that type; a supertype
            // of `Int` leaves it `Int`.
            let mut target = "kotlin.Int";
            for u in &v.up {
                let Some(fq) = ty::fq_of(u) else { return None };
                match fq {
                    "kotlin.Long" | "kotlin.Short" | "kotlin.Byte" if tys.is_empty() && (target == "kotlin.Int" || target == fq) => target = if fq == "kotlin.Long" { "kotlin.Long" } else if fq == "kotlin.Short" { "kotlin.Short" } else { "kotlin.Byte" },
                    "kotlin.Int" | "kotlin.Any" | "kotlin.Number" if target == "kotlin.Int" => {}
                    _ => return None,
                }
            }
            let n = if nullable || tys.iter().any(|t| null_of(t) == Null::Nullable) { Null::Nullable } else { Null::NotNull };
            return Some(ty::with_null(cls(target), n));
        }
        if tys.is_empty() && !nullable {
            // Only upper bounds (an expected type): the variable is their type, if they agree.
            let first = v.up.first()?.clone();
            if expect || v.up.iter().any(|u| *u != first) {
                return None;
            }
            return Some(first);
        }
        let first = tys.first()?.clone();
        let mut j = first;
        for t in &tys[1..] {
            j = self.join(&j, t);
            if matches!(j, Ty::Unknown) {
                return None;
            }
        }
        if nullable {
            j = ty::with_null(j, Null::Nullable);
        }
        if expect && in_ret == Occ::Other {
            return None;
        }
        for u in &v.up {
            if !self.is_subtype(&j, u) {
                return None;
            }
        }
        Some(j)
    }

    /// `fix` for a variable of the declared bounds `bounds`, which matter where nothing but an
    /// expected type says what it is: `val c: Context = getApplication()`, of a `T : Application`,
    /// is an `Application`. With each bound, whether it names one of the variables.
    fn fix_in_bounds(&mut self, v: &Var, bounds: &[(Ty, bool)], in_ret: Occ, expect: bool) -> Option<Ty> {
        let mut t = self.fix(v, in_ret, expect)?;
        if v.eq.is_some() || !v.low.is_empty() {
            return Some(t);
        }
        for (b, open) in bounds.iter().filter(|(b, _)| !ty::is_class(b, "kotlin.Any")) {
            // Another parameter, or a class that is not known.
            let (Some(bound), Some(fq)) = (ty::fq_of(b), ty::fq_of(&t).map(str::to_string)) else { return None };
            let within = self.as_super(&t, bound);
            if matches!(within, Ok(Some(_))) {
                continue;
            }
            match self.as_super(b, &fq) {
                Ok(Some(_)) if !open => t = ty::with_null(b.clone(), null_of(&t)),
                Err(()) if within == Ok(None) => {}
                _ => return None,
            }
        }
        Some(t)
    }

    /// The candidate's environment: the class's type arguments it was found with, and its own
    /// type parameters as the call binds them. With `lambdas`, the results of lambda arguments
    /// count too; without, the parameters are bound as they are when the lambdas' parameters
    /// are worked out. Parameters that cannot be told are left out.
    pub(crate) fn infer_env(&mut self, call: u32, c: &Cand, lambdas: bool) -> Env {
        // Keyed by the signature's address, which the entry keeps alive so that it is not
        // reused for another.
        let key = (call, Arc::as_ptr(&c.sig) as usize, lambdas);
        if let Some((_, e)) = self.envs.get(&key) {
            return (**e).clone();
        }
        let vague = self.vague;
        let e = self.infer_env_inner(call, c, lambdas);
        if self.keep() && self.vague == vague {
            self.envs.insert(key, (c.sig.clone(), Rc::new(e.clone())));
        }
        e
    }

    fn infer_env_inner(&mut self, call: u32, c: &Cand, lambdas: bool) -> Env {
        let f = self.f;
        let sig = c.sig.clone();
        let own: Vec<Arc<str>> = sig.tparams.iter().map(|t| Arc::from(&**t)).collect();
        let class_env: Env = c.env.iter().filter(|(n, _)| !own.iter().any(|o| o == n)).cloned().collect();
        if own.is_empty() {
            return class_env;
        }
        let mut s = Sys { vars: own.iter().map(|n| Var { name: n.clone(), ..Default::default() }).collect() };
        // Type arguments written at the call.
        if let Some(list) = f.tree.child(call, K::TypeArgumentList) {
            let projs: Vec<u32> = f.tree.children(list).filter(|&p| f.tree.k(p) == K::TypeProjection).collect();
            if projs.len() == own.len() {
                for (i, p) in projs.iter().enumerate() {
                    let t = match f.tree.child(*p, K::TypeReference) {
                        Some(tr) if f.tree.child(*p, K::ModifierList).is_none() => self.type_of_ref(tr),
                        _ => Ty::Unknown,
                    };
                    if matches!(t, Ty::Unknown) {
                        s.vars[i].bad = true;
                    } else {
                        s.vars[i].eq = Some(t);
                    }
                }
            } else {
                s.spoil_all();
            }
        }
        // The receiver.
        if let Some(r) = &sig.recv {
            let r = subst(r, &class_env);
            match &c.recv {
                Some(rt) => {
                    let rt = rt.clone();
                    self.c_sub(&mut s, &rt, &r);
                }
                None => s.spoil(&r),
            }
        }
        // The value arguments.
        let mut lams: Vec<(u32, Ty)> = Vec::new();
        let mut i = 0usize;
        let mut named = false;
        let args: Vec<u32> = psi::value_args(f, call).collect();
        for &a in &args {
            let pos = match f.tree.child(a, K::ValueArgumentName) {
                Some(n) => {
                    named = true;
                    ArgPos::Named(name_str(f.text(n)).into())
                }
                None => {
                    if named {
                        // A positional argument after a named one: its place is not its index.
                        s.spoil_all();
                        break;
                    }
                    i += 1;
                    ArgPos::Index(i - 1)
                }
            };
            let Some(p) = Self::param_at(&sig, &pos) else { continue };
            let pt = subst(&p.ty, &class_env);
            if !s.mentions(&pt) {
                continue;
            }
            let vararg = p.vararg;
            match psi::arg_expression(f, a) {
                Some(e) => self.arg_constraint(&mut s, e, &pt, f.own_token(a, T::Mul).is_some(), vararg, &mut lams),
                None => s.spoil(&pt),
            }
        }
        if let Some(la) = f.tree.child(call, K::LambdaArgument) {
            if let Some(p) = sig.params.last() {
                let pt = subst(&p.ty, &class_env);
                if s.mentions(&pt) {
                    match f.tree.first_child(la) {
                        Some(e) => self.arg_constraint(&mut s, e, &pt, false, false, &mut lams),
                        None => s.spoil(&pt),
                    }
                }
            }
        }
        // Declared bounds: one parameter bounded by another passes its lower bounds on.
        let mut links: Vec<(usize, usize)> = Vec::new();
        for (v, b) in sig.bounds.iter() {
            let Some(vi) = s.find(v) else { continue };
            if !s.mentions(b) {
                continue;
            }
            match b {
                Ty::Param { name, .. } if s.find(name).is_some() && s.find(name) != Some(vi) => links.push((vi, s.find(name).unwrap())),
                // `T : Comparable<T>` says nothing about another parameter.
                _ if (0..s.vars.len()).all(|j| j == vi || !s.mentions_var(b, j)) => {}
                _ => {
                    s.vars[vi].bad = true;
                    s.spoil(b);
                }
            }
        }
        // The lambdas: which variables their parameters need, which their results add to.
        let n = s.vars.len();
        let mut needed = vec![false; n];
        let mut shapes: Vec<(u32, Vec<Ty>, Ty)> = Vec::new();
        for (l, pt) in &lams {
            match ty::fn_parts(pt) {
                Some((recv, params, ret)) => {
                    let inputs: Vec<Ty> = recv.into_iter().chain(params).cloned().collect();
                    for (j, nd) in needed.iter_mut().enumerate() {
                        if inputs.iter().any(|t| s.mentions_var(t, j)) {
                            *nd = true;
                        }
                    }
                    shapes.push((*l, inputs, ret.clone()));
                }
                None => s.spoil(pt),
            }
        }
        for (_, inputs, ret) in &shapes {
            for j in 0..n {
                // Another lambda, analysed first, may add to what this one's parameters need.
                if needed[j] && s.mentions_var(ret, j) && !inputs.iter().any(|t| s.mentions_var(t, j)) {
                    s.vars[j].bad = true;
                }
            }
        }
        for &(v, w) in &links {
            if needed[v] || needed[w] {
                // Not worked out: which is fixed first.
                s.vars[v].bad = true;
                s.vars[w].bad = true;
            }
        }
        let expect_node = match f.tree.parent_of(call) {
            Some(p) if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.first_child(p) != Some(call) => p,
            _ => call,
        };
        let ret = subst(&sig.ret, &class_env);
        // An expected type that is written out is one more constraint; one that may exist but is
        // not known leaves undecided what it could change.
        let expect = match self.expected_type(expect_node) {
            Ok(None) => false,
            Ok(Some(t)) => {
                self.c_rev(&mut s, &ret, &t);
                false
            }
            Err(()) => true,
        };
        // The variables the lambdas' parameters need are fixed before the lambdas are analysed.
        let mut fixed: Vec<Option<Ty>> = vec![None; n];
        let bounds: Vec<Vec<(Ty, bool)>> = own.iter().map(|v| sig.bounds.iter().filter(|(n, _)| **n == **v).map(|(_, b)| (subst(b, &class_env), s.mentions(b))).collect()).collect();
        for j in 0..n {
            if needed[j] || !lambdas {
                let o = self.occ(&s, j, &ret, Variance::Out);
                let v = std::mem::take(&mut s.vars[j]);
                fixed[j] = self.fix_in_bounds(&v, &bounds[j], o, expect);
                s.vars[j] = v;
            }
        }
        let mut nothing: Vec<usize> = Vec::new();
        if lambdas && !shapes.is_empty() {
            let early: Env = (0..n).filter(|&j| needed[j]).filter_map(|j| fixed[j].clone().map(|t| (s.vars[j].name.clone(), t))).collect();
            for (l, _, ret) in &shapes {
                let r = subst(ret, &early);
                if !(0..n).any(|j| !needed[j] && s.mentions_var(&r, j)) {
                    continue;
                }
                match self.lambda_result(*l) {
                    Value::Ty(t) => self.c_sub(&mut s, &t, &r),
                    Value::Unit => self.c_sub(&mut s, &cls("kotlin.Unit"), &r),
                    Value::Ilt | Value::Null => {
                        let v = self.lambda_result(*l);
                        match &r {
                            Ty::Param { name, .. } if s.find(name).is_some() => {
                                let k = s.find(name).unwrap();
                                s.vars[k].low.push(if v == Value::Ilt { Low::Ilt } else { Low::Null });
                            }
                            _ => s.spoil(&r),
                        }
                    }
                    Value::Nothing => nothing.extend(if let Ty::Param { name, .. } = &r { s.find(name) } else { None }),
                    Value::Unknown => s.spoil(&r),
                }
            }
        }
        // Lower bounds pass along `T : R`.
        for &(v, w) in &links {
            let (low, eq, bad) = (s.vars[v].low.clone(), s.vars[v].eq.clone(), s.vars[v].bad);
            let wv = &mut s.vars[w];
            wv.low.extend(low);
            if let Some(e) = eq {
                wv.low.push(Low::Ty(e));
            }
            wv.bad |= bad;
        }
        // Said by nothing but a lambda that returns: a `Nothing`, not the type expected.
        for v in nothing {
            s.vars[v].bad |= s.vars[v].low.is_empty() && s.vars[v].eq.is_none();
        }
        if lambdas {
            for j in 0..n {
                if !needed[j] {
                    let o = self.occ(&s, j, &ret, Variance::Out);
                    let v = std::mem::take(&mut s.vars[j]);
                    fixed[j] = self.fix_in_bounds(&v, &bounds[j], o, expect);
                    s.vars[j] = v;
                }
            }
        }
        let mut env = class_env;
        for (j, t) in fixed.into_iter().enumerate() {
            if let Some(t) = t {
                env.push((s.vars[j].name.clone(), t));
            }
        }
        env
    }

    // --- lambdas' results -------------------------------------------------------------------

    /// What the lambda (a `K::Lambda`) gives as its result: its last statement's value. Unknown
    /// when a `return@label` may give another.
    pub fn lambda_result(&mut self, lambda: u32) -> Value {
        if let Some(v) = self.lres.get(&lambda) {
            return v.clone();
        }
        let vague = self.vague;
        let v = self.lambda_result_inner(lambda);
        if self.keep() && self.vague == vague {
            self.lres.insert(lambda, v.clone());
        }
        v
    }

    fn lambda_result_inner(&mut self, lambda: u32) -> Value {
        let f = self.f;
        let Some(lit) = f.tree.child(lambda, K::FunctionLiteral) else { return Value::Unknown };
        // The labels a `return@…` can leave this lambda by: the function it is passed to, and a
        // label of its own.
        let mut labels: Vec<&[u8]> = Vec::new();
        let mut up = lambda;
        while let Some(p) = f.tree.parent_of(up) {
            match f.tree.k(p) {
                K::Labeled => {
                    if let Some(q) = f.tree.child(p, K::LabelQualifier) {
                        let t = f.text(q);
                        labels.push(name_b_label(t));
                    }
                    up = p;
                }
                K::Parenthesized | K::Annotated => up = p,
                K::LambdaArgument | K::ValueArgument => {
                    let call = if f.tree.k(p) == K::LambdaArgument { f.tree.parent_of(p) } else { f.tree.parent_of(p).and_then(|l| f.tree.parent_of(l)) };
                    if let Some(callee) = call.and_then(|c| f.tree.first_child(c)).filter(|&c| f.tree.k(c) == K::NameRef) {
                        labels.push(super::name_b(f.text(callee)));
                    }
                    break;
                }
                _ => break,
            }
        }
        if !labels.is_empty() {
            for n in lit..f.tree.end[lit as usize] {
                if f.tree.k(n) == K::Return {
                    if let Some(q) = f.tree.child(n, K::LabelQualifier) {
                        let t = name_b_label(f.text(q));
                        if labels.iter().any(|l| *l == t) {
                            return Value::Unknown;
                        }
                    }
                }
            }
        }
        match f.tree.child(lit, K::Block) {
            Some(b) => self.block_value(b),
            None => Value::Unit,
        }
    }

    // --- smart casts ------------------------------------------------------------------------

    /// Whether the value named `name` at `at` may be smart cast to another class there: the
    /// same top-level declaration checks a value of that name with `is`, or casts it with `as`,
    /// before it.
    pub(crate) fn may_be_smart_cast(&mut self, at: u32, name: &[u8]) -> bool {
        if self.casts.is_none() {
            let mut m: super::fx::FxMap<Box<[u8]>, Vec<(u32, u32)>> = super::fx::FxMap::default();
            for (n, node, top) in smart_cast_names(self.f) {
                m.entry(n).or_default().push((node, top));
            }
            self.casts = Some(Rc::new(m));
        }
        let casts = self.casts.clone().unwrap();
        if casts.is_empty() {
            return false;
        }
        let Some(list) = casts.get(super::name_b(name)) else { return false };
        let top = top_of(self.f, at);
        list.iter().any(|(node, t)| *t == top && *node < at)
    }

    /// A function declared in this file without a declared type: the type of its expression
    /// body.
    pub(crate) fn own_body_type(&mut self, node: u32) -> Ty {
        let f = self.f;
        match f.tree.k(node) {
            K::Fun => {
                if psi::body_block(f, node).is_some() || super::stub::receiver_and_type(f, node).1.is_some() {
                    return Ty::Unknown;
                }
                match psi::body_expression(f, node) {
                    Some(e) => self.type_of(e),
                    None => Ty::Unknown,
                }
            }
            K::Property | K::ValueParameter => self.local_type(super::Local::Var(node)),
            _ => Ty::Unknown,
        }
    }
}

/// `@label` or `label@`, without the `@` and backticks.
fn name_b_label(t: &[u8]) -> &[u8] {
    let t = t.strip_prefix(b"@").unwrap_or(t);
    let t = t.strip_suffix(b"@").unwrap_or(t);
    super::name_b(t)
}

pub(crate) fn is_assignment(t: T) -> bool {
    matches!(t, T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq)
}

pub(crate) fn when_has_else(f: &crate::kotlin::KtFile, w: u32) -> bool {
    f.tree.children(w).filter(|&c| f.tree.k(c) == K::WhenEntry).any(|e| !f.tree.children(e).any(|c| matches!(f.tree.k(c), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern)))
}

/// The expression a `when` entry gives.
pub(crate) fn when_body(f: &crate::kotlin::KtFile, entry: u32) -> Option<u32> {
    let last = f.tree.last_child(entry)?;
    if matches!(f.tree.k(last), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern | K::WhenGuard) {
        return None;
    }
    Some(last)
}

/// The child of the file a node is in.
fn top_of(f: &crate::kotlin::KtFile, mut n: u32) -> u32 {
    while let Some(p) = f.tree.parent_of(n) {
        if f.tree.k(p) == K::File {
            return n;
        }
        n = p;
    }
    n
}

/// The names a file checks with `is` (in an expression or a `when` on them) or casts with `as`,
/// with the node of the check and the top-level declaration it is in.
fn smart_cast_names(f: &crate::kotlin::KtFile) -> Vec<(Box<[u8]>, u32, u32)> {
    let mut out: Vec<(Box<[u8]>, u32, u32)> = Vec::new();
    let subject_name = |n: u32| -> Option<&[u8]> {
        let n = psi::deparenthesize(f, n);
        match f.tree.k(n) {
            K::NameRef => Some(super::name_b(f.text(n))),
            K::This => Some(b"this"),
            _ => None,
        }
    };
    for n in 0..f.tree.len() as u32 {
        match f.tree.k(n) {
            K::IsExpr => {
                if let Some(nm) = f.tree.first_child(n).and_then(subject_name) {
                    out.push((nm.into(), n, top_of(f, n)));
                }
            }
            K::BinaryWithType if f.op_kind(n) == T::As => {
                if let Some(nm) = f.tree.first_child(n).and_then(subject_name) {
                    out.push((nm.into(), n, top_of(f, n)));
                }
            }
            K::WhenConditionIsPattern => {
                let Some(w) = f.tree.parent_of(n).and_then(|e| f.tree.parent_of(e)) else { continue };
                let Some(subj) = f.tree.first_child(w) else { continue };
                let nm = match f.tree.k(subj) {
                    K::Property => f.name(subj).map(super::name_b),
                    K::WhenEntry => None,
                    _ => subject_name(subj),
                };
                if let Some(nm) = nm {
                    out.push((nm.into(), n, top_of(f, n)));
                }
            }
            _ => {}
        }
    }
    out
}

/// Two types of one class: the arguments they agree on, the others unknown.
fn merge_args(a: &Ty, b: &Ty) -> Ty {
    match (a, b) {
        (Ty::Class { fq, args, null, ext_fn, suspend_fn, flex_mut }, Ty::Class { args: bargs, flex_mut: bflex, .. }) if args.len() == bargs.len() => Ty::Class {
            fq: fq.clone(),
            args: args.iter().zip(bargs).map(|(x, y)| if x == y { x.clone() } else { TyArg { variance: x.variance, ty: Ty::Unknown } }).collect(),
            null: *null,
            ext_fn: *ext_fn,
            suspend_fn: *suspend_fn,
            flex_mut: *flex_mut && *bflex,
        },
        (Ty::Class { fq, null, flex_mut, .. }, Ty::Class { flex_mut: bflex, .. }) => {
            Ty::Class { fq: fq.clone(), args: Vec::new(), null: *null, ext_fn: false, suspend_fn: false, flex_mut: *flex_mut && *bflex }
        }
        (Ty::Class { fq, null, .. }, _) => Ty::Class { fq: fq.clone(), args: Vec::new(), null: *null, ext_fn: false, suspend_fn: false, flex_mut: false },
        _ => Ty::Unknown,
    }
}

impl<'a> Sem<'a> {
    // --- choosing among candidates ------------------------------------------------------------

    /// Whether the class `a` is a proper subclass of the class `b`.
    pub(super) fn strict_subclass(&mut self, a: &str, b: &str) -> bool {
        if a == b {
            return false;
        }
        let me = self.self_type(a);
        matches!(self.as_super(&me, b), Ok(Some(_)))
    }

    /// The candidates of a call, without those the compiler certainly does not choose: a member
    /// another candidate overrides, an extension another with the same parameters on a subclass
    /// of its receiver class is more specific than (both of one library package), a library's
    /// top-level function `@Deprecated` at level `HIDDEN`, and those an argument of a known type
    /// cannot be passed to.
    pub(crate) fn narrow(&mut self, call: u32, mut cands: Vec<Cand>) -> Vec<Cand> {
        let hidden = |c: &Cand| c.sig.decl.is_none() && !c.sig.member && c.sig.flags & super::stub::flag::HIDDEN != 0;
        if cands.len() > 1 && cands.iter().any(hidden) && !cands.iter().all(hidden) {
            cands.retain(|c| !hidden(c));
        }
        if cands.len() < 2 {
            return cands;
        }
        let n = cands.len();
        let mut drop = vec![false; n];
        // Which candidates may hide another: plain members (1) and library extensions (2).
        let plain = |c: &Cand| c.sig.kind == SigKind::Fun && c.sig.member && c.sig.recv.is_none() && c.sig.flags & super::stub::flag::STATIC == 0;
        let lib_ext = |c: &Cand| c.sig.kind == SigKind::Fun && !c.sig.member && c.sig.decl.is_none() && matches!(c.sig.recv, Some(Ty::Class { null: Null::NotNull, .. }));
        let kind: Vec<u8> = cands.iter().map(|c| if plain(c) { 1 } else if lib_ext(c) { 2 } else { 0 }).collect();
        let pairs = (0..n).any(|i| kind[i] != 0 && (i + 1..n).any(|j| kind[j] == kind[i] && cands[j].sig.params.len() == cands[i].sig.params.len()));
        if pairs {
            let keys: Vec<Option<Vec<Ty>>> = cands
                .iter()
                .zip(&kind)
                .map(|(c, &k)| if k == 0 { None } else { Some(c.sig.params.iter().map(|p| platform_free(&subst(&p.ty, &c.env))).collect()) })
                .collect();
            for i in 0..n {
                for j in 0..n {
                    if i == j || drop[i] || drop[j] || kind[i] == 0 || kind[i] != kind[j] {
                        continue;
                    }
                    let (a, b) = (&cands[i], &cands[j]);
                    if a.sig.params.len() != b.sig.params.len() || keys[i] != keys[j] || a.sig.params.iter().zip(&b.sig.params).any(|(x, y)| x.vararg != y.vararg) {
                        continue;
                    }
                    if kind[i] == 1 {
                        if a.sig.owner != b.sig.owner {
                            let (ao, bo) = (a.sig.owner.to_string(), b.sig.owner.to_string());
                            if self.strict_subclass(&ao, &bo) {
                                drop[j] = true;
                            }
                        }
                    } else if a.sig.owner == b.sig.owner && a.sig.tparams.len() == b.sig.tparams.len() {
                        let (Some(ar), Some(br)) = (a.sig.recv.as_ref().and_then(ty::fq_of).map(str::to_string), b.sig.recv.as_ref().and_then(ty::fq_of).map(str::to_string)) else { continue };
                        if self.strict_subclass(&ar, &br) {
                            drop[j] = true;
                        }
                    }
                }
            }
        }
        let mut out: Vec<Cand> = cands.into_iter().zip(drop).filter(|(_, d)| !d).map(|(c, _)| c).collect();
        if out.len() < 2 {
            return out;
        }
        let keep: Vec<bool> = out.clone().iter().map(|c| self.may_apply(call, c)).collect();
        if keep.iter().any(|&k| k) && keep.iter().any(|&k| !k) {
            out = out.into_iter().zip(keep).filter(|(_, k)| *k).map(|(c, _)| c).collect();
        }
        out
    }

    /// `false` when an argument of the call certainly cannot be passed to the candidate: its
    /// class is no subclass of the parameter's, an integer literal where no integer type is
    /// taken, `null` where no nullable type is.
    fn may_apply(&mut self, call: u32, c: &Cand) -> bool {
        let f = self.f;
        let mut i = 0usize;
        let mut named = false;
        for a in psi::value_args(f, call) {
            let pos = match f.tree.child(a, K::ValueArgumentName) {
                Some(nm) => {
                    named = true;
                    ArgPos::Named(name_str(f.text(nm)).into())
                }
                None if named => return true,
                None => {
                    i += 1;
                    ArgPos::Index(i - 1)
                }
            };
            if f.own_token(a, T::Mul).is_some() {
                continue;
            }
            let Some(p) = Self::param_at(&c.sig, &pos) else { continue };
            let pt = subst(&p.ty, &c.env);
            if mentions_param(&pt) || ty::fn_parts(&pt).is_some() {
                continue;
            }
            let Ty::Class { fq: pfq, null: pnull, .. } = &pt else { continue };
            let Some(e) = psi::arg_expression(f, a) else { continue };
            if f.tree.k(psi::deparenthesize(f, e)) == K::Lambda {
                continue;
            }
            match self.value_of(e) {
                Value::Ilt => {
                    if !matches!(&**pfq, "kotlin.Int" | "kotlin.Long" | "kotlin.Short" | "kotlin.Byte" | "kotlin.Number" | "kotlin.Any" | "kotlin.Comparable" | "java.io.Serializable") {
                        return false;
                    }
                }
                Value::Null => {
                    if *pnull == Null::NotNull {
                        return false;
                    }
                }
                Value::Ty(at) => {
                    if ty::fn_parts(&at).is_some() || &**pfq == "kotlin.Any" {
                        continue;
                    }
                    let a0 = ty::with_null(at, Null::NotNull);
                    if self.as_super(&a0, pfq) == Err(()) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// Whether the call `r.name(…)`, on a receiver of type `t`, certainly calls one of `members`
    /// (the member functions of that name `t` has), whatever extensions of the name there are:
    /// the compiler takes a member that applies over every extension. Certainly: the receiver is
    /// not null (or the call is `?.`), and a public member function, neither generic nor with a
    /// `vararg` nor `@Deprecated` at level `HIDDEN`, takes every argument as it is written: each
    /// one's type is known and is a subtype of the parameter's, each lambda has a function type
    /// of its arity and no parameter type written, and every parameter without a default is
    /// given once. Anything less is `false`.
    pub(crate) fn a_member_surely_applies(&mut self, call: u32, name: &str, t: &Ty, members: &[Cand], shape: &super::infer::ArgShape) -> bool {
        let f = self.f;
        // `@HidesMembers`: the standard library's `forEach` extensions win over members.
        if name == "forEach" {
            return false;
        }
        let safe = f.tree.parent_of(call).is_some_and(|p| f.tree.k(p) == K::SafeQualified);
        if !safe && !matches!(t, Ty::Class { null: Null::NotNull, .. }) {
            return false;
        }
        members.iter().any(|c| self.surely_applies(call, c, shape))
    }

    fn surely_applies(&mut self, call: u32, c: &Cand, shape: &super::infer::ArgShape) -> bool {
        use super::stub::flag;
        let s = &c.sig;
        let hidden = flag::PRIVATE | flag::PROTECTED | flag::INTERNAL | flag::STATIC | flag::CONTEXT | flag::HIDDEN;
        if s.kind != SigKind::Fun || !s.member || s.recv.is_some() || s.flags & hidden != 0 || !s.tparams.is_empty() || s.params.iter().any(|p| p.vararg) {
            return false;
        }
        self.args_surely_pass(call, c, shape)
    }

    /// The arguments of `call` with the parameter of `s` each is given to, the trailing lambda's
    /// last; `None` for what is not worked out (a spread, a positional argument after a named
    /// one, a name `s` has no parameter of).
    fn args_of(&self, call: u32, s: &super::Sig) -> Option<Vec<(usize, u32)>> {
        let f = self.f;
        let mut i = 0usize;
        let mut named = false;
        let mut args: Vec<(usize, u32)> = Vec::new();
        for a in psi::value_args(f, call) {
            if f.own_token(a, T::Mul).is_some() {
                return None;
            }
            let at = match f.tree.child(a, K::ValueArgumentName) {
                Some(nm) => {
                    named = true;
                    let nm = name_str(f.text(nm));
                    s.params.iter().position(|p| &*p.name == nm)?
                }
                // A positional argument after a named one: not worked out.
                None if named => return None,
                None => {
                    i += 1;
                    i - 1
                }
            };
            args.push((at, psi::arg_expression(f, a)?));
        }
        if let Some(la) = f.tree.child(call, K::LambdaArgument) {
            args.push((s.params.len().wrapping_sub(1), f.tree.last_child(la)?));
        }
        Some(args)
    }

    /// Whether `c` takes every argument of `call` as it is written (`a_member_surely_applies`),
    /// leaving its receiver aside.
    pub(crate) fn args_surely_pass(&mut self, call: u32, c: &Cand, shape: &super::infer::ArgShape) -> bool {
        let s = &c.sig;
        if !self.fits(s, shape) {
            return false;
        }
        let Some(args) = self.args_of(call, s) else { return false };
        let mut given = vec![false; s.params.len()];
        for (at, e) in args {
            if at >= s.params.len() || given[at] {
                return false;
            }
            given[at] = true;
            let pt = self.param_type_assumed(s, at, &c.env);
            if !self.surely_passes(e, &pt) {
                return false;
            }
        }
        s.params.iter().zip(&given).all(|(p, &g)| g || p.has_default)
    }

    /// The type of parameter `k` of `s`. With no classpath, a project declaration's is read
    /// again with Kotlin's built-in classes taken as existing (`type_of_ref_builtins`), in its own
    /// file's context: `String` is `kotlin.String` there unless that file or the project gives the
    /// name another meaning. Not kept: the signature the worker keeps stays as it was.
    fn param_type_assumed(&mut self, s: &super::Sig, k: usize, env: &Env) -> Ty {
        let t = subst(&s.params[k].ty, env);
        let Some(id) = s.decl.filter(|_| !self.w.has_cp) else { return t };
        let text = {
            let d = self.w.decl(id);
            match d.params.get(k) {
                Some(p) if p.name == s.params[k].name => p.ty.clone(),
                _ => return t,
            }
        };
        let ctx = self.decl_ctx(id, false);
        let was = std::mem::replace(&mut self.builtins, true);
        let t = self.resolve_text(&text, &ctx);
        self.builtins = was;
        subst(&t, env)
    }

    /// Whether the argument `e` can certainly be passed to a parameter of type `pt`.
    pub(super) fn surely_passes(&mut self, e: u32, pt: &Ty) -> bool {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        if mentions_param(pt) {
            return false;
        }
        if f.tree.k(e) == K::Lambda {
            let Some((_, params, _)) = ty::fn_parts(pt) else { return false };
            let list = f.tree.child(e, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::ValueParameterList));
            // A parameter written with its type (`{ s: String -> }`, or inside a destructuring
            // `{ (a: Int, b) -> }`) makes the member inapplicable when the type differs from the
            // parameter's; that is not compared, so it is never sure.
            if list.is_some_and(|l| f.tree.descendants(l).any(|d| f.tree.k(d) == K::TypeReference)) {
                return false;
            }
            let written = list.map(|l| f.tree.children(l).filter(|&c| f.tree.k(c) == K::ValueParameter).count());
            return match written {
                Some(n) => n == params.len(),
                None => params.len() <= 1,
            };
        }
        let Ty::Class { fq: pfq, null: pnull, args: pargs, .. } = pt else { return false };
        if ty::fn_parts(pt).is_some() {
            return false;
        }
        match self.value_of(e) {
            Value::Ilt => matches!(&**pfq, "kotlin.Int" | "kotlin.Long" | "kotlin.Number" | "kotlin.Any"),
            Value::Null => *pnull == Null::Nullable,
            Value::Ty(at) => {
                let Ty::Class { null: anull, .. } = &at else { return false };
                if *anull == Null::Nullable && *pnull != Null::Nullable {
                    return false;
                }
                if ty::fn_parts(&at).is_some() {
                    return false;
                }
                if &**pfq == "kotlin.Any" && pargs.is_empty() {
                    return true;
                }
                match self.as_super(&ty::with_null(at, Null::NotNull), pfq) {
                    Ok(Some(sup)) => pargs.is_empty() || platform_free(&sup) == platform_free(&ty::with_null(pt.clone(), Null::NotNull)),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// The type of `a[i, …]`: what the `get` operators of `a`'s class with that many
    /// parameters agree on.
    pub(crate) fn index_type(&mut self, e: u32) -> Ty {
        let f = self.f;
        let Some(recv) = f.tree.first_child(e) else { return Ty::Unknown };
        let Some(idx) = f.tree.child(e, K::Indices) else { return Ty::Unknown };
        let nidx = f.tree.children(idx).count();
        let t = self.type_of(recv);
        if !matches!(t, Ty::Class { null: Null::NotNull | Null::Platform, .. }) {
            return Ty::Unknown;
        }
        if ty::is_class(&t, "kotlin.Array") {
            return match &t {
                Ty::Class { args, .. } if args.len() == 1 && args[0].variance != Variance::Star => ty::erase_params(&args[0].ty),
                _ => Ty::Unknown,
            };
        }
        let (mems, complete) = self.members(&t, "get");
        let gets: Vec<Cand> = mems.into_iter().filter(|m| m.sig.kind == SigKind::Fun && m.sig.recv.is_none() && m.sig.params.len() == nidx && m.sig.tparams.is_empty()).map(|m| Cand { sig: m.sig, env: m.env, recv: None }).collect();
        if gets.is_empty() || (!complete && gets.is_empty()) {
            return Ty::Unknown;
        }
        let gets = self.narrow(e, gets);
        let mut out: Option<Ty> = None;
        for g in &gets {
            let r = ty::erase_params(&subst(&g.sig.ret, &g.env));
            match &out {
                None => out = Some(r),
                Some(o) if *o == r => {}
                _ => return Ty::Unknown,
            }
        }
        out.unwrap_or(Ty::Unknown)
    }
}

/// What lint's `MemberExtensionConflict` says of a call: the class whose member the call means,
/// and the package of an extension of the same name that applies too.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtConflict {
    pub class: String,
    pub package: String,
}

/// A package the compiler counts as its standard library's (`FqName.startsWith(kotlin)`).
fn in_kotlin(package: &str) -> bool {
    package == "kotlin" || package.starts_with("kotlin.")
}

/// What `member_ext_conflict` keeps of one file (`Sem::mec`), made at its first call there.
///
/// Most calls are of names no extension that counts is in scope for (`map`, `let`, `append`
/// with no extension of the project's): `may_count` answers those from the file's imports and
/// the packages it sees, without `scan_scopes`, and keeps each name's answer.
pub(crate) struct MecFile<'a> {
    /// No call of the file can be reported: no classpath, or a star import of something
    /// unknown (no aliased import can hide it), which leaves every name's extensions untold.
    silent: bool,
    /// Every name is asked of `scan_scopes`: an aliased import (which may hide a package's
    /// names) or a star import of a class makes the shortcut not worth working out.
    full: bool,
    /// The names the non-star imports bring in (alias or last segment), and each one's last
    /// segment: a name among them may have an extension imported by name.
    named: super::fx::FxSet<&'a str>,
    /// The non-star imports by last segment: the packages each imports that name from.
    by_last: super::fx::FxMap<&'a str, Vec<&'a str>>,
    /// The packages outside `kotlin.*` whose top-level extensions the file sees without naming
    /// them: its own, and those it star-imports.
    probe: Vec<&'a str>,
    /// By name as written: whether an extension that counts may be in scope (`may_count`).
    memo: super::fx::FxMap<&'a [u8], bool>,
    /// `direct_supers`' answers in this file.
    supers: super::fx::FxMap<Box<str>, Option<Rc<(Vec<Ty>, u64)>>>,
}

impl<'a> MecFile<'a> {
    /// The packages a non-star import imports `n` from by name, `None` where `n` has a dot (a
    /// backquoted name), which `by_last` cannot tell.
    fn explicit(&self, n: &str) -> Option<Vec<&'a str>> {
        if n.contains('.') {
            return None;
        }
        Some(self.by_last.get(n).cloned().unwrap_or_default())
    }
}

/// Whether an extension of `package` counts for `n` in the file `fs` (lint's applicable
/// candidates): outside `kotlin.*`, or imported by name. `explicit`: `MecFile::explicit`.
fn ext_counts(fs: &super::stub::FileStub, n: &str, explicit: &Option<Vec<&str>>, package: &str) -> bool {
    if !in_kotlin(package) {
        return true;
    }
    match explicit {
        Some(v) => v.contains(&package),
        None => fs.imports.iter().any(|i| !i.star && i.path.strip_suffix(n).and_then(|p| p.strip_suffix('.')) == Some(package)),
    }
}

impl<'a> Sem<'a> {
    // --- a member and an extension that both apply -----------------------------------------

    /// Whether an extension function named `n` (written `name`) that counts may be in scope in
    /// this file, and every extension of the name can be told: `scan_scopes` knows all of them
    /// and has one that counts. `false` is certain; each name's answer is kept for the file.
    ///
    /// Before `scan_scopes`, the file's `MecFile` rules out a name no import names when no
    /// package outside `kotlin.*` that the file sees (its own, its star imports', `java.lang`)
    /// has a top-level extension of it: an extension of `kotlin.*` counts only when imported by
    /// name, and every other one in scope is of one of those packages.
    fn may_count(&mut self, name: &'a [u8], n: &str) -> bool {
        if self.mec.is_none() {
            let m = self.mec_file();
            self.mec = Some(Box::new(m));
        }
        let Some(m) = self.mec.as_ref() else { return false };
        if m.silent {
            return false;
        }
        if let Some(&known) = m.memo.get(name) {
            return known;
        }
        let mut maybe = m.full || m.named.contains(n);
        let probes = m.probe.len();
        let mut i = 0;
        while !maybe && i < probes {
            let Some(p) = self.mec.as_ref().map(|m| m.probe[i]) else { return false };
            i += 1;
            let h = self.pkg_hit(p, n);
            maybe = !h.proj.is_empty() || h.lib.iter().any(|s| s.kind == SigKind::Fun && s.recv.is_some());
        }
        // The default imports outside `kotlin.*` (`java.lang`), as `scan_scopes` reads them: the
        // project's declarations, and the libraries' where a default import may have the name.
        for d in crate::rules::android::DEFAULT_IMPORTS.iter().filter(|d| !in_kotlin(d)) {
            if maybe {
                break;
            }
            maybe = !self.w.top_level(d, n).is_empty() || (self.w.default_import_may_have(n) && self.lib_top(d, n).iter().any(|s| s.kind == SigKind::Fun && s.recv.is_some()));
        }
        let known = maybe && {
            let fs = self.fs;
            let sc = self.scan_scopes(fs, n);
            let explicit = self.mec.as_ref().and_then(|m| m.explicit(n));
            !(sc.unknown_explicit || sc.unknown_star) && sc.exts.iter().any(|e| e.kind == SigKind::Fun && ext_counts(fs, n, &explicit, &e.owner))
        };
        if let Some(m) = self.mec.as_mut() {
            m.memo.insert(name, known);
        }
        known
    }

    /// This file's `MecFile`, from its imports and package.
    fn mec_file(&mut self) -> MecFile<'a> {
        let fs: &'a super::stub::FileStub = self.fs;
        let aliases = fs.imports.iter().any(|i| i.aliased);
        let mut m = MecFile { silent: !self.w.has_cp, full: aliases, named: Default::default(), by_last: Default::default(), probe: Vec::new(), memo: Default::default(), supers: Default::default() };
        if !in_kotlin(&fs.package) {
            m.probe.push(&fs.package);
        }
        for i in &fs.imports {
            if i.star {
                // As `scan_scopes` tells a star import's package from its class.
                if self.w.has_package(&i.path) {
                    if !in_kotlin(&i.path) && !m.probe.contains(&&*i.path) {
                        m.probe.push(&i.path);
                    }
                } else if self.class(&i.path).is_some() {
                    m.full = true;
                } else if !aliases {
                    m.silent = true;
                }
                continue;
            }
            m.named.insert(&i.name);
            match i.path.rfind('.') {
                Some(d) => {
                    let (package, last) = (&i.path[..d], &i.path[d + 1..]);
                    m.named.insert(last);
                    m.by_last.entry(last).or_default().push(package);
                }
                None => {
                    m.named.insert(&i.path);
                }
            }
        }
        m
    }

    /// `r.name(…)`, a call with an explicit receiver that certainly means a member function of
    /// the receiver's class while an extension function of the same name certainly applies too,
    /// as lint's `MemberExtensionConflict` sees it (the K2 resolver's applicable candidates: the
    /// best member, and the first extension outside `kotlin.*` or imported by name). `None` is
    /// "no conflict" as well as "not known":
    ///
    /// - the member: one parameter list of the receiver class's members takes the arguments
    ///   (`surely_applies`), every other one that fits by count certainly does not (`may_apply`)
    ///   or is less specific (`less_specific`);
    /// - the extensions: all of that name can be told (`receiver_exts`), none is a member of an
    ///   implicit receiver or of the project in another Gradle module or source set than the call
    ///   (`same_unit`), and those that may apply at the first scope level that has one are of one
    ///   package, one of them certainly applying (`ext_surely_applies`);
    /// - an integer literal argument goes to an `Int` or a `Long` parameter on both sides (the
    ///   compiler does not count an extension that takes another type there);
    /// - the class: the nearest class from the receiver's up that declares or overrides the member
    ///   (`nearest_declarer`), or the receiver's for `equals`, `hashCode` and `toString` its data
    ///   or value class generates (`generates_any_member`) over an inherited one that is not final.
    pub(crate) fn member_ext_conflict(&mut self, call: u32) -> Option<ExtConflict> {
        use super::stub::flag;
        let f = self.f;
        let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
        let name = f.text(callee);
        let n = name_str(name);
        // `@HidesMembers`: the standard library's `forEach` wins over members.
        if n == "forEach" || f.tree.child(call, K::TypeArgumentList).is_some() {
            return None;
        }
        let recv = self.call_receiver(call)?;
        // Some extension function of the name that counts is in scope, and all can be told.
        if !self.may_count(name, n) {
            return None;
        }
        // The extensions that count: outside `kotlin.*`, or imported by name.
        let fs = self.fs;
        let explicit = self.mec.as_ref().and_then(|m| m.explicit(n));
        let counts = |package: &str| ext_counts(fs, n, &explicit, package);
        let sc = self.scan_scopes(fs, n);
        if matches!(f.tree.k(psi::deparenthesize(f, recv)), K::Super) {
            return None;
        }
        let t = match self.qualifier(recv) {
            super::infer::Qual::Value => self.type_of(recv),
            // An object, or a class's companion; not a nested class's constructor.
            super::infer::Qual::Class(c) if self.class(&format!("{c}.{n}")).is_none() => self.object_type(&c),
            _ => return None,
        };
        let Ty::Class { fq, null, .. } = &t else { return None };
        let safe = f.tree.parent_of(call).is_some_and(|p| f.tree.k(p) == K::SafeQualified);
        // A value of a Java type (`Context!`) takes members and extensions alike.
        if !safe && *null == Null::Nullable {
            return None;
        }
        let fq = fq.to_string();
        let tn = ty::with_null(t.clone(), Null::NotNull);
        let shape = self.arg_shape(call);
        // Every extension `found` below takes is one that counts, takes the arguments by their
        // count, and applies to the receiver's type (`receiver_exts` keeps those `ext_applies`
        // says certainly apply): with no such one in scope, the members need not be worked out.
        let mut any_ext = false;
        for e in sc.exts.iter() {
            if e.kind == SigKind::Fun && e.flags & flag::HIDDEN == 0 && counts(&e.owner) && self.visible(e) && self.fits(e, &shape) && self.ext_may_apply(e, &tn) {
                any_ext = true;
                break;
            }
        }
        if !any_ext {
            return None;
        }
        let (mems, complete) = self.members(&tn, n);
        if !complete || mems.iter().any(|m| m.sig.kind == SigKind::Prop) {
            return None;
        }
        let members: Vec<Cand> = mems.into_iter().filter(|m| m.sig.kind == SigKind::Fun && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0).map(|m| Cand { sig: m.sig, env: m.env, recv: Some(tn.clone()) }).collect();
        // A Java member visible in its package only: whether it applies depends on where the
        // call is, which is not worked out.
        for c in &members {
            if self.fits(&c.sig, &shape) && self.package_private(&c.sig) {
                return None;
            }
        }
        let sure: Vec<usize> = (0..members.len()).filter(|&i| self.surely_applies(call, &members[i], &shape)).collect();
        if sure.is_empty() {
            return None;
        }
        // Each member's parameter types, as the compiler compares overloads' signatures.
        let keys: Vec<Vec<(Ty, bool)>> = members.iter().map(|c| c.sig.params.iter().map(|p| (platform_free(&ty::with_null(subst(&p.ty, &c.env), Null::NotNull)), p.vararg)).collect()).collect();
        // The one more specific than every other that applies (another parameter list).
        let mut chosen: Option<usize> = None;
        for &i in &sure {
            if sure.iter().all(|&j| keys[j] == keys[i] || self.less_specific(call, &members[i], &members[j])) {
                chosen = Some(i);
                break;
            }
        }
        let ci = chosen?;
        let chosen = &members[ci];
        // Named arguments are not for Java's methods.
        if !shape.named.is_empty() && chosen.sig.decl.is_none() && self.is_java(&chosen.sig.owner) {
            return None;
        }
        let ck = &keys[ci];
        let mut owners: Vec<Box<str>> = Vec::new();
        let mut generic = false;
        for (c, kc) in members.iter().zip(&keys) {
            if kc == ck {
                let o: Box<str> = if &*c.sig.owner == "java.lang.Object" { "kotlin.Any".into() } else { c.sig.owner.clone() };
                if !owners.contains(&o) {
                    owners.push(o);
                }
                generic |= c.sig.params.iter().any(|p| mentions_param(&p.ty)) || mentions_param(&c.sig.ret);
                continue;
            }
            // `@Deprecated(level = HIDDEN)`: no candidate.
            if c.sig.flags & flag::HIDDEN != 0 {
                continue;
            }
            if self.fits(&c.sig, &shape) && self.may_apply(call, c) && !self.less_specific(call, chosen, c) {
                return None;
            }
        }
        // Integer literals: the parameter type each is given to.
        let mut lits: Vec<(u32, Ty)> = Vec::new();
        for (at, e) in self.args_of(call, &chosen.sig)? {
            if matches!(self.value_of(e), Value::Ilt) {
                let pt = platform_free(&subst(&chosen.sig.params.get(at)?.ty, &chosen.env));
                if !(ty::is_class(&pt, "kotlin.Int") || ty::is_class(&pt, "kotlin.Long")) {
                    return None;
                }
                lits.push((e, pt));
            }
        }
        let exts = self.receiver_exts(call, name, &tn).ok()?;
        // lint names the first extension: of an explicit import, of the file's package, of a
        // star import, of a default import, in that order (`Scopes::levels`).
        let level = |s: &Arc<super::Sig>| {
            let same = |x: &Arc<super::Sig>| Arc::ptr_eq(x, s) || (x.owner == s.owner && x.decl == s.decl && x.recv == s.recv && x.params.len() == s.params.len() && x.params.iter().zip(&s.params).all(|(a, b)| a.ty == b.ty));
            sc.levels.iter().position(|l| l.iter().any(same))
        };
        // (level, package, certainly applies) of each extension that may apply.
        let mut found: Vec<(usize, Box<str>, bool)> = Vec::new();
        for e in &exts {
            let s = &e.sig;
            if s.member {
                return None;
            }
            // The project's declarations are indexed run-wide: one of another Gradle module or
            // source set may be one the call cannot see (`src/test`, a module not depended on).
            if s.decl.is_some_and(|d| !self.same_unit(d)) {
                return None;
            }
            if s.kind != SigKind::Fun || s.flags & flag::HIDDEN != 0 || !self.visible(s) || !counts(&s.owner) || !self.fits(s, &shape) {
                continue;
            }
            let certain = self.ext_surely_applies(call, e, &tn, &shape, &lits);
            if !certain && !self.may_apply(call, e) {
                continue;
            }
            found.push((level(&e.sig)?, s.owner.clone(), certain));
        }
        // The best level: one package, an extension of which certainly applies.
        let best = found.iter().map(|x| x.0).min()?;
        let first: Vec<&(usize, Box<str>, bool)> = found.iter().filter(|x| x.0 == best).collect();
        if first.iter().any(|x| x.1 != first[0].1) || !first.iter().any(|x| x.2) {
            return None;
        }
        let package = first[0].1.to_string();
        let mut class = self.nearest_declarer(&fq, &owners, generic)?;
        // A data class or object, or a value class, generates `equals`, `hashCode` and `toString`
        // of its own, unless the one it inherits is final: K2 names it.
        if class != fq && self.generates_any_member(&fq, n, chosen.sig.params.len()) {
            if !self.member_final(&class, n, chosen.sig.params.len())? {
                class = fq;
            }
        }
        Some(ExtConflict { class, package })
    }

    /// Whether the project declaration `d` is in the calling file's Gradle module and source set
    /// directory (any file of a run without modules, as lint's command line sees one project).
    fn same_unit(&self, d: super::stub::DeclId) -> bool {
        let (me, other) = (self.fs, &self.w.files[d.0 as usize]);
        me.module == other.module && (me.module == super::stub::NONE || me.set == other.set)
    }

    /// Whether the project class `fq` is a data class or object, or a value class, and `name`
    /// with `arity` parameters is one of the members of `Any` such a class generates.
    fn generates_any_member(&mut self, fq: &str, name: &str, arity: usize) -> bool {
        use super::stub::{flag, DeclKind};
        if !matches!((name, arity), ("equals", 1) | ("hashCode", 0) | ("toString", 0)) {
            return false;
        }
        let Some(Cls::Proj(id)) = self.class(fq) else { return false };
        let d = self.w.decl(id);
        matches!(d.kind, DeclKind::Class | DeclKind::Object) && d.flags & (flag::DATA | flag::VALUE) != 0
    }

    /// Whether the class `fq` declares its member `name` with `arity` parameters final; `None`
    /// when that is not known (no such member found).
    fn member_final(&mut self, fq: &str, name: &str, arity: usize) -> Option<bool> {
        use super::stub::{flag, DeclKind};
        use crate::classpath::callable_flags as cf;
        if fq == "kotlin.Any" {
            return Some(false);
        }
        match self.class(fq)? {
            Cls::Proj(id) => {
                let fsd = &self.w.files[id.0 as usize];
                let mut found = None;
                for &k in &fsd.decls[id.1 as usize].children {
                    let m = &fsd.decls[k as usize];
                    if m.kind == DeclKind::Fun && &*m.name == name && m.params.len() == arity {
                        if found.is_some() {
                            return None;
                        }
                        found = Some(m.flags & flag::FINAL != 0);
                    }
                }
                found
            }
            Cls::Lib(l) => {
                let mut found = None;
                for m in l.members.iter().filter(|m| m.kind == crate::classpath::CallableKind::Fun && &*m.name == name && m.params.len() == arity && m.flags & cf::STATIC == 0) {
                    let fin = if m.flags & cf::FINAL != 0 {
                        true
                    } else if m.flags & (cf::OPEN | cf::ABSTRACT) != 0 {
                        false
                    } else {
                        return None;
                    };
                    if found.is_some_and(|f| f != fin) {
                        return None;
                    }
                    found = Some(fin);
                }
                found
            }
        }
    }

    /// Whether the extension `c` certainly applies to `call` on a receiver of type `t` (not
    /// null): not generic, no `vararg`, a receiver class `t` is a subclass of, every argument
    /// passed as in `surely_applies`, and each integer literal in `lits` given to a parameter of
    /// the type the member takes it as.
    fn ext_surely_applies(&mut self, call: u32, c: &Cand, t: &Ty, shape: &super::infer::ArgShape, lits: &[(u32, Ty)]) -> bool {
        use super::stub::flag;
        let s = &c.sig;
        let hidden = flag::PROTECTED | flag::INTERNAL | flag::STATIC | flag::CONTEXT | flag::HIDDEN;
        if s.kind != SigKind::Fun || s.member || s.flags & hidden != 0 || !s.tparams.is_empty() || s.params.iter().any(|p| p.vararg) {
            return false;
        }
        let Some(r @ Ty::Class { fq: rfq, args: rargs, .. }) = &s.recv else { return false };
        // `c` is one of `receiver_exts`, whose `ext_applies` found `as_super(t, rfq)` to be a
        // type: only its type arguments are left to compare.
        if &**rfq != "kotlin.Any" && !rargs.is_empty() {
            match self.as_super(t, rfq) {
                Ok(Some(sup)) => {
                    if platform_free(&sup) != platform_free(&ty::with_null(r.clone(), Null::NotNull)) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        if !self.args_surely_pass(call, c, shape) {
            return false;
        }
        if lits.is_empty() {
            return true;
        }
        // `args_surely_pass` found the arguments' parameters.
        let Some(args) = self.args_of(call, s) else { return false };
        for (at, e) in args {
            if let Some((_, lt)) = lits.iter().find(|(x, _)| *x == e) {
                match s.params.get(at) {
                    Some(p) if platform_free(&subst(&p.ty, &c.env)) == *lt => {}
                    _ => return false,
                }
            }
        }
        true
    }

    /// Whether the member `b` is less specific than `a` for `call`, both non-generic: each
    /// argument goes to a parameter of `a` whose type is a subtype of `b`'s, one of them a proper
    /// one; or all the same, and `b` has parameters left to their defaults or an empty `vararg`
    /// where `a` has none.
    fn less_specific(&mut self, call: u32, a: &Cand, b: &Cand) -> bool {
        if !a.sig.tparams.is_empty() || !b.sig.tparams.is_empty() {
            return false;
        }
        let (Some(aa), Some(ba)) = (self.args_of(call, &a.sig), self.args_of(call, &b.sig)) else { return false };
        if aa.len() != ba.len() {
            return false;
        }
        let mut strict = false;
        for &(ai, e) in &aa {
            let Some(&(bi, _)) = ba.iter().find(|(_, x)| *x == e) else { return false };
            let (Some(pa), Some(pb)) = (a.sig.params.get(ai), b.sig.params.get(bi)) else { return false };
            if pa.vararg || pb.vararg {
                return false;
            }
            let (ta, tb) = (platform_free(&subst(&pa.ty, &a.env)), platform_free(&subst(&pb.ty, &b.env)));
            if mentions_param(&ta) || mentions_param(&tb) || ty::fn_parts(&ta).is_some() || ty::fn_parts(&tb).is_some() {
                return false;
            }
            if ta == tb {
                continue;
            }
            if !self.surely_subtype(&ta, &tb) {
                return false;
            }
            strict = true;
        }
        if strict {
            return aa.len() == a.sig.params.len();
        }
        let rest: Vec<&super::SParam> = b.sig.params.iter().enumerate().filter(|(i, _)| !ba.iter().any(|(bi, _)| bi == i)).map(|(_, p)| p).collect();
        aa.len() == a.sig.params.len() && !rest.is_empty() && rest.iter().all(|p| p.has_default || p.vararg)
    }

    /// Whether `s` is a member a library class declares package-private (Java): one of the
    /// class's callables of its name and parameter count is.
    fn package_private(&mut self, s: &super::Sig) -> bool {
        if s.decl.is_some() || !s.member {
            return false;
        }
        let Some(Cls::Lib(l)) = self.class(&s.owner) else { return false };
        let pp = match self.c.pkg_private.get(&*l.fq) {
            Some(pp) => pp.clone(),
            None => {
                let v: Vec<(Box<str>, usize)> = l.members.iter().filter(|c| c.flags & crate::classpath::callable_flags::PACKAGE_PRIVATE != 0).map(|c| (c.name.clone(), c.params.len())).collect();
                let pp = if v.is_empty() { None } else { Some(Arc::new(v)) };
                self.c.pkg_private.insert(l.fq.clone(), pp.clone());
                pp
            }
        };
        pp.is_some_and(|v| v.iter().any(|(name, arity)| **name == *s.name && *arity == s.params.len()))
    }

    /// Whether `a` is certainly a subtype of `b` (neither a type parameter nor a function type).
    fn surely_subtype(&mut self, a: &Ty, b: &Ty) -> bool {
        let (Ty::Class { null: an, .. }, Ty::Class { fq: bfq, null: bn, args: bargs, .. }) = (a, b) else { return false };
        if *an == Null::Nullable && *bn != Null::Nullable {
            return false;
        }
        if &**bfq == "kotlin.Any" && bargs.is_empty() {
            return true;
        }
        match self.as_super(&ty::with_null(a.clone(), Null::NotNull), bfq) {
            Ok(Some(sup)) => bargs.is_empty() || platform_free(&sup) == platform_free(&ty::with_null(b.clone(), Null::NotNull)),
            _ => false,
        }
    }

    /// `direct_supers`, kept for the rest of the file (`MecFile::supers`): an ambiguous class
    /// name means what the calling file sees, so the answer is not kept beyond it.
    fn direct_supers_kept(&mut self, fq: &str) -> Option<Rc<(Vec<Ty>, u64)>> {
        let keep = !self.builtins && !self.ignore_unresolved_supers && self.mec.is_some();
        if keep {
            if let Some(hit) = self.mec.as_ref().and_then(|m| m.supers.get(fq)) {
                return hit.clone();
            }
        }
        let v = self.direct_supers(fq).map(Rc::new);
        if keep {
            if let Some(m) = self.mec.as_mut() {
                m.supers.insert(fq.into(), v.clone());
            }
        }
        v
    }

    /// The direct supertypes of the class `fq`, with a bit set for each one delegated (`: I by
    /// x`). `None` when one is unknown.
    fn direct_supers(&mut self, fq: &str) -> Option<(Vec<Ty>, u64)> {
        let (supers, delegated) = match self.class(fq)? {
            Cls::Proj(id) => {
                let d = self.w.decl(id);
                let ctx = self.decl_ctx(id, false);
                let mut v: Vec<Ty> = d.supers.iter().map(|s| self.resolve_text(s, &ctx)).collect();
                match d.kind {
                    super::stub::DeclKind::EnumClass => v.push(ty::cls_args("kotlin.Enum", vec![self.self_type(fq)])),
                    super::stub::DeclKind::AnnotationClass => v.push(cls("kotlin.Annotation")),
                    _ => {}
                }
                (v, d.delegated)
            }
            Cls::Lib(l) => (l.supertypes.clone(), 0),
        };
        if supers.iter().any(|s| !matches!(s, Ty::Class { .. })) {
            return None;
        }
        Some((supers, delegated))
    }

    /// The class lint names for a member that the classes `owners` (supertypes of `c`, or `c`)
    /// declare, called on a `c`: `c` when it declares it or delegates it; else the one its
    /// supertypes that have it agree on (one inherited along two paths is one member, two
    /// different ones make an intersection override in `c`, not worked out); `kotlin.Any` for
    /// what none of them has but `Any` does. `generic`: the member's signature names a type
    /// parameter, which a supertype with type arguments substitutes in an override of `c`'s
    /// own.
    fn nearest_declarer(&mut self, c: &str, owners: &[Box<str>], generic: bool) -> Option<String> {
        let mut memo: super::fx::FxMap<Box<str>, Vec<(u32, Option<String>)>> = super::fx::FxMap::default();
        self.nearest_declarer_at(c, owners, generic, 0, &mut memo)
    }

    /// `nearest_declarer` from `c`, `depth` steps up from the call's class. `memo` keeps each
    /// class's answer at each depth: a class the hierarchy reaches along several paths (a
    /// diamond) is worked out once at that depth, not once a path.
    fn nearest_declarer_at(&mut self, c: &str, owners: &[Box<str>], generic: bool, depth: u32, memo: &mut super::fx::FxMap<Box<str>, Vec<(u32, Option<String>)>>) -> Option<String> {
        if owners.iter().any(|o| **o == *c) {
            return Some(c.to_string());
        }
        if depth > 32 {
            return None;
        }
        if let Some(hit) = memo.get(c).and_then(|v| v.iter().find(|(d, _)| *d == depth)) {
            return hit.1.clone();
        }
        let r = self.nearest_declarer_of_supers(c, owners, generic, depth, memo);
        memo.entry(c.into()).or_default().push((depth, r.clone()));
        r
    }

    /// `nearest_declarer_at` for a `c` that is none of `owners`, from its supertypes.
    fn nearest_declarer_of_supers(&mut self, c: &str, owners: &[Box<str>], generic: bool, depth: u32, memo: &mut super::fx::FxMap<Box<str>, Vec<(u32, Option<String>)>>) -> Option<String> {
        let sd = self.direct_supers_kept(c)?;
        let (supers, delegated) = (&sd.0, sd.1);
        let mut found: Option<String> = None;
        let (mut via_delegate, mut via_super, mut substituted) = (false, false, false);
        for (i, s) in supers.iter().enumerate() {
            let Ty::Class { fq: sfq, args, .. } = s else { return None };
            let is_delegated = i < 64 && delegated & (1 << i) != 0;
            // Delegation brings no member of `Any`.
            let has = |o: &str| !(is_delegated && o == "kotlin.Any");
            let lin = self.lin(sfq);
            if !lin.complete {
                return None;
            }
            let provides = lin.items.iter().any(|it| ty::fq_of(it).is_some_and(|x| owners.iter().any(|o| **o == *x && has(o))));
            if !provides {
                continue;
            }
            if is_delegated {
                via_delegate = true;
                continue;
            }
            // A supertype with type arguments: `c` has the member as a substitution override (along
            // one path only: which of two such lint names is not worked out).
            let subst = generic && !args.is_empty();
            if via_super && (subst || substituted) {
                return None;
            }
            via_super = true;
            substituted = subst;
            let near = if subst { c.to_string() } else { self.nearest_declarer_at(sfq, owners, generic, depth + 1, memo)? };
            match &found {
                None => found = Some(near),
                Some(x) if *x == near => {}
                Some(_) => return None,
            }
        }
        if via_delegate {
            return if via_super { None } else { Some(c.to_string()) };
        }
        match found {
            Some(x) => Some(x),
            None if owners.iter().any(|o| &**o == "kotlin.Any") => Some("kotlin.Any".to_string()),
            None => None,
        }
    }
}

/// A type with platform nullability read as not null.
fn platform_free(t: &Ty) -> Ty {
    match t {
        Ty::Class { fq, args, null, ext_fn, suspend_fn, flex_mut } => Ty::Class {
            fq: fq.clone(),
            args: args.iter().map(|a| TyArg { variance: a.variance, ty: platform_free(&a.ty) }).collect(),
            null: if *null == Null::Platform { Null::NotNull } else { *null },
            ext_fn: *ext_fn,
            suspend_fn: *suspend_fn,
            flex_mut: *flex_mut,
        },
        Ty::Param { name, null } => Ty::Param { name: name.clone(), null: if *null == Null::Platform { Null::NotNull } else { *null } },
        Ty::Unknown => Ty::Unknown,
    }
}
