//! What a name refers to, what type an expression has, which functions a call may mean, and what
//! a lambda is given.
//!
//! Overloads are not chosen as the compiler chooses them. A call's candidates are every function
//! it can mean by name, receiver and argument count (never fewer than the compiler considers),
//! and an answer is given only when all of them agree on it.

use super::stub::{flag, DeclKind};
use super::ty::{self, cls, subst, Env, Null, Ty};
use super::solve::Value;
use super::{name_str, Cls, Level, Local, Mem, Recv, Sem, Sig, SigKind, SParam, Why};
use crate::classpath as cp;
use crate::kotlin::{Soft, K, T};
use crate::rules::psi;
use std::rc::Rc;
use std::sync::Arc;

/// Set on a lambda's node in `busy` while its signature, not its type, is worked out.
const SIG_MARK: u32 = 1 << 31;

/// What a lambda gets from where it is passed.
#[derive(Debug, Default)]
pub struct LamSig {
    /// False: nothing below is known (the receiver in particular).
    pub known: bool,
    /// How many parameters the expected function type has (0 when no function type is expected).
    pub arity: usize,
    pub recv: Option<Ty>,
    pub params: Vec<Ty>,
}

/// What an unqualified name means as a value.
#[derive(Clone, Debug)]
pub enum Val {
    Local(Local),
    /// A property of an implicit receiver.
    Member(Mem),
    /// A declaration in the body of a local or anonymous class of this file: its node.
    NodeMember(u32),
    /// Top-level properties (or extension properties that apply), all the name can mean.
    Top(Vec<Arc<Sig>>),
    /// A class or object.
    Classifier(Box<str>),
    /// An enum entry of this class.
    EnumEntry(Box<str>),
    Package(String),
    Unknown(Why),
}

#[derive(Clone, Debug)]
pub struct Cand {
    pub sig: Arc<Sig>,
    pub env: Env,
    /// The receiver an extension was found applicable to (explicit or implicit).
    pub recv: Option<Ty>,
}

/// The getter behind the synthetic property `n` of a Java class: `getX()` of `x`, `isX()` itself.
fn java_getter_name(n: &str) -> Option<String> {
    match n.as_bytes() {
        [b'i', b's', c, ..] if c.is_ascii_uppercase() => Some(n.to_string()),
        [c, ..] if c.is_ascii_lowercase() => Some(format!("get{}{}", (*c as char).to_ascii_uppercase(), &n[1..])),
        _ => None,
    }
}

enum Tri<X> {
    Yes(X),
    No,
    Maybe,
}

#[derive(Debug)]
pub struct ArgShape {
    pub positional: usize,
    pub named: Vec<Box<str>>,
    pub trailing: bool,
}

impl ArgShape {
    fn count(&self) -> usize {
        self.positional + self.named.len() + self.trailing as usize
    }
}

#[derive(Debug, Clone)]
pub enum ArgPos {
    Trailing,
    Index(usize),
    Named(Box<str>),
}

pub(crate) enum Exp {
    None,
    Ty(Ty),
    Arg(u32, ArgPos),
    Unknown,
}

#[derive(Debug, PartialEq)]
enum Shape {
    Unknown,
    NotFn,
    Fn { arity: usize, recv: Option<Ty>, params: Vec<Ty> },
}

/// The arguments of a call as they are written, for whether a function refuses them.
struct Given {
    shape: ArgShape,
    /// How many type arguments are written.
    types: usize,
    args: Vec<Arg>,
}

struct Arg {
    e: u32,
    pos: ArgPos,
    /// A lambda, an anonymous function or a callable reference.
    function: bool,
    value: Value,
    not_null: bool,
    /// Not made of literals: its type is not one that the place it stands decides.
    exact: bool,
}

/// The one abstract function of a functional interface: its receiver, parameters and result.
type Sam = (Option<Ty>, Vec<Ty>, Ty);

/// Whether the type parameter `p` is in `t`.
pub(super) fn names_param(t: &Ty, p: &str) -> bool {
    match t {
        Ty::Param { name, .. } => **name == *p,
        Ty::Class { args, .. } => args.iter().any(|a| names_param(&a.ty, p)),
        Ty::Unknown => false,
    }
}

/// What an expression before a `.` is.
#[derive(Clone)]
pub enum Qual {
    Value,
    Class(Box<str>),
    Package(String),
    Unknown(Why),
}

impl<'a> Sem<'a> {
    // --- implicit receivers ---------------------------------------------------------------

    /// The members named `name` an implicit receiver has: resolved ones, declarations of a local
    /// or anonymous class (as nodes), and whether that is all of them.
    pub fn recv_members(&mut self, r: &Recv, name: &[u8]) -> (Vec<Mem>, Vec<u32>, bool) {
        let n = name_str(name);
        if let Ty::Class { .. } = &r.ty {
            let (mut m, complete) = self.members(&r.ty, n);
            if r.outer {
                m.retain(|m| m.sig.flags & flag::STATIC != 0);
            }
            return (m, Vec::new(), complete);
        }
        let Some(node) = r.node else { return (Vec::new(), Vec::new(), false) };
        let nodes = self.node_members(node, name);
        let (supers, mut complete) = self.node_supers(node);
        let mut mems = Vec::new();
        for s in supers {
            let (m, c) = self.members(&s, n);
            mems.extend(m);
            complete &= c;
        }
        let (any, c) = self.members(&cls("kotlin.Any"), n);
        mems.extend(any);
        complete &= c;
        if r.outer {
            // A constructor's parameters: the class has no instance yet.
            mems.retain(|m| m.sig.flags & flag::STATIC != 0);
            return (mems, Vec::new(), complete);
        }
        (mems, nodes, complete)
    }

    /// Drops the members of `r` the code at `at` cannot see: the private ones of a class of this
    /// file that is not around it, and protected ones ([`Self::sees_protected`]). The compiler goes
    /// on to an extension, or to a declaration further out. A call or property with its receiver
    /// written (`qualified`) can only be an extension: without one of the name the member stays, as
    /// the compiler's error names it.
    fn retain_reachable(&mut self, at: u32, name: &[u8], r: &Recv, qualified: Option<u32>, mems: &mut Vec<Mem>) {
        let private = |s: &Sig| s.decl.is_some() && s.member && s.flags & flag::PRIVATE != 0;
        let declared = |s: &Sig| s.member && s.flags & flag::PROTECTED != 0;
        // An `override` is as visible as what it overrides, where it does not say otherwise.
        let kinds: Vec<SigKind> = mems.iter().filter(|m| declared(&m.sig)).map(|m| m.sig.kind).collect();
        let protected = |s: &Sig| declared(s) || s.flags & flag::OVERRIDE != 0 && s.flags & (flag::PUBLIC | flag::INTERNAL) == 0 && kinds.contains(&s.kind);
        if !mems.iter().any(|m| private(&m.sig) || protected(&m.sig)) || qualified.is_some() && self.exts(name).0.is_empty() && self.member_exts(at, name).is_ok_and(|m| m.is_empty()) {
            return;
        }
        let f = self.f;
        let around: Vec<u32> = std::iter::successors(Some(at), |&n| f.tree.parent_of(n)).filter(|&n| matches!(f.tree.k(n), K::Class | K::ObjectDeclaration | K::EnumEntry)).collect();
        let on_super = qualified.is_some_and(|q| f.tree.k(q) == K::Super);
        // A companion's members are seen in the class it belongs to.
        let companion_of = ty::fq_of(&r.ty).and_then(|fq| self.companion_owner(fq));
        // The ones left out, which hide what they override: that is no member of `r` either.
        let mut hidden: Vec<Arc<Sig>> = Vec::new();
        mems.retain(|m| {
            let seen = if private(&m.sig) {
                // Not inherited: a subclass's instance does not have it, in the class itself either.
                let class = self.companion_owner(&m.sig.owner);
                ty::fq_of(&r.ty).is_none_or(|t| t == &*m.sig.owner) && around.iter().any(|&c| self.class_fq_of_node_str(c) == Some(class.unwrap_or(&m.sig.owner)))
            } else {
                // A Java class's package sees them too, and its protected field may have a public getter
                // that makes a property of the name (`URLConnection.url`).
                !protected(&m.sig) || m.sig.decl.is_none() && self.is_java(&m.sig.owner) || around.iter().any(|&c| companion_of.is_some_and(|class| self.node_inherits(c, class)) || self.sees_protected(c, &m.sig.owner, r, on_super))
            };
            let overridden = |h: &Arc<Sig>| h.owner != m.sig.owner && h.kind == m.sig.kind && h.recv == m.sig.recv && h.params.len() == m.sig.params.len() && h.params.iter().zip(&m.sig.params).all(|(x, y)| x.ty == y.ty);
            if !seen {
                hidden.push(m.sig.clone());
                return false;
            }
            !hidden.iter().any(overridden)
        });
    }

    /// The class the companion object `fq` belongs to.
    fn companion_owner<'n>(&mut self, fq: &'n str) -> Option<&'n str> {
        let companion = match self.class(fq)? {
            Cls::Proj(id) => self.w.decl(id).kind == DeclKind::Companion,
            Cls::Lib(l) => l.kind == cp::ClassKind::CompanionObject,
        };
        fq.rsplit_once('.').filter(|_| companion).map(|(class, _)| class)
    }

    /// Whether the class `c` sees what its superclass `owner` declares protected, on the receiver
    /// `r`: only on itself and its own subclasses, and on `super`. `true` where that cannot be told.
    fn sees_protected(&mut self, c: u32, owner: &str, r: &Recv, on_super: bool) -> bool {
        self.node_inherits(c, owner)
            && (on_super || r.node == Some(c) || self.class_fq_of_node_str(c).is_some_and(|fq| ty::fq_of(&r.ty).is_none_or(|t| self.inherits(t, fq))))
    }

    /// `inherits`, of a class-like node of this file.
    fn node_inherits(&mut self, c: u32, of: &str) -> bool {
        match self.class_fq_of_node_str(c) {
            Some(fq) => self.inherits(fq, of),
            None => {
                let (supers, complete) = self.node_supers(c);
                !complete || supers.iter().filter_map(ty::fq_of).any(|s| self.inherits(s, of))
            }
        }
    }

    /// Whether the class `fq` is `of` or below it, or may be.
    fn inherits(&mut self, fq: &str, of: &str) -> bool {
        let lin = self.lin(fq);
        fq == of || !lin.complete || lin.items.iter().any(|t| ty::fq_of(t) == Some(of))
    }

    fn inner_ext_names(&mut self) -> &Vec<Box<[u8]>> {
        if self.inner_exts.is_none() {
            let f = self.f;
            let mut v: Vec<Box<[u8]>> = Vec::new();
            for n in 0..f.tree.len() {
                if !matches!(f.tree.k(n), K::Fun | K::Property) || f.tree.parent_of(n) == Some(0) {
                    continue;
                }
                if super::stub::receiver_and_type(f, n).0.is_some() {
                    if let Some(nm) = f.name(n) {
                        v.push(name_str(nm).as_bytes().into());
                    }
                }
            }
            self.inner_exts = Some(v);
        }
        self.inner_exts.as_ref().unwrap()
    }

    /// The extensions named `name` the file's imports and package bring, and whether that is
    /// all an extension of that name can be here.
    fn exts(&mut self, name: &[u8]) -> (Arc<Vec<Arc<Sig>>>, bool) {
        self.exts_but(name, false)
    }

    /// `exts`; with `inner_elsewhere`, the caller looks for the extensions declared inside
    /// classes and functions itself (`member_exts`).
    fn exts_but(&mut self, name: &[u8], inner_elsewhere: bool) -> (Arc<Vec<Arc<Sig>>>, bool) {
        let n = name_str(name);
        let sc = self.scan_scopes(self.fs, n);
        let mut known = !(sc.unknown_explicit || sc.unknown_star);
        if !inner_elsewhere && self.inner_ext_names().iter().any(|x| &**x == n.as_bytes()) {
            known = false;
        }
        (sc.exts.clone(), known)
    }

    /// Whether the extension `sig` may apply to a receiver of type `t`: `ext_applies` does not
    /// rule it out.
    pub(super) fn ext_may_apply(&mut self, sig: &Sig, t: &Ty) -> bool {
        !matches!(self.ext_applies(sig, t), Tri::No)
    }

    fn ext_applies(&mut self, sig: &Sig, t: &Ty) -> Tri<Env> {
        let Some(recv) = &sig.recv else { return Tri::No };
        match recv {
            Ty::Param { name, .. } if sig.tparams.iter().any(|t| **t == **name) => {
                // `fun <C : Iterable<T>> C.onEach(…)` is not a candidate on a receiver that is
                // no `Iterable`.
                if matches!(t, Ty::Class { .. }) {
                    for (_, b) in sig.bounds.iter().filter(|(n, _)| **n == **name) {
                        if let Ty::Class { fq, .. } = b {
                            if &**fq != "kotlin.Any" && self.as_super(t, fq) == Err(()) {
                                return Tri::No;
                            }
                        }
                    }
                }
                let mut env = Env::new();
                if !matches!(t, Ty::Unknown) {
                    env.push((name.clone(), ty::with_null(t.clone(), Null::NotNull)));
                }
                Tri::Yes(env)
            }
            Ty::Class { fq, .. } => {
                if &**fq == "kotlin.Any" {
                    return Tri::Yes(Env::new());
                }
                if !matches!(t, Ty::Class { .. }) {
                    return Tri::Maybe;
                }
                match self.as_super(t, fq) {
                    Ok(Some(sup)) => {
                        let mut env = Env::new();
                        self.unify(recv, &sup, &sig.tparams, &mut env);
                        Tri::Yes(env)
                    }
                    Ok(None) => Tri::Maybe,
                    Err(()) => Tri::No,
                }
            }
            _ => Tri::Maybe,
        }
    }

    /// `ext_applies` for an implicit receiver. A local or anonymous class's `this` has no type
    /// here, but its supertypes do: an extension applies when it applies to one of them.
    fn recv_ext_applies(&mut self, sig: &Sig, r: &Recv) -> Tri<Env> {
        if r.outer {
            return Tri::No;
        }
        let (Ty::Unknown, Some(node)) = (&r.ty, r.node) else { return self.ext_applies(sig, &r.ty) };
        match &sig.recv {
            Some(Ty::Param { name, .. }) if sig.tparams.iter().any(|t| **t == **name) => return Tri::Yes(Env::new()),
            Some(Ty::Class { fq, null, .. }) if &**fq == "kotlin.Any" || (*null == Null::Nullable && &**fq == "kotlin.Any") => return Tri::Yes(Env::new()),
            Some(Ty::Class { .. }) => {}
            _ => return Tri::Maybe,
        }
        let (supers, complete) = self.node_supers(node);
        let mut any_maybe = !complete;
        let mut yes: Option<Env> = None;
        for s in &supers {
            match self.ext_applies(sig, s) {
                // Supertypes that bind the extension's parameters differently: not worked out.
                Tri::Yes(env) => match &yes {
                    None => yes = Some(env),
                    Some(e) if *e == env => {}
                    Some(_) => return Tri::Maybe,
                },
                Tri::Maybe => any_maybe = true,
                Tri::No => {}
            }
        }
        match yes {
            Some(env) if env.is_empty() || !any_maybe => Tri::Yes(env),
            Some(_) => Tri::Maybe,
            None if any_maybe => Tri::Maybe,
            None => Tri::No,
        }
    }

    /// Bind the type parameters `tparams` that `pat` mentions to what `actual` has in their place.
    fn unify(&mut self, pat: &Ty, actual: &Ty, tparams: &[Box<str>], env: &mut Env) {
        match pat {
            Ty::Param { name, .. } => {
                if tparams.iter().any(|t| **t == **name) && !env.iter().any(|(n, _)| n == name) && !matches!(actual, Ty::Unknown) {
                    env.push((name.clone(), actual.clone()));
                }
            }
            Ty::Class { fq, args, .. } => {
                let Ty::Class { .. } = actual else { return };
                let Ok(Some(Ty::Class { args: aargs, .. })) = self.as_super(actual, fq) else { return };
                for (p, a) in args.iter().zip(aargs.iter()) {
                    self.unify(&p.ty, &a.ty, tparams, env);
                }
            }
            Ty::Unknown => {}
        }
    }

    // --- names as values ------------------------------------------------------------------

    /// What an unqualified name used as a value refers to.
    pub fn resolve_value(&mut self, at: u32, name: &[u8]) -> Val {
        let same = name == self.f.text(at);
        if same {
            if let Some((v, owner)) = self.vals.get(&at) {
                if owner.is_some() {
                    self.last_owner = *owner;
                }
                return v.clone();
            }
        }
        let vague = self.vague;
        let v = self.resolve_value_inner(at, name);
        let owner = if matches!(v, Val::Member(_) | Val::NodeMember(_)) { self.last_owner } else { None };
        if same && self.cut >= self.busy.len() && self.vague == vague {
            self.vals.insert(at, (v.clone(), owner));
        }
        if self.trace.is_some() {
            let d = match &v {
                Val::Local(l) => format!("local {l:?}"),
                Val::Member(m) => format!("member {}.{}", m.sig.owner, m.sig.name),
                Val::NodeMember(n) => format!("member at node {n}"),
                Val::Top(s) => format!("top-level {}", s.iter().map(|s| format!("{}.{}", s.owner, s.name)).collect::<Vec<_>>().join(" | ")),
                Val::Classifier(c) => format!("class {c}"),
                Val::EnumEntry(..) => "enum entry".to_string(),
                Val::Package(p) => format!("package {p}"),
                Val::Unknown(w) => format!("unknown ({w:?})"),
            };
            self.tr(at, "name", &d);
        }
        v
    }

    fn resolve_value_inner(&mut self, at: u32, name: &[u8]) -> Val {
        let n = name_str(name);
        let mut cur = self.cursor(at);
        while let Some(l) = self.next_level(&mut cur, name) {
            match l {
                Level::Locals(ls) => {
                    if let Some(v) = ls.iter().find(|l| matches!(l, Local::Var(_) | Local::CtorParam(_) | Local::It(_) | Local::Field)) {
                        return Val::Local(*v);
                    }
                    if ls.iter().any(|l| matches!(l, Local::Class(_))) {
                        return Val::Unknown(self.why(Why::Unsupported));
                    }
                }
                // (A constructor's `val` in an initializer is the likely one all the same.)
                Level::Unknown(w) => return self.initializer_property(at, name).map_or(Val::Unknown(w), |p| Val::Local(Local::CtorParam(p))),
                Level::Recv(r) => {
                    let (mut mems, nodes, complete) = self.recv_members(&r, name);
                    self.retain_reachable(at, name, &r, None, &mut mems);
                    // Which receiver it is, for `flow`: the class itself or its companion (which
                    // comes after it); `flow` knows none of a superclass's companion.
                    let companion = cur.stage == 3;
                    let owner = (cur.supers == 0).then_some((cur.n, companion));
                    if let Some(&nd) = nodes.iter().find(|&&c| self.f.tree.k(c) != K::Fun) {
                        self.last_owner = owner;
                        return Val::NodeMember(nd);
                    }
                    if let Some(m) = mems.iter().find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none()) {
                        self.last_owner = owner;
                        return Val::Member(m.clone());
                    }
                    if mems.iter().any(|m| m.sig.kind == SigKind::Prop) {
                        return Val::Unknown(self.why(Why::Unsupported));
                    }
                    // A nested class, object or enum entry of the receiver's class. (Those of a
                    // superclass's companion are not in scope.)
                    if let (Ty::Class { fq, .. }, true) = (&r.ty, owner.is_some()) {
                        if let Some(v) = self.static_value(fq, n) {
                            return v;
                        }
                    }
                    if !complete && !self.ignore_unresolved_supers {
                        return Val::Unknown(self.why(Why::Supertype));
                    }
                    // `width` in `with(view) { … }` is `view.getWidth()`, not a `width` further out.
                    if self.may_be_java_property(&r, n) {
                        return Val::Unknown(self.why(Why::Unresolved));
                    }
                    let (exts, known) = self.exts(name);
                    if !known {
                        return Val::Unknown(self.why(Why::Import));
                    }
                    let mut found = Vec::new();
                    for e in exts.iter().filter(|e| e.kind == SigKind::Prop) {
                        match self.recv_ext_applies(e, &r) {
                            Tri::Yes(_) => found.push(e.clone()),
                            Tri::Maybe => return Val::Unknown(self.why(Why::Receiver)),
                            Tri::No => {}
                        }
                    }
                    if !found.is_empty() {
                        return Val::Top(found);
                    }
                }
                Level::File => {
                    let sc = self.scan_scopes(self.fs, n);
                    if sc.unknown_explicit {
                        return Val::Unknown(self.why(Why::Import));
                    }
                    for lvl in 0..4 {
                        if lvl == 2 && sc.unknown_star {
                            return Val::Unknown(self.why(Why::Import));
                        }
                        let props: Vec<Arc<Sig>> = sc.levels[lvl].iter().filter(|s| s.kind == SigKind::Prop && s.recv.is_none()).cloned().collect();
                        if !props.is_empty() {
                            return Val::Top(props);
                        }
                        if let Some(c) = &sc.classes[lvl] {
                            return Val::Classifier(c.clone());
                        }
                    }
                    if sc.unknown_star {
                        return Val::Unknown(self.why(Why::Import));
                    }
                    if self.w.has_package(n) {
                        return Val::Package(n.to_string());
                    }
                    return Val::Unknown(self.why(Why::Unresolved));
                }
            }
        }
        Val::Unknown(self.why(Why::Unresolved))
    }

    /// A nested classifier or enum entry `name` of the class `fq`, as a value.
    pub(crate) fn static_value(&mut self, fq: &str, name: &str) -> Option<Val> {
        match self.class(fq)? {
            Cls::Proj(id) => {
                let fsd = &self.w.files[id.0 as usize];
                for &k in &fsd.decls[id.1 as usize].children {
                    let d = &fsd.decls[k as usize];
                    if &*d.name != name {
                        continue;
                    }
                    if d.kind == DeclKind::EnumEntry {
                        return Some(Val::EnumEntry(fq.into()));
                    }
                    if d.kind.is_classifier() {
                        return Some(Val::Classifier(d.fq.clone()));
                    }
                }
                None
            }
            Cls::Lib(l) => {
                if l.enum_entries.iter().any(|e| &**e == name) {
                    return Some(Val::EnumEntry(fq.into()));
                }
                if l.nested.iter().any(|e| &**e == name) {
                    return Some(Val::Classifier(format!("{fq}.{name}").into()));
                }
                None
            }
        }
    }

    // --- types of expressions -------------------------------------------------------------

    pub fn type_of(&mut self, e: u32) -> Ty {
        if let Some(t) = self.types.get(&e) {
            return t.clone();
        }
        if self.cycle(e) {
            return Ty::Unknown;
        }
        let vague = self.vague;
        self.busy.push(e);
        let t = self.type_of_inner(e);
        self.busy.pop();
        self.c.stats.types += 1;
        if !matches!(t, Ty::Unknown) {
            self.c.stats.types_known += 1;
        }
        if self.trace.is_some() {
            self.tr(e, "type", &t);
        }
        if self.keep() && self.vague == vague {
            self.types.insert(e, t.clone());
        }
        t
    }

    fn type_of_inner(&mut self, e: u32) -> Ty {
        let f = self.f;
        match f.tree.k(e) {
            K::StringTemplate => cls("kotlin.String"),
            K::BoolConst => cls("kotlin.Boolean"),
            K::CharConst => cls("kotlin.Char"),
            K::IntConst | K::FloatConst => match super::stub::hint_of(f, e) {
                super::stub::Hint::Int => cls("kotlin.Int"),
                super::stub::Hint::Long => cls("kotlin.Long"),
                super::stub::Hint::Float => cls("kotlin.Float"),
                super::stub::Hint::Double => cls("kotlin.Double"),
                _ => Ty::Unknown,
            },
            K::Parenthesized | K::Labeled | K::Annotated => match f.tree.last_child(e) {
                Some(c) if psi::is_expression(f.tree.k(c)) => self.type_of(c),
                _ => Ty::Unknown,
            },
            K::NameRef => {
                let v = self.resolve_value(e, f.text(e));
                if !matches!(v, Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) | Val::Unknown(_)) && (self.may_be_smart_cast(e, f.text(e)) || self.stands_for_cast(&v, 0)) {
                    // The type the flow gives it there (`flow`), or unknown.
                    return match self.flow_ref(e) {
                        Some(Some(t)) => t,
                        Some(None) => self.val_type(&v),
                        None => Ty::Unknown,
                    };
                }
                self.val_type(&v)
            }
            K::This => {
                if f.tree.child(e, K::LabelQualifier).is_none() && self.may_be_smart_cast(e, b"this") {
                    return match self.flow_ref(e) {
                        Some(Some(t)) => t,
                        Some(None) => self.this_type(e),
                        None => Ty::Unknown,
                    };
                }
                self.this_type(e)
            }
            K::DotQualified | K::SafeQualified => {
                let mut kids = f.tree.children(e);
                let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return Ty::Unknown };
                let t = match f.tree.k(sel) {
                    K::Call => self.call_type(sel),
                    K::NameRef => self.selector_type(recv, sel),
                    _ => Ty::Unknown,
                };
                ty::nullable_if(t, f.tree.k(e) == K::SafeQualified)
            }
            K::Call => self.call_type(e),
            K::BinaryWithType => {
                let Some(tr) = f.tree.child(e, K::TypeReference) else { return Ty::Unknown };
                let t = self.type_of_ref(tr);
                ty::nullable_if(t, f.op_kind(e) == T::AsSafe)
            }
            K::IsExpr => cls("kotlin.Boolean"),
            // `X::class`: `KClass<X>`, for a class without type parameters (a generic one's is
            // `KClass<X<*>>`). On a value (`x::class`) it is `KClass<out T>`: not modelled.
            K::ClassLiteral => {
                let Some(recv) = f.tree.first_child(e) else { return Ty::Unknown };
                if !matches!(f.tree.k(recv), K::NameRef | K::DotQualified) {
                    return Ty::Unknown;
                }
                match self.qualifier(recv) {
                    Qual::Class(c) => match self.class(&c) {
                        Some(k) if self.class_tparams(&k).is_empty() => ty::cls_args("kotlin.reflect.KClass", vec![cls(&c)]),
                        _ => Ty::Unknown,
                    },
                    _ => Ty::Unknown,
                }
            }
            K::ObjectLiteral => {
                // An anonymous `object : SingleSuper(...) {}` with exactly one supertype and no
                // member overrides resolves cleanly to that supertype without masking overridden
                // member signatures or annotations.
                let Some(obj) = f.tree.child(e, K::ObjectDeclaration) else { return Ty::Unknown };
                let has_members = f.tree.child(obj, K::ClassBody).is_some_and(|b| {
                    f.tree.children(b).any(|c| matches!(f.tree.k(c), K::Fun | K::Property))
                });
                if has_members {
                    return Ty::Unknown;
                }
                let Some(list) = f.tree.child(obj, K::SuperTypeList) else { return Ty::Unknown };
                let mut entries = f.tree.children(list).filter(|&c| matches!(f.tree.k(c), K::SuperTypeCallEntry | K::SuperTypeEntry | K::DelegatedSuperTypeEntry));
                let (Some(only), None) = (entries.next(), entries.next()) else { return Ty::Unknown };
                let Some(tr) = f.tree.descendants(only).find(|&d| f.tree.k(d) == K::TypeReference) else { return Ty::Unknown };
                let ty = self.type_of_ref(tr);
                match ty {
                    Ty::Class { .. } => ty::with_null(ty, Null::NotNull),
                    _ => Ty::Unknown,
                }
            }
            K::Binary => self.binary_type(e),
            K::Prefix => match f.op_kind(e) {
                T::Excl => cls("kotlin.Boolean"),
                // `-1L`, `-1.5`: the literal's type.
                T::Minus | T::Plus => match f.tree.last_child(e) {
                    Some(c) if matches!(f.tree.k(c), K::IntConst | K::FloatConst) => self.type_of(c),
                    _ => Ty::Unknown,
                },
                _ => Ty::Unknown,
            },
            K::ArrayAccess => self.index_type(e),
            K::If => self.if_type(e),
            K::When => self.when_type(e),
            K::Try => self.try_type(e),
            K::Postfix => {
                if f.op_kind(e) == T::ExclExcl {
                    match f.tree.first_child(e) {
                        Some(c) => ty::with_null(self.type_of(c), Null::NotNull),
                        None => Ty::Unknown,
                    }
                } else {
                    Ty::Unknown
                }
            }
            _ => Ty::Unknown,
        }
    }

    fn binary_type(&mut self, e: u32) -> Ty {
        let f = self.f;
        let op = f.op_kind(e);
        match op {
            T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq | T::Lt | T::Gt | T::LtEq | T::GtEq | T::AndAnd | T::OrOr | T::In | T::NotIn => cls("kotlin.Boolean"),
            T::Plus => {
                // `String + anything` is a String: `String.plus(Any?)` is a member, and wins.
                let Some(l) = f.tree.first_child(e) else { return Ty::Unknown };
                let lt = self.type_of(l);
                if ty::is_class(&lt, "kotlin.String") && !matches!(lt, Ty::Class { null: Null::Nullable | Null::Platform, .. }) {
                    cls("kotlin.String")
                } else {
                    // Reuse `lt`: asking again re-walks a long `a + b + c ...` chain once more per level
                    // (exponential) wherever depth cut off its answer and it was not kept.
                    self.arithmetic_type(e, Some(lt))
                }
            }
            T::Elvis => {
                let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
                let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return Ty::Unknown };
                self.elvis_type(l, r)
            }
            T::Minus | T::Mul | T::Div | T::Perc => self.arithmetic_type(e, None),
            T::Ident => self.range_infix_type(e),
            _ => Ty::Unknown,
        }
    }

    /// `a downTo b`, `a until b`, `p step n` of the standard library's integer and character
    /// ranges (`kotlin.ranges`, extensions): their progression or range type. Unknown for other
    /// infix calls, or where an extension of that name other than the library's is in scope.
    fn range_infix_type(&mut self, e: u32) -> Ty {
        let f = self.f;
        let name = f.op_text(e);
        if name == b"to" {
            let (exts, known) = self.exts(name);
            if !known || exts.iter().any(|s| s.decl.is_some() || (s.owner.as_ref() != "kotlin" && !s.owner.starts_with("kotlin."))) {
                return Ty::Unknown;
            }
            let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
            let (Some(l), Some(r), None) = (kids.next(), kids.next(), kids.next()) else { return Ty::Unknown };
            let lt = self.type_of(l);
            let rt = self.type_of(r);
            if matches!(lt, Ty::Unknown) || matches!(rt, Ty::Unknown) {
                return Ty::Unknown;
            }
            let (mems, complete) = self.members(&lt, "to");
            if !complete || !mems.is_empty() {
                return Ty::Unknown;
            }
            return Ty::Class {
                fq: "kotlin.Pair".into(),
                args: vec![
                    super::TyArg { variance: super::Variance::Inv, ty: lt },
                    super::TyArg { variance: super::Variance::Inv, ty: rt },
                ],
                null: Null::NotNull,
                ext_fn: false,
                suspend_fn: false,
                flex_mut: false,
            };
        }
        if !matches!(name, b"downTo" | b"until" | b"step") {
            return Ty::Unknown;
        }
        let (exts, known) = self.exts(name);
        if !known || exts.iter().any(|s| s.decl.is_some() || !s.owner.starts_with("kotlin.")) {
            return Ty::Unknown;
        }
        let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
        let (Some(l), Some(r), None) = (kids.next(), kids.next(), kids.next()) else { return Ty::Unknown };
        let kind = |t: &Ty| match t {
            Ty::Class { fq, args, null: Null::NotNull, .. } if args.is_empty() => match &**fq {
                "kotlin.Byte" | "kotlin.Short" | "kotlin.Int" => Some("Int"),
                "kotlin.Long" => Some("Long"),
                "kotlin.Char" => Some("Char"),
                "kotlin.ranges.IntProgression" | "kotlin.ranges.IntRange" => Some("IntP"),
                "kotlin.ranges.LongProgression" | "kotlin.ranges.LongRange" => Some("LongP"),
                "kotlin.ranges.CharProgression" | "kotlin.ranges.CharRange" => Some("CharP"),
                _ => None,
            },
            _ => None,
        };
        let (lt, rt) = (self.type_of(l), self.type_of(r));
        let (Some(a), Some(b)) = (kind(&lt), kind(&rt)) else { return Ty::Unknown };
        let elem = match (name, a, b) {
            (b"step", "IntP", "Int") => return cls("kotlin.ranges.IntProgression"),
            (b"step", "CharP", "Int") => return cls("kotlin.ranges.CharProgression"),
            (b"step", "LongP", "Long") => return cls("kotlin.ranges.LongProgression"),
            (b"step", ..) => return Ty::Unknown,
            (_, "Char", "Char") => "Char",
            (_, "Int", "Int") => "Int",
            (_, "Int" | "Long", "Int" | "Long") => "Long",
            _ => return Ty::Unknown,
        };
        if name == b"downTo" {
            cls(&format!("kotlin.ranges.{elem}Progression"))
        } else {
            cls(&format!("kotlin.ranges.{elem}Range"))
        }
    }

    /// `a + b`, `a - b`, `a * b`, `a / b`, `a % b` of two numbers: the built-in operator's type,
    /// the wider of `Int` (for `Byte` and `Short` too), `Long`, `Float` and `Double`. Unknown for
    /// other types (an `operator fun` of their own) and for literals alone, which take the type
    /// that is expected.
    fn arithmetic_type(&mut self, e: u32, left: Option<Ty>) -> Ty {
        let f = self.f;
        let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
        let (Some(l), Some(r), None) = (kids.next(), kids.next(), kids.next()) else { return Ty::Unknown };
        let literal = |n: u32| {
            let n = psi::deparenthesize(f, n);
            match f.tree.k(n) {
                K::IntConst => true,
                K::Prefix => f.tree.last_child(n).is_some_and(|c| f.tree.k(c) == K::IntConst),
                _ => false,
            }
        };
        if literal(l) && literal(r) {
            return Ty::Unknown;
        }
        const RANKS: [&str; 6] = ["kotlin.Byte", "kotlin.Short", "kotlin.Int", "kotlin.Long", "kotlin.Float", "kotlin.Double"];
        let mut rank = 2;
        let mut left = left;
        for n in [l, r] {
            let t = match left.take() {
                Some(t) if n == l => t,
                _ => self.type_of(n),
            };
            let Ty::Class { fq, args, null, .. } = &t else { return Ty::Unknown };
            if *null == Null::Nullable || !args.is_empty() {
                return Ty::Unknown;
            }
            let Some(i) = RANKS.iter().position(|x| *x == &**fq) else { return Ty::Unknown };
            rank = rank.max(i);
        }
        cls(RANKS[rank])
    }

    /// Whether a local variable was given its value by a name that may be smart cast
    /// (`val y = x`): it is smart cast with it.
    fn stands_for_cast(&mut self, v: &Val, depth: u32) -> bool {
        let Val::Local(Local::Var(n)) = v else { return false };
        let f = self.f;
        if depth > 4 || f.tree.k(*n) != K::Property || super::stub::receiver_and_type(f, *n).1.is_some() {
            return false;
        }
        let Some(i) = psi::initializer(f, *n) else { return false };
        let d = psi::deparenthesize(f, i);
        match f.tree.k(d) {
            K::NameRef => {
                if self.may_be_smart_cast(d, f.text(d)) {
                    return true;
                }
                let from = self.resolve_value(d, f.text(d));
                self.stands_for_cast(&from, depth + 1)
            }
            K::This => self.may_be_smart_cast(d, b"this"),
            _ => false,
        }
    }

    pub fn val_type(&mut self, v: &Val) -> Ty {
        match v {
            Val::Local(l) => self.local_type(*l),
            Val::Member(m) => {
                if matches!(m.sig.ret, Ty::Unknown) {
                    // A property of this file without a declared type: its initializer's.
                    if let Some(n) = self.node_of_sig(&m.sig) {
                        let t = self.own_body_type(n);
                        return ty::erase_params(&subst(&t, &m.env));
                    }
                }
                ty::erase_params(&subst(&m.sig.ret, &m.env))
            }
            Val::NodeMember(n) => match self.f.tree.k(*n) {
                K::Property | K::ValueParameter => self.local_type(Local::Var(*n)),
                _ => Ty::Unknown,
            },
            Val::Top(sigs) => {
                if let [one] = sigs.as_slice() {
                    if matches!(one.ret, Ty::Unknown) {
                        if let Some(n) = self.node_of_sig(one) {
                            let t = self.own_body_type(n);
                            return ty::erase_params(&t);
                        }
                    }
                }
                let first = ty::erase_params(&sigs[0].ret);
                if sigs.iter().all(|s| ty::erase_params(&s.ret) == first) {
                    first
                } else {
                    Ty::Unknown
                }
            }
            Val::Classifier(fq) => self.object_type(fq),
            Val::EnumEntry(fq) => cls(fq),
            Val::Package(_) | Val::Unknown(_) => Ty::Unknown,
        }
    }

    /// A class name used as a value: the object itself, or the class's companion.
    /// The type of `E.entries` for an enum class `E` (Kotlin 1.9's synthetic property, of Kotlin
    /// and Java enums): `kotlin.enums.EnumEntries<E>`. `None` where `fq` is not an enum class, the
    /// libraries have no `EnumEntries`, or its companion may have a member `entries` (an enum
    /// entry of that name is found before this).
    fn enum_entries_type(&mut self, fq: &str) -> Option<Ty> {
        let is_enum = match self.class(fq)? {
            Cls::Proj(id) => self.w.files[id.0 as usize].decls[id.1 as usize].kind == DeclKind::EnumClass,
            Cls::Lib(l) => l.kind == cp::ClassKind::EnumClass,
        };
        if !is_enum || self.class("kotlin.enums.EnumEntries").is_none() {
            return None;
        }
        let companion = self.object_type(fq);
        if !matches!(companion, Ty::Unknown) {
            let (mems, complete) = self.members(&companion, "entries");
            if !complete || !mems.is_empty() {
                return None;
            }
        }
        Some(ty::cls_args("kotlin.enums.EnumEntries", vec![cls(fq)]))
    }

    pub(crate) fn object_type(&mut self, fq: &str) -> Ty {
        match self.class(fq) {
            Some(Cls::Proj(id)) => {
                let fsd = &self.w.files[id.0 as usize];
                let d = &fsd.decls[id.1 as usize];
                if matches!(d.kind, DeclKind::Object | DeclKind::Companion) {
                    return cls(fq);
                }
                match d.children.iter().find(|&&k| fsd.decls[k as usize].kind == DeclKind::Companion) {
                    Some(&k) => cls(&fsd.decls[k as usize].fq),
                    None => Ty::Unknown,
                }
            }
            Some(Cls::Lib(l)) => {
                if matches!(l.kind, cp::ClassKind::Object | cp::ClassKind::CompanionObject) {
                    return cls(fq);
                }
                match &l.companion {
                    Some(c) => cls(&format!("{fq}.{c}")),
                    None => Ty::Unknown,
                }
            }
            None => Ty::Unknown,
        }
    }

    pub(crate) fn is_interface(&mut self, fq: &str) -> bool {
        match self.class(fq) {
            Some(Cls::Proj(id)) => self.w.decl(id).kind == DeclKind::Interface,
            Some(Cls::Lib(l)) => l.kind == cp::ClassKind::Interface,
            None => false,
        }
    }

    /// Whether `Name(…)` cannot mean the class `fq`: an interface that is no SAM (`MutableStateFlow`,
    /// which a function of the same name stands in for) whose companion has no `invoke`.
    pub(crate) fn never_called(&mut self, fq: &str) -> bool {
        if !self.is_interface(fq) {
            return false;
        }
        let me = self.self_type(fq);
        if !matches!(self.sam_of(&me), Some(None)) {
            return false;
        }
        match self.object_type(fq) {
            Ty::Unknown => true,
            companion => {
                let (mems, complete) = self.members(&companion, "invoke");
                let (exts, known) = self.exts(b"invoke");
                mems.is_empty() && complete && exts.is_empty() && known
            }
        }
    }

    pub fn local_type(&mut self, l: Local) -> Ty {
        let f = self.f;
        match l {
            Local::Var(n) | Local::CtorParam(n) => match f.tree.k(n) {
                K::Property => {
                    let (_, ty) = super::stub::receiver_and_type(f, n);
                    if let Some(t) = ty {
                        return self.type_of_ref(t);
                    }
                    if f.tree.child(n, K::PropertyDelegate).is_some() {
                        return Ty::Unknown;
                    }
                    match psi::initializer(f, n) {
                        Some(i) => {
                            // `val y = x` where `x` is smart cast: the variable has the declared
                            // type of `x`, and is smart cast as `x` is wherever it is read
                            // (`flow`).
                            let d = psi::deparenthesize(f, i);
                            match f.tree.k(d) {
                                K::NameRef => {
                                    // (Not through `type_of`: its guard against a cycle, `val a = b`
                                    // and `val b = a`, is kept here by hand.)
                                    if self.cycle(d) {
                                        return Ty::Unknown;
                                    }
                                    self.busy.push(d);
                                    let v = self.resolve_value(d, f.text(d));
                                    let t = self.val_type(&v);
                                    self.busy.pop();
                                    t
                                }
                                K::This if f.tree.child(d, K::LabelQualifier).is_none() => self.this_type(d),
                                _ => self.type_of(i),
                            }
                        }
                        None => Ty::Unknown,
                    }
                }
                K::ValueParameter => {
                    if let Some(t) = f.tree.child(n, K::TypeReference) {
                        if f.has_modifier(n, crate::kotlin::Soft::Vararg) {
                            return Ty::Unknown;
                        }
                        return self.type_of_ref(t);
                    }
                    let Some(owner) = f.tree.parent_of(n) else { return Ty::Unknown };
                    match f.tree.k(owner) {
                        K::ValueParameterList => {
                            let Some(lit) = f.tree.parent_of(owner) else { return Ty::Unknown };
                            if f.tree.k(lit) != K::FunctionLiteral {
                                return Ty::Unknown;
                            }
                            let idx = f.tree.children(owner).filter(|&c| f.tree.k(c) == K::ValueParameter).position(|c| c == n);
                            let lambda = f.tree.parent_of(lit).unwrap_or(lit);
                            let sig = self.lambda_sig(lambda);
                            match idx {
                                Some(i) if sig.known => sig.params.get(i).cloned().unwrap_or(Ty::Unknown),
                                _ => Ty::Unknown,
                            }
                        }
                        K::For => {
                            let Some(range) = f.tree.child(owner, K::LoopRange).and_then(|r| f.tree.first_child(r)) else { return Ty::Unknown };
                            let rt = self.type_of(range);
                            self.element_type(&rt)
                        }
                        _ => Ty::Unknown,
                    }
                }
                K::DestructuringEntry => match f.tree.child(n, K::TypeReference) {
                    Some(t) => self.type_of_ref(t),
                    None => self.component_type(n),
                },
                _ => Ty::Unknown,
            },
            Local::It(lambda) => {
                let sig = self.lambda_sig(lambda);
                if sig.known {
                    sig.params.first().cloned().unwrap_or(Ty::Unknown)
                } else {
                    Ty::Unknown
                }
            }
            Local::Fun(_) | Local::Class(_) | Local::Field => Ty::Unknown,
        }
    }

    /// The type of a variable of `val (a, b) = value`: what the `componentN` of `value`'s class
    /// returns, where that is a member that is declared. Those the compiler makes for a data class
    /// of the project, and extensions (`List`'s), are left unknown.
    fn component_type(&mut self, entry: u32) -> Ty {
        let f = self.f;
        let Some(value) = psi::destructured(f, entry) else { return Ty::Unknown };
        let Some(i) = f.tree.parent_of(entry).and_then(|d| f.tree.children(d).filter(|&c| f.tree.k(c) == K::DestructuringEntry).position(|c| c == entry)) else { return Ty::Unknown };
        let t = self.type_of(value);
        if !matches!(t, Ty::Class { null: Null::NotNull, .. }) {
            return Ty::Unknown;
        }
        let (mems, complete) = self.members(&t, &format!("component{}", i + 1));
        match mems.as_slice() {
            [m] if complete && m.sig.kind == SigKind::Fun && m.sig.recv.is_none() && m.sig.params.is_empty() && m.sig.tparams.is_empty() => ty::subst(&m.sig.ret, &m.env),
            _ => Ty::Unknown,
        }
    }

    /// What iterating over a value of this type yields, for the types that say so themselves.
    fn element_type(&mut self, t: &Ty) -> Ty {
        if !matches!(t, Ty::Class { null: Null::NotNull, .. }) {
            return Ty::Unknown;
        }
        if let Ty::Class { fq, args, .. } = t {
            if &**fq == "kotlin.Array" {
                return args.first().map(|a| ty::erase_params(&a.ty)).unwrap_or(Ty::Unknown);
            }
        }
        match self.as_super(t, "kotlin.collections.Iterable") {
            Ok(Some(Ty::Class { args, .. })) => args.first().map(|a| ty::erase_params(&a.ty)).unwrap_or(Ty::Unknown),
            _ => Ty::Unknown,
        }
    }

    /// The type of `this` (unlabelled) at a place.
    pub fn this_type(&mut self, at: u32) -> Ty {
        if let Some(q) = self.f.tree.child(at, K::LabelQualifier) {
            return self.labelled_this(at, q);
        }
        let mut cur = self.recv_cursor(at);
        // A name no declaration has: only the receivers are of interest.
        while let Some(l) = self.next_level(&mut cur, b"\0this") {
            match l {
                Level::Recv(r) => return r.ty,
                Level::Unknown(_) => return Ty::Unknown,
                Level::File => return Ty::Unknown,
                Level::Locals(_) => {}
            }
        }
        Ty::Unknown
    }

    /// `this@Label`: the class around named so. A function or a lambda of that name nearer than
    /// the class has the label instead, and its receiver is not worked out here.
    fn labelled_this(&mut self, at: u32, q: u32) -> Ty {
        let f = self.f;
        let label = name_str(f.text(q).strip_prefix(b"@").unwrap_or(f.text(q)));
        let mut p = f.tree.parent_of(at);
        // The outermost lambda seen so far on the way up.
        let mut lambda: Option<u32> = None;
        while let Some(a) = p {
            p = f.tree.parent_of(a);
            match f.tree.k(a) {
                K::Class | K::ObjectDeclaration | K::EnumEntry if f.name(a).map(name_str) == Some(label) => return self.class_recv(a).ty,
                K::Fun if f.name(a).map(name_str) == Some(label) => return Ty::Unknown,
                K::Lambda => lambda = Some(a),
                K::Labeled => {
                    let t = f.text(a);
                    if t.len() > label.len() && t.starts_with(label.as_bytes()) && t[label.len()] == b'@' {
                        // `label@{ … this@label … }`: that lambda's receiver.
                        return match f.tree.last_child(a).filter(|&l| f.tree.k(l) == K::Lambda && Some(l) == lambda) {
                            Some(l) => self.lambda_recv_of(l),
                            None => Ty::Unknown,
                        };
                    }
                }
                K::Call => {
                    // `name { this@name }`: the lambda takes the name of the function it is passed to.
                    if let Some(callee) = f.tree.first_child(a) {
                        let t = f.text(callee);
                        let last = t.rsplit(|&b| b == b'.').next().unwrap_or(t);
                        if name_str(last) == label {
                            return match lambda {
                                Some(l) if f.tree.k(callee) == K::NameRef && f.tree.parent_of(l).is_some_and(|lp| f.tree.k(lp) == K::LambdaArgument || f.tree.k(lp) == K::ValueArgument) => self.lambda_recv_of(l),
                                _ => Ty::Unknown,
                            };
                        }
                    }
                }
                _ => {}
            }
        }
        Ty::Unknown
    }

    /// The receiver a lambda is given, if it is known to have one.
    fn lambda_recv_of(&mut self, lambda: u32) -> Ty {
        let sig = self.lambda_sig(lambda);
        match (&sig.recv, sig.known) {
            (Some(r), true) => r.clone(),
            _ => Ty::Unknown,
        }
    }

    /// What an expression before a `.` is: a value, or the name of a class or a package.
    pub fn qualifier(&mut self, e: u32) -> Qual {
        let f = self.f;
        let k = f.tree.k(e);
        if !matches!(k, K::NameRef | K::DotQualified) {
            return Qual::Value;
        }
        if let Some(q) = self.quals.get(&e) {
            return q.clone();
        }
        let vague = self.vague;
        let q = match k {
            K::NameRef => match self.resolve_value(e, f.text(e)) {
                Val::Classifier(c) => Qual::Class(c),
                Val::Package(p) => Qual::Package(p),
                Val::Unknown(w) => Qual::Unknown(w),
                _ => Qual::Value,
            },
            K::DotQualified => {
                let mut kids = f.tree.children(e);
                let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return Qual::Value };
                if f.tree.k(r) != K::NameRef {
                    return Qual::Value;
                }
                let name = name_str(f.text(r));
                match self.qualifier(l) {
                    Qual::Package(p) => {
                        let fq = format!("{p}.{name}");
                        if self.class(&fq).is_some() {
                            Qual::Class(fq.into())
                        } else if self.w.has_package(&fq) {
                            Qual::Package(fq)
                        } else if !self.w.top_level(&p, name).is_empty() || !self.lib_top_any(&p, name) {
                            // A top-level property, or nothing known: a value either way.
                            Qual::Value
                        } else {
                            Qual::Value
                        }
                    }
                    Qual::Class(c) => match self.static_value(&c, name) {
                        Some(Val::Classifier(n)) => Qual::Class(n),
                        _ => Qual::Value,
                    },
                    Qual::Unknown(w) => Qual::Unknown(w),
                    Qual::Value => Qual::Value,
                }
            }
            _ => Qual::Value,
        };
        if self.cut >= self.busy.len() && self.vague == vague {
            self.quals.insert(e, q.clone());
        }
        q
    }

    fn lib_top_any(&mut self, package: &str, name: &str) -> bool {
        !self.lib_top(package, name).is_empty()
    }

    /// The Java getter `recv.name` reads (`getName()`, or `isName()` for `isName`), on a value
    /// receiver. `Ok(None)`: it reads something else (a property, a static, a package member).
    pub fn java_getter(&mut self, recv: u32, sel: u32) -> Result<Option<Cand>, Why> {
        if let Some(r) = self.getters.get(&(recv, sel)) {
            return r.clone();
        }
        let vague = self.vague;
        let r = self.java_getter_inner(recv, sel);
        if self.cut >= self.busy.len() && self.vague == vague {
            self.getters.insert((recv, sel), r.clone());
        }
        r
    }

    fn java_getter_inner(&mut self, recv: u32, sel: u32) -> Result<Option<Cand>, Why> {
        let f = self.f;
        let n = name_str(f.text(sel));
        let Some(getter) = java_getter_name(n) else { return Ok(None) };
        match self.qualifier(recv) {
            Qual::Unknown(w) => return Err(w),
            Qual::Package(_) | Qual::Class(_) => return Ok(None),
            Qual::Value => {}
        }
        let t = match self.type_of(recv) {
            Ty::Unknown => return Err(self.why(Why::Receiver)),
            t => t,
        };
        let (mems, complete) = self.members(&t, n);
        if mems.iter().any(|m| m.sig.kind == SigKind::Prop) {
            return Ok(None);
        }
        if !complete {
            return Err(self.why(Why::Supertype));
        }
        let (gm, complete) = self.members(&t, &getter);
        if !complete {
            return Err(self.why(Why::Supertype));
        }
        let Some(g) = gm.into_iter().find(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty() && m.sig.decl.is_none() && m.sig.flags & flag::STATIC == 0) else { return Ok(None) };
        if !self.is_java(&g.sig.owner) {
            return Ok(None);
        }
        Ok(Some(Cand { sig: g.sig, env: g.env, recv: Some(t) }))
    }

    /// The Java setter an assignment to `recv.name` calls (Kotlin's synthetic property), given
    /// `name`. `Ok(None)`: it is not one.
    pub fn java_setter(&mut self, recv: u32, sel: u32) -> Result<Option<Cand>, Why> {
        match self.qualifier(recv) {
            Qual::Unknown(w) => return Err(w),
            Qual::Package(_) | Qual::Class(_) => return Ok(None),
            Qual::Value => {}
        }
        let t = match self.type_of(recv) {
            Ty::Unknown => return Err(self.why(Why::Receiver)),
            t => t,
        };
        let n = name_str(self.f.text(sel)).to_string();
        self.java_accessor_of(&t, &n, true)
    }

    /// The Java getter (or, with `set`, setter) an unqualified `name` at `at` reaches through
    /// an implicit receiver (`apply { name = x }`). `None`: it is not one, or not known.
    pub fn implicit_java_accessor(&mut self, at: u32, set: bool) -> Option<Cand> {
        let name: Box<[u8]> = self.f.text(at).into();
        let n = name_str(&name).to_string();
        let mut cur = self.cursor(at);
        while let Some(l) = self.next_level(&mut cur, &name) {
            match l {
                Level::Locals(ls) => {
                    if !ls.is_empty() {
                        return None;
                    }
                }
                Level::Unknown(_) | Level::File => return None,
                Level::Recv(r) if r.outer => {}
                Level::Recv(r) => {
                    let (mems, nodes, complete) = self.recv_members(&r, &name);
                    if !mems.is_empty() || !nodes.is_empty() || !complete {
                        return None;
                    }
                    if let Ty::Class { .. } = &r.ty {
                        match self.java_accessor_of(&r.ty, &n, set) {
                            Ok(Some(c)) => return Some(c),
                            Ok(None) => {}
                            Err(_) => return None,
                        }
                    } else {
                        return None;
                    }
                }
            }
        }
        None
    }

    /// Whether `n`, no declared property of the implicit receiver `r`, is or may be a synthetic
    /// one: a getter that Java declares, or that overrides one that may be Java's.
    fn may_be_java_property(&mut self, r: &Recv, n: &str) -> bool {
        let Some(getter) = java_getter_name(n) else { return false };
        let (getters, nodes, complete) = self.recv_members(r, getter.as_bytes());
        !complete && !self.ignore_unresolved_supers
            || nodes.iter().any(|&g| self.f.tree.k(g) == K::Fun && self.f.has_modifier(g, Soft::Override))
            || getters.iter().any(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty() && m.sig.flags & flag::STATIC == 0 && (m.sig.flags & flag::OVERRIDE != 0 || self.is_java(&m.sig.owner)))
    }

    /// The Java accessor of the synthetic property `n` on `t`: the getter (`getX()`, `isX()`),
    /// or with `set` the setter `setX(v)` of a property that has a getter.
    fn java_accessor_of(&mut self, t: &Ty, n: &str, set: bool) -> Result<Option<Cand>, Why> {
        let Some(getter) = java_getter_name(n) else { return Ok(None) };
        let (mems, complete) = self.members(t, n);
        if mems.iter().any(|m| m.sig.kind == SigKind::Prop) {
            return Ok(None);
        }
        if !complete {
            return Err(self.why(Why::Supertype));
        }
        let java_fun = |m: &Mem, params: usize| m.sig.kind == SigKind::Fun && m.sig.params.len() == params && m.sig.decl.is_none() && m.sig.flags & flag::STATIC == 0;
        let (gm, complete) = self.members(t, &getter);
        if !complete {
            return Err(self.why(Why::Supertype));
        }
        let Some(g) = gm.into_iter().find(|m| java_fun(m, 0)) else { return Ok(None) };
        if !self.is_java(&g.sig.owner) {
            return Ok(None);
        }
        if !set {
            return Ok(Some(Cand { sig: g.sig, env: g.env, recv: Some(t.clone()) }));
        }
        let base = if getter.starts_with("is") { &getter[2..] } else { &getter[3..] };
        let (sm, complete) = self.members(t, &format!("set{base}"));
        if !complete {
            return Err(self.why(Why::Supertype));
        }
        let mut setters = sm.into_iter().filter(|m| java_fun(m, 1));
        let (Some(s), None) = (setters.next(), setters.next()) else { return Ok(None) };
        if !self.is_java(&s.sig.owner) {
            return Ok(None);
        }
        Ok(Some(Cand { sig: s.sig, env: s.env, recv: Some(t.clone()) }))
    }

    /// Whether `name(…)` on a `t` without a member of that name may be of the Java getter's property
    /// `name` (`deque.first()`, of `getFirst()`): an extension `invoke` in scope is of its type. The
    /// compiler takes that before an extension `name`.
    fn may_invoke_accessor(&mut self, t: &Ty, n: &str) -> bool {
        let (exts, _) = self.exts(b"invoke");
        // The standard library's is of a `DeepRecursiveFunction`.
        let invokes: Vec<&Arc<Sig>> = exts.iter().filter(|e| e.kind == SigKind::Fun && !e.owner.starts_with("kotlin")).collect();
        if invokes.is_empty() {
            return false;
        }
        let Ok(Some(getter)) = self.java_accessor_of(t, n, false) else { return false };
        let t = ty::erase_params(&subst(&getter.sig.ret, &getter.env));
        invokes.iter().any(|e| !matches!(self.ext_applies(e, &t), Tri::No))
    }

    /// The type of `recv.name`.
    fn selector_type(&mut self, recv: u32, sel: u32) -> Ty {
        let f = self.f;
        let name = f.text(sel);
        let n = name_str(name);
        let t = match self.qualifier(recv) {
            Qual::Unknown(_) => return Ty::Unknown,
            Qual::Package(p) => {
                let mut sigs: Vec<Arc<Sig>> = Vec::new();
                self.package_callables(self.fs, &p, n, &mut sigs);
                sigs.retain(|s| s.kind == SigKind::Prop && s.recv.is_none());
                if sigs.is_empty() {
                    return Ty::Unknown;
                }
                return self.val_type(&Val::Top(sigs));
            }
            Qual::Class(c) => {
                match self.static_value(&c, n) {
                    Some(Val::EnumEntry(fq)) => return cls(&fq),
                    Some(Val::Classifier(fq)) => return self.object_type(&fq),
                    _ => {}
                }
                if n == "entries" {
                    if let Some(t) = self.enum_entries_type(&c) {
                        return t;
                    }
                }
                // A member of the object or companion, or a Java static field.
                if let Some(Cls::Lib(l)) = self.class(&c) {
                    if l.origin == cp::Origin::Java {
                        let own = self.own_members(&Cls::Lib(l), n);
                        let statics: Vec<&Arc<Sig>> = own.iter().filter(|s| s.kind == SigKind::Prop && s.flags & flag::STATIC != 0).collect();
                        return match statics.as_slice() {
                            [one] => ty::erase_params(&one.ret),
                            _ => Ty::Unknown,
                        };
                    }
                }
                self.object_type(&c)
            }
            Qual::Value => self.type_of(recv),
        };
        if matches!(t, Ty::Unknown) {
            self.why(Why::Receiver);
            return Ty::Unknown;
        }
        let (mut mems, complete) = self.members(&t, n);
        self.retain_reachable(recv, name, &Recv { ty: t.clone(), node: None, outer: false }, Some(recv), &mut mems);
        let props: Vec<Mem> = mems.iter().filter(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0).cloned().collect();
        if let Some(first) = props.first() {
            // The most derived declaration comes first; overrides may only narrow the type.
            return self.val_type(&Val::Member(first.clone()));
        }
        if !complete {
            self.why(Why::Supertype);
            return Ty::Unknown;
        }
        // A Java getter read as a property: `x.name` for `getName()`.
        if let Some(c) = name.first().filter(|c| c.is_ascii_lowercase()) {
            let getter = format!("get{}{}", (*c as char).to_ascii_uppercase(), &n[1..]);
            let (gm, _) = self.members(&t, &getter);
            let getters: Vec<&Mem> = gm.iter().filter(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty() && m.sig.decl.is_none() && m.sig.flags & flag::STATIC == 0).collect();
            if let Some(g) = getters.first() {
                if self.is_java(&g.sig.owner) {
                    // The project's override of it, where there is one, may narrow the type (not an `int`).
                    let narrows = !matches!(&g.sig.ret, Ty::Class { fq, null: Null::NotNull, .. } if super::flow::FINAL_BUILTINS.contains(&&**fq));
                    let read = gm.iter().find(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty()).filter(|m| narrows && m.sig.decl.is_some());
                    let g = read.unwrap_or(g);
                    return ty::erase_params(&subst(&g.sig.ret, &g.env));
                }
            }
        }
        let (exts, known) = self.exts(name);
        if !known {
            self.why(Why::Import);
            return Ty::Unknown;
        }
        let mut out: Option<Ty> = None;
        for e in exts.iter().filter(|e| e.kind == SigKind::Prop) {
            match self.ext_applies(e, &t) {
                Tri::Yes(env) => {
                    let rt = ty::erase_params(&subst(&e.ret, &env));
                    match &out {
                        None => out = Some(rt),
                        Some(o) if *o == rt => {}
                        Some(_) => return Ty::Unknown,
                    }
                }
                Tri::Maybe => return Ty::Unknown,
                Tri::No => {}
            }
        }
        // A member extension property of an implicit receiver could be meant instead; such
        // properties are rare enough that this is not looked into, only refused.
        match out {
            Some(t) if self.member_exts(sel, name).is_ok_and(|v| v.is_empty()) => t,
            _ => Ty::Unknown,
        }
    }

    /// The Kotlin properties `recv.name` reads (as `selector_type` finds them): the members of
    /// the receiver's type of that name, the one read first and those it overrides after it; or
    /// the top-level or extension properties it can mean. Empty: not a Kotlin property (a Java
    /// field or getter, a class, an enum entry). `Err`: not known.
    pub fn selector_props(&mut self, recv: u32, sel: u32) -> Result<Vec<Arc<Sig>>, Why> {
        let f = self.f;
        let name = f.text(sel);
        let n = name_str(name);
        let t = match self.qualifier(recv) {
            Qual::Unknown(w) => return Err(w),
            Qual::Package(p) => {
                let mut sigs: Vec<Arc<Sig>> = Vec::new();
                self.package_callables(self.fs, &p, n, &mut sigs);
                sigs.retain(|s| s.kind == SigKind::Prop && s.recv.is_none());
                return Ok(sigs);
            }
            Qual::Class(c) => {
                if self.static_value(&c, n).is_some() || self.is_java(&c) {
                    return Ok(Vec::new());
                }
                self.object_type(&c)
            }
            Qual::Value => self.type_of(recv),
        };
        if matches!(t, Ty::Unknown) {
            return Err(self.why(Why::Receiver));
        }
        let (mut mems, complete) = self.members(&t, n);
        self.retain_reachable(recv, name, &Recv { ty: t.clone(), node: None, outer: false }, Some(recv), &mut mems);
        let props: Vec<Arc<Sig>> = mems.iter().filter(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0).map(|m| m.sig.clone()).collect();
        if !props.is_empty() {
            if !complete {
                return Err(self.why(Why::Supertype));
            }
            return Ok(props);
        }
        if !complete {
            return Err(self.why(Why::Supertype));
        }
        if mems.iter().any(|m| m.sig.kind == SigKind::Prop) {
            return Err(self.why(Why::Unsupported));
        }
        // A Java getter read as a property.
        if let Some(c) = name.first().filter(|c| c.is_ascii_lowercase()) {
            let getter = format!("get{}{}", (*c as char).to_ascii_uppercase(), &n[1..]);
            let (gm, _) = self.members(&t, &getter);
            if gm.iter().any(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty() && m.sig.decl.is_none() && m.sig.flags & flag::STATIC == 0) {
                return Err(self.why(Why::Unsupported));
            }
        }
        let (exts, known) = self.exts(name);
        if !known {
            return Err(self.why(Why::Import));
        }
        let mut out = Vec::new();
        for e in exts.iter().filter(|e| e.kind == SigKind::Prop) {
            match self.ext_applies(e, &t) {
                Tri::Yes(_) => out.push(e.clone()),
                Tri::Maybe => return Err(self.why(Why::Unsupported)),
                Tri::No => {}
            }
        }
        if !out.is_empty() && !self.member_exts(sel, name).is_ok_and(|v| v.is_empty()) {
            return Err(self.why(Why::Unsupported));
        }
        Ok(out)
    }

    pub(crate) fn is_java(&mut self, fq: &str) -> bool {
        matches!(self.class(fq), Some(Cls::Lib(l)) if l.origin == cp::Origin::Java)
    }

    /// Extensions named `name` that are members of the implicit receivers around `at` (a DSL
    /// scope's `Modifier.weight`): they come before imported extensions. `Err` when a receiver
    /// around is unknown.
    pub(crate) fn member_exts(&mut self, at: u32, name: &[u8]) -> Result<Vec<Mem>, Why> {
        let mut out = Vec::new();
        let n = name_str(name);
        let has_local_ext = self.inner_ext_names().iter().any(|x| &**x == n.as_bytes());
        let mut cur = if has_local_ext { self.cursor(at) } else { self.recv_cursor(at) };
        while let Some(l) = self.next_level(&mut cur, name) {
            match l {
                Level::Locals(ls) => {
                    for l in ls {
                        if let Local::Fun(n) = l {
                            if super::stub::receiver_and_type(self.f, n).0.is_some() {
                                return Err(self.why(Why::Unsupported));
                            }
                        }
                    }
                }
                Level::Unknown(w) => return Err(w),
                Level::Recv(r) => {
                    let (mems, nodes, complete) = self.recv_members(&r, name);
                    for n in nodes {
                        if super::stub::receiver_and_type(self.f, n).0.is_some() {
                            return Err(self.why(Why::Unsupported));
                        }
                    }
                    let exts: Vec<Mem> = mems.into_iter().filter(|m| m.sig.recv.is_some()).collect();
                    if exts.is_empty() && !complete && !self.ignore_unresolved_supers {
                        return Err(self.why(Why::Supertype));
                    }
                    out.extend(exts);
                }
                Level::File => break,
            }
        }
        Ok(out)
    }

    /// The extension functions named `name` a call `r.name(…)` on a receiver of type `t` can
    /// mean: the imported ones and the members of the implicit receivers around. `Err` when
    /// they cannot all be told.
    pub(crate) fn receiver_exts(&mut self, call: u32, name: &[u8], t: &Ty) -> Result<Vec<Cand>, Why> {
        let (exts, known) = self.exts_but(name, true);
        if !known {
            return Err(self.why(Why::Import));
        }
        let mexts = self.member_exts(call, name)?;
        let mut out = Vec::new();
        for e in exts.iter() {
            if e.kind != SigKind::Fun {
                continue;
            }
            match self.ext_applies(e, t) {
                Tri::Yes(env) => out.push(Cand { sig: e.clone(), env, recv: Some(t.clone()) }),
                Tri::Maybe => return Err(self.why(Why::Receiver)),
                Tri::No => {}
            }
        }
        for m in mexts {
            if m.sig.kind != SigKind::Fun {
                continue;
            }
            match self.ext_applies(&m.sig, t) {
                Tri::Yes(mut env) => {
                    env.extend(m.env);
                    out.push(Cand { sig: m.sig, env, recv: Some(t.clone()) });
                }
                Tri::Maybe => return Err(self.why(Why::Receiver)),
                Tri::No => {}
            }
        }
        Ok(out)
    }

    // --- calls ----------------------------------------------------------------------------

    pub fn arg_shape(&self, call: u32) -> ArgShape {
        let f = self.f;
        let mut s = ArgShape { positional: 0, named: Vec::new(), trailing: f.tree.child(call, K::LambdaArgument).is_some() };
        for a in psi::value_args(f, call) {
            match f.tree.child(a, K::ValueArgumentName) {
                Some(n) => s.named.push(name_str(f.text(n)).into()),
                None => s.positional += 1,
            }
        }
        s
    }

    pub(crate) fn fits(&mut self, sig: &Sig, a: &ArgShape) -> bool {
        let given = a.count();
        let vararg = sig.params.iter().any(|p| p.vararg);
        if !vararg && given > sig.params.len() {
            return false;
        }
        if given < sig.params.iter().filter(|p| !p.has_default && !p.vararg).count() {
            return false;
        }
        // Java parameter names are not part of a call; Kotlin ones must exist. (A library's
        // top-level function is Kotlin's.)
        if sig.decl.is_some() || !sig.member {
            if a.named.iter().any(|n| !sig.params.iter().any(|p| p.name == *n)) {
                return false;
            }
            // Nor can one be called without a parameter it requires, however many are given.
            let unnamed = sig.params.iter().enumerate().filter(|(i, p)| !p.has_default && !p.vararg && !a.named.contains(&p.name) && !(a.trailing && i + 1 == sig.params.len())).count();
            if unnamed > a.positional {
                return false;
            }
        }
        if a.trailing {
            match sig.params.last() {
                None => return false,
                Some(p) => {
                    if let Ty::Class { fq, .. } = &p.ty {
                        if matches!(&**fq, "kotlin.String" | "kotlin.Int" | "kotlin.Long" | "kotlin.Boolean" | "kotlin.Float" | "kotlin.Double" | "kotlin.Char") {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    pub(crate) fn param_at<'s>(sig: &'s Sig, pos: &ArgPos) -> Option<&'s SParam> {
        match pos {
            ArgPos::Trailing => sig.params.last(),
            ArgPos::Named(n) => sig.params.iter().find(|p| p.name == *n),
            ArgPos::Index(i) => {
                if let Some(v) = sig.params.iter().position(|p| p.vararg) {
                    if v <= *i {
                        return sig.params.get(v);
                    }
                }
                sig.params.get(*i)
            }
        }
    }

    /// The constructors a class name can be called as.
    fn ctor_cands(&mut self, fq: &str, out: &mut Vec<Cand>) -> Result<(), Why> {
        let Some(c) = self.class(fq) else { return Err(self.why(Why::Library)) };
        let ctors = self.own_members(&c, "<init>");
        match &c {
            Cls::Proj(id) => {
                let d = self.w.decl(*id);
                match d.kind {
                    DeclKind::Class | DeclKind::EnumClass | DeclKind::AnnotationClass => {}
                    // `Name(…)` on an object or interface: `invoke`, or a SAM constructor.
                    _ => return Err(self.why(Why::Unsupported)),
                }
                if ctors.is_empty() {
                    let me = self.self_type(fq);
                    out.push(Cand { sig: Arc::new(Sig { name: "<init>".into(), kind: SigKind::Ctor, owner: fq.into(), member: true, recv: None, params: Vec::new(), ret: me, tparams: d.type_params.clone(), bounds: Vec::new(), flags: 0, decl: None }), env: Env::new(), recv: None });
                }
            }
            Cls::Lib(l) => {
                if !matches!(l.kind, cp::ClassKind::Class | cp::ClassKind::AnnotationClass | cp::ClassKind::EnumClass) {
                    return Err(self.why(Why::Unsupported));
                }
            }
        }
        out.extend(ctors.iter().map(|s| Cand { sig: s.clone(), env: Env::new(), recv: None }));
        Ok(())
    }

    /// A function-typed value called as a function.
    fn invoke_cand(&mut self, t: &Ty, name: &str) -> Option<Cand> {
        let (recv, params, ret) = ty::fn_parts(t)?;
        if recv.is_some() || matches!(t, Ty::Class { null: Null::Nullable, .. }) {
            return None;
        }
        Some(Cand {
            sig: Arc::new(Sig {
                name: name.into(),
                kind: SigKind::Fun,
                owner: "".into(),
                member: false,
                recv: None,
                params: params.into_iter().enumerate().map(|(i, p)| SParam { name: format!("p{i}").into(), ty: p.clone(), has_default: false, vararg: false, flags: 0 }).collect(),
                ret: ret.clone(),
                tparams: Vec::new(),
                bounds: Vec::new(),
                flags: flag::FN_INVOKE,
                decl: None,
            }),
            env: Env::new(),
            recv: None,
        })
    }

    /// What `value(…)` calls for a value of type `t`: the function type itself, or the `invoke`
    /// operators of its class (members and the extensions in scope).
    fn invoke_cands(&mut self, t: &Ty, name: &str, shape: &ArgShape) -> Result<Vec<Cand>, Why> {
        if ty::fn_parts(t).is_some() {
            return match self.invoke_cand(t, name) {
                Some(c) => Ok(vec![c]),
                None => Err(self.why(Why::Unsupported)),
            };
        }
        if !matches!(t, Ty::Class { null: Null::NotNull, .. }) {
            return Err(self.why(Why::Receiver));
        }
        let (mems, complete) = self.members(t, "invoke");
        if !complete {
            return Err(self.why(Why::Supertype));
        }
        let mut out: Vec<Cand> = Vec::new();
        for m in mems {
            if m.sig.kind != SigKind::Fun || m.sig.recv.is_some() {
                return Err(self.why(Why::Unsupported));
            }
            if self.fits(&m.sig, shape) {
                out.push(Cand { sig: m.sig, env: m.env, recv: None });
            }
        }
        let (exts, known) = self.exts(b"invoke");
        if !known {
            return Err(self.why(Why::Import));
        }
        for e in exts.iter().filter(|e| e.kind == SigKind::Fun) {
            match self.ext_applies(e, t) {
                Tri::Yes(env) => {
                    if self.fits(e, shape) {
                        out.push(Cand { sig: e.clone(), env, recv: Some(t.clone()) });
                    }
                }
                Tri::Maybe => return Err(self.why(Why::Receiver)),
                Tri::No => {}
            }
        }
        if out.is_empty() {
            return Err(self.why(Why::Unresolved));
        }
        Ok(out)
    }

    /// The candidates of `name(…)` where the members found by that name are properties only:
    /// the `invoke` of the property's type.
    fn property_invoke(&mut self, mems: &[Mem], name: &str, shape: &ArgShape) -> Result<Vec<Cand>, Why> {
        let mut t: Option<Ty> = None;
        for m in mems {
            if m.sig.kind != SigKind::Prop || m.sig.recv.is_some() {
                return Err(self.why(Why::Unsupported));
            }
            let mt = subst(&m.sig.ret, &m.env);
            match &t {
                None => t = Some(mt),
                Some(prev) if *prev == mt => {}
                Some(_) => return Err(self.why(Why::Unsupported)),
            }
        }
        match t {
            Some(t) => self.invoke_cands(&t, name, shape),
            None => Err(self.why(Why::Unsupported)),
        }
    }

    /// A local function's signature, from its node.
    fn local_fun_cand(&mut self, n: u32) -> Option<Cand> {
        let f = self.f;
        let (recv, ret) = super::stub::receiver_and_type(f, n);
        if recv.is_some() {
            return None;
        }
        let mut params = Vec::new();
        for p in psi::value_params(f, n) {
            let tref = f.tree.child(p, K::TypeReference);
            let t = match tref {
                Some(t) => self.type_of_ref(t),
                None => Ty::Unknown,
            };
            let mut flags = super::stub::param_flags(f, p);
            if flags & crate::classpath::param_flags::COMPOSABLE == 0 {
                if let Some(tr) = tref {
                    let pctx = self.node_ctx(tr);
                    if self.expands_to_composable_alias(f.text_str(tr), &pctx) {
                        flags |= crate::classpath::param_flags::COMPOSABLE;
                    }
                }
            }
            params.push(SParam { name: f.name(p).map(name_str).unwrap_or("").into(), ty: t, has_default: f.own_token(p, T::Eq).is_some(), vararg: f.has_modifier(p, crate::kotlin::Soft::Vararg), flags });
        }
        let ret = match ret {
            Some(t) => self.type_of_ref(t),
            None if psi::body_block(f, n).is_some() => cls("kotlin.Unit"),
            None => self.own_body_type(n),
        };
        let tparams = match f.tree.child(n, K::TypeParameterList) {
            Some(l) => f.tree.children(l).filter_map(|c| f.name(c)).map(|b| name_str(b).into()).collect(),
            None => Vec::new(),
        };
        Some(Cand { sig: Arc::new(Sig { name: f.name(n).map(name_str).unwrap_or("").into(), kind: SigKind::Fun, owner: "".into(), member: false, recv: None, params, ret, tparams, bounds: Vec::new(), flags: 0, decl: None }), env: Env::new(), recv: None })
    }

    /// The explicit receiver of a call: `r` in `r.f()` or `r?.f()`.
    pub fn call_receiver(&self, call: u32) -> Option<u32> {
        let f = self.f;
        let p = f.tree.parent_of(call)?;
        if !matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) {
            return None;
        }
        let first = f.tree.first_child(p)?;
        if first == call {
            None
        } else {
            Some(first)
        }
    }

    /// Every function a call can mean (by name, receiver and argument count).
    pub fn call_cands(&mut self, call: u32) -> Result<Vec<Cand>, Why> {
        self.call_cands_rc(call).map(|v| (*v).clone())
    }

    /// Shared memoized call candidates, avoiding cloning the candidate vector across flow typing
    /// and semantic rule queries.
    pub fn call_cands_rc(&mut self, call: u32) -> Result<Rc<Vec<Cand>>, Why> {
        match self.call_cands_gated(call, |_, _| true) {
            Some(r) => r,
            None => unreachable!("an ungated call is resolved"),
        }
    }

    /// `call_cands_rc`, for a question whose answer can only be yes where one of the candidates
    /// is a certain kind: `wanted` sees the candidates that fit the call before `solve::narrow`
    /// chooses among several of them (which types the arguments), and where it says none is,
    /// the call is not narrowed and `None` is the answer. What was found is kept for the next
    /// question about the call, asked where nothing is being worked out.
    pub fn call_cands_gated(&mut self, call: u32, wanted: impl FnOnce(&mut Self, &[Cand]) -> bool) -> Option<Result<Rc<Vec<Cand>>, Why>> {
        if let Some(r) = self.cands.get(&call) {
            let r = r.clone();
            self.c.stats.calls += 1;
            if r.is_ok() {
                self.c.stats.calls_known += 1;
            }
            return Some(r);
        }
        let vague = self.vague;
        let top = self.busy.is_empty() && self.bodies.is_empty() && self.flow_depth == 0 && self.c.depth == 0 && self.c.sig_busy.is_empty();
        let fitting = match if top { self.prefit.remove(&call) } else { None } {
            Some(fitting) => Ok(fitting),
            None => self.call_fitting_inner(call),
        };
        if fitting.as_ref().is_ok_and(|v| v.len() > 1) && !wanted(self, fitting.as_deref().unwrap_or_default()) {
            if self.keep() && self.vague == vague && top {
                if let Ok(v) = fitting {
                    self.prefit.insert(call, v);
                }
            }
            return None;
        }
        self.c.stats.calls += 1;
        let r = fitting.map(|fitting| self.narrow_fitting(call, fitting)).map(Rc::new);
        if self.keep() && self.vague == vague {
            self.cands.insert(call, r.clone());
        }
        if r.is_ok() {
            self.c.stats.calls_known += 1;
        }
        if self.trace.is_some() {
            let d = match &r {
                Ok(c) => c.iter().map(|c| format!("{}.{}/{}", c.sig.owner, c.sig.name, c.sig.params.len())).collect::<Vec<_>>().join(" | "),
                Err(w) => format!("unknown ({w:?})"),
            };
            self.tr(call, "call", &d);
        }
        Some(r)
    }

    /// The candidates of a call that fit it, before `solve::narrow`.
    fn call_fitting_inner(&mut self, call: u32) -> Result<Vec<Cand>, Why> {
        let f = self.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return Err(self.why(Why::Unsupported)) };
        let name = f.text(callee);
        let n = name_str(name);
        let shape = self.arg_shape(call);
        let mut out: Vec<Cand> = Vec::new();
        match self.call_receiver(call) {
            None => self.unqualified_cands(call, name, &shape, &mut out)?,
            Some(recv) => {
                let t = match self.qualifier(recv) {
                    Qual::Unknown(w) => return Err(w),
                    Qual::Package(p) => {
                        let mut sigs: Vec<Arc<Sig>> = Vec::new();
                        self.package_callables(self.fs, &p, n, &mut sigs);
                        out.extend(sigs.into_iter().filter(|s| s.kind == SigKind::Fun && s.recv.is_none()).map(|s| Cand { sig: s, env: Env::new(), recv: None }));
                        let fq = format!("{p}.{n}");
                        if self.class(&fq).is_some() {
                            self.ctor_cands(&fq, &mut out)?;
                        }
                        None
                    }
                    Qual::Class(c) => {
                        // A nested class's constructor, a Java static, or a member of the object
                        // or companion (extensions on those included).
                        if let Some(Val::Classifier(nested)) = self.static_value(&c, n) {
                            self.ctor_cands(&nested, &mut out)?;
                        }
                        if let Some(Cls::Lib(l)) = self.class(&c) {
                            if l.origin == cp::Origin::Java {
                                let own = self.own_members(&Cls::Lib(l), n);
                                out.extend(own.iter().filter(|s| s.kind == SigKind::Fun && s.flags & flag::STATIC != 0).map(|s| Cand { sig: s.clone(), env: Env::new(), recv: None }));
                            }
                        }
                        match self.object_type(&c) {
                            Ty::Unknown => None,
                            t => Some(t),
                        }
                    }
                    Qual::Value => match self.type_of(recv) {
                        Ty::Unknown => return Err(self.why(Why::Receiver)),
                        Ty::Param { name: tp_name, null } => match self.type_param_bounds(call, &tp_name) {
                            Some(bounds) if bounds.len() == 1 => {
                                let b = bounds.into_iter().next().unwrap();
                                Some(if null == Null::Nullable { ty::with_null(b, Null::Nullable) } else { b })
                            }
                            _ => Some(Ty::Param { name: tp_name, null }),
                        },
                        t => Some(t),
                    },
                };
                if let Some(t) = t {
                    let (mut mems, complete) = self.members(&t, n);
                    self.retain_reachable(call, name, &Recv { ty: t.clone(), node: None, outer: false }, Some(recv), &mut mems);
                    if !complete {
                        return Err(self.why(Why::Supertype));
                    }
                    if mems.iter().any(|m| m.sig.kind == SigKind::Prop) {
                        // A property called through `invoke`.
                        return self.property_invoke(&mems, n, &shape);
                    }
                    let members: Vec<Cand> = mems.into_iter().filter(|m| m.sig.flags & flag::STATIC == 0 && m.sig.recv.is_none()).map(|m| Cand { sig: m.sig, env: m.env, recv: Some(t.clone()) }).collect();
                    if members.is_empty() && self.may_invoke_accessor(&t, n) {
                        return Err(self.why(Why::Unsupported));
                    }
                    match self.receiver_exts(call, name, &t) {
                        Ok(exts) => {
                            out.extend(members);
                            out.extend(exts);
                        }
                        // The extensions of that name cannot all be told (no classpath for the
                        // default imports, an import of something unknown, a receiver around
                        // that is unknown). The compiler chooses a member of the receiver's type
                        // over every extension when one applies, so a member that certainly
                        // applies is the call whatever they are.
                        Err(w) => {
                            if !out.is_empty() || !self.a_member_surely_applies(call, n, &t, &members, &shape) {
                                return Err(w);
                            }
                            out.extend(members);
                        }
                    }
                }
            }
        }
        // Type arguments written at the call.
        let targs: Vec<Ty> = match f.tree.child(call, K::TypeArgumentList) {
            Some(list) => f.tree.children(list).map(|p| f.tree.child(p, K::TypeReference).map(|t| self.type_of_ref(t)).unwrap_or(Ty::Unknown)).collect(),
            None => Vec::new(),
        };
        let mut fitting = Vec::new();
        for mut c in out {
            if !self.fits(&c.sig, &shape) {
                continue;
            }
            if !targs.is_empty() {
                if c.sig.tparams.len() != targs.len() {
                    continue;
                }
                for (name, t) in c.sig.tparams.iter().zip(&targs) {
                    if !matches!(t, Ty::Unknown) && !c.env.iter().any(|(n, _)| **n == **name) {
                        c.env.push((name.clone().into(), t.clone()));
                    }
                }
            }
            fitting.push(c);
        }
        if fitting.is_empty() {
            return Err(self.why(Why::Overload));
        }
        // The same top-level function declared twice in one package (an `expect` and its
        // `actual`s, a copy per source set): with every source set analysed as one module, as
        // the real tool does, the call is ambiguous.
        for (i, a) in fitting.iter().enumerate() {
            if a.sig.decl.is_some() && !a.sig.member && a.sig.kind == SigKind::Fun && a.sig.flags & flag::PRIVATE == 0 {
                let same = |b: &Cand| b.sig.decl.is_some() && b.sig.flags & flag::PRIVATE == 0 && b.sig.decl != a.sig.decl && !b.sig.member && b.sig.owner == a.sig.owner && b.sig.recv == a.sig.recv && b.sig.params.len() == a.sig.params.len() && b.sig.params.iter().zip(&a.sig.params).all(|(x, y)| x.ty == y.ty && x.vararg == y.vararg);
                if fitting[i + 1..].iter().any(same) {
                    return Err(self.why(Why::Overload));
                }
            }
        }
        Ok(fitting)
    }

    /// The candidates `narrow` keeps of those that fit a call, noting all of them where it drops
    /// some (`call_fitting`).
    fn narrow_fitting(&mut self, call: u32, fitting: Vec<Cand>) -> Vec<Cand> {
        let n = fitting.len();
        let all = if n > 1 { Some(fitting.clone()) } else { None };
        let out = self.narrow(call, fitting);
        if let Some(all) = all.filter(|_| out.len() < n && self.cut >= self.busy.len()) {
            self.fitting.insert(call, Rc::new(all));
        }
        out
    }

    /// Every candidate of a call that fits it by argument count and names, before those the
    /// compiler certainly does not choose were dropped by the arguments' types: what a call with
    /// an argument the compiler cannot type stays ambiguous between. `None` when the call is not
    /// resolved.
    pub fn call_fitting(&mut self, call: u32) -> Option<Rc<Vec<Cand>>> {
        let cands = self.call_cands_rc(call).ok()?;
        match self.fitting.get(&call) {
            Some(all) => Some(all.clone()),
            None => Some(cands),
        }
    }

    /// Whether resolving `call` (whose callee is a `K::NameRef`) could produce a non-builtin
    /// `operator fun invoke` candidate (`sig.name == "invoke"` and `sig.flags & FN_INVOKE == 0`).
    /// Used by annotation-reach checks to skip full overload resolution and argument typing on
    /// calls whose written name is not marked.
    pub(crate) fn call_may_be_invoke(&mut self, call: u32) -> bool {
        if let Some(hit) = self.cands.get(&call) {
            return hit.as_ref().is_ok_and(|cands| cands.iter().any(|c| &*c.sig.name == "invoke" && c.sig.flags & flag::FN_INVOKE == 0));
        }
        let f = self.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else {
            return false;
        };
        let name = f.text(callee);
        let n = name_str(name);
        match self.call_receiver(call) {
            None => {
                let mut cur = self.cursor(call);
                while let Some(l) = self.next_level(&mut cur, name) {
                    match l {
                        Level::Locals(ls) => {
                            for loc in &ls {
                                match *loc {
                                    Local::Fun(_) | Local::Class(_) | Local::Field => {}
                                    v => {
                                        let t = self.local_type(v);
                                        if !matches!(ty::fn_parts(&t), Some((None, _, _))) || matches!(t, Ty::Class { null: Null::Nullable, .. }) {
                                            return true;
                                        }
                                    }
                                }
                            }
                            return false;
                        }
                        Level::Unknown(_) => return false,
                        Level::Recv(r) => {
                            let (mems, nodes, complete) = self.recv_members(&r, name);
                            if !nodes.is_empty() {
                                return false;
                            }
                            if mems.iter().any(|m| m.sig.kind == SigKind::Prop || m.sig.recv.is_some()) {
                                return true;
                            }
                            if !complete {
                                return false;
                            }
                        }
                        Level::File => return false,
                    }
                }
                false
            }
            Some(recv) => {
                let t = match self.qualifier(recv) {
                    Qual::Unknown(_) | Qual::Package(_) => return false,
                    Qual::Class(c) => match self.object_type(&c) {
                        Ty::Unknown => return false,
                        t => t,
                    },
                    Qual::Value => match self.type_of(recv) {
                        Ty::Unknown => return false,
                        t => t,
                    },
                };
                let (mems, _) = self.members(&t, n);
                mems.iter().any(|m| m.sig.kind == SigKind::Prop)
            }
        }
    }

    /// Whether `call` is guaranteed NOT to resolve to an Android SDK member method or constructor
    /// listed in `api` (matching `check_new_api_callee`). Skips `receiver_exts`, `narrow`, and
    /// argument type inference for the ~98% of calls that target project, Kotlin, Compose, or
    /// third-party library declarations.
    pub(crate) fn call_cannot_be_api(&mut self, call: u32, api: &cp::ApiDb) -> bool {
        if self.cands.get(&call).is_some() {
            return false;
        }
        let f = self.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else {
            return true;
        };
        let name = f.text(callee);
        let n = name_str(name);
        match self.call_receiver(call) {
            None => {
                let mut cur = self.cursor(call);
                while let Some(l) = self.next_level(&mut cur, name) {
                    match l {
                        Level::Locals(ls) => {
                            return ls.iter().all(|loc| matches!(loc, Local::Fun(_) | Local::Class(_) | Local::Field));
                        }
                        Level::Unknown(_) => return true,
                        Level::Recv(r) => {
                            let (mems, nodes, complete) = self.recv_members(&r, name);
                            if !nodes.is_empty() {
                                return true;
                            }
                            if mems.iter().any(|m| m.sig.decl.is_none() && (m.sig.kind == SigKind::Prop || api.has_root_package(&m.sig.owner))) {
                                return false;
                            }
                            if !complete {
                                return true;
                            }
                            if let Ty::Class { fq, .. } = &r.ty {
                                if api.has_root_package(fq) && self.static_value(fq, n).is_some() {
                                    return false;
                                }
                            }
                        }
                        Level::File => {
                            let sc = self.scan_scopes(self.fs, n);
                            if sc.unknown_explicit {
                                return true;
                            }
                            for lvl in 0..4 {
                                if lvl == 2 && sc.unknown_star {
                                    return true;
                                }
                                if sc.levels[lvl].iter().any(|s| s.kind == SigKind::Prop && s.recv.is_none()) {
                                    return true;
                                }
                                if let Some(c) = &sc.classes[lvl] {
                                    if api.has_root_package(c)
                                        || self.classifier(c).is_some_and(|id| self.w.decl(id).kind == DeclKind::TypeAlias)
                                        || (self.class(c).is_none() && self.w.has_cp && self.w.cp.typealias(c).is_some())
                                    {
                                        return false;
                                    }
                                    return true;
                                }
                                if sc.levels[lvl].iter().any(|s| s.kind == SigKind::Fun && s.recv.is_none()) {
                                    return true;
                                }
                            }
                            return true;
                        }
                    }
                }
                true
            }
            Some(recv) => {
                let t = match self.qualifier(recv) {
                    Qual::Unknown(_) => return true,
                    Qual::Package(p) => return !api.has_package(&p),
                    Qual::Class(c) => {
                        if api.has_root_package(&c) {
                            return false;
                        }
                        match self.object_type(&c) {
                            Ty::Unknown => return true,
                            t => t,
                        }
                    }
                    Qual::Value => match self.type_of(recv) {
                        Ty::Unknown => return true,
                        t => t,
                    },
                };
                let (mems, complete) = self.members(&t, n);
                if !complete {
                    return true;
                }
                !mems.iter().any(|m| m.sig.kind == SigKind::Prop || (m.sig.decl.is_none() && api.has_root_package(&m.sig.owner)))
            }
        }
    }

    /// Whether a lambda passed to `call` is guaranteed to bind to a Kotlin function type
    /// (`kotlin.Function*` / `kotlin.coroutines.*`), never a SAM interface, allowing
    /// `sam_interface_for_lambda` to skip full overload resolution and argument type inference.
    pub(crate) fn call_lambda_cannot_be_sam(&mut self, call: u32, is_trailing: bool, named_arg: Option<&str>, pos_idx: Option<usize>) -> bool {
        if self.cands.get(&call).is_some() {
            return false;
        }
        let is_kt_fn = |ty: &Ty| matches!(ty, Ty::Class { fq, .. } if fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines."));
        let sig_ok = |s: &Sig| -> bool {
            if s.kind == SigKind::Ctor {
                return false;
            }
            if is_trailing {
                s.params.last().is_some_and(|p| is_kt_fn(&p.ty))
            } else if let Some(aname) = named_arg {
                s.params.iter().find(|p| &*p.name == aname).is_some_and(|p| is_kt_fn(&p.ty))
            } else if let Some(idx) = pos_idx {
                s.params.get(idx).is_some_and(|p| is_kt_fn(&p.ty))
            } else {
                false
            }
        };
        let f = self.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else {
            return true;
        };
        let name = f.text(callee);
        let n = name_str(name);
        match self.call_receiver(call) {
            None => {
                let mut checked_exts = false;
                let mut cur = self.cursor(call);
                while let Some(l) = self.next_level(&mut cur, name) {
                    match l {
                        Level::Locals(_) => return false,
                        Level::Unknown(_) => return true,
                        Level::Recv(r) => {
                            let (mems, nodes, complete) = self.recv_members(&r, name);
                            if !nodes.is_empty() || !complete || !mems.is_empty() {
                                return false;
                            }
                            if let Ty::Class { fq, .. } = &r.ty {
                                if self.static_value(fq, n).is_some() {
                                    return false;
                                }
                            }
                            if !checked_exts {
                                checked_exts = true;
                                let (exts, known) = self.exts(name);
                                if !known || !exts.iter().filter(|e| e.kind == SigKind::Fun).all(|e| sig_ok(e)) {
                                    return false;
                                }
                            }
                        }
                        Level::File => {
                            let Some((funs, None)) = self.unqualified_file_level(n) else {
                                return false;
                            };
                            return !funs.is_empty() && funs.iter().all(|s| sig_ok(s));
                        }
                    }
                }
                false
            }
            Some(recv) => match self.qualifier(recv) {
                Qual::Unknown(_) => true,
                Qual::Package(_) | Qual::Class(_) => false,
                Qual::Value => {
                    let t = self.type_of(recv);
                    if matches!(t, Ty::Unknown) {
                        return true;
                    }
                    let (mems, complete) = self.members(&t, n);
                    if !complete {
                        return true;
                    }
                    if mems.iter().any(|m| m.sig.kind == SigKind::Prop) {
                        return false;
                    }
                    if !mems.iter().all(|m| m.sig.flags & flag::STATIC != 0 || m.sig.recv.is_some() || sig_ok(&m.sig)) {
                        return false;
                    }
                    let (exts, known) = self.exts(name);
                    known && exts.iter().filter(|e| e.kind == SigKind::Fun).all(|e| sig_ok(e))
                }
            },
        }
    }

    /// What `unqualified_cands`'s `Level::File` finds for `name`: `None` if `Level::File` would
    /// error (`unknown_explicit`, `unknown_star`, top-level `Prop`) or find nothing; otherwise
    /// `(funs, class_fq)` at the first non-empty scope level (0..4).
    pub(crate) fn unqualified_file_level(&mut self, name: &str) -> Option<(Vec<Arc<Sig>>, Option<Box<str>>)> {
        let sc = self.scan_scopes(self.fs, name);
        if sc.unknown_explicit {
            return None;
        }
        for lvl in 0..4 {
            if lvl == 2 && sc.unknown_star {
                return None;
            }
            if sc.levels[lvl].iter().any(|s| s.kind == SigKind::Prop && s.recv.is_none()) {
                return None;
            }
            let funs: Vec<Arc<Sig>> = sc.levels[lvl].iter().filter(|s| s.kind == SigKind::Fun && s.recv.is_none()).cloned().collect();
            let cls = sc.classes[lvl].clone();
            if !funs.is_empty() || cls.is_some() {
                return Some((funs, cls));
            }
        }
        None
    }

    fn unqualified_cands(&mut self, call: u32, name: &[u8], shape: &ArgShape, out: &mut Vec<Cand>) -> Result<(), Why> {
        let n = name_str(name);
        let mut cur = self.cursor(call);
        while let Some(l) = self.next_level(&mut cur, name) {
            match l {
                Level::Locals(ls) => {
                    for l in &ls {
                        match *l {
                            Local::Fun(node) => match self.local_fun_cand(node) {
                                Some(c) => out.push(c),
                                None => return Err(self.why(Why::Unsupported)),
                            },
                            Local::Class(_) => return Err(self.why(Why::Unsupported)),
                            Local::Field => return Err(self.why(Why::Unsupported)),
                            v => {
                                // A function-typed value: `block()`.
                                let t = self.local_type(v);
                                out.extend(self.invoke_cands(&t, n, shape)?);
                            }
                        }
                    }
                    return Ok(());
                }
                Level::Unknown(w) => return Err(w),
                Level::Recv(r) => {
                    let (mut mems, nodes, complete) = self.recv_members(&r, name);
                    self.retain_reachable(call, name, &r, None, &mut mems);
                    if !nodes.is_empty() {
                        // A function of a local or anonymous class.
                        let mut any = false;
                        for nd in nodes {
                            if self.f.tree.k(nd) != K::Fun {
                                return Err(self.why(Why::Unsupported));
                            }
                            match self.local_fun_cand(nd) {
                                Some(c) => {
                                    out.push(Cand { recv: Some(r.ty.clone()), ..c });
                                    any = true;
                                }
                                None => return Err(self.why(Why::Unsupported)),
                            }
                        }
                        // One that it inherits and does not override is an overload: not chosen between.
                        let overridden = |m: &Mem| out.iter().any(|c| c.sig.params.len() == m.sig.params.len() && c.sig.params.iter().zip(&m.sig.params).all(|(x, y)| x.ty == subst(&y.ty, &m.env)));
                        if any && mems.iter().any(|m| m.sig.kind == SigKind::Fun && m.sig.recv.is_none() && self.fits(&m.sig, shape) && !overridden(m)) {
                            return Err(self.why(Why::Overload));
                        }
                        if any {
                            return Ok(());
                        }
                    }
                    if mems.iter().any(|m| m.sig.kind == SigKind::Prop || m.sig.recv.is_some()) {
                        if !complete {
                            return Err(self.why(Why::Supertype));
                        }
                        // A property called through `invoke`: `useCase(…)`.
                        out.extend(self.property_invoke(&mems, n, shape)?);
                        return Ok(());
                    }
                    let funs: Vec<Cand> = mems.into_iter().filter(|m| m.sig.kind == SigKind::Fun).map(|m| Cand { sig: m.sig, env: m.env, recv: Some(r.ty.clone()) }).collect();
                    let mut here: Vec<Cand> = Vec::new();
                    for c in funs {
                        if self.fits(&c.sig, shape) {
                            here.push(c);
                        }
                    }
                    if !complete && !self.ignore_unresolved_supers {
                        return Err(self.why(Why::Supertype));
                    }
                    // A data class's own `copy` is not among its members here, and may be meant.
                    if n == "copy" && self.is_data(&r) {
                        return Err(self.why(Why::Unsupported));
                    }
                    if here.is_empty() && self.may_invoke_accessor(&r.ty, n) {
                        return Err(self.why(Why::Unsupported));
                    }
                    // A nested class of the receiver's class, called as a constructor.
                    if let Ty::Class { fq, .. } = &r.ty {
                        if let Some(Val::Classifier(nested)) = self.static_value(fq, n) {
                            self.ctor_cands(&nested, &mut here)?;
                        }
                    }
                    let (exts, known) = self.exts(name);
                    if !known {
                        return Err(self.why(Why::Import));
                    }
                    for e in exts.iter().filter(|e| e.kind == SigKind::Fun) {
                        match self.recv_ext_applies(e, &r) {
                            Tri::Yes(env) => {
                                if self.fits(e, shape) {
                                    here.push(Cand { sig: e.clone(), env, recv: Some(r.ty.clone()) });
                                }
                            }
                            Tri::Maybe => return Err(self.why(Why::Receiver)),
                            Tri::No => {}
                        }
                    }
                    if !here.is_empty() {
                        out.extend(here);
                        return Ok(());
                    }
                }
                Level::File => {
                    let sc = self.scan_scopes(self.fs, n);
                    if sc.unknown_explicit {
                        return Err(self.why(Why::Import));
                    }
                    for lvl in 0..4 {
                        if lvl == 2 && sc.unknown_star {
                            return Err(self.why(Why::Import));
                        }
                        if sc.levels[lvl].iter().any(|s| s.kind == SigKind::Prop && s.recv.is_none()) {
                            return Err(self.why(Why::Unsupported));
                        }
                        let mut here: Vec<Cand> = sc.levels[lvl].iter().filter(|s| s.kind == SigKind::Fun && s.recv.is_none()).map(|s| Cand { sig: s.clone(), env: Env::new(), recv: None }).collect();
                        if let Some(c) = &sc.classes[lvl] {
                            // One a class around inherits is nearer, and was not looked for above.
                            if self.classifier_around(call, n) == Some(true) {
                                return Err(self.why(Why::Unsupported));
                            }
                            self.class_call_cands(c, &mut here)?;
                        }
                        if !here.is_empty() {
                            out.extend(here);
                            return Ok(());
                        }
                    }
                    return Err(self.why(Why::Unresolved));
                }
            }
        }
        Err(self.why(Why::Unresolved))
    }

    /// Whether an implicit receiver is of a data class of the project, or may be.
    pub(crate) fn is_data(&mut self, r: &Recv) -> bool {
        match (&r.ty, r.node) {
            _ if r.outer => false,
            (Ty::Class { fq, .. }, _) => matches!(self.class(fq), Some(Cls::Proj(id)) if self.w.decl(id).flags & flag::DATA != 0),
            (_, Some(class)) => self.f.has_modifier(class, Soft::Data),
            _ => true,
        }
    }

    // --- past the nearer declarations of a name ---------------------------------------------

    /// The function at file level that an unqualified call with one argument certainly calls,
    /// past the nearer declarations of its name. `call_cands` stops at the nearest scope with a
    /// function of the call's argument count; the compiler goes on outward while none there
    /// takes the argument. So here each declaration of the name before the function that takes
    /// it (local, a member of an implicit receiver or of a superclass's companion, an extension
    /// on one, a value with `invoke`, a top-level one of a nearer import level) certainly does
    /// not take the argument. Anything less is `None`. `given`: the argument's type, where the
    /// caller knows it and the resolver does not (generated code). `also`: the types that an
    /// implicit receiver may have besides its own, by a smart cast. `casts`: the types of values
    /// that the code before the call says have another type, and that type.
    pub(crate) fn past_inapplicable(&mut self, call: u32, given: Option<Ty>, also: &[Ty], casts: &[(Ty, Ty)]) -> Option<Arc<Sig>> {
        let f = self.f;
        let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
        if self.call_receiver(call).is_some() {
            return None;
        }
        let name = f.text(callee);
        let n = name_str(name);
        let arg = self.given(call, given).filter(|g| g.args.len() == 1 && g.types == 0)?;
        if !self.lambdas_are_certain(call) {
            return None;
        }
        let mut cur = self.cursor(call);
        while let Some(l) = self.next_level(&mut cur, name) {
            match l {
                Level::Unknown(_) => return None,
                Level::Locals(ls) => {
                    for l in ls {
                        let past = match l {
                            Local::Fun(node) => match self.local_fun_cand(node) {
                                Some(c) => self.cannot_take(&c, &arg),
                                None => false,
                            },
                            Local::Class(_) | Local::Field => false,
                            v => {
                                let t = self.local_type(v);
                                self.cast_value_cannot_take(&t, n, &arg, casts)
                            }
                        };
                        if !past {
                            return None;
                        }
                    }
                }
                Level::Recv(r) => {
                    let cast = also.iter().map(|t| Recv { ty: t.clone(), node: None, outer: false });
                    if !std::iter::once(r).chain(cast).all(|r| self.receiver_cannot_take(&r, name, &arg, casts)) {
                        return None;
                    }
                }
                Level::File => {
                    let sc = self.scan_scopes(self.fs, n);
                    // (Of a class imported with `*`, the scan has no entry and no inherited static.)
                    if sc.unknown_explicit || self.fs.imports.iter().any(|i| i.star && !self.w.has_package(&i.path)) {
                        return None;
                    }
                    for lvl in 0..4 {
                        if (lvl == 2 && sc.unknown_star) || sc.classes[lvl].is_some() {
                            return None;
                        }
                        let mut hit: Option<Arc<Sig>> = None;
                        for s in sc.levels[lvl].iter().filter(|s| s.recv.is_none()) {
                            let past = match s.kind {
                                SigKind::Fun => self.cannot_take(&Cand { sig: s.clone(), env: Env::new(), recv: None }, &arg),
                                SigKind::Prop => self.cast_value_cannot_take(&s.ret, n, &arg, casts),
                                _ => false,
                            };
                            if past {
                                continue;
                            }
                            if s.kind != SigKind::Fun || hit.is_some() || !self.takes_as_any(s, &arg) {
                                return None;
                            }
                            hit = Some(s.clone());
                        }
                        if hit.is_some() {
                            return hit;
                        }
                    }
                    return None;
                }
            }
        }
        None
    }

    /// The arguments of a call; `None` with a spread. `given`: the type of the first, where the
    /// caller knows it.
    fn given(&mut self, call: u32, given: Option<Ty>) -> Option<Given> {
        let f = self.f;
        let mut args = Vec::new();
        let mut index = 0;
        for a in psi::value_args(f, call) {
            if f.own_token(a, T::Mul).is_some() {
                return None;
            }
            let pos = match f.tree.child(a, K::ValueArgumentName) {
                Some(n) => ArgPos::Named(name_str(f.text(n)).into()),
                None => {
                    index += 1;
                    ArgPos::Index(index - 1)
                }
            };
            let e = psi::deparenthesize(f, psi::arg_expression(f, a)?);
            args.push(self.arg(pos, e, given.clone().filter(|_| args.is_empty())));
        }
        for l in f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument) {
            let e = psi::deparenthesize(f, f.tree.last_child(l)?);
            args.push(self.arg(ArgPos::Trailing, e, None));
        }
        let types = f.tree.child(call, K::TypeArgumentList).map_or(0, |l| f.tree.children(l).count());
        Some(Given { shape: self.arg_shape(call), types, args })
    }

    fn arg(&mut self, pos: ArgPos, e: u32, given: Option<Ty>) -> Arg {
        let f = self.f;
        let function = matches!(f.tree.k(e), K::Lambda | K::Fun | K::CallableRef);
        let value = match given {
            Some(t) => Value::Ty(t),
            None if function || self.rests_on_a_guess(e) => Value::Unknown,
            // `x!!` where the code before it says that `x` is null.
            None if ty::is_class(&self.flow_type(e).ty, "kotlin.Nothing") => Value::Unknown,
            None => self.value_of(e),
        };
        let not_null = match &value {
            _ if function => true,
            Value::Ilt | Value::Nothing => true,
            Value::Ty(Ty::Class { null: Null::NotNull | Null::Platform, .. }) => true,
            Value::Ty(_) => matches!(self.flow_type(e).nn, super::flow::Nn::NotNull | super::flow::Nn::Platform),
            Value::Null | Value::Unit | Value::Unknown => false,
        };
        // (`1.inv()` is a constant like `-1`, and becomes a `Long` as that does.)
        let mut first = e;
        while let Some(of) = f.tree.first_child(first).filter(|_| matches!(f.tree.k(first), K::DotQualified | K::SafeQualified)) {
            first = psi::deparenthesize(f, of);
        }
        let exact = matches!(f.tree.k(e), K::NameRef | K::Call | K::DotQualified | K::SafeQualified) && !matches!(f.tree.k(first), K::IntConst | K::Prefix | K::Binary);
        Arg { e, pos, function, value, not_null, exact }
    }

    /// Whether the value `e` (a name or a chain of them) may be known to be `null` at its place, and so
    /// be a `Nothing?` there: the code before it in the function compares it with `null` or makes it
    /// that, and the flow does not say it is not. (It does not follow what a lambda never returns
    /// from: `if (x != null) run { error("") }`.)
    fn may_be_null(&mut self, e: u32) -> bool {
        let f = self.f;
        let plain = |t: &[u8]| -> Vec<u8> { t.strip_prefix(b"this.").unwrap_or(t).iter().copied().filter(|&c| c != b'`').collect() };
        let bare = |n: u32| plain(f.text(n));
        let mut around = None;
        let mut n = e;
        while let Some(p) = f.tree.parent_of(n) {
            if matches!(f.tree.k(p), K::Fun | K::Property | K::ClassInitializer | K::PropertyAccessor | K::SecondaryConstructor) {
                around = Some(p);
            }
            n = p;
        }
        let Some(around) = around else { return false };
        let about = |null: u32| {
            let p = f.tree.parent_of(null)?;
            let when = |c: u32| f.tree.parent_of(c).and_then(|entry| f.tree.parent_of(entry)).and_then(|when| f.tree.first_child(when));
            match f.tree.k(p) {
                K::WhenConditionExpr => when(p).map(|s| if f.tree.k(s) == K::Property { f.name(s).map(plain) == Some(bare(e)) } else { bare(s) == bare(e) }),
                K::Property => Some(f.name(p).map(plain) == Some(bare(e))),
                _ => Some(f.tree.children(p).any(|c| c != null && bare(c) == bare(e))),
            }
        };
        let nulls: Vec<u32> = f.tree.descendants(around).filter(|&d| d < e && f.tree.k(d) == K::Null).collect();
        for d in nulls {
            if about(d) != Some(true) {
                continue;
            }
            // A comparison tells nothing beyond the lambda it is in, when that does not run in place,
            // nor beyond an `if` whose branches all go on.
            let holds = |c: u32, x: u32| c == x || f.tree.descendants(c).contains(&x);
            let assigned = f.tree.parent_of(d).is_some_and(|p| f.tree.k(p) == K::Binary && super::solve::is_assignment(f.op_kind(p)));
            let apart = f.tree.ancestor(d, &[K::Lambda]).filter(|&l| holds(around, l) && !holds(l, e));
            if apart.is_some_and(|l| !self.runs_in_place(l)) {
                continue;
            }
            let branches = f.tree.ancestor(d, &[K::If, K::When]).filter(|&c| holds(around, c) && !holds(c, e));
            if !assigned && apart.is_none() && branches.is_some_and(|c| !self.may_jump(c)) {
                continue;
            }
            return self.flow_type(e).nn != super::flow::Nn::NotNull;
        }
        false
    }

    /// Whether the code of `n` may not go on to what follows it.
    fn may_jump(&mut self, n: u32) -> bool {
        let f = self.f;
        let range = f.tree.descendants(n);
        let mut d = range.start;
        while d < range.end {
            let jumps = match f.tree.k(d) {
                K::Return | K::Throw | K::Break | K::Continue => true,
                K::Lambda if self.runs_in_place(d) => true,
                K::Lambda => {
                    d = f.tree.descendants(d).end;
                    continue;
                }
                K::Call => self.call_cands_rc(d).map_or(true, |cands| cands.iter().any(|c| ty::fq_of(&c.sig.ret).is_none_or(|t| t == "kotlin.Nothing"))),
                _ => false,
            };
            if jumps {
                return true;
            }
            d += 1;
        }
        false
    }

    /// Whether the lambda `l` may run where it stands: a function with a contract takes it.
    fn runs_in_place(&mut self, l: u32) -> bool {
        match self.expected(l) {
            Exp::Arg(call, _) => self.call_cands_rc(call).map_or(true, |cands| cands.iter().any(|c| c.sig.flags & flag::CONTRACT != 0)),
            Exp::Unknown => true,
            _ => false,
        }
    }

    /// Whether the declaration `s`, a member of a receiver of type `of` where one is written, may be
    /// one that cannot be used at `at`: the compiler goes past it.
    fn may_be_hidden(&mut self, s: &Sig, at: u32, of: Option<&Ty>) -> bool {
        if s.flags & flag::INTERNAL != 0 && s.decl.is_none() {
            return true;
        }
        if !(s.member || s.kind == SigKind::Ctor) || s.flags & (flag::PRIVATE | flag::PROTECTED) == 0 {
            return false;
        }
        let f = self.f;
        let mut n = at;
        while let Some(p) = f.tree.parent_of(n) {
            n = p;
            if !matches!(f.tree.k(p), K::Class | K::ObjectDeclaration | K::EnumEntry) {
                continue;
            }
            let around = self.class_recv(p).ty;
            // One that is private in a superclass is not the subclass's, even inside the superclass.
            if of.is_none() && s.flags & flag::PRIVATE != 0 && ty::fq_of(&around) != Some(&*s.owner) {
                let supers = if around == Ty::Unknown { self.node_supers(p).0 } else { vec![around.clone()] };
                if supers.iter().any(|t| matches!(self.as_super(t, &s.owner), Ok(Some(_)))) {
                    return true;
                }
            }
            let seen = match ty::fq_of(&around) {
                Some(class) if class == &*s.owner => true,
                Some(class) => {
                    let class: Box<str> = class.into();
                    s.flags & flag::PRIVATE == 0 && matches!(self.as_super(&around, &s.owner), Ok(Some(_))) && of.is_none_or(|t| matches!(self.as_super(t, &class), Ok(Some(_))))
                }
                // (A local class: its superclasses are all there is to ask.)
                None => s.flags & flag::PRIVATE == 0 && of.is_none() && self.node_supers(p).0.iter().any(|t| matches!(self.as_super(t, &s.owner), Ok(Some(_)))),
            };
            if seen {
                return false;
            }
        }
        true
    }

    /// The functions a call certainly means one of. Without a receiver, `call_cands` gives those of
    /// the nearest scope that has any with the call's argument count, where the compiler goes on to
    /// the next while none takes the arguments: so they surely do, or no other scope has one.
    pub(crate) fn callees(&mut self, call: u32) -> Option<Vec<Cand>> {
        let (cands, others) = self.callees_or(call)?;
        others.is_empty().then_some(cands)
    }

    /// The functions a call means one of, as `call_cands` finds them (without those that certainly
    /// do not take the arguments), and the ones of farther scopes it may mean instead.
    fn callees_or(&mut self, call: u32) -> Option<(Vec<Cand>, Vec<Arc<Sig>>)> {
        let mut cands = self.call_cands_rc(call).ok()?.to_vec();
        // The compiler goes past a hidden one, and past one whose context parameters nothing gives.
        if cands.iter().any(|c| c.sig.flags & (flag::HIDDEN | flag::CONTEXT) != 0) {
            return None;
        }
        // Nor does it take one that is private elsewhere.
        let of = self.call_receiver(call).map(|r| self.type_of(r)).filter(|t| *t != Ty::Unknown);
        if cands.iter().any(|c| self.may_be_hidden(&c.sig, call, of.as_ref())) {
            return None;
        }
        if let (None, Some(name)) = (self.call_receiver(call), self.f.tree.first_child(call).filter(|&c| self.f.tree.k(c) == K::NameRef)) {
            if !cands.iter().any(|c| c.sig.member && c.sig.recv.is_some()) && self.may_be_member_extension(call, self.f.text(name), Some(&cands)) {
                return None;
            }
        }
        let shape = self.arg_shape(call);
        if shape.count() == 0 {
            return (!cands.is_empty()).then_some((cands, Vec::new()));
        }
        let given = self.given(call, None);
        if let Some(g) = &given {
            cands.retain(|c| !self.cannot_take(c, g));
        }
        if cands.is_empty() {
            return None;
        }
        // (With a receiver, they are its members and every extension function.)
        if let Some(r) = self.call_receiver(call) {
            return (!self.may_call_a_value(call, r)).then_some((cands, Vec::new()));
        }
        if given.is_some_and(|g| cands.iter().all(|c| self.surely_takes(c, &g))) {
            return Some((cands, Vec::new()));
        }
        // Top-level functions are the last there are.
        if !cands.iter().all(|c| !c.sig.member && c.sig.recv.is_none() && c.sig.kind == SigKind::Fun) {
            return None;
        }
        let f = self.f;
        let name = f.text(f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?);
        let sc = self.scan_scopes(self.fs, name_str(name));
        if sc.unknown_explicit || sc.unknown_star || sc.classes.iter().any(|c| c.is_some()) {
            return None;
        }
        let others: Vec<Arc<Sig>> = sc.levels.iter().flat_map(|l| l.iter()).filter(|s| s.recv.is_none()).cloned().collect();
        let others = others.into_iter().filter(|o| !cands.iter().any(|c| Arc::ptr_eq(&c.sig, o)) && self.fits(o, &shape)).collect();
        Some((cands, others))
    }

    /// Whether `receiver.name(…)` may call a value: an extension property, or a value whose type has
    /// a receiver (`load: ImageView.(Any?) -> Unit`). `call_cands` knows only functions there.
    fn may_call_a_value(&mut self, call: u32, receiver: u32) -> bool {
        let f = self.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return true };
        let name = f.text(callee);
        let shape = self.arg_shape(call);
        let of = match self.qualifier(receiver) {
            Qual::Class(c) => self.object_type(&c),
            _ => self.type_of(receiver),
        };
        let mut cur = self.cursor(call);
        while let Some(l) = self.next_level(&mut cur, name) {
            let mut props: Vec<(Arc<Sig>, Env)> = Vec::new();
            let file = matches!(l, Level::File);
            match l {
                Level::Unknown(_) => return true,
                Level::Locals(ls) => {
                    for l in ls.into_iter().filter(|l| !matches!(l, Local::Fun(_) | Local::Class(_))) {
                        let t = self.local_type(l);
                        if self.takes_a_receiver(&t, &shape) {
                            return true;
                        }
                    }
                }
                Level::Recv(r) => {
                    let (mems, nodes, complete) = self.recv_members(&r, name);
                    if !complete || nodes.iter().any(|&nd| f.tree.k(nd) != K::Fun) {
                        return true;
                    }
                    props.extend(mems.into_iter().map(|m| (m.sig, m.env)));
                }
                Level::File => props.extend(self.scan_scopes(self.fs, name_str(name)).levels.iter().flat_map(|l| l.iter()).map(|s| (s.clone(), Env::new()))),
            }
            for (s, env) in props.iter().filter(|(s, _)| s.kind == SigKind::Prop) {
                let t = subst(&s.ret, env);
                let called = if s.recv.is_some() { !matches!(self.ext_applies(s, &of), Tri::No) && self.may_invoke(&t, name_str(name), &shape) } else { self.takes_a_receiver(&t, &shape) };
                if called {
                    return true;
                }
            }
            if file {
                return false;
            }
        }
        true
    }

    /// Whether a value of type `t` may be called, with so many arguments.
    fn may_invoke(&mut self, t: &Ty, name: &str, shape: &ArgShape) -> bool {
        if let Some((_, params, _)) = ty::fn_parts(t) {
            return params.len() == shape.count();
        }
        !matches!(self.invoke_cands(&ty::with_null(t.clone(), Null::NotNull), name, shape), Err(Why::Unresolved))
    }

    /// Whether a value of type `t` may be called on a receiver, with so many arguments.
    fn takes_a_receiver(&mut self, t: &Ty, shape: &ArgShape) -> bool {
        if let Some((recv, params, _)) = ty::fn_parts(t) {
            return recv.is_some() && params.len() == shape.count();
        }
        let (mems, complete) = self.members(&ty::with_null(t.clone(), Null::NotNull), "invoke");
        !complete || ty::fq_of(t).is_none() || mems.iter().any(|m| m.sig.recv.is_some())
    }

    /// Whether a class has properties of one name and different types from two supertypes, neither
    /// overriding the other.
    fn are_of_two_types(&mut self, mems: &[Mem]) -> bool {
        let mut plain = mems.iter().filter(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none());
        let Some(first) = plain.next() else { return false };
        plain.any(|m| m.sig.ret != first.sig.ret && m.sig.owner != first.sig.owner && !self.strict_subclass(&first.sig.owner, &m.sig.owner))
    }

    /// Whether `name` at `at` may be a member extension (`val View.x` in a class around) on a receiver
    /// nearer than the one it was found on, which comes first: `found` has the functions of a call, or
    /// it is a value.
    fn may_be_member_extension(&mut self, at: u32, name: &[u8], found: Option<&[Cand]>) -> bool {
        let f = self.f;
        let mut receivers: Vec<Recv> = Vec::new();
        let mut extensions: Vec<Arc<Sig>> = Vec::new();
        // The receivers before the one with the member.
        let mut nearer = None;
        let mut unknown = false;
        let mut cur = self.cursor(at);
        while let Some(l) = self.next_level(&mut cur, name) {
            match l {
                Level::Recv(r) => {
                    let (mems, nodes, _) = self.recv_members(&r, name);
                    let kind = if found.is_some() { SigKind::Fun } else { SigKind::Prop };
                    let is_extension = |n: u32| super::stub::receiver_and_type(f, n).0.is_some();
                    if nodes.iter().any(|&n| matches!(f.tree.k(n), K::Fun | K::Property) && (f.tree.k(n) == K::Fun) == found.is_some() && is_extension(n)) {
                        return true;
                    }
                    let own = match found {
                        Some(cands) => cands.iter().any(|c| mems.iter().any(|m| Arc::ptr_eq(&m.sig, &c.sig)) || (c.sig.decl.is_none() && !nodes.is_empty())),
                        None => !nodes.is_empty() || mems.iter().any(|m| m.sig.kind == kind && m.sig.recv.is_none()),
                    };
                    if own && nearer.is_none() {
                        if found.is_none() && self.are_of_two_types(&mems) {
                            return true;
                        }
                        nearer = Some(receivers.len());
                    }
                    extensions.extend(mems.into_iter().map(|m| m.sig).filter(|s| s.kind == kind && s.recv.is_some()));
                    receivers.push(r);
                }
                // A constructor's parameter comes with the members of its class; any other is nearer
                // than all receivers.
                Level::Locals(ls) if found.is_none() && !ls.iter().all(|l| matches!(l, Local::Fun(_) | Local::Class(_))) => {
                    if receivers.is_empty() && !ls.iter().any(|l| matches!(l, Local::CtorParam(_))) {
                        return false;
                    }
                    if unknown {
                        return true;
                    }
                    nearer = nearer.or(Some(receivers.len()));
                }
                Level::Unknown(_) => unknown = true,
                _ => {}
            }
        }
        receivers.truncate(nearer.unwrap_or(receivers.len()));
        extensions.iter().any(|e| receivers.iter().any(|r| !matches!(self.recv_ext_applies(e, r), Tri::No)))
    }

    /// Whether the type of `e` rests on a call that may mean another function, with another
    /// result, than the ones found for it (`callees`): the call it is of, one of its receiver, or
    /// one a type parameter of the result is inferred from.
    pub(crate) fn rests_on_a_guess(&mut self, e: u32) -> bool {
        let f = self.f;
        let mut todo = vec![e];
        let mut seen: Vec<u32> = Vec::new();
        while let Some(n) = todo.pop() {
            match f.tree.k(n) {
                // Of the same type whatever is in them.
                K::StringTemplate | K::Lambda | K::Fun | K::ObjectLiteral | K::ValueArgumentList | K::LambdaArgument => continue,
                // A local variable without a type has its initializer's.
                K::NameRef => {
                    let of = f.tree.parent_of(n).filter(|&p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)).and_then(|p| f.tree.first_child(p)).filter(|&r| r != n);
                    if let Some(of) = of {
                        let t = self.type_of(of);
                        if t != Ty::Unknown {
                            let mems = self.members(&t, name_str(f.text(n))).0;
                            if self.are_of_two_types(&mems) || mems.iter().any(|m| self.may_be_hidden(&m.sig, n, Some(&t))) {
                                return true;
                            }
                        }
                        continue;
                    }
                    if self.may_be_null(n) || self.may_be_member_extension(n, f.text(n), None) {
                        return true;
                    }
                    match self.resolve_value(n, f.text(n)) {
                        Val::Local(Local::Var(v)) => {
                            if f.tree.k(v) == K::Property && super::stub::receiver_and_type(f, v).1.is_none() && !seen.contains(&v) {
                                seen.push(v);
                                todo.extend(psi::initializer(f, v));
                            }
                        }
                        Val::Member(m) if self.may_be_hidden(&m.sig, n, None) => return true,
                        Val::Top(sigs) if sigs.iter().any(|s| self.may_be_hidden(s, n, None)) => return true,
                        _ => {}
                    }
                }
                // Of a `Box<in T>`, the resolver gives a `T` for what is any value at all.
                K::DotQualified | K::SafeQualified => {
                    let of = f.tree.first_child(n).map_or(Ty::Unknown, |r| self.type_of(r));
                    if matches!(&of, Ty::Class { args, .. } if args.iter().any(|a| a.variance == ty::Variance::In)) || self.may_be_null(n) {
                        return true;
                    }
                }
                // An `if` without `else` is no value.
                K::If if f.tree.child(n, K::Else).is_none() => return true,
                K::ArrayAccess => {
                    let of = f.tree.first_child(n).map_or(Ty::Unknown, |r| self.type_of(r));
                    if !ty::fq_of(&of).is_some_and(|c| c.starts_with("kotlin.")) {
                        return true;
                    }
                }
                K::Call => {
                    let Some((cands, others)) = self.callees_or(n) else { return true };
                    if !cands.iter().all(|c| others.iter().all(|o| o.ret == c.sig.ret && o.tparams.is_empty())) || !self.inferred_from(n, &cands, &mut todo) {
                        return true;
                    }
                }
                _ => {}
            }
            todo.extend(f.tree.children(n));
        }
        false
    }

    /// Adds to `todo` the arguments of a call that the type parameters of its functions' results
    /// are inferred from: of a lambda that gives one, what the lambda does. False: not worked out.
    fn inferred_from(&mut self, call: u32, cands: &[Cand], todo: &mut Vec<u32>) -> bool {
        let f = self.f;
        for c in cands.iter().filter(|c| !c.sig.tparams.is_empty()) {
            let of_result = |t: &Ty| c.sig.tparams.iter().any(|p| names_param(&c.sig.ret, p) && names_param(t, p));
            for a in psi::value_args(f, call).chain(f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument)) {
                let trailing = f.tree.k(a) == K::LambdaArgument;
                let Some(e) = (if trailing { f.tree.last_child(a) } else { psi::arg_expression(f, a) }) else { return false };
                let e = psi::deparenthesize(f, e);
                if f.tree.k(e) != K::Lambda {
                    todo.push(e);
                    continue;
                }
                let gives = |p: &SParam| ty::fn_parts(&p.ty).is_none_or(|(_, _, ret)| of_result(ret));
                if !c.sig.params.iter().any(|p| gives(p) && of_result(&p.ty)) {
                    continue;
                }
                if f.tree.descendants(e).any(|d| f.tree.k(d) == K::Return) {
                    return false;
                }
                let block = f.tree.child(e, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::Block));
                todo.extend(block.and_then(|b| f.tree.last_child(b)));
            }
        }
        true
    }

    /// Whether what a lambda around `node` brings into scope is certain (its receiver above all).
    pub(crate) fn lambdas_are_certain(&mut self, node: u32) -> bool {
        let f = self.f;
        let mut n = node;
        while let Some(p) = f.tree.parent_of(n) {
            if f.tree.k(p) == K::Lambda {
                if let Exp::Arg(call, _) = self.expected(p) {
                    let Some(cands) = self.callees(call) else { return false };
                    // What its type parameters are inferred from: `with(x) { … }`.
                    let mut from: Vec<u32> = self.call_receiver(call).into_iter().collect();
                    if cands.iter().any(|c| !c.sig.tparams.is_empty()) {
                        from.extend(psi::value_args(f, call).filter_map(|a| psi::arg_expression(f, a)));
                    }
                    if from.into_iter().any(|e| self.rests_on_a_guess(e)) {
                        return false;
                    }
                }
            }
            n = p;
        }
        true
    }

    /// Whether `s`, a function with one parameter of type `Any`, takes the argument.
    fn takes_as_any(&mut self, s: &Sig, g: &Given) -> bool {
        self.fits(s, &g.shape) && g.args.iter().all(|a| a.not_null && Self::param_at(s, &a.pos).is_some_and(|p| !p.vararg && ty::is_class(&p.ty, "kotlin.Any")))
    }

    /// Whether nothing an implicit receiver brings under a name takes the argument: its members
    /// (extensions among them, whatever they extend) and
    /// the extensions in scope that may apply to it.
    fn receiver_cannot_take(&mut self, r: &Recv, name: &[u8], a: &Given, casts: &[(Ty, Ty)]) -> bool {
        let n = name_str(name);
        let (mems, nodes, complete) = self.recv_members(r, name);
        if !complete || !mems.iter().all(|m| self.member_cannot_take(m, n, a, casts)) {
            return false;
        }
        for nd in nodes {
            let past = self.f.tree.k(nd) == K::Fun && self.local_fun_cand(nd).is_some_and(|c| self.cannot_take(&c, a));
            if !past {
                return false;
            }
        }
        // The class's scope: nested classes.
        if let Some(node) = r.node {
            let direct = match &r.ty {
                Ty::Class { .. } => vec![r.ty.clone()],
                _ => self.node_supers(node).0,
            };
            for t in direct {
                let Some(fq) = ty::fq_of(&t) else { return false };
                let lin = self.lin(fq);
                for item in lin.items.iter().filter_map(ty::fq_of) {
                    if self.static_value(item, n).is_some() {
                        return false;
                    }
                }
            }
        }
        let (exts, known) = self.exts_but(name, true);
        known
            && exts.iter().all(|e| {
                let c = Cand { sig: e.clone(), env: Env::new(), recv: None };
                e.kind == SigKind::Fun && (self.cannot_take(&c, a) || matches!(self.recv_ext_applies(e, r), Tri::No))
            })
    }

    fn member_cannot_take(&mut self, m: &Mem, name: &str, a: &Given, casts: &[(Ty, Ty)]) -> bool {
        match m.sig.kind {
            SigKind::Fun => self.cannot_take(&Cand { sig: m.sig.clone(), env: m.env.clone(), recv: None }, a),
            SigKind::Prop if m.sig.recv.is_none() => self.cast_value_cannot_take(&subst(&m.sig.ret, &m.env), name, a, casts),
            _ => false,
        }
    }

    /// `value_cannot_take` for a value declared with type `t`, whatever a cast in `casts` makes of it.
    fn cast_value_cannot_take(&mut self, t: &Ty, name: &str, a: &Given, casts: &[(Ty, Ty)]) -> bool {
        self.value_cannot_take(t, name, a)
            && casts.iter().all(|(of, to)| {
                let related = match (ty::fq_of(t), ty::fq_of(of)) {
                    (Some(x), Some(y)) => self.as_super(t, y) != Err(()) || self.as_super(of, x) != Err(()),
                    _ => true,
                };
                !related || self.value_cannot_take(to, name, a)
            })
    }

    /// Whether a value of type `t` certainly cannot be called with the argument: it is of no
    /// function type and has no `invoke`, or none that takes the argument.
    fn value_cannot_take(&mut self, t: &Ty, name: &str, a: &Given) -> bool {
        let t = if ty::fn_parts(t).is_some() { t.clone() } else { ty::with_null(t.clone(), Null::NotNull) };
        match self.invoke_cands(&t, name, &a.shape) {
            Ok(cands) => cands.iter().all(|c| self.cannot_take(c, a)),
            Err(w) => w == Why::Unresolved,
        }
    }

    /// Whether the function `c` certainly does not take the arguments: another number of
    /// parameters, a name it has no parameter of, or a parameter of a type an argument's value
    /// is not of.
    fn cannot_take(&mut self, c: &Cand, g: &Given) -> bool {
        !self.fits(&c.sig, &g.shape)
            || self.lacks_an_argument(&c.sig, g)
            || g.args.iter().any(|a| match Self::param_at(&c.sig, &a.pos) {
                // (`name = array` gives a `vararg` parameter all its values.)
                Some(p) if p.vararg && matches!(a.pos, ArgPos::Named(_)) && matches!(&a.value, Value::Ty(t) if ty::fq_of(t).is_none_or(|t| t.ends_with("Array"))) => false,
                Some(p) => {
                    let t = subst(&p.ty, &c.env);
                    self.is_no_value_of(&t, &c.sig, a)
                }
                None => matches!(a.pos, ArgPos::Named(_)) && c.sig.flags & flag::FN_INVOKE == 0 && !self.is_java(&c.sig.owner),
            })
    }

    /// Whether a parameter that needs an argument has none: `fits` only counts them, and a lambda
    /// after the parentheses is the last parameter's.
    fn lacks_an_argument(&self, s: &Sig, g: &Given) -> bool {
        let has = |p: &SParam| g.args.iter().any(|a| Self::param_at(s, &a.pos).is_some_and(|q| std::ptr::eq(p, q)));
        s.params.iter().any(|p| !p.has_default && !p.vararg && !has(p))
    }

    /// Whether the function `c` certainly takes the arguments.
    fn surely_takes(&mut self, c: &Cand, g: &Given) -> bool {
        if g.types != 0 && g.types != c.sig.tparams.len() {
            return false;
        }
        let mut taken = vec![false; c.sig.params.len()];
        for a in &g.args {
            let Some(at) = Self::param_at(&c.sig, &a.pos).and_then(|p| c.sig.params.iter().position(|q| std::ptr::eq(p, q))) else { return false };
            let p = &c.sig.params[at];
            if p.vararg || std::mem::replace(&mut taken[at], true) {
                return false;
            }
            let t = subst(&p.ty, &c.env);
            let passes = match self.f.tree.k(a.e) {
                K::Lambda => self.surely_takes_lambda(&t, a.e),
                _ => match &t {
                    // Whatever it is, it is an `Any?`, and a type parameter without a bound is
                    // inferred to be what it is.
                    Ty::Class { fq, null: Null::Nullable, .. } if &**fq == "kotlin.Any" => true,
                    Ty::Param { name, .. } => c.sig.tparams.iter().any(|t| **t == **name) && !c.sig.bounds.iter().any(|(b, _)| **b == **name),
                    _ => self.surely_passes(a.e, &t),
                },
            };
            if !passes {
                return false;
            }
        }
        c.sig.params.iter().zip(&taken).all(|(p, &t)| t || p.has_default || p.vararg)
    }

    /// Whether a lambda can be passed to a parameter of type `t`: a function type, or what a lambda
    /// is converted to, of as many parameters. What it does decides nothing: the compiler looks
    /// into it when it has chosen the function.
    fn surely_takes_lambda(&mut self, t: &Ty, lambda: u32) -> bool {
        let f = self.f;
        let Shape::Fn { arity, .. } = self.shape_of(t) else { return false };
        match f.tree.child(lambda, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::ValueParameterList)) {
            // (A parameter written with its type takes only that.)
            Some(l) => f.tree.children(l).filter(|&c| f.tree.k(c) == K::ValueParameter).count() == arity && !f.tree.descendants(l).any(|d| f.tree.k(d) == K::TypeReference),
            None => arity <= 1,
        }
    }

    /// Whether no function, nor what one is converted to, is a value of type `t`.
    fn takes_no_function(&mut self, t: &Ty) -> bool {
        let Ty::Class { fq, .. } = t else { return false };
        !ty::is_fn_class(fq) && !fq.starts_with("kotlin.reflect.") && !matches!(&**fq, "kotlin.Any" | "kotlin.Function" | "java.io.Serializable") && matches!(self.sam_of(t), Some(None))
    }

    /// Whether the argument certainly cannot be passed to a parameter of type `t` of `s`.
    fn is_no_value_of(&mut self, t: &Ty, s: &Sig, a: &Arg) -> bool {
        const OF_INT: &[&str] = &["kotlin.Int", "kotlin.Long", "kotlin.Short", "kotlin.Byte", "kotlin.UInt", "kotlin.ULong", "kotlin.UShort", "kotlin.UByte", "kotlin.Number", "kotlin.Comparable", "java.io.Serializable"];
        let (fq, null) = match t {
            Ty::Class { flex_mut: true, .. } | Ty::Unknown => return false,
            Ty::Class { fq, null, .. } => (&**fq, *null),
            Ty::Param { name, .. } => {
                let bounds: Vec<Ty> = s.bounds.iter().filter(|(n, b)| **n == **name && matches!(b, Ty::Class { .. })).map(|(_, b)| b.clone()).collect();
                return bounds.iter().any(|b| self.is_no_value_of(b, s, a));
            }
        };
        if fq == "kotlin.Any" {
            return false;
        }
        if a.function {
            return self.takes_no_function(t);
        }
        match &a.value {
            // `Int` is more in Java than it is in Kotlin (`java.lang.constant.Constable`).
            Value::Ilt => !OF_INT.contains(&fq) && !fq.starts_with("java."),
            Value::Null => null == Null::NotNull,
            Value::Ty(of) => {
                let Some(class) = ty::fq_of(of) else { return false };
                if ty::is_fn_class(class) {
                    return self.takes_no_function(t);
                }
                // So are the other classes that Kotlin has for Java's: `String` is `Serializable`.
                if fq.starts_with("java.") && self.lin(class).items.iter().filter_map(ty::fq_of).any(|c| c.starts_with("kotlin.") && c != "kotlin.Any") {
                    return false;
                }
                // Every array is one, which its class file does not say.
                if fq == "kotlin.Cloneable" && class.ends_with("Array") {
                    return false;
                }
                // `1 + 2` is a constant, which converts as `1` does.
                if !a.exact && ty::is_class(of, "kotlin.Int") && OF_INT.contains(&fq) {
                    return false;
                }
                let of = ty::with_null(of.clone(), Null::NotNull);
                // An object of a class that is a function type is converted as a function is.
                let mut is_no = |target: &str| self.as_super(&of, target) == Err(());
                if ty::is_fn_class(fq) {
                    return is_no("kotlin.Function");
                }
                is_no(fq) && (is_no("kotlin.Function") || self.takes_no_function(t))
            }
            Value::Nothing | Value::Unit | Value::Unknown => false,
        }
    }

    /// `Name(…)` where `Name` is a class, an interface (a SAM constructor) or a typealias.
    fn class_call_cands(&mut self, fq: &str, out: &mut Vec<Cand>) -> Result<(), Why> {
        if let Some(id) = self.classifier(fq) {
            if self.w.decl(id).kind == DeclKind::TypeAlias {
                let ctx = self.decl_ctx(id, false);
                let t = match &self.w.decl(id).ret {
                    super::stub::Hint::Text(t) => self.resolve_text(t, &ctx),
                    _ => Ty::Unknown,
                };
                return match ty::fq_of(&t) {
                    Some(target) if !ty::is_fn_class(target) => {
                        let target = target.to_string();
                        self.class_call_cands(&target, out)
                    }
                    _ => Err(self.why(Why::Unsupported)),
                };
            }
        } else if self.class(fq).is_none() {
            // A library typealias.
            let t = if self.w.has_cp { self.w.cp.typealias(fq) } else { None };
            return match t.as_ref().and_then(ty::fq_of) {
                Some(target) if !ty::is_fn_class(target) && target != fq => {
                    let target = target.to_string();
                    self.class_call_cands(&target, out)
                }
                _ => Err(self.why(Why::Library)),
            };
        }
        if self.is_interface(fq) {
            if self.never_called(fq) {
                return Ok(());
            }
            let me = self.self_type(fq);
            return match self.sam_of(&me) {
                Some(Some((recv, params, ret))) => {
                    let extends = recv.is_some();
                    let types: Vec<Ty> = recv.into_iter().chain(params).chain(std::iter::once(ret)).collect();
                    let mut fnty = ty::cls_args(&format!("kotlin.Function{}", types.len() - 1), types);
                    if let Ty::Class { ext_fn, .. } = &mut fnty {
                        *ext_fn = extends;
                    }
                    let tparams = match self.class(fq) {
                        Some(c) => self.class_tparams(&c),
                        None => Vec::new(),
                    };
                    out.push(Cand {
                        sig: Arc::new(Sig { name: "<init>".into(), kind: SigKind::Ctor, owner: fq.into(), member: true, recv: None, params: vec![SParam { name: "function".into(), ty: fnty, has_default: false, vararg: false, flags: 0 }], ret: me, tparams, bounds: Vec::new(), flags: 0, decl: None }),
                        env: Env::new(),
                        recv: None,
                    });
                    Ok(())
                }
                _ => Err(self.why(Why::Unsupported)),
            };
        }
        self.ctor_cands(fq, out)
    }

    /// The type of a call: what every candidate returns, if they agree. The function's own
    /// type parameters are bound as `solve::infer_env` binds them; the rest is unknown.
    pub fn call_type(&mut self, call: u32) -> Ty {
        let Ok(cands) = self.call_cands_rc(call) else { return Ty::Unknown };
        let mut out: Option<Ty> = None;
        for c in cands.iter() {
            let ret = match &c.sig.ret {
                // A function of this file without a declared type: its expression body's.
                Ty::Unknown => match self.node_of_sig(&c.sig) {
                    Some(n) if c.sig.kind == SigKind::Fun => self.own_body_type(n),
                    _ => Ty::Unknown,
                },
                r => r.clone(),
            };
            let env = if c.sig.tparams.is_empty() || !super::solve::mentions_param(&ret) { c.env.clone() } else { self.infer_env(call, c, true) };
            let t = ty::subst_erase_unbound(&ret, &env);
            match &out {
                None => out = Some(t),
                Some(o) if *o == t => {}
                Some(o) => {
                    // The same class with different arguments: the class is still known.
                    match (ty::fq_of(o), ty::fq_of(&t)) {
                        (Some(a), Some(b)) if a == b => out = Some(cls(a)),
                        _ => {
                            self.why(Why::Overload);
                            return Ty::Unknown;
                        }
                    }
                }
            }
        }
        out.unwrap_or(Ty::Unknown)
    }

    // --- lambdas --------------------------------------------------------------------------

    /// The single abstract method of an interface, as (receiver, parameters, result): `Some(None)` when
    /// the type is not such an interface, `None` when that cannot be told.
    fn sam_of(&mut self, t: &Ty) -> Option<Option<Sam>> {
        let Ty::Class { fq, .. } = t else { return Some(None) };
        let c = self.class(fq)?;
        match &c {
            Cls::Proj(id) => {
                let d = self.w.decl(*id);
                if d.kind != DeclKind::Interface || d.flags & flag::FUN_INTERFACE == 0 {
                    return Some(None);
                }
                if !d.supers.is_empty() {
                    return None;
                }
                let fsd = &self.w.files[id.0 as usize];
                let funs: Vec<u32> = d.children.iter().copied().filter(|&k| fsd.decls[k as usize].kind == DeclKind::Fun).collect();
                // Which of several functions is the abstract one is not in the stub.
                let [one] = funs.as_slice() else { return None };
                let sig = self.proj_sig((id.0, *one));
                let env = self.env_of(t);
                Some(Some((sig.recv.as_ref().map(|t| subst(t, &env)), sig.params.iter().map(|p| subst(&p.ty, &env)).collect(), subst(&sig.ret, &env))))
            }
            Cls::Lib(l) => {
                if l.kind != cp::ClassKind::Interface {
                    return Some(None);
                }
                if l.origin != cp::Origin::Java && l.flags & cp::class_flags::FUN_INTERFACE == 0 {
                    return Some(None);
                }
                let lin = self.lin(fq);
                if !lin.complete {
                    return None;
                }
                let env = self.env_of(t);
                let mut found: Option<Sam> = None;
                for item in lin.items.iter() {
                    let item = subst(item, &env);
                    let Some(Cls::Lib(il)) = ty::fq_of(&item).and_then(|q| self.class(q)) else { continue };
                    if il.kind != cp::ClassKind::Interface {
                        continue;
                    }
                    let ienv = self.env_of(&item);
                    for m in il.members.iter().filter(|m| m.kind == cp::CallableKind::Fun && m.flags & cp::callable_flags::ABSTRACT != 0 && m.flags & cp::callable_flags::STATIC == 0) {
                        if matches!(&*m.name, "equals" | "hashCode" | "toString") {
                            continue;
                        }
                        let sig = (m.receiver.as_ref().map(|t| subst(t, &ienv)), m.params.iter().map(|p| subst(&p.ty, &ienv)).collect::<Vec<Ty>>(), subst(&m.ret, &ienv));
                        match &found {
                            None => found = Some(sig),
                            // An override repeated in a subinterface is the same method.
                            Some(prev) if prev.1.len() == sig.1.len() && prev.0.is_some() == sig.0.is_some() => {}
                            Some(_) => return Some(None),
                        }
                    }
                }
                Some(found)
            }
        }
    }

    fn shape_of(&mut self, t: &Ty) -> Shape {
        match t {
            Ty::Unknown => Shape::Unknown,
            // A type parameter nothing bound: the lambda is typed on its own.
            Ty::Param { .. } => Shape::NotFn,
            Ty::Class { fq, .. } => {
                if let Some((recv, params, _)) = ty::fn_parts(t) {
                    return Shape::Fn { arity: params.len(), recv: recv.cloned(), params: params.into_iter().cloned().collect() };
                }
                if matches!(&**fq, "kotlin.Any" | "kotlin.Function") {
                    return Shape::NotFn;
                }
                match self.sam_of(t) {
                    Some(Some((recv, params, _))) => Shape::Fn { arity: params.len(), recv, params },
                    Some(None) => Shape::NotFn,
                    None => Shape::Unknown,
                }
            }
        }
    }

    pub(crate) fn expected(&mut self, lambda: u32) -> Exp {
        let f = self.f;
        let mut e = lambda;
        let mut p = match f.tree.parent_of(e) {
            Some(p) => p,
            None => return Exp::Unknown,
        };
        while matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated) {
            e = p;
            p = match f.tree.parent_of(e) {
                Some(p) => p,
                None => return Exp::Unknown,
            };
        }
        match f.tree.k(p) {
            K::LambdaArgument => match f.tree.parent_of(p) {
                Some(call) if f.tree.k(call) == K::Call => Exp::Arg(call, ArgPos::Trailing),
                _ => Exp::Unknown,
            },
            K::ValueArgument => {
                let Some(list) = f.tree.parent_of(p) else { return Exp::Unknown };
                let Some(call) = f.tree.parent_of(list) else { return Exp::Unknown };
                if f.tree.k(call) != K::Call || f.own_token(p, T::Mul).is_some() {
                    return Exp::Unknown;
                }
                if let Some(n) = f.tree.child(p, K::ValueArgumentName) {
                    return Exp::Arg(call, ArgPos::Named(name_str(f.text(n)).into()));
                }
                let mut i = 0;
                for a in f.tree.children(list) {
                    if a == p {
                        break;
                    }
                    if f.tree.k(a) != K::ValueArgument {
                        continue;
                    }
                    // A positional argument after a named or spread one: its place is not its index.
                    if f.tree.child(a, K::ValueArgumentName).is_some() || f.own_token(a, T::Mul).is_some() {
                        return Exp::Unknown;
                    }
                    i += 1;
                }
                Exp::Arg(call, ArgPos::Index(i))
            }
            K::Property => {
                if psi::initializer(f, p) != Some(e) {
                    return Exp::Unknown;
                }
                match super::stub::receiver_and_type(f, p).1 {
                    Some(t) => Exp::Ty(self.type_of_ref(t)),
                    None => Exp::None,
                }
            }
            K::ValueParameter => match f.tree.child(p, K::TypeReference) {
                Some(t) => Exp::Ty(self.type_of_ref(t)),
                None => Exp::Unknown,
            },
            K::Fun => match super::stub::receiver_and_type(f, p).1 {
                Some(t) => Exp::Ty(self.type_of_ref(t)),
                None if f.name(p).is_some() => Exp::None,
                None => Exp::Unknown,
            },
            // A lambda as a statement, called on the spot or used as a receiver: nothing expects
            // a type of it.
            K::Block => Exp::None,
            K::Call | K::DotQualified | K::SafeQualified if f.tree.first_child(p) == Some(e) => Exp::None,
            _ => Exp::Unknown,
        }
    }

    /// The type that is expected of the expression `e` where it stands, through the blocks and
    /// lambdas it is the value of: `Some(None)` when there is none, `None` when that cannot be told.
    fn wanted(&mut self, e: u32) -> Option<Option<Ty>> {
        if !self.may_expect(e) {
            return Some(None);
        }
        let f = self.f;
        let mut e = e;
        loop {
            let p = f.tree.parent_of(e)?;
            let owner = f.tree.parent_of(p)?;
            e = match f.tree.k(p) {
                K::Parenthesized | K::Labeled | K::Annotated => p,
                K::DotQualified | K::SafeQualified if f.tree.first_child(p) != Some(e) => p,
                K::Then | K::Else | K::WhenEntry => owner,
                K::Block => match f.tree.k(owner) {
                    K::Then | K::Else | K::WhenEntry | K::Catch => f.tree.parent_of(owner)?,
                    K::Try => owner,
                    K::FunctionLiteral => return self.wanted_result(f.tree.parent_of(owner)?),
                    _ => return None,
                },
                _ => break,
            };
        }
        match self.expected(e) {
            Exp::Unknown => None,
            Exp::None => Some(None),
            Exp::Ty(t) => Some(Some(t)),
            Exp::Arg(call, pos) => self.wanted_by(call, &pos, false),
        }
    }

    /// `wanted` for the value of a lambda.
    fn wanted_result(&mut self, lambda: u32) -> Option<Option<Ty>> {
        if let Exp::Arg(call, pos) = self.expected(lambda) {
            return self.wanted_by(call, &pos, true);
        }
        match self.wanted(lambda)? {
            Some(t) => self.result_of(&t).map(Some),
            None => Some(None),
        }
    }

    /// The type that every function a call may mean has for an argument, or for what the argument
    /// returns.
    fn wanted_by(&mut self, call: u32, pos: &ArgPos, result: bool) -> Option<Option<Ty>> {
        let cands = self.call_cands_rc(call).ok()?;
        let mut agreed: Option<Option<Ty>> = None;
        for c in cands.iter() {
            let p = Self::param_at(&c.sig, pos)?;
            let env = if c.sig.tparams.is_empty() { c.env.clone() } else { self.infer_env(call, c, false) };
            let mut t = subst(&p.ty, &env);
            if result {
                t = self.result_of(&t)?;
            }
            let t = self.settled(call, &c.sig, t)?;
            if agreed.as_ref().is_some_and(|a| *a != t) {
                return None;
            }
            agreed = Some(t);
        }
        agreed
    }

    fn result_of(&mut self, t: &Ty) -> Option<Ty> {
        match ty::fn_parts(t) {
            Some((_, _, ret)) => Some(ret.clone()),
            None => self.sam_of(t)?.map(|(_, _, ret)| ret),
        }
    }

    /// `t`, a type that the function `s` has for an argument of `call`. A type parameter that the
    /// other arguments leave open is what is expected of the call, where it is the call's type, and
    /// nothing where the result does not name it.
    fn settled(&mut self, call: u32, s: &Sig, t: Ty) -> Option<Option<Ty>> {
        let Ty::Param { name, .. } = &t else { return Some(Some(t)) };
        let f = self.f;
        let elsewhere = s.recv.iter().chain(s.params.iter().map(|p| &p.ty)).filter(|t| names_param(t, name)).count() > 1;
        let several = s.params.iter().any(|p| p.vararg && names_param(&p.ty, name)) && psi::value_args(f, call).count() > 1;
        if elsewhere || several || f.tree.child(call, K::TypeArgumentList).is_some() || !s.tparams.iter().any(|p| **p == **name) || s.bounds.iter().any(|(p, _)| **p == **name) {
            return None;
        }
        if !names_param(&s.ret, name) || !self.may_expect(call) {
            return Some(None);
        }
        match &s.ret {
            Ty::Param { .. } => self.wanted(call),
            _ => None,
        }
    }

    /// What the lambda `lambda` (a `K::Lambda`) is given where it stands.
    pub fn lambda_sig(&mut self, lambda: u32) -> Rc<LamSig> {
        if let Some(s) = self.lams.get(&lambda) {
            return s.clone();
        }
        let unknown = Rc::new(LamSig::default());
        // Marked apart from the lambda's own type, which may be asked while it is being given.
        let key = lambda | SIG_MARK;
        if self.cycle(key) {
            return unknown;
        }
        let vague = self.vague;
        self.busy.push(key);
        let sig = self.lambda_sig_inner(lambda);
        self.busy.pop();
        self.c.stats.lambdas += 1;
        if sig.known {
            self.c.stats.lambdas_known += 1;
        }
        if self.trace.is_some() {
            let d = if sig.known { format!("{} parameters, receiver {}", sig.arity, sig.recv.as_ref().map(|r| r.to_string()).unwrap_or("none".into())) } else { "unknown".to_string() };
            self.tr(lambda, "lambda", &d);
        }
        let sig = Rc::new(sig);
        if self.keep() && self.vague == vague {
            self.lams.insert(lambda, sig.clone());
        }
        sig
    }

    fn lambda_sig_inner(&mut self, lambda: u32) -> LamSig {
        let f = self.f;
        // How many parameters the lambda declares itself, if it declares any.
        let lit = f.tree.child(lambda, K::FunctionLiteral).unwrap_or(lambda);
        let declared: Option<usize> = if f.tree.child(lit, K::ValueParameterList).is_some() || f.own_token(lit, T::Arrow).is_some() { Some(psi::value_params(f, lit).count()) } else { None };
        let shapes: Vec<Shape> = match self.expected(lambda) {
            Exp::Unknown => {
                self.why(Why::Unsupported);
                return LamSig::default();
            }
            // The last of a block may be the value of what the block is in.
            Exp::None => match self.wanted(lambda) {
                Some(None) => vec![Shape::NotFn],
                Some(Some(t)) => vec![self.shape_of(&t)],
                None => {
                    self.why(Why::Unsupported);
                    return LamSig::default();
                }
            },
            Exp::Ty(t) => vec![self.shape_of(&t)],
            Exp::Arg(call, pos) => {
                let Ok(cands) = self.call_cands_rc(call) else { return LamSig::default() };
                let mut v = Vec::new();
                let mut declared = Vec::new();
                for c in cands.iter() {
                    let Some(p) = Self::param_at(&c.sig, &pos) else { continue };
                    let env = if c.sig.tparams.is_empty() { c.env.clone() } else { self.infer_env(call, c, false) };
                    let t = subst(&p.ty, &env);
                    v.push(match self.settled(call, &c.sig, t) {
                        Some(Some(t)) => self.shape_of(&t),
                        Some(None) => Shape::NotFn,
                        None => Shape::Unknown,
                    });
                    declared.push(subst(&p.ty, &c.env));
                }
                // Where one takes a function, the call is of no overload that takes something else
                // there (Coil's `target(Target?)` beside `target(onStart = {}, …)`).
                if v.iter().any(|s| matches!(s, Shape::Fn { .. })) && v.iter().any(|s| matches!(s, Shape::NotFn)) {
                    let mut declared = declared.iter();
                    v.retain(|s| {
                        let t = declared.next();
                        !(matches!(s, Shape::NotFn) && t.is_some_and(|t| self.takes_no_function(t)))
                    });
                }
                v
            }
        };
        let mut agreed: Option<Shape> = None;
        for s in shapes {
            match &s {
                Shape::Unknown => {
                    self.why(Why::Overload);
                    return LamSig::default();
                }
                // A function type of another size cannot take this lambda.
                Shape::Fn { arity, .. } => match declared {
                    Some(k) if *arity != k => continue,
                    None if *arity > 1 => continue,
                    _ => {}
                },
                Shape::NotFn => {}
            }
            match &agreed {
                None => agreed = Some(s),
                Some(a) => {
                    let same = match (a, &s) {
                        (Shape::NotFn, Shape::NotFn) => true,
                        (Shape::Fn { arity: a1, recv: r1, .. }, Shape::Fn { arity: a2, recv: r2, .. }) => a1 == a2 && r1 == r2,
                        _ => false,
                    };
                    if !same {
                        self.why(Why::Overload);
                        return LamSig::default();
                    }
                    // Parameter types the candidates differ on are not known.
                    if let (Some(Shape::Fn { params: p1, .. }), Shape::Fn { params: p2, .. }) = (&mut agreed, &s) {
                        for (x, y) in p1.iter_mut().zip(p2) {
                            if x != y {
                                *x = Ty::Unknown;
                            }
                        }
                    }
                }
            }
        }
        match agreed {
            None => {
                self.why(Why::Overload);
                LamSig::default()
            }
            Some(Shape::NotFn) | Some(Shape::Unknown) => LamSig { known: true, arity: 0, recv: None, params: Vec::new() },
            Some(Shape::Fn { arity, recv, params }) => {
                // A receiver of unknown type would leave every name inside unknown.
                if matches!(recv, Some(Ty::Unknown)) || matches!(recv, Some(Ty::Param { .. })) {
                    self.why(Why::Receiver);
                    return LamSig::default();
                }
                LamSig { known: true, arity, recv, params: params.iter().map(ty::erase_params).collect() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classpath::Classpath;
    use crate::kotlin::{KtFile, KtWorkspace, K};
    use crate::sem::stub::extract;
    use crate::sem::{Cache, Sem, World};

    /// `E.entries` of a project's or a library's enum is `kotlin.enums.EnumEntries<E>`; a
    /// companion's own `entries` and an enum entry named so are not it.
    #[test]
    fn enum_entries_is_typed() {
        let Some(_) = crate::test_support::classpath_file("enum_entries_is_typed") else { return };
        let src = "enum class Z { A }\nenum class C { A; companion object { val entries = 1 } }\nenum class N { entries }\nval z = Z.entries\nval l = DeprecationLevel.entries\nval c = C.entries\nval n = N.entries\n";
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("Test.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let world = World::build(vec![extract(&f, 0)], Classpath::open(&crate::test_support::classpath_entries()), true);
        let mut cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[0], &mut cache);
        let types: Vec<String> = (0..f.tree.len() as u32).filter(|&n| f.tree.k(n) == K::Property).filter_map(|n| psi::initializer(&f, n)).map(|i| format!("{:?}", ty::fq_of(&sem.type_of(i)))).collect();
        assert_eq!(types, ["Some(\"kotlin.Int\")", "Some(\"kotlin.enums.EnumEntries\")", "Some(\"kotlin.enums.EnumEntries\")", "Some(\"kotlin.Int\")", "Some(\"N\")"]);
    }

    #[test]
    fn long_string_plus_chain_does_not_go_exponential() {
        let mut src = String::from("val s = \"a\"");
        for _ in 0..150 {
            src.push_str(" + \"b\"");
        }
        src.push_str("\nval short = \"a\" + \"b\"\nval wide = 1L + 1.0\n");

        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("Test.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let stub = extract(&f, 0);
        let world = World::build(vec![stub], Classpath::open(&[]), true);
        let mut cache = Cache::default();
        let mut sem = Sem::new(&f, &world, &world.files[0], &mut cache);

        let mut props = Vec::new();
        for n in 0..f.tree.len() as u32 {
            if f.tree.k(n) == K::Property {
                if let Some(init) = psi::initializer(&f, n) {
                    props.push(sem.type_of(init));
                }
            }
        }
        assert_eq!(props.len(), 3);
        assert!(matches!(props[0], Ty::Unknown));
        assert!(ty::is_class(&props[1], "kotlin.String"));
        assert!(ty::is_class(&props[2], "kotlin.Double"));
    }

    /// A class declared in two source sets of a multiplatform module (`androidMain` and
    /// `iosMain`) is resolved, from a file of one of them, to that set's declaration; from a
    /// set with none of its own (`commonMain`) it stays unknown.
    #[test]
    fn a_class_in_two_source_sets_resolves_to_the_users_set() {
        use crate::sem::stub::source_set_of;
        assert_eq!(source_set_of("shared/src/androidMain/kotlin/p/A.kt"), "shared/src/androidMain");
        assert_eq!(source_set_of("src/main/kotlin/A.kt"), "src/main");
        assert_eq!(source_set_of("src/A.kt"), "");
        assert_eq!(source_set_of("A.kt"), "");
        let files = [
            ("shared/src/androidMain/kotlin/p/Holder.kt", "package p\nclass Holder { fun size(): Alpha = Alpha() }\n"),
            ("shared/src/iosMain/kotlin/p/Holder.kt", "package p\nclass Holder { fun size(): Beta = Beta() }\n"),
            ("shared/src/androidMain/kotlin/p/Use.kt", "package p\nfun use(h: Holder) { val s = h.size() }\n"),
            ("shared/src/iosMain/kotlin/p/Use.kt", "package p\nfun use(h: Holder) { val s = h.size() }\n"),
            ("app/src/androidMain/kotlin/p/Other.kt", "package p\nfun other(h: Holder) { val s = h.size() }\n"),
            ("shared/src/commonMain/kotlin/p/Common.kt", "package p\nfun common(h: Holder) { val s = h.size() }\n"),
            ("shared/src/commonMain/kotlin/p/Types.kt", "package p\nclass Alpha\nclass Beta\n"),
        ];
        let parsed: Vec<KtWorkspace> = files
            .iter()
            .map(|(_, src)| {
                let mut ws = KtWorkspace::default();
                ws.parse(src.as_bytes());
                ws
            })
            .collect();
        let kts: Vec<KtFile> = files.iter().zip(&parsed).map(|((path, src), ws)| KtFile::new(path, src.as_bytes(), &ws.lexed, &ws.tree)).collect();
        let stubs = kts
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let mut s = extract(f, i as u32);
                s.set = source_set_of(files[i].0).into();
                s
            })
            .collect();
        let world = World::build(stubs, Classpath::open(&[]), true);
        let mut cache = Cache::default();
        let mut size_of = |i: usize| {
            let f = &kts[i];
            let mut sem = Sem::new(f, &world, &world.files[i], &mut cache);
            let n = (0..f.tree.len() as u32).find(|&n| f.tree.k(n) == K::Property).unwrap();
            sem.type_of(psi::initializer(f, n).unwrap())
        };
        assert!(ty::is_class(&size_of(2), "p.Alpha"));
        assert!(ty::is_class(&size_of(3), "p.Beta"));
        // Another module's androidMain: the androidMain declaration.
        assert!(ty::is_class(&size_of(4), "p.Alpha"));
        assert!(matches!(size_of(5), Ty::Unknown));
    }
}
