//! Flow typing: the type a stable value has at a place in the code (smart casts), which
//! expressions are of type `Nothing`, and which code is not reachable.
//!
//! One body at a time (a function, a property with its accessors, an initializer block), and
//! only when something asks about a node of it: the body is walked once in evaluation order, as
//! the compiler's own analysis walks it (one pass, loops not iterated: what a loop or a lambda
//! that may run more than once assigns is forgotten where it starts). The walk carries, for
//! every value it has seen, what the code so far says of it beyond its declared type:
//!
//! - whether it is `null` (`x == null`, `x!!`, `x ?: return`, `x?.y != null`, `x is T`,
//!   `require(x != null)`, an assignment of a value that is not `null`, …);
//! - a class narrower than the declared one (`x is T`, `x as T`, an assignment);
//! - what a local `val` says of other values when it is tested later (`val ok = x != null`,
//!   `val n = x?.length`), and which local stands for which (`val y = x`).
//!
//! and whether the place is reached. Each answer has three values, as everywhere in the
//! resolver. What the walk records for a place is certain: where the compiler may know more
//! than was worked out here (a call with a contract this code does not read, a call it cannot
//! resolve, a value whose stability is not certain), the value is marked unknown from there
//! on, and where it may know less the same. A rule that gets unknown says nothing.
//!
//! Which values are stable is the compiler's rule (K2): a local `val`, a parameter, `this`, a
//! local `var` that no closure writes concurrently, and a member or top-level `val` without a
//! getter or a delegate, final, declared in the module that reads it. In a multi-module Gradle
//! build, non-`const` properties from another module are `Stab::Unstable` (matching Kotlin's
//! `SMARTCAST_IMPOSSIBLE` across modules); in a flat CLI run (`modules.is_empty()`) every
//! project file shares one module as detekt's single-module run does; a library's property never is.
//!
//! Everything here was settled against the real detekt's reports of the compiler's own
//! diagnostics, case by case (the fixtures of the rules that read this are those cases).

use super::fx::FxMap;
use super::infer::{Exp, Qual, Val};
use super::solve::{is_assignment, mentions_param, when_body, when_has_else, Value};
use super::stub::{flag, DeclId, DeclKind, NONE};
use super::ty::{self, cls, Null, Ty};
use super::{name_b, name_str, Cls, Level, Local, Sem, SigKind};
use crate::classpath as cp;
use crate::kotlin::{K, T};
use crate::rules::psi;
use std::ops::ControlFlow;
use std::rc::Rc;

/// Whether a place in the code is reached.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reach {
    Alive,
    /// The compiler reports the code there as unreachable.
    Dead,
    /// Not worked out: after a call that cannot be resolved (it may return `Nothing`), in a
    /// part of the file no body contains.
    Maybe,
}

/// Whether a type admits `null`, as the compiler's diagnostics ask it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nn {
    /// It cannot be `null` (`String`, a value smart cast from `String?`).
    NotNull,
    /// It is marked nullable (`String?`).
    Nullable,
    /// From Java without a nullability annotation (`String!`): neither of the two above.
    Platform,
    Unknown,
}

/// The type of an expression where it stands, smart casts applied.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowTy {
    /// The class and arguments; `Ty::Unknown` when not known (`nn` may still be).
    pub ty: Ty,
    pub nn: Nn,
}

impl FlowTy {
    pub fn of(t: Ty) -> FlowTy {
        let nn = match &t {
            Ty::Class { null: Null::NotNull, .. } => Nn::NotNull,
            Ty::Class { null: Null::Nullable, .. } | Ty::Param { null: Null::Nullable, .. } => Nn::Nullable,
            Ty::Class { null: Null::Platform, .. } => Nn::Platform,
            // A type parameter can be null or not by its bounds, which are not looked at.
            _ => Nn::Unknown,
        };
        FlowTy { ty: t, nn }
    }

    pub fn unknown() -> FlowTy {
        FlowTy { ty: Ty::Unknown, nn: Nn::Unknown }
    }

    /// `ty` with `nn` written into it where it is known.
    fn ty_marked(&self) -> Ty {
        match self.nn {
            Nn::NotNull => ty::with_null(self.ty.clone(), Null::NotNull),
            Nn::Nullable => ty::with_null(self.ty.clone(), Null::Nullable),
            _ => self.ty.clone(),
        }
    }
}

/// What the flow says of a value being `null`, beyond its declared type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NullF {
    /// Nothing.
    Decl,
    NotNull,
    /// It is `null` (`x == null` held).
    IsNull,
    /// Nothing or not null: the compiler may know it is not null where this code does not.
    MaybeNn,
    Unknown,
}

#[derive(Clone, PartialEq, Debug)]
enum ClassF {
    Decl,
    To(Ty),
    Unknown,
}

#[derive(Clone, PartialEq, Debug)]
struct Info {
    null: NullF,
    class: ClassF,
}

const DECL: Info = Info { null: NullF::Decl, class: ClassF::Decl };
/// What a value has where the compiler may know more than was walked (a class's initializers).
const FOG: Info = Info { null: NullF::MaybeNn, class: ClassF::Unknown };
const UNKNOWN: Info = Info { null: NullF::Unknown, class: ClassF::Unknown };

/// What a local `val` implies of other values when it is true, false, or not null.
struct Imp {
    t: Vec<(u32, Info, u32)>,
    f: Vec<(u32, Info, u32)>,
    nn: Vec<(u32, Info, u32)>,
}

/// What is known where the walk stands.
///
/// Code after a jump is walked too, as the compiler does it: what is known there goes on in a
/// straight line, and where two paths meet in dead code both count (alive, only the paths that
/// are alive do: `if (x == null) return` leaves `x` not null after it, and says nothing of `x`
/// where the `if` itself is never reached). Where it is not known whether the code is reached
/// (`Maybe`), what is recorded holds either way.
#[derive(Clone)]
struct State {
    reach: Reach,
    /// No path at all leads here: what a merge starts from.
    none: bool,
    /// For `Maybe`: which unknown made it so. Two states of one origin are reached or not
    /// together.
    origin: u32,
    vars: Vec<(u32, Info)>,
    imps: Vec<(u32, Rc<Imp>)>,
    /// A local that stands for another value: (the local, the value).
    alias: Vec<(u32, u32)>,
    /// Two values that may be one to the compiler: a fact about either leaves the other unknown.
    links: Vec<(u32, u32)>,
    /// Values whose members' facts are unknown.
    murky: Vec<u32>,
    /// Locals that stand for the value of a safe call (`val n = o?.v`), with what their own
    /// type says where nothing is known of that value: `Nullable` (`o` could be `null` there),
    /// `NotNull` (`o` was known not to be: the local is `o.v`), `Unknown`.
    own: Vec<(u32, Nn)>,
}

impl State {
    fn new() -> State {
        State { reach: Reach::Alive, none: false, origin: 0, vars: Vec::new(), imps: Vec::new(), alias: Vec::new(), links: Vec::new(), murky: Vec::new(), own: Vec::new() }
    }

    fn dead() -> State {
        let mut s = State::new();
        s.reach = Reach::Dead;
        s.none = true;
        s
    }

    fn info(&self, fb: &Fb, id: u32) -> Info {
        if let Some((_, i)) = self.vars.iter().find(|(v, _)| *v == id) {
            return i.clone();
        }
        let v = &fb.vars[id as usize];
        if !self.murky.is_empty() && v.parent != NONE && self.murky.iter().any(|&m| fb.under(id, m)) {
            return UNKNOWN;
        }
        DECL
    }

    fn set(&mut self, fb: &Fb, id: u32, info: Info) {
        let default = DECL;
        let murky = !self.murky.is_empty() && self.murky.iter().any(|&m| fb.under(id, m));
        match self.vars.iter().position(|(v, _)| *v == id) {
            Some(i) if info == default && !murky => {
                self.vars.swap_remove(i);
            }
            Some(i) => self.vars[i].1 = info,
            None if info == default && !murky => {}
            None => self.vars.push((id, info)),
        }
    }

    fn maybe(&mut self) {
        if self.reach != Reach::Dead {
            self.reach = Reach::Maybe;
            self.origin = fresh_origin();
        }
    }

    /// What ran in between ended with reach `r`.
    fn then(&mut self, r: Reach) {
        match r {
            Reach::Dead => self.reach = Reach::Dead,
            Reach::Maybe => self.maybe(),
            Reach::Alive => {}
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Root {
    /// A local variable, a parameter: its node.
    Local(u32),
    /// The `it` of a lambda.
    It(u32),
    /// `this` of the class, function or lambda at a node; `true`: the class's companion.
    This(u32, bool),
    /// A class or object named as a qualifier: `Obj` of `Obj.x`.
    Qual(Box<str>),
    Top(DeclId),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Seg {
    Decl(DeclId),
    Node(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stab {
    Stable,
    Unstable,
    Unknown,
}

fn worst(a: Stab, b: Stab) -> Stab {
    match (a, b) {
        (Stab::Unstable, _) | (_, Stab::Unstable) => Stab::Unstable,
        (Stab::Unknown, _) | (_, Stab::Unknown) => Stab::Unknown,
        _ => Stab::Stable,
    }
}

struct Var {
    root: Root,
    path: Vec<Seg>,
    name: Box<[u8]>,
    stab: Stab,
    base: FlowTy,
    /// The declaration of a local `var` this is (not one of its members), or `NONE`.
    var_decl: u32,
    /// The value this is a member of.
    parent: u32,
    /// Its type may not be the compiler's in its arguments (inferred from what is not
    /// `reliable`).
    loose: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum KeyRes {
    Var(u32),
    /// No value a smart cast applies to: its type is the declared one.
    NotVar,
    /// It may be one, and which is not worked out: its type is unknown.
    Lost,
}

/// How the function a lambda is passed to runs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// Once, on the spot (`run`, `let`, `apply`, …).
    Once,
    /// On the spot, any number of times: a lambda given to an inline function (`forEach`).
    InPlace,
    /// Later, or not at all, as far as the compiler knows: no contract says otherwise.
    Not,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CallKind {
    /// Not resolved.
    Unknown,
    /// Resolved, with a contract this code does not know.
    Contract,
    Plain,
    /// It runs its lambda on the spot, any number of times.
    InPlace,
    Scope,
    /// `require(c)`, `check(c)`.
    RequireCond,
    /// `requireNotNull(x)`, `checkNotNull(x)`.
    RequireNotNull,
    /// `x.isNullOrEmpty()`, `x.isNullOrBlank()`.
    NullOrEmpty,
}

struct Frame {
    label: Option<Box<[u8]>>,
    breaks: Vec<State>,
    continues: Vec<State>,
}

/// What a `when` branches on.
#[derive(Clone, Copy)]
enum Subj {
    Node(u32),
    Var(u32),
}

/// The walk of one body.
struct Fb {
    tab: usize,
    root: u32,
    end: u32,
    vars: Vec<Var>,
    ids: FxMap<(Root, Vec<Seg>), u32>,
    /// How many times each value was assigned so far, in the order of the walk.
    stamps: Vec<u32>,
    loops: Vec<Frame>,
    /// Assignments and `++`/`--` in the body: (the node, the name assigned, whether the target
    /// is a bare name).
    writes: Vec<(u32, u32, bool)>,
    /// The values read since some point, for what a call or an initializer may say of them.
    touched: Vec<u32>,
    closures: Vec<(u32, Place)>,
    keys: FxMap<u32, KeyRes>,
    /// What each assignment walked left known of the variable it assigns: (the assignment, the
    /// variable, what; `None`: not worked out).
    assigned: Vec<(u32, u32, Option<Info>)>,
}

impl Fb {
    /// Whether `id` is a member (at any depth) of `of`.
    fn under(&self, id: u32, of: u32) -> bool {
        let mut p = self.vars[id as usize].parent;
        while p != NONE {
            if p == of {
                return true;
            }
            p = self.vars[p as usize].parent;
        }
        false
    }
}

/// Whether a name read at `m` is where something may be found out about whether it is `null`
/// (or of what class): compared (`x != null`, `x?.y == null`), asserted (`x!!`), the left of
/// `?:`, tested or cast (`is`, `as`), a `when`'s subject, assigned, a local's initializer (it
/// stands for it, or says something of it), or given to `requireNotNull` and the like.
fn narrows_at(f: &crate::kotlin::KtFile, m: u32) -> Narrow {
    let yes = |b: bool| if b { Narrow::Yes } else { Narrow::No };
    let mut c = m;
    loop {
        let Some(p) = f.tree.parent_of(c) else { return Narrow::No };
        let first = f.tree.first_child(p) == Some(c);
        match f.tree.k(p) {
            K::Parenthesized => c = p,
            K::DotQualified | K::SafeQualified => {
                if first {
                    let sel = f.tree.children(p).nth(1);
                    if sel.is_some_and(|s| f.tree.k(s) == K::Call && matches!(psi::callee_name(f, s), Some(b"isNullOrEmpty" | b"isNullOrBlank"))) {
                        return Narrow::Yes;
                    }
                }
                c = p;
            }
            K::Binary => {
                return yes(match f.op_kind(p) {
                    T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq => true,
                    // `x ?: return`: not null after, when the right may not complete.
                    T::Elvis => first && f.tree.children(p).filter(|&c| f.tree.k(c) != K::OperationRef).nth(1).is_some_and(|r| matches!(f.tree.k(psi::deparenthesize(f, r)), K::Return | K::Throw | K::Break | K::Continue | K::Call | K::DotQualified | K::Block)),
                    // (`v = x`: `v` stands for `x`.)
                    op => is_assignment(op),
                });
            }
            K::Postfix | K::Prefix => return yes(matches!(f.op_kind(p), T::ExclExcl | T::PlusPlus | T::MinusMinus)),
            K::IsExpr | K::BinaryWithType | K::When => return yes(first),
            // A local's initializer: what is found out of the local later may say something of
            // what it was made from (`val n = x?.length`, `val y = x`).
            K::Property => return if psi::initializer(f, p) == Some(c) { Narrow::Init(p) } else { Narrow::No },
            K::ValueArgument => {
                let call = f.tree.parent_of(p).and_then(|l| f.tree.parent_of(l));
                return yes(call.is_some_and(|call| matches!(psi::callee_name(f, call), Some(b"requireNotNull" | b"checkNotNull"))));
            }
            _ => return Narrow::No,
        }
    }
}

enum Narrow {
    No,
    Yes,
    /// In the initializer of this local.
    Init(u32),
}

/// In `NameIdx::locals`: a parameter of a lambda.
const LAMBDA: u32 = u32::MAX - 1;

/// Whether a lambda is given to a call made with `?.`, or to a scope function.
fn scope_lambda(f: &crate::kotlin::KtFile, lambda: u32) -> bool {
    let mut x = lambda;
    loop {
        let Some(p) = f.tree.parent_of(x) else { return false };
        match f.tree.k(p) {
            K::Labeled | K::Parenthesized | K::LambdaArgument | K::ValueArgument | K::ValueArgumentList => x = p,
            K::Call => return f.tree.parent_of(p).is_some_and(|q| f.tree.k(q) == K::SafeQualified) || matches!(psi::callee_name(f, p), Some(b"let" | b"also" | b"run" | b"apply" | b"with" | b"takeIf" | b"takeUnless" | b"use")),
            _ => return false,
        }
    }
}

/// Whether a local's initializer is a value it stands for (`val y = x`, `val n = o?.v`).
fn stands_for(f: &crate::kotlin::KtFile, i: u32) -> bool {
    let i = psi::deparenthesize(f, i);
    match f.tree.k(i) {
        K::NameRef | K::This => true,
        K::DotQualified | K::SafeQualified => f.tree.children(i).nth(1).is_some_and(|s| f.tree.k(s) == K::NameRef),
        _ => false,
    }
}

/// What `Sem::may_be_not_null` knows of a body: where each name is first read, where `this`
/// is, and the names of its local variables.
pub struct NameIdx {
    first: FxMap<Box<[u8]>, u32>,
    /// Names known not null within a part of the body: (name, from, to).
    scoped: Vec<(Box<[u8]>, u32, u32)>,
    this_at: u32,
    /// Local variables and lambda parameters: name, declaration, and the initializer of one
    /// declared without a type (`NONE`: none).
    locals: Vec<(Box<[u8]>, u32, Option<u32>)>,
}

/// What the walk of a body found.
pub struct Tab {
    root: u32,
    /// Per node from `root`: 0 not walked, 1 reached, 2 not reached, 3 not known; at the point
    /// the compiler's graph has the node (after its operands for a call, at its start for a
    /// loop).
    at: Vec<u8>,
    /// The names, `this` and member chains whose type there is not the declared one.
    refs: FxMap<u32, FlowTy>,
    /// The same nodes, and whether the class differs (not only whether it can be `null`).
    diffs: Vec<(u32, bool)>,
    /// The types of local variables declared without one: their initializer's, there.
    decl_ty: FxMap<u32, FlowTy>,
    /// Names and chains whose type the resolver may not have as the compiler has it, in its
    /// arguments or in whether it can be `null`.
    loose: Vec<u32>,
    done: bool,
}

enum Fv {
    Ty(FlowTy),
    Ilt,
    Null,
    Nothing,
    Unit,
    Unknown,
}

fn is_nothing(t: &Ty) -> bool {
    matches!(t, Ty::Class { fq, null: Null::NotNull, .. } if &**fq == "kotlin.Nothing")
}

const FINAL_BUILTINS: &[&str] = &["kotlin.String", "kotlin.Int", "kotlin.Long", "kotlin.Boolean", "kotlin.Double", "kotlin.Float", "kotlin.Char", "kotlin.Short", "kotlin.Byte"];

impl<'a> Sem<'a> {
    // --- what rules ask -----------------------------------------------------------------------

    /// The type of the expression `e` where it stands, as the compiler has it: smart casts
    /// applied to it and to what it is made of. Unknown where that is not certain.
    pub fn flow_type(&mut self, e: u32) -> FlowTy {
        if !self.flow_ok() {
            return FlowTy::unknown();
        }
        let t = self.ftype(e);
        if self.traced(e) {
            let r = self.reach(e);
            self.tr(e, "flow type", &format!("{} ({:?}), reached: {:?}", t.ty, t.nn, r));
        }
        t
    }

    /// Whether flow typing answers for this file at all: not where it has a syntax error. The
    /// compiler's recovery from one is not this parser's, and what it then reports (unreachable
    /// code, smart casts) follows its own tree, so every answer there is unknown.
    fn flow_ok(&mut self) -> bool {
        let f = self.f;
        *self.parsed_clean.get_or_insert_with(|| !f.tree.kind.contains(&K::Error))
    }

    /// `false` where `flow_type(e)` cannot say `Nn::NotNull`, worked out without walking the
    /// body: for a rule that reports only that, to ask the flow only where it may. A name, `this`
    /// or a member chain is not null only by its declared type or by a smart cast, and a smart
    /// cast needs the name read before (`x != null`, `x!!`, `x is T`, …) or a local variable
    /// (smart cast where it is declared, or standing for another value). A call is not null only
    /// by a candidate that does not declare a nullable type; a safe call never.
    pub fn may_be_not_null(&mut self, e: u32) -> bool {
        if !self.flow_ok() {
            return false;
        }
        let r = self.may_be_not_null_inner(e, e, 0);
        r
    }

    /// `at`: where the value is used (a local's initializer stands for the local there).
    fn may_be_not_null_inner(&mut self, e: u32, at: u32, depth: u32) -> bool {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        if depth > 8 {
            return true;
        }
        let not_null = |t: &Ty| matches!(t, Ty::Class { null: Null::NotNull, .. });
        let maybe_nullable = |t: &Ty| matches!(t, Ty::Class { null: Null::Nullable | Null::Platform, .. } | Ty::Unknown);
        match f.tree.k(e) {
            K::Null | K::SafeQualified | K::Lambda | K::CallableRef => false,
            // (`this` is also a lambda's receiver: `x?.run { this }`.)
            K::This => true,
            K::NameRef => {
                let plain = self.plain_type(e);
                if !maybe_nullable(&plain) {
                    return true;
                }
                let Some(idx) = self.name_idx(e) else { return false };
                let name = name_b(f.text(e));
                if idx.first.get(name).is_some_and(|&p| p < at) || idx.scoped.iter().any(|(n, a, b)| **n == *name && *a < at && at < *b) {
                    return true;
                }
                // A local variable: of its initializer's type where it is declared, smart cast
                // to it if it has a type of its own, or standing for the value it was given
                // (`val y = x`); a lambda's parameter given a value not null (`x?.let { it }`).
                for (n, decl, init) in idx.locals.iter() {
                    if **n != *name || *decl > e {
                        continue;
                    }
                    match init {
                        Some(i) if *i == NONE => {}
                        Some(i) if *i == LAMBDA => {
                            if matches!(plain, Ty::Unknown) {
                                return true;
                            }
                        }
                        // (`val n = o?.v` is `o.v` where `o?.v` is found not null.)
                        Some(i) if stands_for(f, *i) && f.tree.k(psi::deparenthesize(f, *i)) == K::SafeQualified => {
                            if f.tree.descendants(*i).any(|d| f.tree.k(d) == K::NameRef && { let dn = name_b(f.text(d)); idx.first.get(dn).is_some_and(|&p| p < at) }) {
                                return true;
                            }
                        }
                        Some(i) => {
                            if self.may_be_not_null_inner(*i, at, depth + 1) {
                                return true;
                            }
                        }
                        None => return true,
                    }
                }
                false
            }
            K::DotQualified => match f.tree.children(e).nth(1) {
                Some(sel) if f.tree.k(sel) == K::NameRef => {
                    let plain = self.type_of(e);
                    if !maybe_nullable(&plain) {
                        return true;
                    }
                    // `a.b` not null: checked before, or `a` smart cast to a class whose `b` is.
                    let Some(idx) = self.name_idx(e) else { return false };
                    let sn = name_b(f.text(sel));
                    if idx.first.get(sn).is_some_and(|&p| p < at) {
                        return true;
                    }
                    let inner: Vec<u32> = f.tree.descendants(e).filter(|&n| n != sel && matches!(f.tree.k(n), K::NameRef | K::This)).collect();
                    inner.into_iter().any(|n| if f.tree.k(n) == K::This { idx.this_at < at } else { self.may_be_smart_cast(n, f.text(n)) })
                }
                Some(sel) if f.tree.k(sel) == K::Call => self.call_may_be_not_null(sel),
                _ => true,
            },
            K::Call => self.call_may_be_not_null(e),
            K::ArrayAccess | K::Prefix | K::BinaryWithType => {
                let t = self.type_of(e);
                not_null(&t)
            }
            K::Binary if f.op_kind(e) == T::Elvis => match f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef).nth(1) {
                Some(r) => match f.tree.k(psi::deparenthesize(f, r)) {
                    K::Return | K::Throw | K::Break | K::Continue => true,
                    _ => self.may_be_not_null_inner(r, at, depth + 1),
                },
                None => false,
            },
            K::Binary => {
                let t = self.type_of(e);
                not_null(&t)
            }
            _ => true,
        }
    }

    /// Whether a call can be not null by what its candidates declare (see `call_null`): a
    /// constructor, a type that is not nullable, or none stated.
    fn call_may_be_not_null(&mut self, call: u32) -> bool {
        let Ok(cands) = self.call_cands_rc(call) else { return false };
        cands.iter().any(|c| c.sig.kind == SigKind::Ctor || !self.states_type(&c.sig) || !matches!(&c.sig.ret, Ty::Class { null: Null::Nullable | Null::Platform, .. } | Ty::Param { null: Null::Nullable | Null::Platform, .. }))
    }

    /// `NameIdx` of the body `n` is in.
    fn name_idx(&mut self, n: u32) -> Option<Rc<NameIdx>> {
        let f = self.f;
        let root = self.flow_root(n)?;
        if let Some(i) = self.name_idx.get(&root) {
            return Some(i.clone());
        }
        let mut i = NameIdx { first: FxMap::default(), scoped: Vec::new(), this_at: u32::MAX, locals: Vec::new() };
        let mut inits: Vec<(u32, u32)> = Vec::new();
        for m in root..f.tree.end[root as usize] {
            match f.tree.k(m) {
                K::NameRef => {
                    match narrows_at(f, m) {
                        Narrow::No => {}
                        Narrow::Yes => {
                            let map = &mut i.first;
                            map.entry(name_b(f.text(m)).into()).or_insert(m);
                        }
                        Narrow::Init(p) => inits.push((p, m)),
                    }
                }
                // `x?.let { x }`: not null in what the safe call does.
                K::SafeQualified => {
                    if let Some(r) = f.tree.first_child(m).map(|r| psi::deparenthesize(f, r)).filter(|&r| f.tree.k(r) == K::NameRef) {
                        i.scoped.push((name_b(f.text(r)).into(), r, f.tree.end[m as usize]));
                    }
                }
                K::This => i.this_at = i.this_at.min(m),
                K::Property if m != root => {
                    if let Some(nm) = f.name(m) {
                        // Declared with a type: smart cast to its initializer's where it is
                        // declared (`None`); without, of its initializer's type.
                        i.locals.push((name_b(nm).into(), m, Some(psi::initializer(f, m).unwrap_or(NONE))));
                    }
                }
                K::DestructuringEntry => {
                    if let Some(nm) = f.name(m) {
                        i.locals.push((name_b(nm).into(), m, None));
                    }
                }
                // The parameters of a lambda given to a safe call (`x?.let { it }`).
                // A lambda's parameters: given what a scope function or a safe call is called on
                // (`x?.let { it }`), and otherwise what the flow may know better than the
                // resolver where the resolver does not know.
                K::Lambda => {
                    let how = if scope_lambda(f, m) { None } else { Some(LAMBDA) };
                    i.locals.push((Box::from(&b"it"[..]), m, how));
                    if let Some(ps) = f.tree.child(m, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::ValueParameterList)) {
                        for p in f.tree.descendants(ps).filter(|&p| f.tree.k(p) == K::ValueParameter).collect::<Vec<_>>() {
                            if let Some(nm) = f.name(p) {
                                i.locals.push((name_b(nm).into(), m, how));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // (`val n = x?.length; val m = n; if (m != null) …`: to the end of such chains.)
        let mut done = vec![false; inits.len()];
        loop {
            let mut more = false;
            for (k, &(p, m)) in inits.iter().enumerate() {
                if !done[k] && f.name(p).is_some_and(|n| i.first.contains_key(name_b(n))) {
                    done[k] = true;
                    more = true;
                    let e = i.first.entry(name_b(f.text(m)).into()).or_insert(m);
                    *e = (*e).min(m);
                }
            }
            if !more {
                break;
            }
        }
        let i = Rc::new(i);
        self.name_idx.insert(root, i.clone());
        Some(i)
    }

    /// Whether the node `n` is reached: for an expression, whether the compiler's graph reaches
    /// the point where it is evaluated (a call after its arguments, a loop at its start).
    pub fn reach(&mut self, n: u32) -> Reach {
        if !self.flow_ok() {
            return Reach::Maybe;
        }
        match self.flow_code(n) {
            1 => Reach::Alive,
            2 => Reach::Dead,
            _ => Reach::Maybe,
        }
    }

    pub(crate) fn flow_code(&mut self, n: u32) -> u8 {
        let Some(ti) = self.flow_tab(n) else { return 0 };
        let t = &self.flows[ti];
        t.at[(n - t.root) as usize]
    }

    /// The body a node is in: the outermost function, property, constructor or initializer
    /// block around it.
    pub fn flow_root(&self, n: u32) -> Option<u32> {
        let f = self.f;
        let mut top = None;
        let mut cur = n;
        loop {
            if matches!(f.tree.k(cur), K::Fun | K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer | K::Property) {
                top = Some(cur);
            }
            match f.tree.parent_of(cur) {
                Some(p) => cur = p,
                None => return top,
            }
        }
    }

    fn flow_tab(&mut self, n: u32) -> Option<usize> {
        let root = self.flow_root(n)?;
        if let Some(&i) = self.flow_idx.get(&root) {
            return Some(i);
        }
        if self.flow_depth >= 6 {
            self.vague += 1;
            return None;
        }
        Some(self.flow_run(root))
    }

    /// For `type_of`: the type the flow gives a name or `this` at `e`. `None`: unknown;
    /// `Some(None)`: the declared one.
    pub(crate) fn flow_ref(&mut self, e: u32) -> Option<Option<Ty>> {
        let ti = self.flow_tab(e)?;
        let t = &self.flows[ti];
        if t.at[(e - t.root) as usize] == 0 {
            if !t.done {
                self.vague += 1;
            }
            return None;
        }
        match t.refs.get(&e) {
            Some(ft) if matches!(ft.ty, Ty::Unknown) => None,
            Some(ft) => Some(Some(ft.ty_marked())),
            None => Some(None),
        }
    }

    // --- types with smart casts ---------------------------------------------------------------

    pub(crate) fn ftype(&mut self, e: u32) -> FlowTy {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        if let Some(ft) = self.flow_types.get(&e) {
            return ft.clone();
        }
        let vague = self.vague;
        let ft = self.ftype_inner(e);
        if self.flow_depth == 0 && self.vague == vague && self.cut >= self.busy.len() {
            self.flow_types.insert(e, ft.clone());
        }
        ft
    }

    fn ftype_inner(&mut self, e: u32) -> FlowTy {
        let f = self.f;
        match f.tree.k(e) {
            K::NameRef | K::This => self.ref_ft(e),
            K::Null => FlowTy { ty: ty::with_null(cls("kotlin.Nothing"), Null::Nullable), nn: Nn::Nullable },
            K::DotQualified | K::SafeQualified => match f.tree.children(e).nth(1) {
                Some(sel) if f.tree.k(sel) == K::NameRef => self.ref_ft(e),
                _ => self.other_ft(e),
            },
            K::Postfix if f.op_kind(e) == T::ExclExcl => match f.tree.first_child(e) {
                Some(c) => {
                    let i = self.ftype(c);
                    FlowTy { ty: ty::with_null(i.ty, Null::NotNull), nn: Nn::NotNull }
                }
                None => FlowTy::unknown(),
            },
            K::Binary if f.op_kind(e) == T::Elvis => {
                let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
                let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return FlowTy::unknown() };
                self.elvis_ft(l, r)
            }
            K::If => {
                let (Some(then), Some(els)) = (f.tree.child(e, K::Then), f.tree.child(e, K::Else)) else { return FlowTy::of(cls("kotlin.Unit")) };
                let mut vals = Vec::new();
                for b in [then, els] {
                    vals.push(match f.tree.last_child(b) {
                        Some(x) => self.fvalue(x),
                        None => Fv::Unit,
                    });
                }
                self.branches_ft(e, vals)
            }
            K::When => {
                let mut vals = Vec::new();
                for entry in f.tree.children(e).filter(|&c| f.tree.k(c) == K::WhenEntry) {
                    match when_body(f, entry) {
                        Some(b) => vals.push(self.fvalue(b)),
                        None => return FlowTy::unknown(),
                    }
                }
                self.branches_ft(e, vals)
            }
            K::Try => {
                let mut vals = Vec::new();
                for c in f.tree.children(e) {
                    match f.tree.k(c) {
                        K::Block => vals.push(self.fvalue(c)),
                        K::Catch => match f.tree.child(c, K::Block) {
                            Some(b) => vals.push(self.fvalue(b)),
                            None => return FlowTy::unknown(),
                        },
                        _ => {}
                    }
                }
                self.branches_ft(e, vals)
            }
            _ => self.other_ft(e),
        }
    }

    fn fvalue(&mut self, e: u32) -> Fv {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        match f.tree.k(e) {
            K::Null => Fv::Null,
            K::Return | K::Throw | K::Break | K::Continue => Fv::Nothing,
            K::Property | K::Fun | K::Class | K::ObjectDeclaration | K::TypeAlias | K::DestructuringDeclaration | K::For | K::While | K::DoWhile => Fv::Unit,
            K::Binary if is_assignment(f.op_kind(e)) => Fv::Unit,
            K::If if f.tree.child(e, K::Else).is_none() => Fv::Unit,
            K::Block => match f.tree.last_child(e) {
                None => Fv::Unit,
                Some(s) if f.tree.k(s) == K::When && !when_has_else(f, s) => Fv::Unknown,
                Some(s) => self.fvalue(s),
            },
            K::IntConst | K::Prefix if self.value_of(e) == Value::Ilt => Fv::Ilt,
            _ => {
                let ft = self.ftype(e);
                if ty::is_class(&ft.ty, "kotlin.Nothing") {
                    return if is_nothing(&ft.ty) { Fv::Nothing } else { Fv::Null };
                }
                if matches!(ft.ty, Ty::Unknown) && ft.nn == Nn::Unknown {
                    Fv::Unknown
                } else {
                    Fv::Ty(ft)
                }
            }
        }
    }

    fn branches_ft(&mut self, e: u32, vals: Vec<Fv>) -> FlowTy {
        let mut values = Vec::new();
        let (mut nullable, mut vague) = (false, false);
        for v in vals {
            values.push(match v {
                Fv::Ty(ft) => {
                    match ft.nn {
                        Nn::Nullable => nullable = true,
                        Nn::NotNull => {}
                        _ => vague = true,
                    }
                    if matches!(ft.ty, Ty::Unknown) {
                        Value::Unknown
                    } else {
                        Value::Ty(ft.ty_marked())
                    }
                }
                Fv::Ilt => Value::Ilt,
                Fv::Null => {
                    nullable = true;
                    Value::Null
                }
                Fv::Nothing => Value::Nothing,
                Fv::Unit => Value::Unit,
                Fv::Unknown => {
                    vague = true;
                    Value::Unknown
                }
            });
        }
        let t = self.branches_type(e, values);
        let nn = if nullable {
            Nn::Nullable
        } else if vague {
            Nn::Unknown
        } else {
            Nn::NotNull
        };
        FlowTy { ty: t, nn }
    }

    fn elvis_ft(&mut self, l: u32, r: u32) -> FlowTy {
        let lt = self.ftype(l);
        let certain = matches!(lt.nn, Nn::NotNull | Nn::Nullable);
        let l0 = ty::with_null(lt.ty.clone(), Null::NotNull);
        match self.fvalue(r) {
            Fv::Nothing => FlowTy { ty: l0, nn: if certain { Nn::NotNull } else { Nn::Unknown } },
            Fv::Null => FlowTy { ty: ty::with_null(lt.ty, Null::Nullable), nn: Nn::Nullable },
            Fv::Ilt if certain && (ty::is_class(&l0, "kotlin.Int") || ty::is_class(&l0, "kotlin.Long")) => FlowTy { ty: l0, nn: Nn::NotNull },
            Fv::Ty(rt) => {
                let nn = match rt.nn {
                    Nn::Nullable => Nn::Nullable,
                    Nn::NotNull if certain => Nn::NotNull,
                    _ => Nn::Unknown,
                };
                let j = if matches!(l0, Ty::Unknown) || matches!(rt.ty, Ty::Unknown) { Ty::Unknown } else { self.join(&l0, &ty::with_null(rt.ty.clone(), Null::NotNull)) };
                let ft = FlowTy { ty: j, nn };
                FlowTy { ty: ft.ty_marked(), nn }
            }
            _ => FlowTy::unknown(),
        }
    }

    /// A name, `this` or a member chain: what the walk recorded, else its declared type.
    fn ref_ft(&mut self, e: u32) -> FlowTy {
        let Some(ti) = self.flow_tab(e) else { return FlowTy::unknown() };
        let t = &self.flows[ti];
        if t.at[(e - t.root) as usize] == 0 {
            if !t.done {
                self.vague += 1;
            }
            return FlowTy::unknown();
        }
        if let Some(ft) = t.refs.get(&e) {
            return ft.clone();
        }
        FlowTy::of(self.type_of(e))
    }

    /// Any other expression: its class as the resolver has it, where no smart cast inside
    /// could change it, and whether it can be `null` worked out here. The resolver's types say
    /// what class a value is of; whether it can be `null` they say only as far as one
    /// declaration says it (several candidates of a call are merged into their class, and a
    /// type variable of Java filled in loses that it is a platform type).
    fn other_ft(&mut self, e: u32) -> FlowTy {
        let f = self.f;
        let Some(ti) = self.flow_tab(e) else { return FlowTy::unknown() };
        {
            let t = &self.flows[ti];
            if t.at[(e - t.root) as usize] == 0 {
                if !t.done {
                    self.vague += 1;
                }
                return FlowTy::unknown();
            }
        }
        let ty = self.type_of(e);
        // What is never `null`, whatever is inside it.
        match f.tree.k(e) {
            K::StringTemplate | K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::IsExpr | K::ObjectLiteral | K::ClassLiteral => {
                return FlowTy { ty, nn: Nn::NotNull };
            }
            // (The compiler says nothing of `!!` on a lambda or on a callable reference.)
            K::Lambda | K::CallableRef => return FlowTy::unknown(),
            // A cast has the type it names.
            K::BinaryWithType => return FlowTy::of(ty),
            K::Binary if matches!(f.op_kind(e), T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq | T::AndAnd | T::OrOr) => {
                return FlowTy { ty, nn: Nn::NotNull };
            }
            _ => {}
        }
        let end = f.tree.end[e as usize];
        // The names inside whose type the resolver did not have as the flow has it.
        let (mut class, mut nulls) = (false, Vec::new());
        for &(n, c) in &self.flows[ti].diffs {
            if n > e && n < end {
                if c {
                    class = true;
                } else if !self.under_assertion(n) {
                    // `x!!` is not null whatever is known of `x`.
                    nulls.push(n);
                }
            }
        }
        if class {
            return FlowTy::unknown();
        }
        match f.tree.k(e) {
            K::Call => {
                let nn = self.call_null(e, None, &nulls);
                FlowTy { ty: if nn == Nn::Unknown { Ty::Unknown } else { ty }, nn }
            }
            K::DotQualified | K::SafeQualified => {
                let mut kids = f.tree.children(e);
                let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return FlowTy::unknown() };
                if f.tree.k(sel) != K::Call {
                    return FlowTy::unknown();
                }
                let mut nn = self.call_null(sel, Some(recv), &nulls);
                if nn == Nn::Unknown {
                    return FlowTy::unknown();
                }
                if f.tree.k(e) == K::SafeQualified {
                    // A safe call's result is nullable whatever its receiver is.
                    nn = Nn::Nullable;
                }
                FlowTy { ty, nn }
            }
            K::ArrayAccess => {
                // `a[i]` of a Kotlin class whose type is the compiler's: what its `get` says.
                let Some(recv) = f.tree.first_child(e) else { return FlowTy::unknown() };
                let kotlin = match ty::fq_of(&self.type_of(recv)) {
                    Some(fq) => fq.starts_with("kotlin.") || self.classifier(fq).is_some(),
                    None => false,
                };
                if kotlin && nulls.is_empty() && self.reliable(recv, 0) {
                    FlowTy::of(ty)
                } else {
                    FlowTy::unknown()
                }
            }
            // An operator is a call: one of the language's own types on a value of them is
            // taken as known, and no other (`operator fun Q.not(): Q?`).
            K::Binary | K::Prefix => {
                let own = |t: &Ty| matches!(t, Ty::Class { fq, null: Null::NotNull, .. } if matches!(&**fq, "kotlin.Boolean" | "kotlin.String" | "kotlin.Int" | "kotlin.Long" | "kotlin.Float" | "kotlin.Double" | "kotlin.Char" | "kotlin.Short" | "kotlin.Byte"));
                let first = match f.tree.first_child(e) {
                    Some(x) => self.ftype(x),
                    None => FlowTy::unknown(),
                };
                if own(&ty) && first.nn == Nn::NotNull && own(&first.ty) && nulls.is_empty() {
                    FlowTy::of(ty)
                } else {
                    FlowTy::unknown()
                }
            }
            _ => FlowTy::unknown(),
        }
    }

    /// Whether the result of a call can be `null`, from what its candidates declare.
    fn call_null(&mut self, call: u32, recv: Option<u32>, nulls: &[u32]) -> Nn {
        let f = self.f;
        let Ok(cands) = self.call_cands_rc(call) else { return Nn::Unknown };
        if cands.is_empty() {
            return Nn::Unknown;
        }
        let kind = self.call_kind(call);
        let recv_d = recv.map(|r| psi::deparenthesize(f, r));
        // A name inside that the compiler knows not to be null where the resolver did not: as
        // the receiver of a member, or of an extension of a class that is not nullable, it
        // changes nothing; anywhere else another function may be meant.
        let receiver_only = nulls.iter().all(|&n| Some(n) == recv_d) && cands.iter().all(|c| c.sig.member || matches!(&c.sig.recv, Some(Ty::Class { null: Null::NotNull, .. })));
        if !nulls.is_empty() && !receiver_only && cands.len() > 1 {
            return Nn::Unknown;
        }
        let mut out: Option<Nn> = None;
        let mut javas = Vec::with_capacity(cands.len());
        for c in cands.iter() {
            javas.push(c.sig.decl.is_none() && self.is_java(&c.sig.owner));
        }
        // A member of Java that overrides one of Kotlin (`HashMap.remove`) has the types of
        // that one where it states none of its own.
        let kotlin_member = cands.iter().zip(&javas).any(|(c, &j)| !j && c.sig.member);
        for (c, &java) in cands.iter().zip(&javas) {
            let platform = matches!(&c.sig.ret, Ty::Class { null: Null::Platform, .. } | Ty::Param { null: Null::Platform, .. });
            if java && platform && kotlin_member && c.sig.kind != SigKind::Ctor {
                continue;
            }
            let stated = self.states_type(&c.sig);
            let n = match &c.sig.ret {
                _ if c.sig.kind == SigKind::Ctor => Nn::NotNull,
                // No declared type: its body's, when it is in this file.
                _ if !stated => match self.node_of_sig(&c.sig).and_then(|n| psi::body_expression(f, n)) {
                    Some(b) => self.body_nn(b),
                    None => Nn::Unknown,
                },
                _ if platform => Nn::Platform,
                // An annotation the compiler only warns about, or does not know.
                _ if java && c.sig.flags & flag::NULL_EXACT == 0 => Nn::Unknown,
                Ty::Class { null: Null::Nullable, .. } | Ty::Param { null: Null::Nullable, .. } if java => Nn::Nullable,
                Ty::Class { null: Null::NotNull, .. } | Ty::Param { null: Null::NotNull, .. } if java => Nn::NotNull,
                Ty::Class { null: Null::NotNull, .. } => Nn::NotNull,
                Ty::Class { null: Null::Nullable, .. } | Ty::Param { null: Null::Nullable, .. } => Nn::Nullable,
                Ty::Class { null: Null::Platform, .. } => Nn::Platform,
                // No declared type: its body's, when it is in this file.
                Ty::Unknown => match self.node_of_sig(&c.sig).and_then(|n| psi::body_expression(f, n)) {
                    Some(b) => self.body_nn(b),
                    None => Nn::Unknown,
                },
                Ty::Param { .. } => {
                    // `T`: what it stands for.
                    if kind == CallKind::Scope {
                        match (psi::callee_name(f, call), recv) {
                            (Some(b"also" | b"apply"), Some(r)) => self.ftype(r).nn,
                            (Some(b"let" | b"run"), _) | (Some(b"with"), None) => self.lambda_result_nn(call),
                            _ => Nn::Unknown,
                        }
                    } else if same_result(&cands) && nulls.is_empty() && f.tree.child(call, K::LambdaArgument).is_none() && self.inputs_reliable(call, recv, 0) {
                        FlowTy::of(self.type_of(call)).nn
                    } else {
                        Nn::Unknown
                    }
                }
            };
            match out {
                None => out = Some(n),
                Some(o) if o == n => {}
                Some(_) => return Nn::Unknown,
            }
        }
        out.unwrap_or(Nn::Unknown)
    }

    /// Whether the body expression `b` of a function called here can be `null`. A function that
    /// calls itself from its own body (`fun f(n: Int): Int? = if (n > 0) f(n - 1) else null`,
    /// its stated type unknown without the libraries) would be typed forever: there it is
    /// unknown, and nothing worked out meanwhile is kept.
    fn body_nn(&mut self, b: u32) -> Nn {
        if self.bodies.contains(&b) {
            self.vague += 1;
            return Nn::Unknown;
        }
        self.bodies.push(b);
        let nn = self.ftype(b).nn;
        self.bodies.pop();
        nn
    }

    /// Whether what the lambda a call is given ends with can be `null`: the result of `let`,
    /// `run` and `with`. Unknown where the lambda leaves by a `return@` of its own.
    fn lambda_result_nn(&mut self, call: u32) -> Nn {
        let f = self.f;
        let lambda = f.tree.child(call, K::LambdaArgument).and_then(|a| f.tree.first_child(a)).map(|l| psi::deparenthesize(f, l));
        let Some(lit) = lambda.filter(|&l| f.tree.k(l) == K::Lambda).and_then(|l| f.tree.child(l, K::FunctionLiteral)) else { return Nn::Unknown };
        if f.tree.descendants(lit).any(|n| f.tree.k(n) == K::Return && f.tree.child(n, K::LabelQualifier).is_some()) {
            return Nn::Unknown;
        }
        let Some(body) = f.tree.child(lit, K::Block) else { return Nn::Unknown };
        match f.tree.children(body).last() {
            // (An empty lambda's result is `Unit`.)
            None => Nn::NotNull,
            Some(last) if psi::is_expression(f.tree.k(last)) && !(f.tree.k(last) == K::Binary && is_assignment(f.op_kind(last))) => self.ftype(last).nn,
            Some(_) => Nn::Unknown,
        }
    }

    /// Whether the resolver's type of `e` is the compiler's in all its parts, the arguments of
    /// the type too: what a type inferred from it can be trusted on.
    fn reliable(&mut self, e: u32, depth: u32) -> bool {
        let f = self.f;
        if depth > 8 {
            return false;
        }
        let e = psi::deparenthesize(f, e);
        match f.tree.k(e) {
            K::StringTemplate | K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::IsExpr | K::BinaryWithType => true,
            K::NameRef | K::This => self.ref_reliable(e),
            K::Postfix if f.op_kind(e) == T::ExclExcl => f.tree.first_child(e).is_some_and(|c| self.reliable(c, depth + 1)),
            K::DotQualified | K::SafeQualified => {
                let mut kids = f.tree.children(e);
                let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return false };
                match f.tree.k(sel) {
                    K::NameRef => self.ref_reliable(e),
                    K::Call => self.call_reliable(sel, Some(recv), depth),
                    _ => false,
                }
            }
            K::Call => self.call_reliable(e, None, depth),
            _ => false,
        }
    }

    fn call_reliable(&mut self, call: u32, recv: Option<u32>, depth: u32) -> bool {
        let f = self.f;
        let Ok(cands) = self.call_cands_rc(call) else { return false };
        // Several functions it may be: they must agree on what they give.
        if !same_result(&cands) {
            return false;
        }
        for c in cands.iter() {
            if c.sig.decl.is_none() && self.is_java(&c.sig.owner) {
                return false;
            }
        }
        let c = &cands[0];
        let stated = self.states_type(&c.sig);
        match &c.sig.ret {
            // No declared type: its body's, in this file.
            r if matches!(r, Ty::Unknown) || !stated => match self.node_of_sig(&c.sig).and_then(|n| psi::body_expression(f, n)) {
                Some(b) if cands.len() == 1 => self.reliable(b, depth + 1),
                _ => false,
            },
            r if !mentions_param(r) => true,
            _ => f.tree.child(call, K::LambdaArgument).is_none() && self.inputs_reliable(call, recv, depth),
        }
    }

    /// Whether the receiver and the arguments of a call are all `reliable`, none a lambda.
    fn inputs_reliable(&mut self, call: u32, recv: Option<u32>, depth: u32) -> bool {
        let f = self.f;
        if let Some(r) = recv {
            // A class or a package before the dot is no value.
            let value = matches!(self.qualifier(r), Qual::Value);
            if value && !self.reliable(r, depth + 1) {
                return false;
            }
        }
        for a in psi::value_args(f, call) {
            let Some(x) = psi::arg_expression(f, a) else { return false };
            if matches!(f.tree.k(psi::deparenthesize(f, x)), K::Lambda | K::Fun) || !self.reliable(x, depth + 1) {
                return false;
            }
        }
        true
    }

    /// Whether the walk found a name or member chain to have the type the resolver gives it.
    fn ref_reliable(&mut self, e: u32) -> bool {
        let Some(ti) = self.flow_tab(e) else { return false };
        let t = &self.flows[ti];
        t.at[(e - t.root) as usize] != 0 && !t.refs.contains_key(&e) && !t.loose.contains(&e)
    }

    /// Whether the node is what `!!` is applied to.
    fn under_assertion(&self, n: u32) -> bool {
        let f = self.f;
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            match f.tree.k(a) {
                K::Parenthesized => p = f.tree.parent_of(a),
                K::Postfix => return f.op_kind(a) == T::ExclExcl,
                _ => return false,
            }
        }
        false
    }

    // --- the walk -----------------------------------------------------------------------------

    fn flow_run(&mut self, root: u32) -> usize {
        let f = self.f;
        let end = f.tree.end[root as usize];
        let ti = self.flows.len();
        self.flows.push(Tab { root, at: vec![0; (end - root) as usize], refs: FxMap::default(), diffs: Vec::new(), decl_ty: FxMap::default(), loose: Vec::new(), done: false });
        self.flow_idx.insert(root, ti);
        self.flow_depth += 1;
        // What is being typed around this walk is not being typed inside it.
        let busy = std::mem::take(&mut self.busy);
        let mut fb = Fb { tab: ti, root, end, vars: Vec::new(), ids: FxMap::default(), stamps: Vec::new(), loops: Vec::new(), writes: Vec::new(), touched: Vec::new(), closures: Vec::new(), keys: FxMap::default(), assigned: Vec::new() };
        self.prescan(&mut fb);
        match f.tree.k(root) {
            K::Fun | K::SecondaryConstructor | K::PropertyAccessor => {
                self.fw_function(&mut fb, root, State::new());
            }
            // Each initializer of a class starts from nothing: the compiler carries no smart
            // cast from one to the next.
            K::ClassInitializer => {
                let mut st = State::new();
                if let Some(b) = f.tree.child(root, K::Block) {
                    self.fw(&mut fb, b, &mut st);
                }
            }
            _ => {
                let mut st = State::new();
                if let Some(d) = f.tree.child(root, K::PropertyDelegate) {
                    for c in f.tree.children(d) {
                        if psi::is_expression(f.tree.k(c)) {
                            self.fw(&mut fb, c, &mut st);
                        }
                    }
                } else if let Some(i) = psi::initializer(f, root) {
                    self.fw(&mut fb, i, &mut st);
                }
                self.mark(&fb, root, st.reach);
                for a in f.tree.children(root) {
                    if f.tree.k(a) == K::PropertyAccessor {
                        self.fw_function(&mut fb, a, State::new());
                    }
                }
            }
        }
        self.busy = busy;
        self.flow_depth -= 1;
        self.flows[ti].done = true;
        ti
    }

    fn prescan(&mut self, fb: &mut Fb) {
        let f = self.f;
        for n in fb.root..fb.end {
            let target = match f.tree.k(n) {
                K::Binary if is_assignment(f.op_kind(n)) => f.tree.first_child(n),
                K::Prefix | K::Postfix if matches!(f.op_kind(n), T::PlusPlus | T::MinusMinus) => f.tree.children(n).find(|&c| f.tree.k(c) != K::OperationRef),
                _ => None,
            };
            let Some(t) = target else { continue };
            let t = psi::deparenthesize(f, t);
            match f.tree.k(t) {
                K::NameRef => fb.writes.push((n, t, true)),
                K::DotQualified | K::SafeQualified => {
                    if let Some(s) = f.tree.last_child(t).filter(|&s| f.tree.k(s) == K::NameRef) {
                        fb.writes.push((n, s, false));
                    }
                }
                _ => {}
            }
        }
    }

    #[inline]
    fn mark(&mut self, fb: &Fb, n: u32, r: Reach) {
        self.flows[fb.tab].at[(n - fb.root) as usize] = match r {
            Reach::Alive => 1,
            Reach::Dead => 2,
            Reach::Maybe => 3,
        };
    }

    /// A function, constructor or accessor: its parameters' default values, then its body.
    fn fw_function(&mut self, fb: &mut Fb, fun: u32, entry: State) -> State {
        let f = self.f;
        for p in psi::value_params(f, fun) {
            if f.own_token(p, T::Eq).is_some() {
                if let Some(d) = f.tree.last_child(p).filter(|&c| psi::is_expression(f.tree.k(c))) {
                    let mut st = entry.clone();
                    self.fw(fb, d, &mut st);
                }
            }
        }
        let mut st = entry;
        if let Some(dc) = f.tree.child(fun, K::ConstructorDelegationCall) {
            for a in psi::value_args(f, dc) {
                if let Some(x) = psi::arg_expression(f, a) {
                    self.fw(fb, x, &mut st);
                }
            }
        }
        if let Some(b) = f.tree.child(fun, K::Block) {
            self.fw(fb, b, &mut st);
        } else if f.own_token(fun, T::Eq).is_some() {
            if let Some(x) = f.tree.last_child(fun).filter(|&c| psi::is_expression(f.tree.k(c))) {
                self.fw(fb, x, &mut st);
            }
        }
        st
    }

    fn fw(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        match f.tree.k(e) {
            K::Parenthesized | K::Labeled | K::Annotated => {
                if let Some(c) = f.tree.last_child(e).filter(|&c| psi::is_expression(f.tree.k(c)) || matches!(f.tree.k(c), K::Property | K::Class | K::ObjectDeclaration | K::DestructuringDeclaration)) {
                    self.fw(fb, c, st);
                }
            }
            K::Block => {
                for s in f.tree.children(e) {
                    self.fw(fb, s, st);
                }
            }
            K::Property => self.fw_property(fb, e, st),
            K::DestructuringDeclaration => {
                if let Some(i) = f.tree.last_child(e).filter(|&c| psi::is_expression(f.tree.k(c))) {
                    self.fw(fb, i, st);
                }
                self.mark(fb, e, st.reach);
            }
            K::Fun => {
                self.mark(fb, e, st.reach);
                self.fw_closure(fb, e, st, Place::Not);
            }
            K::Class | K::ObjectDeclaration => {
                self.mark(fb, e, st.reach);
                self.fw_class(fb, e, st, false);
            }
            K::ObjectLiteral => {
                self.mark(fb, e, st.reach);
                if let Some(o) = f.tree.child(e, K::ObjectDeclaration) {
                    self.fw_class(fb, o, st, true);
                }
            }
            K::Lambda => {
                self.mark(fb, e, st.reach);
                self.fw_closure(fb, e, st, Place::Not);
            }
            K::If => {
                self.mark(fb, e, st.reach);
                let Some(c) = f.tree.child(e, K::Condition).and_then(|c| f.tree.first_child(c)) else { return };
                let (mut t, mut fl) = self.fw_cond(fb, c, std::mem::replace(st, State::dead()));
                if let Some(x) = f.tree.child(e, K::Then).and_then(|b| f.tree.first_child(b)) {
                    self.fw(fb, x, &mut t);
                }
                if let Some(x) = f.tree.child(e, K::Else).and_then(|b| f.tree.first_child(b)) {
                    self.fw(fb, x, &mut fl);
                }
                *st = self.merge(fb, t, fl);
            }
            K::When => self.fw_when(fb, e, st),
            K::While => {
                self.mark(fb, e, st.reach);
                let before = st.clone();
                self.drop_assigned(fb, st, e);
                fb.loops.push(Frame { label: self.label_of(e), breaks: Vec::new(), continues: Vec::new() });
                let cond = f.tree.child(e, K::Condition).and_then(|c| f.tree.first_child(c));
                let (mut t, mut fl) = match cond {
                    Some(c) => self.fw_cond(fb, c, st.clone()),
                    None => (st.clone(), st.clone()),
                };
                self.forever(cond, &mut fl);
                if let Some(b) = f.tree.child(e, K::Body).and_then(|b| f.tree.first_child(b)) {
                    self.fw(fb, b, &mut t);
                }
                let frame = fb.loops.pop().unwrap();
                *st = fl;
                for b in frame.breaks {
                    *st = self.merge(fb, std::mem::replace(st, State::dead()), b);
                }
                self.fuzz_changed(fb, st, &before);
            }
            K::DoWhile => {
                self.mark(fb, e, st.reach);
                let before = st.clone();
                self.drop_assigned(fb, st, e);
                fb.loops.push(Frame { label: self.label_of(e), breaks: Vec::new(), continues: Vec::new() });
                let mut b = st.clone();
                if let Some(x) = f.tree.child(e, K::Body).and_then(|b| f.tree.first_child(b)) {
                    self.fw(fb, x, &mut b);
                }
                let conts = std::mem::take(&mut fb.loops.last_mut().unwrap().continues);
                for c in conts {
                    b = self.merge(fb, b, c);
                }
                let cond = f.tree.child(e, K::Condition).and_then(|c| f.tree.first_child(c));
                let (_, mut fl) = match cond {
                    Some(c) => self.fw_cond(fb, c, b),
                    None => (b.clone(), b),
                };
                self.forever(cond, &mut fl);
                let frame = fb.loops.pop().unwrap();
                *st = fl;
                for b in frame.breaks {
                    *st = self.merge(fb, std::mem::replace(st, State::dead()), b);
                }
                self.fuzz_changed(fb, st, &before);
            }
            K::For => {
                self.mark(fb, e, st.reach);
                if let Some(r) = f.tree.child(e, K::LoopRange).and_then(|r| f.tree.first_child(r)) {
                    self.fw(fb, r, st);
                }
                let before = st.clone();
                self.drop_assigned(fb, st, e);
                fb.loops.push(Frame { label: self.label_of(e), breaks: Vec::new(), continues: Vec::new() });
                let mut b = st.clone();
                if let Some(x) = f.tree.child(e, K::Body).and_then(|b| f.tree.first_child(b)) {
                    self.fw(fb, x, &mut b);
                }
                let frame = fb.loops.pop().unwrap();
                for b in frame.breaks {
                    *st = self.merge(fb, std::mem::replace(st, State::dead()), b);
                }
                self.fuzz_changed(fb, st, &before);
            }
            K::Try => self.fw_try(fb, e, st),
            K::Return | K::Throw => {
                if let Some(x) = f.tree.last_child(e).filter(|&c| psi::is_expression(f.tree.k(c))) {
                    self.fw(fb, x, st);
                }
                self.mark(fb, e, st.reach);
                st.reach = Reach::Dead;
            }
            K::Break | K::Continue => {
                self.mark(fb, e, st.reach);
                let label: Option<&[u8]> = f.tree.child(e, K::LabelQualifier).map(|q| {
                    let t = f.text(q);
                    name_b(t.strip_prefix(b"@").unwrap_or(t))
                });
                let frame = match label {
                    Some(l) => fb.loops.iter_mut().rev().find(|fr| fr.label.as_deref() == Some(l)),
                    None => fb.loops.last_mut(),
                };
                if let Some(fr) = frame {
                    if f.tree.k(e) == K::Break {
                        fr.breaks.push(st.clone());
                    } else {
                        fr.continues.push(st.clone());
                    }
                }
                st.reach = Reach::Dead;
            }
            K::Binary => self.fw_binary(fb, e, st),
            K::BinaryWithType => {
                let Some(x) = f.tree.first_child(e) else { return };
                self.fw(fb, x, st);
                self.mark(fb, e, st.reach);
                if f.op_kind(e) == T::As {
                    if let Some(tr) = f.tree.child(e, K::TypeReference) {
                        // `x as T`: x is a T from here on, and not null unless T is `T?`.
                        self.type_fact(fb, st, Subj::Node(x), tr);
                    }
                }
            }
            K::IsExpr => {
                if let Some(x) = f.tree.first_child(e) {
                    self.fw(fb, x, st);
                }
                self.mark(fb, e, st.reach);
            }
            K::Prefix => match f.op_kind(e) {
                T::Excl => {
                    let (t, fl) = self.fw_cond(fb, e, std::mem::replace(st, State::dead()));
                    *st = self.merge(fb, t, fl);
                }
                T::PlusPlus | T::MinusMinus => self.fw_incdec(fb, e, st),
                _ => {
                    if let Some(x) = f.tree.last_child(e) {
                        self.fw(fb, x, st);
                    }
                    self.mark(fb, e, st.reach);
                }
            },
            K::Postfix => match f.op_kind(e) {
                T::ExclExcl => {
                    let Some(x) = f.tree.first_child(e) else { return };
                    self.fw(fb, x, st);
                    self.mark(fb, e, st.reach);
                    // `null!!`, or a value known to be null: nothing comes after.
                    let it = self.ftype(x);
                    let d = psi::deparenthesize(f, x);
                    if f.tree.k(d) == K::Null || (ty::is_class(&it.ty, "kotlin.Nothing") && it.nn == Nn::Nullable) {
                        st.reach = Reach::Dead;
                    } else if let KeyRes::Var(id) = self.key_res(fb, x, st) {
                        // The compiler may know it to be null there, and then nothing comes
                        // after.
                        if self.var_ft(fb, st, id, x).1.null == NullF::Unknown {
                            st.maybe();
                        }
                    }
                    self.nn_implies(fb, x, st, false);
                }
                T::PlusPlus | T::MinusMinus => self.fw_incdec(fb, e, st),
                _ => {
                    if let Some(x) = f.tree.first_child(e) {
                        self.fw(fb, x, st);
                    }
                    self.mark(fb, e, st.reach);
                }
            },
            K::Call => self.fw_call(fb, e, None, e, st),
            K::DotQualified | K::SafeQualified => {
                let mut kids = f.tree.children(e);
                let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return };
                let safe = f.tree.k(e) == K::SafeQualified;
                match f.tree.k(sel) {
                    K::Call => self.fw_call(fb, sel, Some((recv, safe)), e, st),
                    K::NameRef => {
                        self.fw(fb, recv, st);
                        if safe {
                            let null = st.clone();
                            self.nn_implies(fb, recv, st, false);
                            self.fw_ref(fb, e, st);
                            *st = self.merge(fb, std::mem::replace(st, State::dead()), null);
                        } else {
                            self.fw_ref(fb, e, st);
                        }
                        self.mark(fb, sel, st.reach);
                    }
                    _ => {
                        self.fw(fb, recv, st);
                        if psi::is_expression(f.tree.k(sel)) {
                            self.fw(fb, sel, st);
                        }
                        self.mark(fb, e, st.reach);
                        st.maybe();
                    }
                }
            }
            K::ArrayAccess => {
                if let Some(x) = f.tree.first_child(e) {
                    self.fw(fb, x, st);
                }
                if let Some(idx) = f.tree.child(e, K::Indices) {
                    for i in f.tree.children(idx) {
                        self.fw(fb, i, st);
                    }
                }
                self.mark(fb, e, st.reach);
            }
            K::StringTemplate => {
                for entry in f.tree.children(e) {
                    for c in f.tree.children(entry) {
                        if psi::is_expression(f.tree.k(c)) {
                            self.fw(fb, c, st);
                        }
                    }
                }
                self.mark(fb, e, st.reach);
            }
            K::NameRef | K::This => self.fw_ref(fb, e, st),
            K::CallableRef | K::ClassLiteral => {
                // `x::name`, `x::class`: the receiver is evaluated, the name after `::` is not a
                // value.
                let kids: Vec<u32> = f.tree.children(e).filter(|&c| psi::is_expression(f.tree.k(c))).collect();
                let recv = if f.tree.k(e) == K::ClassLiteral { kids.first() } else if kids.len() >= 2 { kids.first() } else { None };
                if let Some(&r) = recv {
                    self.fw(fb, r, st);
                }
                self.mark(fb, e, st.reach);
            }
            K::CollectionLiteral => {
                for c in f.tree.children(e) {
                    if psi::is_expression(f.tree.k(c)) {
                        self.fw(fb, c, st);
                    }
                }
                self.mark(fb, e, st.reach);
            }
            K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null | K::Super | K::TypeAlias => self.mark(fb, e, st.reach),
            _ => {}
        }
    }

    /// `while (true)`: the loop is left by `break` alone.
    fn forever(&self, cond: Option<u32>, exit: &mut State) {
        let f = self.f;
        let Some(c) = cond else { return };
        let d = psi::deparenthesize(f, c);
        if f.tree.k(d) == K::BoolConst && f.text(d) == b"true" {
            if d == c {
                exit.reach = Reach::Dead;
            } else {
                exit.maybe();
            }
        }
    }

    fn label_of(&self, e: u32) -> Option<Box<[u8]>> {
        let f = self.f;
        let mut p = f.tree.parent_of(e)?;
        while matches!(f.tree.k(p), K::Annotated | K::Parenthesized) {
            p = f.tree.parent_of(p)?;
        }
        if f.tree.k(p) != K::Labeled {
            return None;
        }
        let q = f.tree.child(p, K::LabelQualifier)?;
        let t = f.text(q);
        Some(name_b(t.strip_suffix(b"@").unwrap_or(t)).into())
    }

    fn fw_incdec(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        let Some(x) = f.tree.children(e).find(|&c| f.tree.k(c) != K::OperationRef) else { return };
        self.fw(fb, x, st);
        self.mark(fb, e, st.reach);
        if let KeyRes::Var(id) = self.key_raw(fb, x) {
            self.reassign(fb, st, id);
            self.set_after_op(fb, st, id);
            fb.assigned.push((e, id, Some(st.info(fb, id))));
        }
    }

    /// What a variable is after `x += …` or `x++`: of its declared class where that is a final
    /// one of the language, and nothing certain otherwise.
    fn set_after_op(&mut self, fb: &mut Fb, st: &mut State, id: u32) {
        let base = &fb.vars[id as usize].base;
        let final_builtin = ty::fq_of(&base.ty).is_some_and(|fq| FINAL_BUILTINS.contains(&fq));
        let null = if base.nn == Nn::NotNull {
            NullF::Decl
        } else if ty::is_class(&base.ty, "kotlin.String") {
            NullF::NotNull
        } else {
            NullF::Unknown
        };
        st.set(fb, id, Info { null, class: if final_builtin { ClassF::Decl } else { ClassF::Unknown } });
    }

    fn fw_binary(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        let op = f.op_kind(e);
        let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
        let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return };
        match op {
            T::Eq => {
                let target = psi::deparenthesize(f, l);
                match f.tree.k(target) {
                    K::NameRef => {
                        self.fw(fb, r, st);
                        self.mark(fb, e, st.reach);
                        self.mark(fb, target, st.reach);
                        match self.key_raw(fb, target) {
                            KeyRes::Var(id) => {
                                self.reassign(fb, st, id);
                                if matches!(fb.vars[id as usize].root, Root::Local(_)) && fb.vars[id as usize].path.is_empty() {
                                    let ft = self.ftype(r);
                                    self.set_assigned(fb, st, id, r, &ft);
                                    let aliased = self.bind_alias(fb, st, id, r);
                                    let left = if aliased || !st.links.is_empty() { None } else { Some(st.info(fb, id)) };
                                    fb.assigned.push((e, id, left));
                                } else {
                                    st.set(fb, id, UNKNOWN);
                                }
                            }
                            _ => {}
                        }
                    }
                    K::DotQualified | K::SafeQualified => {
                        if let Some(recv) = f.tree.first_child(target) {
                            self.fw(fb, recv, st);
                        }
                        self.fw(fb, r, st);
                        self.mark(fb, e, st.reach);
                        self.mark(fb, target, st.reach);
                        if let KeyRes::Var(id) = self.key_raw(fb, target) {
                            self.reassign(fb, st, id);
                            st.set(fb, id, UNKNOWN);
                        }
                    }
                    _ => {
                        self.fw(fb, l, st);
                        self.fw(fb, r, st);
                        self.mark(fb, e, st.reach);
                    }
                }
            }
            T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq => {
                self.fw(fb, l, st);
                self.fw(fb, r, st);
                self.mark(fb, e, st.reach);
                if let KeyRes::Var(id) = self.key_raw(fb, l) {
                    // `list += x` on a `val` calls `plusAssign`: nothing is assigned.
                    if fb.vars[id as usize].var_decl != NONE || !fb.vars[id as usize].path.is_empty() {
                        self.reassign(fb, st, id);
                        self.set_after_op(fb, st, id);
                        fb.assigned.push((e, id, Some(st.info(fb, id))));
                    }
                }
            }
            T::AndAnd | T::OrOr | T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq => {
                let (t, fl) = self.fw_cond(fb, e, std::mem::replace(st, State::dead()));
                *st = self.merge(fb, t, fl);
            }
            T::Elvis => {
                self.fw(fb, l, st);
                let mut right = st.clone();
                self.nn_implies(fb, l, st, false);
                self.null_facts(fb, l, &mut right);
                self.fw(fb, r, &mut right);
                *st = self.merge(fb, std::mem::replace(st, State::dead()), right);
                self.mark(fb, e, st.reach);
            }
            _ => {
                self.fw(fb, l, st);
                self.fw(fb, r, st);
                self.mark(fb, e, st.reach);
                // An infix call of a named function may be anything a call is.
                if op == T::Ident && !matches!(f.op_text(e), b"to" | b"until" | b"downTo" | b"step" | b"and" | b"or" | b"xor" | b"shl" | b"shr" | b"ushr" | b"in" | b"is") {
                    st.maybe();
                }
            }
        }
    }

    /// A local variable, or the subject variable of a `when`.
    fn fw_property(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        let (_, tyref) = super::stub::receiver_and_type(f, e);
        let is_var = f.own_token(e, T::Var).is_some();
        if let Some(d) = f.tree.child(e, K::PropertyDelegate) {
            for c in f.tree.children(d) {
                if psi::is_expression(f.tree.k(c)) {
                    self.fw(fb, c, st);
                }
            }
            self.mark(fb, e, st.reach);
            return;
        }
        let Some(init) = psi::initializer(f, e) else {
            self.mark(fb, e, st.reach);
            return;
        };
        let t0 = fb.touched.len();
        // What a `val` says of other values when it is tested later.
        let mut deltas: Option<(Vec<(u32, Info, u32)>, Vec<(u32, Info, u32)>)> = None;
        if !is_var && self.condish(init) {
            let (t, fl) = self.fw_cond(fb, init, std::mem::replace(st, State::dead()));
            let v = self.merge(fb, t.clone(), fl.clone());
            deltas = Some((self.diff(fb, &t, &v), self.diff(fb, &fl, &v)));
            *st = v;
        } else {
            self.fw(fb, init, st);
        }
        self.mark(fb, e, st.reach);
        let ft = self.ftype(init);
        if tyref.is_none() {
            self.flows[fb.tab].decl_ty.insert(e, ft);
        }
        let id = self.local_var(fb, e);
        let mut aliased = false;
        if tyref.is_none() {
            aliased = self.bind_alias(fb, st, id, init);
        }
        if !is_var && !aliased {
            // What the `val` not being null says: what its initializer not being null says of
            // other values (`x?.length`: of `x`). Of the value the initializer itself is, it
            // says nothing: the `val` does not stand for it.
            let mut nn = st.clone();
            self.nn_implies(fb, init, &mut nn, false);
            let mut dn = self.diff(fb, &nn, st);
            if let KeyRes::Var(own) = self.key_res(fb, init, st) {
                let d = psi::deparenthesize(f, init);
                if f.tree.k(d) == K::SafeQualified {
                    for x in dn.iter_mut().filter(|x| x.0 == own) {
                        x.1 = UNKNOWN;
                    }
                } else {
                    dn.clear();
                }
            }
            let (dt, df) = deltas.unwrap_or_default();
            if !(dn.is_empty() && dt.is_empty() && df.is_empty()) {
                st.imps.push((id, Rc::new(Imp { t: dt, f: df, nn: dn })));
            }
        }
        fb.touched.truncate(t0.max(fb.touched.len().min(t0)));
    }

    /// Whether an initializer is of a form whose truth says something of other values.
    fn condish(&self, e: u32) -> bool {
        let f = self.f;
        let d = psi::deparenthesize(f, e);
        match f.tree.k(d) {
            K::Binary => matches!(f.op_kind(d), T::AndAnd | T::OrOr | T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq | T::Elvis),
            K::Prefix => f.op_kind(d) == T::Excl,
            K::IsExpr => true,
            K::DotQualified | K::SafeQualified => f.tree.children(d).nth(1).is_some_and(|s| f.tree.k(s) == K::Call && matches!(psi::callee_name(f, s), Some(b"isNullOrEmpty") | Some(b"isNullOrBlank"))),
            _ => false,
        }
    }

    /// The facts `a` has that `b` does not, with when each value was last assigned.
    fn diff(&self, fb: &Fb, a: &State, b: &State) -> Vec<(u32, Info, u32)> {
        let mut out = Vec::new();
        for (id, ia) in &a.vars {
            if *ia != b.info(fb, *id) {
                out.push((*id, ia.clone(), fb.stamps[*id as usize]));
            }
        }
        out
    }

    fn apply_imp(&mut self, fb: &mut Fb, st: &mut State, list: &[(u32, Info, u32)]) {
        for (id, info, stamp) in list {
            // Assigned since: what was said of the old value says nothing of the new.
            if fb.stamps[*id as usize] != *stamp {
                continue;
            }
            match info.null {
                NullF::NotNull | NullF::IsNull | NullF::MaybeNn => self.meet_null(fb, st, *id, info.null),
                NullF::Unknown => {
                    let mut i = st.info(fb, *id);
                    i.null = NullF::Unknown;
                    st.set(fb, *id, i);
                }
                _ => {}
            }
            match &info.class {
                ClassF::To(t) => self.meet_class(fb, st, *id, &t.clone(), true),
                ClassF::Unknown => {
                    let mut i = st.info(fb, *id);
                    i.class = ClassF::Unknown;
                    st.set(fb, *id, i);
                }
                ClassF::Decl => {}
            }
        }
    }

    /// A class or object declared in a body (`literal`: an object expression). Its initializers
    /// run where it stands; its functions are closures.
    fn fw_class(&mut self, fb: &mut Fb, c: u32, st: &mut State, literal: bool) {
        let f = self.f;
        if let Some(list) = f.tree.child(c, K::SuperTypeList) {
            for entry in f.tree.children(list) {
                match f.tree.k(entry) {
                    K::SuperTypeCallEntry => {
                        for a in psi::value_args(f, entry).collect::<Vec<_>>() {
                            if let Some(x) = psi::arg_expression(f, a) {
                                self.fw(fb, x, st);
                            }
                        }
                    }
                    K::DelegatedSuperTypeEntry => {
                        if let Some(x) = f.tree.last_child(entry).filter(|&x| psi::is_expression(f.tree.k(x))) {
                            self.fw(fb, x, st);
                        }
                    }
                    _ => {}
                }
            }
        }
        let Some(body) = f.tree.child(c, K::ClassBody) else { return };
        // The initializer blocks and the properties' initializers. Each starts from what was
        // known where the class stands: the compiler carries nothing from one to the next but
        // whether it completes.
        let entry = st.clone();
        let mut run = st.clone();
        let mut gains: Vec<Vec<(u32, Info, u32)>> = Vec::new();
        for m in f.tree.children(body) {
            let exprs: Vec<u32> = match f.tree.k(m) {
                K::ClassInitializer => f.tree.child(m, K::Block).into_iter().collect(),
                K::Property => match f.tree.child(m, K::PropertyDelegate) {
                    Some(d) => f.tree.children(d).filter(|&x| psi::is_expression(f.tree.k(x))).collect(),
                    None => psi::initializer(f, m).into_iter().collect(),
                },
                _ => continue,
            };
            if exprs.is_empty() {
                continue;
            }
            let mut part = entry.clone();
            part.reach = run.reach;
            part.origin = run.origin;
            if !literal {
                self.drop_assigned(fb, &mut part, c);
            }
            for x in exprs {
                self.fw(fb, x, &mut part);
            }
            run.reach = part.reach;
            run.origin = part.origin;
            gains.push(self.diff(fb, &part, &entry));
        }
        if literal {
            // An object expression's initializers have all run where it ends: what each found
            // holds after it.
            for g in &gains {
                self.apply_imp(fb, st, g);
            }
            st.reach = run.reach;
            st.origin = run.origin;
            self.closure_effects(fb, c, st, Place::Unknown, &run);
        } else {
            // A class is made later, any number of times.
            self.closure_effects(fb, c, st, Place::Not, &run);
        }
        let init = run;
        // The functions: they know what was known where the class stands (not what its
        // initializers found), and are not reached when the initializers never complete.
        let mut member = entry;
        member.then(init.reach);
        for m in f.tree.children(body) {
            match f.tree.k(m) {
                K::Property => {
                    for a in f.tree.children(m) {
                        if f.tree.k(a) == K::PropertyAccessor {
                            self.fw_closure_from(fb, a, member.clone(), st, Place::Not);
                        }
                    }
                }
                K::Fun | K::SecondaryConstructor => {
                    self.fw_closure_from(fb, m, member.clone(), st, Place::Not);
                }
                K::Class | K::ObjectDeclaration => {
                    let mut inner = member.clone();
                    self.fw_class(fb, m, &mut inner, false);
                }
                _ => {}
            }
        }
    }

    /// A lambda, an anonymous or local function, a member of a local class: its body, walked
    /// from what is known where it stands. Returns the state at its end.
    fn fw_closure(&mut self, fb: &mut Fb, node: u32, st: &mut State, place: Place) -> State {
        let entry = st.clone();
        self.fw_closure_from(fb, node, entry, st, place)
    }

    /// The same, entered from `entry`; `st` is the state where the closure stands, which gets
    /// what the closure does to the variables around it.
    fn fw_closure_from(&mut self, fb: &mut Fb, node: u32, mut entry: State, st: &mut State, place: Place) -> State {
        let f = self.f;
        if place != Place::Once {
            self.drop_assigned(fb, &mut entry, node);
        }
        fb.closures.push((node, place));
        let t0 = fb.touched.len();
        let frames = fb.loops.len();
        let end = match f.tree.k(node) {
            K::Lambda => {
                let mut s = entry;
                if let Some(b) = f.tree.child(node, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::Block)) {
                    self.fw(fb, b, &mut s);
                }
                s
            }
            _ => self.fw_function(fb, node, entry),
        };
        fb.loops.truncate(frames);
        fb.touched.truncate(t0);
        self.closure_effects(fb, node, st, place, &end);
        end
    }

    /// What a closure (or a local class) does to the variables declared outside it that it
    /// assigns: nothing is known of them after it.
    fn closure_effects(&mut self, fb: &mut Fb, node: u32, st: &mut State, place: Place, end: &State) {
        let f = self.f;
        let (lo, hi) = (node, f.tree.end[node as usize]);
        let targets: Vec<u32> = fb.writes.iter().filter(|w| w.0 > lo && w.0 < hi && w.2).map(|w| w.1).collect();
        let mut seen: Vec<u32> = Vec::new();
        for t in targets {
            let KeyRes::Var(id) = self.key_raw(fb, t) else { continue };
            let d = fb.vars[id as usize].var_decl;
            if d == NONE || d > lo || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            // Its declared type: what a lambda assigns is not carried out of it, run on the
            // spot or not (and where it is not, the variable is not stable from here on).
            self.reassign(fb, st, id);
            if place == Place::Unknown && end.reach != Reach::Dead {
                st.set(fb, id, UNKNOWN);
            }
        }
    }

    fn fw_try(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        self.mark(fb, e, st.reach);
        let Some(block) = f.tree.child(e, K::Block) else { return };
        let before = st.clone();
        self.fw(fb, block, st);
        // A `catch` is entered from anywhere in the `try`: it knows what was known before it,
        // and of a variable the `try` assigns what every assignment and the start agree on.
        let entry = self.handler_entry(fb, &before, &[block]);
        let mut normal = std::mem::replace(st, State::dead());
        // `finally` is entered from anywhere in the `catch`es too.
        let mut blocks = vec![block];
        for c in f.tree.children(e) {
            if f.tree.k(c) != K::Catch {
                continue;
            }
            let mut cs = entry.clone();
            if let Some(b) = f.tree.child(c, K::Block) {
                self.fw(fb, b, &mut cs);
                blocks.push(b);
            }
            normal = self.merge(fb, normal, cs);
        }
        let fin_entry = self.handler_entry(fb, &before, &blocks);
        let Some(fin) = f.tree.child(e, K::Finally).and_then(|x| f.tree.child(x, K::Block)) else {
            *st = normal;
            self.fuzz_changed(fb, st, &before);
            return;
        };
        let mut fs = fin_entry.clone();
        self.fw(fb, fin, &mut fs);
        // After it: what the `try` and the `catch`es left where they completed, and what
        // `finally` did on top. That is worked out only for what the `try` left as it found it.
        let mut ids: Vec<u32> = fs.vars.iter().map(|x| x.0).collect();
        for (id, _) in &fin_entry.vars {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        for id in ids {
            let (was, is) = (fin_entry.info(fb, id), fs.info(fb, id));
            if was != is {
                let same = normal.info(fb, id) == was;
                normal.set(fb, id, if same { is } else { UNKNOWN });
            }
        }
        let moved: Vec<u32> = fs.alias.iter().filter(|p| !fin_entry.alias.contains(p)).chain(fin_entry.alias.iter().filter(|p| !fs.alias.contains(p))).map(|p| p.0).collect();
        for a in moved {
            normal.alias.retain(|p| p.0 != a);
            normal.set(fb, a, UNKNOWN);
        }
        normal.then(fs.reach);
        *st = normal;
        self.fuzz_changed(fb, st, &before);
    }

    fn fw_when(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        self.mark(fb, e, st.reach);
        let mut subj: Option<Subj> = None;
        let mut subj_node: Option<u32> = None;
        if let Some(first) = f.tree.first_child(e) {
            match f.tree.k(first) {
                K::WhenEntry => {}
                K::Property => {
                    self.fw_property(fb, first, st);
                    subj = Some(Subj::Var(self.local_var(fb, first)));
                    subj_node = Some(first);
                }
                _ => {
                    self.fw(fb, first, st);
                    subj = Some(Subj::Node(first));
                    subj_node = Some(first);
                }
            }
        }
        let mut cur = std::mem::replace(st, State::dead());
        let mut out = State::dead();
        let mut has_else = false;
        for entry in f.tree.children(e).filter(|&c| f.tree.k(c) == K::WhenEntry) {
            let conds: Vec<u32> = f.tree.children(entry).filter(|&c| matches!(f.tree.k(c), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern)).collect();
            let mut body_st;
            if conds.is_empty() {
                has_else = true;
                body_st = std::mem::replace(&mut cur, State::dead());
            } else {
                body_st = State::dead();
                for c in conds {
                    let (t, fl) = self.when_cond(fb, c, subj, cur);
                    body_st = self.merge(fb, body_st, t);
                    cur = fl;
                }
                if let Some(g) = f.tree.child(entry, K::WhenGuard).and_then(|g| f.tree.last_child(g)) {
                    let (gt, gf) = self.fw_cond(fb, g, body_st);
                    body_st = gt;
                    cur = self.merge(fb, cur, gf);
                }
            }
            if let Some(b) = when_body(f, entry) {
                self.fw(fb, b, &mut body_st);
            }
            out = self.merge(fb, out, body_st);
        }
        if !has_else {
            // Without `else`: nothing falls through a `when` that must be exhaustive.
            match self.when_exhaustive(subj_node) {
                Some(true) => {}
                Some(false) => out = self.merge(fb, out, cur),
                None => {
                    cur.maybe();
                    out = self.merge(fb, out, cur);
                }
            }
        }
        *st = out;
    }

    /// Whether a `when` without `else` is exhaustive: on a subject of an enum, a sealed type or
    /// `Boolean` it has to be (statement or not), on any other subject it cannot be.
    fn when_exhaustive(&mut self, subj: Option<u32>) -> Option<bool> {
        let f = self.f;
        let Some(s) = subj else { return Some(false) };
        let t = if f.tree.k(s) == K::Property { self.flows.last().and_then(|_| None).unwrap_or_else(|| self.local_type(Local::Var(s))) } else { self.ftype(s).ty };
        let Ty::Class { fq, .. } = &t else { return None };
        if &**fq == "kotlin.Boolean" {
            return Some(true);
        }
        match self.class(fq)? {
            Cls::Proj(id) => {
                let d = self.w.decl(id);
                Some(d.kind == DeclKind::EnumClass || d.flags & flag::SEALED != 0)
            }
            Cls::Lib(l) => Some(l.kind == cp::ClassKind::EnumClass || l.flags & cp::class_flags::SEALED != 0),
        }
    }

    fn when_cond(&mut self, fb: &mut Fb, c: u32, subj: Option<Subj>, mut st: State) -> (State, State) {
        let f = self.f;
        match f.tree.k(c) {
            K::WhenConditionExpr => {
                let Some(x) = f.tree.first_child(c) else { return (st.clone(), st) };
                let Some(s) = subj else { return self.fw_cond(fb, x, st) };
                self.fw(fb, x, &mut st);
                self.eq_facts(fb, st, s, x, true)
            }
            K::WhenConditionIsPattern => {
                let (Some(s), Some(tr)) = (subj, f.tree.child(c, K::TypeReference)) else { return (st.clone(), st) };
                let negated = f.tok_text(f.tree.tok_start[c as usize]) == b"!is";
                self.is_facts(fb, st, s, tr, negated)
            }
            _ => {
                for x in f.tree.children(c) {
                    if psi::is_expression(f.tree.k(x)) {
                        self.fw(fb, x, &mut st);
                    }
                }
                (st.clone(), st)
            }
        }
    }

    /// A boolean expression: the states where it is true and where it is false.
    fn fw_cond(&mut self, fb: &mut Fb, e: u32, mut st: State) -> (State, State) {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        match f.tree.k(e) {
            K::Binary => {
                let op = f.op_kind(e);
                let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
                let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return (st.clone(), st) };
                match op {
                    T::AndAnd => {
                        let (t1, f1) = self.fw_cond(fb, l, st);
                        let (t2, f2) = self.fw_cond(fb, r, t1);
                        let fl = self.merge(fb, f1, f2);
                        self.mark(fb, e, if t2.reach == Reach::Dead { fl.reach } else { t2.reach });
                        // The right side never completes: the whole is reached as false, and
                        // what follows it either way knows what its being false says.
                        let t = match t2.reach {
                            Reach::Dead if !t2.none && fl.reach != Reach::Dead => fl.clone(),
                            Reach::Maybe if fl.reach != Reach::Dead => self.blend(fb, t2, &fl),
                            _ => t2,
                        };
                        (t, fl)
                    }
                    T::OrOr => {
                        let (t1, f1) = self.fw_cond(fb, l, st);
                        let (t2, f2) = self.fw_cond(fb, r, f1);
                        let t = self.merge(fb, t1, t2);
                        self.mark(fb, e, if t.reach == Reach::Dead { f2.reach } else { t.reach });
                        let fl = match f2.reach {
                            Reach::Dead if !f2.none && t.reach != Reach::Dead => t.clone(),
                            Reach::Maybe if t.reach != Reach::Dead => self.blend(fb, f2, &t),
                            _ => f2,
                        };
                        (t, fl)
                    }
                    T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq => {
                        let eq = matches!(op, T::EqEq | T::EqEqEq);
                        let (dl, dr) = (psi::deparenthesize(f, l), psi::deparenthesize(f, r));
                        // `x == true`: x is true and not null; where it is false, x is false
                        // only if it cannot be null.
                        let konst = if f.tree.k(dr) == K::BoolConst {
                            Some((l, dr))
                        } else if f.tree.k(dl) == K::BoolConst {
                            Some((r, dl))
                        } else {
                            None
                        };
                        if let Some((x, k)) = konst {
                            let (xt, xf) = if x == l {
                                let p = self.fw_cond(fb, x, st);
                                self.mark(fb, k, p.0.reach);
                                p
                            } else {
                                self.mark(fb, k, st.reach);
                                self.fw_cond(fb, x, st)
                            };
                            let v = self.merge(fb, xt.clone(), xf.clone());
                            self.mark(fb, e, v.reach);
                            let c = f.text(k) == b"true";
                            let mut ts = if c { xt.clone() } else { xf.clone() };
                            self.nn_implies(fb, x, &mut ts, false);
                            let fs = match self.ftype(x).nn {
                                Nn::NotNull => {
                                    if c {
                                        xf
                                    } else {
                                        xt
                                    }
                                }
                                Nn::Nullable => v,
                                _ => {
                                    let other = if c { xf } else { xt };
                                    self.blend(fb, v, &other)
                                }
                            };
                            return if eq { (ts, fs) } else { (fs, ts) };
                        }
                        self.fw(fb, l, &mut st);
                        self.fw(fb, r, &mut st);
                        self.mark(fb, e, st.reach);
                        self.eq_facts(fb, st, Subj::Node(l), r, eq)
                    }
                    T::Elvis if matches!(f.tree.k(psi::deparenthesize(f, r)), K::BoolConst) => {
                        // `x ?: false` is true where x is true, and x is not null there.
                        let k = psi::deparenthesize(f, r);
                        let c = f.text(k) == b"true";
                        let (xt, xf) = self.fw_cond(fb, l, st);
                        let v = self.merge(fb, xt.clone(), xf.clone());
                        self.mark(fb, k, v.reach);
                        self.mark(fb, e, v.reach);
                        let mut sure = if c { xf.clone() } else { xt.clone() };
                        self.nn_implies(fb, l, &mut sure, false);
                        let other = self.blend(fb, v, if c { &xt } else { &xf });
                        if c {
                            (other, sure)
                        } else {
                            (sure, other)
                        }
                    }
                    _ => {
                        self.fw(fb, e, &mut st);
                        (st.clone(), st)
                    }
                }
            }
            K::Prefix if f.op_kind(e) == T::Excl => {
                let Some(x) = f.tree.last_child(e) else { return (st.clone(), st) };
                let (t, fl) = self.fw_cond(fb, x, st);
                self.mark(fb, e, if t.reach == Reach::Dead { fl.reach } else { t.reach });
                (fl, t)
            }
            K::IsExpr => {
                let (Some(x), Some(tr)) = (f.tree.first_child(e), f.tree.child(e, K::TypeReference)) else { return (st.clone(), st) };
                self.fw(fb, x, &mut st);
                self.mark(fb, e, st.reach);
                self.is_facts(fb, st, Subj::Node(x), tr, f.op_kind(e) == T::NotIs)
            }
            K::NameRef => {
                self.fw_ref(fb, e, &mut st);
                if let KeyRes::Var(id) = self.key_res(fb, e, &st) {
                    if let Some(imp) = st.imps.iter().find(|(v, _)| *v == id).map(|(_, i)| i.clone()) {
                        let (mut t, mut fl) = (st.clone(), st);
                        self.apply_imp(fb, &mut t, &imp.t);
                        self.apply_imp(fb, &mut fl, &imp.f);
                        return (t, fl);
                    }
                }
                (st.clone(), st)
            }
            K::DotQualified | K::SafeQualified => {
                self.fw(fb, e, &mut st);
                // `x.isNullOrEmpty()` is false only where x is not null.
                let mut kids = f.tree.children(e);
                if let (Some(recv), Some(sel)) = (kids.next(), kids.next()) {
                    if f.tree.k(e) == K::DotQualified && f.tree.k(sel) == K::Call && matches!(psi::callee_name(f, sel), Some(b"isNullOrEmpty") | Some(b"isNullOrBlank")) && self.call_kind(sel) == CallKind::NullOrEmpty {
                        let mut fl = st.clone();
                        self.nn_implies(fb, recv, &mut fl, false);
                        return (st, fl);
                    }
                }
                (st.clone(), st)
            }
            _ => {
                self.fw(fb, e, &mut st);
                (st.clone(), st)
            }
        }
    }

    /// `x is T`, or `!is` when `negated`: (true, false).
    fn is_facts(&mut self, fb: &mut Fb, st: State, subj: Subj, tr: u32, negated: bool) -> (State, State) {
        let f = self.f;
        let mut pos = st.clone();
        let mut neg = st;
        self.type_fact(fb, &mut pos, subj, tr);
        // `x !is T?`: x is not null.
        if f.tree.first_child(tr).is_some_and(|c| f.tree.k(c) == K::NullableType) {
            self.subj_nn(fb, &mut neg, subj, false);
        }
        if negated {
            (neg, pos)
        } else {
            (pos, neg)
        }
    }

    /// The subject is of the type the reference `tr` names.
    fn type_fact(&mut self, fb: &mut Fb, st: &mut State, subj: Subj, tr: u32) {
        let f = self.f;
        let t = self.type_of_ref(tr);
        let marked = f.tree.first_child(tr).is_some_and(|c| f.tree.k(c) == K::NullableType) || matches!(t, Ty::Class { null: Null::Nullable, .. } | Ty::Param { null: Null::Nullable, .. });
        let id = match subj {
            Subj::Var(v) => Some(self.resolve(fb, st, v)),
            Subj::Node(n) => match self.key_res(fb, n, st) {
                KeyRes::Var(id) => Some(id),
                _ => None,
            },
        };
        match &t {
            Ty::Class { .. } => {
                if let Some(id) = id {
                    self.meet_class(fb, st, id, &t, false);
                }
                if !marked {
                    self.subj_nn(fb, st, subj, false);
                }
            }
            _ => {
                // A type parameter, or a type that is not known: what it says is not either.
                if let Some(id) = id {
                    let mut i = st.info(fb, id);
                    i.class = ClassF::Unknown;
                    st.set(fb, id, i);
                    self.poison_links(fb, st, id);
                }
                if !marked {
                    self.subj_nn(fb, st, subj, true);
                }
            }
        }
    }

    fn subj_nn(&mut self, fb: &mut Fb, st: &mut State, subj: Subj, maybe: bool) {
        match subj {
            Subj::Node(n) => self.nn_implies(fb, n, st, maybe),
            Subj::Var(v) => {
                let id = self.resolve(fb, st, v);
                self.var_nn(fb, st, id, maybe);
            }
        }
    }

    /// `l == r` (`!=` when not `eq`), both walked: (true, false).
    fn eq_facts(&mut self, fb: &mut Fb, st: State, l: Subj, r: u32, eq: bool) -> (State, State) {
        let f = self.f;
        let dr = psi::deparenthesize(f, r);
        let ln = match l {
            Subj::Node(n) => Some(psi::deparenthesize(f, n)),
            Subj::Var(_) => None,
        };
        let mut t = st.clone();
        let mut fl = st;
        if f.tree.k(dr) == K::Null {
            match l {
                Subj::Node(n) => self.null_facts(fb, n, &mut t),
                Subj::Var(v) => {
                    let id = self.resolve(fb, &t, v);
                    self.meet_null(fb, &mut t, id, NullF::IsNull);
                }
            }
            self.subj_nn(fb, &mut fl, l, false);
        } else if ln.is_some_and(|n| f.tree.k(n) == K::Null) {
            self.null_facts(fb, r, &mut t);
            self.nn_implies(fb, r, &mut fl, false);
        } else if f.tree.k(dr) == K::BoolConst && matches!(l, Subj::Var(_) | Subj::Node(_)) && ln.is_none_or(|n| f.tree.k(n) == K::NameRef) {
            // A `when` on a boolean `val`: `true ->`.
            let id = match l {
                Subj::Var(v) => Some(self.resolve(fb, &t, v)),
                Subj::Node(n) => match self.key_res(fb, n, &t) {
                    KeyRes::Var(id) => Some(id),
                    _ => None,
                },
            };
            let c = f.text(dr) == b"true";
            if let Some(id) = id {
                if let Some(imp) = t.imps.iter().find(|(v, _)| *v == id).map(|(_, i)| i.clone()) {
                    self.apply_imp(fb, &mut t, if c { &imp.t } else { &imp.f });
                    let nn = fb.vars[id as usize].base.nn == Nn::NotNull;
                    if nn {
                        self.apply_imp(fb, &mut fl, if c { &imp.f } else { &imp.t });
                    } else {
                        let touched: Vec<u32> = imp.t.iter().chain(imp.f.iter()).map(|x| x.0).collect();
                        for v in touched {
                            fl.set(fb, v, UNKNOWN);
                        }
                    }
                }
            }
            self.subj_nn(fb, &mut t, l, false);
        } else {
            let lt = match l {
                Subj::Node(n) => self.ftype(n),
                Subj::Var(v) => {
                    let id = self.resolve(fb, &t, v);
                    self.var_ft(fb, &t, id, r).0
                }
            };
            let rt = self.ftype(r);
            // The one that may be null is not, where they are equal and the other cannot be.
            match rt.nn {
                Nn::NotNull => self.subj_nn(fb, &mut t, l, false),
                Nn::Nullable => {}
                _ => self.subj_nn(fb, &mut t, l, true),
            }
            match lt.nn {
                Nn::NotNull => self.nn_implies(fb, r, &mut t, false),
                Nn::Nullable => {}
                _ => self.nn_implies(fb, r, &mut t, true),
            }
            // And it may be of the other's class (`===`, or `==` with an `equals` that is not
            // overridden), which is not worked out where that would be news.
            let lid = match l {
                Subj::Var(v) => Some(self.resolve(fb, &t, v)),
                Subj::Node(n) => match self.key_res(fb, n, &t) {
                    KeyRes::Var(id) => Some(id),
                    _ => None,
                },
            };
            if let Some(id) = lid {
                if !self.adds_nothing(&lt.ty, &rt.ty) {
                    let mut i = t.info(fb, id);
                    i.class = ClassF::Unknown;
                    t.set(fb, id, i);
                }
            }
            if let KeyRes::Var(id) = self.key_res(fb, r, &t) {
                if !self.adds_nothing(&rt.ty, &lt.ty) {
                    let mut i = t.info(fb, id);
                    i.class = ClassF::Unknown;
                    t.set(fb, id, i);
                }
            }
        }
        if eq {
            (t, fl)
        } else {
            (fl, t)
        }
    }

    /// Whether knowing that a value of type `x` is also of type `o` says nothing new of its
    /// class.
    fn adds_nothing(&mut self, x: &Ty, o: &Ty) -> bool {
        let (Ty::Class { fq: a, .. }, Ty::Class { fq: b, .. }) = (x, o) else { return false };
        if a == b || &**b == "kotlin.Any" || &**b == "kotlin.Nothing" {
            return true;
        }
        let x0 = ty::with_null(x.clone(), Null::NotNull);
        matches!(self.as_super(&x0, b), Ok(Some(_)))
    }

    // --- calls --------------------------------------------------------------------------------

    fn call_kind(&mut self, call: u32) -> CallKind {
        if let Some(&k) = self.call_kinds.get(&call) {
            return k;
        }
        let Ok(cands) = self.call_cands_rc(call) else {
            if self.cands.contains_key(&call) {
                self.call_kinds.insert(call, CallKind::Unknown);
            }
            return CallKind::Unknown;
        };
        let Some(first) = cands.first() else {
            if self.cands.contains_key(&call) {
                self.call_kinds.insert(call, CallKind::Unknown);
            }
            return CallKind::Unknown;
        };
        let contract = cands.iter().any(|c| c.sig.flags & flag::CONTRACT != 0);
        let same = cands.iter().all(|c| c.sig.name == first.sig.name && c.sig.owner == first.sig.owner && !c.sig.member && c.sig.decl.is_none() && c.sig.kind == SigKind::Fun);
        let kind = if same {
            match (&*first.sig.owner, &*first.sig.name) {
                // `callsInPlace(block, EXACTLY_ONCE)`, and nothing else.
                ("kotlin", "run" | "with" | "apply" | "also" | "let" | "takeIf" | "takeUnless" | "synchronized" | "use")
                | ("kotlin.io", "use")
                | ("kotlin.text", "buildString")
                | ("kotlin.collections", "buildList" | "buildSet" | "buildMap")
                | ("kotlin.system", "measureTimeMillis" | "measureNanoTime")
                | ("kotlin.time", "measureTime" | "measureTimedValue")
                | ("kotlin.concurrent", "withLock" | "read" | "write")
                | ("kotlinx.coroutines", "coroutineScope" | "supervisorScope" | "withContext" | "withTimeout" | "withTimeoutOrNull" | "runBlocking")
                | ("kotlinx.coroutines.sync", "withLock" | "withPermit") => Some(CallKind::Scope),
                // `callsInPlace(block)`, at most once or any number of times, and nothing else.
                ("kotlin", "repeat" | "getOrElse" | "onSuccess" | "onFailure" | "fold" | "map" | "recover") | ("kotlin.collections" | "kotlin.text", "ifEmpty" | "ifBlank" | "getOrElse" | "elementAtOrElse") => Some(CallKind::InPlace),
                ("kotlin", "require" | "check") => Some(CallKind::RequireCond),
                ("kotlin", "requireNotNull" | "checkNotNull") => Some(CallKind::RequireNotNull),
                ("kotlin.text" | "kotlin.collections", "isNullOrEmpty" | "isNullOrBlank") => Some(CallKind::NullOrEmpty),
                _ => None,
            }
        } else {
            None
        }
        .unwrap_or(if contract { CallKind::Contract } else { CallKind::Plain });
        if self.cands.contains_key(&call) {
            self.call_kinds.insert(call, kind);
        }
        kind
    }

    /// How a call that is none of the known ones runs the lambda `l` it is given: on the spot
    /// when the function is inline and the parameter is of a function type, neither `noinline`
    /// nor `crossinline`.
    fn plain_place(&mut self, call: u32, l: u32) -> Place {
        let Some(Ok(cands)) = self.cands.get(&call).cloned() else { return Place::Unknown };
        if cands.iter().all(|c| c.sig.flags & flag::INLINE == 0) {
            return Place::Not;
        }
        if cands.iter().any(|c| c.sig.flags & flag::INLINE == 0 || c.sig.flags & flag::INLINE_MIXED != 0) {
            return Place::Unknown;
        }
        // A lambda given to a parameter of another type (`T`, `Any`, an interface) is an object
        // like any other.
        let Exp::Arg(c, pos) = self.expected(l) else { return Place::Unknown };
        if c != call {
            return Place::Unknown;
        }
        let mut all = true;
        let mut none = true;
        for cand in cands.iter() {
            match Self::param_at(&cand.sig, &pos) {
                Some(p) if ty::fn_parts(&p.ty).is_some() => none = false,
                Some(p) if matches!(p.ty, Ty::Param { .. }) => all = false,
                _ => {
                    all = false;
                    none = false;
                }
            }
        }
        if all {
            Place::InPlace
        } else if none {
            Place::Not
        } else {
            Place::Unknown
        }
    }

    /// The type of a value a lambda is given (its first parameter when `first`, its receiver
    /// when `recv`), which the resolver typed `t` from the declared types of what the call is
    /// made of. The compiler types it from their types where the call stands: after `x?.`, and
    /// where `x` is known not to be `null`, a parameter that is `x` itself is not nullable.
    fn lambda_value_ft(&mut self, lambda: u32, first: bool, recv: bool, t: Ty) -> (FlowTy, bool) {
        let f = self.f;
        let base = FlowTy::of(t);
        let mut p = f.tree.parent_of(lambda);
        while let Some(a) = p {
            if !matches!(f.tree.k(a), K::Parenthesized | K::Labeled | K::Annotated) {
                break;
            }
            p = f.tree.parent_of(a);
        }
        let call = match p.map(|a| (a, f.tree.k(a))) {
            Some((a, K::LambdaArgument)) => f.tree.parent_of(a),
            Some((a, K::ValueArgument)) => f.tree.parent_of(a).and_then(|l| f.tree.parent_of(l)),
            // Not given to a call: its type is one that is written somewhere.
            _ => return (base, false),
        };
        let Some(call) = call.filter(|&c| f.tree.k(c) == K::Call) else { return (base, false) };
        let outer = f.tree.parent_of(call).filter(|&o| matches!(f.tree.k(o), K::DotQualified | K::SafeQualified) && f.tree.children(o).nth(1) == Some(call));
        let safe = outer.is_some_and(|o| f.tree.k(o) == K::SafeQualified);
        let receiver = outer.and_then(|o| f.tree.first_child(o));
        if self.call_kind(call) == CallKind::Scope {
            // `T.let(block: (T) -> R)`, `T.run(block: T.() -> R)`, `with(receiver: T, block: T.() -> R)`:
            // the value is the receiver.
            let subject = match psi::callee_name(f, call) {
                Some(b"let" | b"also" | b"takeIf" | b"takeUnless" | b"use") if first && !recv => receiver,
                Some(b"run" | b"apply") if recv => receiver,
                Some(b"with") if recv && receiver.is_none() => psi::value_args(f, call).next().filter(|&a| f.tree.child(a, K::ValueArgumentName).is_none()).and_then(|a| psi::arg_expression(f, a)),
                _ => None,
            };
            if let Some(s) = subject {
                let ft = self.ftype(s);
                let loose = !self.reliable(s, 0);
                return (if safe { FlowTy { ty: ty::with_null(ft.ty, Null::NotNull), nn: Nn::NotNull } } else { ft }, loose);
            }
        }
        // Any other function: the resolver's word holds where it is of Kotlin and what it was
        // inferred from (the receiver, the other arguments) is as the compiler has it.
        let kotlin = match self.call_cands_rc(call) {
            Ok(cands) => {
                let mut all = !cands.is_empty();
                for c in cands.iter() {
                    all &= !(c.sig.decl.is_none() && self.is_java(&c.sig.owner));
                }
                all
            }
            Err(_) => false,
        };
        let mut sure = kotlin && receiver.is_none_or(|r| !matches!(self.qualifier(r), Qual::Value) || self.reliable(r, 0));
        if sure {
            for a in psi::value_args(f, call) {
                let Some(x) = psi::arg_expression(f, a) else { continue };
                if !matches!(f.tree.k(psi::deparenthesize(f, x)), K::Lambda | K::Fun) && !self.reliable(x, 0) {
                    sure = false;
                }
            }
        }
        if !sure || safe && base.nn == Nn::Nullable {
            (FlowTy { ty: base.ty, nn: Nn::Unknown }, true)
        } else {
            (base, false)
        }
    }

    /// Whether a type parameter named at `at` has a bound that is not nullable (`T : Any`).
    fn bound_nn(&mut self, at: u32, name: &str) -> Nn {
        let f = self.f;
        let mut p = Some(at);
        while let Some(a) = p {
            if let Some(tp) = f.tree.child(a, K::TypeParameterList).and_then(|l| f.tree.children(l).find(|&c| f.tree.k(c) == K::TypeParameter && f.name(c).map(name_str) == Some(name))) {
                let mut bounds: Vec<u32> = f.tree.child(tp, K::TypeReference).into_iter().collect();
                if let Some(list) = f.tree.child(a, K::TypeConstraintList) {
                    for c in f.tree.children(list) {
                        if f.tree.first_child(c).is_some_and(|n| f.tree.k(n) == K::NameRef && name_str(f.text(n)) == name) {
                            bounds.extend(f.tree.child(c, K::TypeReference));
                        }
                    }
                }
                for b in bounds {
                    if matches!(self.type_of_ref(b), Ty::Class { null: Null::NotNull, .. }) {
                        return Nn::NotNull;
                    }
                }
                return Nn::Unknown;
            }
            p = f.tree.parent_of(a);
        }
        Nn::Unknown
    }

    /// The type a declaration states, for flow: a type parameter with a bound that is not
    /// nullable cannot be `null`.
    fn stated_ft(&mut self, decl: u32, t: Ty) -> FlowTy {
        let mut ft = FlowTy::of(t);
        if let Ty::Param { name, null: Null::NotNull } = &ft.ty {
            ft.nn = self.bound_nn(decl, name);
        }
        ft
    }

    fn seg_of(&self, id: DeclId) -> Seg {
        let fsd = &self.w.files[id.0 as usize];
        let node = fsd.decls[id.1 as usize].node;
        if fsd.file == self.fs.file && node != NONE {
            Seg::Node(node)
        } else {
            Seg::Decl(id)
        }
    }

    /// Whether a call is of type `Nothing`.
    fn call_nothing(&mut self, call: u32, kind: CallKind) -> Option<bool> {
        if kind == CallKind::Unknown {
            return None;
        }
        if kind == CallKind::Scope {
            // Its result is the lambda's: `Nothing` where the lambda never completes.
            return Some(false);
        }
        // Fast path: when every cached candidate declares a concrete class return type, avoid
        // running `type_of` / generic constraint inference just to check for `kotlin.Nothing`.
        if let Some(Ok(v)) = self.cands.get(&call) {
            if !v.is_empty() {
                if v.iter().all(|c| matches!(&c.sig.ret, Ty::Class { fq, .. } if &**fq != "kotlin.Nothing")) {
                    return Some(false);
                }
                if self.busy.is_empty() && v.iter().all(|c| matches!(&c.sig.ret, Ty::Class { fq, null: Null::NotNull, .. } if &**fq == "kotlin.Nothing")) {
                    return Some(true);
                }
            }
        }
        let t = self.type_of(call);
        if is_nothing(&t) {
            return Some(true);
        }
        if !matches!(t, Ty::Unknown) {
            return Some(false);
        }
        match self.cands.get(&call) {
            // A result that is a type parameter of the call can be inferred to `Nothing`.
            Some(Ok(v)) if v.iter().all(|c| matches!(&c.sig.ret, Ty::Class { fq, .. } if &**fq != "kotlin.Nothing")) => Some(false),
            _ => None,
        }
    }

    fn fw_call(&mut self, fb: &mut Fb, call: u32, recv: Option<(u32, bool)>, outer: u32, st: &mut State) {
        let f = self.f;
        let t0 = fb.touched.len();
        let mut null_st: Option<State> = None;
        if let Some((r, safe)) = recv {
            self.fw(fb, r, st);
            if safe {
                null_st = Some(st.clone());
                self.nn_implies(fb, r, st, false);
            }
        }
        let callee = f.tree.first_child(call);
        let named = callee.is_some_and(|c| f.tree.k(c) == K::NameRef);
        if let Some(c) = callee {
            if !named && psi::is_expression(f.tree.k(c)) {
                self.fw(fb, c, st);
            }
        }
        let name: &[u8] = if named { callee.map(|c| f.text(c)).unwrap_or(b"") } else { b"" };
        let cond_first = recv.is_none() && matches!(name, b"require" | b"check");
        let mut cond_true: Option<State> = None;
        let mut first_arg: Option<u32> = None;
        let mut lambdas: Vec<u32> = Vec::new();
        for (i, a) in psi::value_args(f, call).enumerate() {
            let Some(x) = psi::arg_expression(f, a) else { continue };
            let d = psi::deparenthesize(f, x);
            if matches!(f.tree.k(d), K::Lambda | K::Fun) {
                lambdas.push(d);
                continue;
            }
            if i == 0 && f.tree.child(a, K::ValueArgumentName).is_none() {
                first_arg = Some(x);
                if cond_first {
                    let (t, fl) = self.fw_cond(fb, x, std::mem::replace(st, State::dead()));
                    cond_true = Some(t.clone());
                    *st = self.merge(fb, t, fl);
                    continue;
                }
            }
            self.fw(fb, x, st);
        }
        if let Some(l) = f.tree.child(call, K::LambdaArgument).and_then(|la| f.tree.first_child(la)) {
            let d = psi::deparenthesize(f, l);
            if matches!(f.tree.k(d), K::Lambda | K::Fun) {
                lambdas.push(d);
            } else {
                self.fw(fb, l, st);
            }
        }
        let kind = if named { self.call_kind(call) } else { CallKind::Unknown };
        let t1 = fb.touched.len();
        let mut lambda_dead = false;
        let mut lambda_maybe = false;
        for &l in &lambdas {
            let place = match kind {
                CallKind::Scope => Place::Once,
                CallKind::InPlace => Place::InPlace,
                CallKind::Unknown | CallKind::Contract => Place::Unknown,
                _ => self.plain_place(call, l),
            };
            self.mark(fb, l, st.reach);
            let end = self.fw_closure(fb, l, st, place);
            match end.reach {
                Reach::Dead => lambda_dead = true,
                Reach::Maybe => lambda_maybe = true,
                Reach::Alive => {}
            }
        }
        self.mark(fb, call, st.reach);
        if outer != call {
            self.mark(fb, outer, st.reach);
        }
        if let Some(c) = callee.filter(|_| named) {
            self.mark(fb, c, st.reach);
        }
        match kind {
            CallKind::RequireCond => {
                if let Some(mut t) = cond_true {
                    t.reach = st.reach;
                    t.origin = st.origin;
                    *st = t;
                }
            }
            CallKind::RequireNotNull => {
                if let Some(a) = first_arg {
                    self.nn_implies(fb, a, st, false);
                }
            }
            CallKind::Unknown | CallKind::Contract => {
                // A contract may say of its arguments what is not read here.
                for idx in t0.min(t1)..t1 {
                    let id = fb.touched[idx];
                    let mut i = st.info(fb, id);
                    i.null = match i.null {
                        NullF::Decl | NullF::MaybeNn => NullF::MaybeNn,
                        NullF::NotNull => NullF::NotNull,
                        _ => NullF::Unknown,
                    };
                    i.class = ClassF::Unknown;
                    st.set(fb, id, i);
                }
            }
            _ => {}
        }
        if st.reach != Reach::Dead {
            match (kind, self.call_nothing(call, kind)) {
                (_, Some(true)) => st.reach = Reach::Dead,
                (_, None) => st.maybe(),
                (CallKind::Scope, _) if lambda_dead => st.reach = Reach::Dead,
                (CallKind::Scope, _) if lambda_maybe => st.maybe(),
                // It may run the lambda once, on the spot.
                (CallKind::Contract, _) if lambda_dead || lambda_maybe => st.maybe(),
                _ => {}
            }
        }
        if let Some(ns) = null_st {
            *st = self.merge(fb, std::mem::replace(st, State::dead()), ns);
        }
    }

    // --- values -------------------------------------------------------------------------------

    fn intern(&mut self, fb: &mut Fb, root: Root, path: Vec<Seg>, name: &[u8], stab: Stab, base: FlowTy, var_decl: u32, parent: u32) -> u32 {
        if let Some(&id) = fb.ids.get(&(root.clone(), path.clone())) {
            return id;
        }
        let id = fb.vars.len() as u32;
        let stab = if parent != NONE { worst(stab, fb.vars[parent as usize].stab) } else { stab };
        fb.vars.push(Var { root: root.clone(), path: path.clone(), name: name.into(), stab, base, var_decl, parent, loose: false });
        fb.stamps.push(0);
        fb.ids.insert((root, path), id);
        id
    }

    /// The value a local declaration (a variable, a parameter) is.
    fn local_var(&mut self, fb: &mut Fb, n: u32) -> u32 {
        if let Some(&id) = fb.ids.get(&(Root::Local(n), Vec::new())) {
            return id;
        }
        let f = self.f;
        let mut stab = Stab::Stable;
        let mut var_decl = NONE;
        let mut loose = false;
        let base = match f.tree.k(n) {
            K::Property => {
                if f.tree.child(n, K::PropertyDelegate).is_some() {
                    stab = Stab::Unstable;
                }
                if f.own_token(n, T::Var).is_some() {
                    var_decl = n;
                }
                match self.flows[fb.tab].decl_ty.get(&n) {
                    Some(ft) if super::stub::receiver_and_type(f, n).1.is_none() => {
                        let ft = ft.clone();
                        loose = match psi::initializer(f, n) {
                            Some(i) => !self.reliable(i, 0),
                            None => true,
                        };
                        ft
                    }
                    _ if super::stub::receiver_and_type(f, n).1.is_none() => {
                        loose = true;
                        FlowTy::unknown()
                    }
                    _ => {
                        let t = self.local_type(Local::Var(n));
                        self.stated_ft(n, t)
                    }
                }
            }
            K::DestructuringEntry => {
                if f.tree.parent_of(n).is_some_and(|p| f.own_token(p, T::Var).is_some()) {
                    var_decl = n;
                }
                match psi::destructured(f, n).filter(|_| f.tree.child(n, K::TypeReference).is_none()) {
                    Some(value) if !self.reliable(value, 0) => {
                        loose = true;
                        FlowTy::unknown()
                    }
                    _ => FlowTy::of(self.local_type(Local::Var(n))),
                }
            }
            _ => {
                if f.own_token(n, T::Var).is_some() {
                    stab = Stab::Unstable;
                }
                let t = self.local_type(Local::Var(n));
                // A lambda's parameter without a type of its own.
                let lit = f.tree.parent_of(n).filter(|&l| f.tree.k(l) == K::ValueParameterList).and_then(|l| f.tree.parent_of(l)).filter(|&l| f.tree.k(l) == K::FunctionLiteral);
                match lit {
                    Some(lit) if f.tree.child(n, K::TypeReference).is_none() => {
                        let first = psi::value_params(f, lit).next() == Some(n);
                        let lambda = f.tree.parent_of(lit).unwrap_or(lit);
                        let (ft, l) = self.lambda_value_ft(lambda, first, false, t);
                        loose = l;
                        ft
                    }
                    _ if f.tree.child(n, K::TypeReference).is_none() => {
                        // A loop's variable: what the range's type says its elements are.
                        let range = f.tree.parent_of(n).filter(|&o| f.tree.k(o) == K::For).and_then(|o| f.tree.child(o, K::LoopRange)).and_then(|r| f.tree.first_child(r));
                        if range.is_some_and(|r| self.reliable(r, 0)) {
                            FlowTy::of(t)
                        } else {
                            loose = true;
                            FlowTy::unknown()
                        }
                    }
                    _ => self.stated_ft(n, t),
                }
            }
        };
        let name = f.name(n).map(name_b).unwrap_or(b"");
        let var = self.intern(fb, Root::Local(n), Vec::new(), name, stab, base, var_decl, NONE);
        fb.vars[var as usize].loose |= loose;
        var
    }

    /// The value an expression is, before aliases: a name, `this`, a member chain, any of them
    /// under `!!` or in parentheses.
    fn key_raw(&mut self, fb: &mut Fb, e: u32) -> KeyRes {
        let f = self.f;
        let mut e = psi::deparenthesize(f, e);
        while f.tree.k(e) == K::Postfix && f.op_kind(e) == T::ExclExcl {
            match f.tree.first_child(e) {
                Some(c) => e = psi::deparenthesize(f, c),
                None => return KeyRes::NotVar,
            }
        }
        if let Some(k) = fb.keys.get(&e) {
            return *k;
        }
        let k = self.key_compute(fb, e);
        fb.keys.insert(e, k);
        k
    }

    fn key_compute(&mut self, fb: &mut Fb, e: u32) -> KeyRes {
        let f = self.f;
        match f.tree.k(e) {
            K::NameRef => {
                self.last_owner = None;
                let name = f.text(e);
                let v = self.resolve_value(e, name);
                let owner = self.last_owner.take();
                match &v {
                    Val::Local(Local::Var(n)) | Val::Local(Local::CtorParam(n)) => KeyRes::Var(self.local_var(fb, *n)),
                    Val::Local(Local::It(l)) => {
                        let t = self.val_type(&v);
                        let (base, loose) = self.lambda_value_ft(*l, true, false, t);
                        let var = self.intern(fb, Root::It(*l), Vec::new(), b"it", Stab::Stable, base, NONE, NONE);
                        fb.vars[var as usize].loose |= loose;
                        KeyRes::Var(var)
                    }
                    Val::Local(Local::Field) => KeyRes::Lost,
                    Val::Local(_) => KeyRes::NotVar,
                    Val::Member(m) => {
                        let (Some((on, comp)), Some(id)) = (owner, m.sig.decl) else { return if m.sig.decl.is_none() { KeyRes::NotVar } else { KeyRes::Lost } };
                        let recv_ty = self.class_recv_ty(on, comp);
                        let stab = self.decl_stab(id, recv_ty.as_ref());
                        let this = self.intern(fb, Root::This(on, comp), Vec::new(), b"this", Stab::Stable, FlowTy::unknown(), NONE, NONE);
                        let (base, loose) = self.member_ft(m, None);
                        let seg = self.seg_of(id);
                        let var = self.intern(fb, Root::This(on, comp), vec![seg], name_b(name), stab, base, NONE, this);
                        fb.vars[var as usize].loose |= loose;
                        KeyRes::Var(var)
                    }
                    Val::NodeMember(nd) => {
                        let Some((on, comp)) = owner else { return KeyRes::Lost };
                        let stab = self.node_stab(*nd);
                        let this = self.intern(fb, Root::This(on, comp), Vec::new(), b"this", Stab::Stable, FlowTy::unknown(), NONE, NONE);
                        let (base, loose) = self.node_ft(*nd);
                        let var = self.intern(fb, Root::This(on, comp), vec![Seg::Node(*nd)], name_b(name), stab, base, NONE, this);
                        fb.vars[var as usize].loose |= loose;
                        KeyRes::Var(var)
                    }
                    Val::Top(sigs) => {
                        if sigs.iter().all(|s| s.decl.is_none()) {
                            // A library's property is no stable value here.
                            return KeyRes::NotVar;
                        }
                        let [one] = sigs.as_slice() else { return KeyRes::Lost };
                        let Some(id) = one.decl else { return KeyRes::Lost };
                        if one.recv.is_some() {
                            return KeyRes::NotVar;
                        }
                        let stab = self.decl_stab(id, None);
                        let (base, loose) = match self.node_of_sig(one) {
                            Some(n) => self.node_ft(n),
                            None if !self.states_type(one) => (FlowTy { ty: self.val_type(&v), nn: Nn::Unknown }, true),
                            None => (FlowTy::of(self.val_type(&v)), matches!(one.ret, Ty::Unknown)),
                        };
                        let var = self.intern(fb, Root::Top(id), Vec::new(), name_b(name), stab, base, NONE, NONE);
                        fb.vars[var as usize].loose |= loose;
                        KeyRes::Var(var)
                    }
                    Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => KeyRes::NotVar,
                    Val::Unknown(_) => KeyRes::Lost,
                }
            }
            K::This => {
                if f.tree.child(e, K::LabelQualifier).is_some() {
                    return KeyRes::Lost;
                }
                let Some(on) = self.this_owner(e) else { return KeyRes::Lost };
                let t = self.this_type(e);
                let (base, loose) = match f.tree.k(on) {
                    K::FunctionLiteral => self.lambda_value_ft(f.tree.parent_of(on).unwrap_or(on), false, true, t),
                    K::Lambda => self.lambda_value_ft(on, false, true, t),
                    _ => (FlowTy::of(t), false),
                };
                let id = self.intern(fb, Root::This(on, false), Vec::new(), b"this", Stab::Stable, base.clone(), NONE, NONE);
                fb.vars[id as usize].loose |= loose;
                // A member of it read before gave it no type.
                if fb.vars[id as usize].base == FlowTy::unknown() {
                    fb.vars[id as usize].base = base;
                }
                KeyRes::Var(id)
            }
            K::DotQualified | K::SafeQualified => {
                let mut kids = f.tree.children(e);
                let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return KeyRes::NotVar };
                if f.tree.k(sel) != K::NameRef {
                    return KeyRes::NotVar;
                }
                let name = f.text(sel);
                let n = name_str(name);
                match self.qualifier(recv) {
                    Qual::Unknown(_) => KeyRes::Lost,
                    Qual::Package(p) => {
                        let ids: Vec<DeclId> = self.w.top_level(&p, n).iter().copied().filter(|&id| self.w.decl(id).kind == DeclKind::Prop).collect();
                        let [id] = ids.as_slice() else { return if ids.is_empty() { KeyRes::NotVar } else { KeyRes::Lost } };
                        if self.w.decl(*id).receiver.is_some() {
                            return KeyRes::NotVar;
                        }
                        let stab = self.decl_stab(*id, None);
                        let d = self.w.decl(*id);
                        let stated = !matches!(d.ret, super::stub::Hint::None | super::stub::Hint::CallOf(_));
                        let base = if stated { FlowTy::of(self.type_of(e)) } else { FlowTy::unknown() };
                        let var = self.intern(fb, Root::Top(*id), Vec::new(), name_b(name), stab, base, NONE, NONE);
                        fb.vars[var as usize].loose |= !stated;
                        KeyRes::Var(var)
                    }
                    Qual::Class(c) => {
                        let ot = self.object_type(&c);
                        if matches!(ot, Ty::Unknown) {
                            return KeyRes::NotVar;
                        }
                        let (mems, complete) = self.members(&ot, n);
                        let Some(m) = mems.iter().find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none()) else { return if complete { KeyRes::NotVar } else { KeyRes::Lost } };
                        let Some(id) = m.sig.decl else { return KeyRes::NotVar };
                        let stab = self.decl_stab(id, Some(&ot));
                        let q = self.intern(fb, Root::Qual(c.clone()), Vec::new(), b"", Stab::Stable, FlowTy::unknown(), NONE, NONE);
                        let m = m.clone();
                        let (base, loose) = self.member_ft(&m, None);
                        let seg = self.seg_of(id);
                        let var = self.intern(fb, Root::Qual(c), vec![seg], name_b(name), stab, base, NONE, q);
                        fb.vars[var as usize].loose |= loose;
                        KeyRes::Var(var)
                    }
                    Qual::Value => {
                        let rid = match self.key_raw(fb, recv) {
                            KeyRes::Var(id) => id,
                            other => return other,
                        };
                        let rt = self.ftype(recv).ty;
                        if !matches!(rt, Ty::Class { .. }) {
                            return KeyRes::Lost;
                        }
                        let (mems, complete) = self.members(&rt, n);
                        let Some(m) = mems.iter().find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0) else { return if complete { KeyRes::NotVar } else { KeyRes::Lost } };
                        let Some(id) = m.sig.decl else { return KeyRes::NotVar };
                        let stab = self.decl_stab(id, Some(&rt));
                        let m = m.clone();
                        let (base, loose) = self.member_ft(&m, Some(recv));
                        let (root, mut path) = (fb.vars[rid as usize].root.clone(), fb.vars[rid as usize].path.clone());
                        path.push(self.seg_of(id));
                        let var = self.intern(fb, root, path, name_b(name), stab, base, NONE, rid);
                        fb.vars[var as usize].loose |= loose;
                        KeyRes::Var(var)
                    }
                }
            }
            _ => KeyRes::NotVar,
        }
    }

    /// The value an expression is where it stands: `key_raw`, with a local that stands for
    /// another value read as that one.
    fn key_res(&mut self, fb: &mut Fb, e: u32, st: &State) -> KeyRes {
        match self.key_raw(fb, e) {
            KeyRes::Var(id) => KeyRes::Var(self.resolve(fb, st, id)),
            other => other,
        }
    }

    fn resolve(&mut self, fb: &mut Fb, st: &State, id: u32) -> u32 {
        if st.alias.is_empty() {
            return id;
        }
        if let Some((_, to)) = st.alias.iter().find(|(a, _)| *a == id) {
            return *to;
        }
        let parent = fb.vars[id as usize].parent;
        if parent == NONE || fb.vars[id as usize].path.is_empty() {
            return id;
        }
        let p = self.resolve(fb, st, parent);
        if p == parent {
            return id;
        }
        // A member of a local that stands for another value is that value's member.
        let v = &fb.vars[id as usize];
        let seg = v.path.last().unwrap().clone();
        let (name, stab, base) = (v.name.clone(), v.stab, v.base.clone());
        let (root, mut path) = (fb.vars[p as usize].root.clone(), fb.vars[p as usize].path.clone());
        path.push(seg);
        self.intern(fb, root, path, &name, stab, base, NONE, p)
    }

    /// The node whose `this` an unlabelled `this` at `at` is.
    fn this_owner(&mut self, at: u32) -> Option<u32> {
        let mut cur = self.cursor(at);
        while let Some(l) = self.next_level(&mut cur, b"\0this") {
            match l {
                Level::Recv(_) => return Some(cur.n),
                Level::Unknown(_) | Level::File => return None,
                Level::Locals(_) => {}
            }
        }
        None
    }

    /// The type of the receiver a node gives (a class's own type, or its companion's).
    fn class_recv_ty(&mut self, node: u32, companion: bool) -> Option<Ty> {
        let f = self.f;
        if !matches!(f.tree.k(node), K::Class | K::ObjectDeclaration | K::EnumEntry) {
            return None;
        }
        let n = if companion { f.tree.child(node, K::ClassBody).and_then(|b| f.tree.children(b).find(|&c| f.tree.k(c) == K::ObjectDeclaration && psi::is_companion(f, c)))? } else { node };
        match self.class_recv(n).ty {
            Ty::Unknown => None,
            t => Some(t),
        }
    }

    /// Whether a project's property is a stable value read through a receiver of type `recv`.
    fn decl_stab(&mut self, id: DeclId, recv: Option<&Ty>) -> Stab {
        let fsd = &self.w.files[id.0 as usize];
        let d = &fsd.decls[id.1 as usize];
        let fl = d.flags;
        if fl & (flag::VAR | flag::GETTER | flag::DELEGATED) != 0 || d.receiver.is_some() {
            return Stab::Unstable;
        }
        if fl & (flag::EXPECT | flag::ACTUAL) != 0 {
            return Stab::Unknown;
        }
        if fl & flag::CONST == 0 && fsd.module != NONE && self.fs.module != NONE && fsd.module != self.fs.module {
            return Stab::Unstable;
        }
        let mut s = Stab::Stable;
        if d.parent != NONE {
            let pd = &fsd.decls[d.parent as usize];
            let class_final = matches!(pd.kind, DeclKind::Class | DeclKind::Object | DeclKind::Companion | DeclKind::AnnotationClass) && pd.flags & (flag::OPEN | flag::ABSTRACT | flag::SEALED) == 0;
            let open = fl & (flag::OPEN | flag::ABSTRACT) != 0 || pd.kind == DeclKind::Interface || (fl & flag::OVERRIDE != 0 && fl & flag::FINAL == 0 && !class_final);
            if open {
                // Stable only through a receiver whose class is final.
                s = match recv.and_then(ty::fq_of).and_then(|fq| self.classifier(fq)) {
                    Some(cid) => {
                        let cd = self.w.decl(cid);
                        if cd.kind == DeclKind::Interface || cd.flags & (flag::OPEN | flag::ABSTRACT | flag::SEALED) != 0 {
                            Stab::Unstable
                        } else if matches!(cd.kind, DeclKind::Class | DeclKind::Object | DeclKind::Companion) {
                            Stab::Stable
                        } else {
                            Stab::Unknown
                        }
                    }
                    None => Stab::Unknown,
                };
            }
        }
        s
    }

    /// The same for a member of a local or anonymous class, from its node.
    fn node_stab(&self, n: u32) -> Stab {
        use crate::kotlin::Soft;
        let f = self.f;
        let unstable = match f.tree.k(n) {
            K::Property => f.own_token(n, T::Var).is_some() || f.tree.child(n, K::PropertyDelegate).is_some() || f.tree.children(n).any(|a| f.tree.k(a) == K::PropertyAccessor && super::stub::is_getter(f, a)),
            K::ValueParameter => f.own_token(n, T::Var).is_some(),
            _ => return Stab::Unknown,
        };
        if unstable {
            return Stab::Unstable;
        }
        if f.has_modifier(n, Soft::Expect) || f.has_modifier(n, Soft::Actual) {
            return Stab::Unknown;
        }
        // A property a subclass may override is stable only where the class is final: here it
        // is read through `this` of its own class.
        let Some(class) = f.tree.ancestor(n, &[K::Class, K::ObjectDeclaration, K::EnumEntry]) else { return Stab::Unknown };
        let interface = f.tree.k(class) == K::Class && psi::is_interface(f, class);
        let class_open = interface || f.has_modifier(class, Soft::Open) || f.has_modifier(class, Soft::Abstract) || f.has_modifier(class, Soft::Sealed);
        let explicit = interface || f.has_modifier(n, Soft::Open) || f.has_modifier(n, Soft::Abstract);
        let inherited = f.has_modifier(n, Soft::Override) && !f.has_modifier(n, Soft::Final);
        if explicit || inherited {
            if class_open {
                Stab::Unstable
            } else if f.tree.k(class) == K::Class && !f.has_modifier(class, Soft::Enum) || f.tree.k(class) == K::ObjectDeclaration {
                Stab::Stable
            } else {
                Stab::Unknown
            }
        } else {
            Stab::Stable
        }
    }

    /// Whether the value `id` is stable where it is read at `at`.
    fn stab_at(&mut self, fb: &mut Fb, id: u32, at: u32) -> Stab {
        let s = fb.vars[id as usize].stab;
        if s == Stab::Unstable {
            return s;
        }
        // The local `var` at the root of the chain.
        let mut r = id;
        while fb.vars[r as usize].parent != NONE {
            r = fb.vars[r as usize].parent;
        }
        let d = fb.vars[r as usize].var_decl;
        if d == NONE {
            return s;
        }
        worst(s, self.capture_stab(fb, r, d, at))
    }

    /// The closures between a node and the declaration `d` that do not run on the spot, the
    /// outermost first, with whether that is certain.
    fn closures_between(&mut self, fb: &Fb, n: u32, d: u32) -> Vec<(u32, bool)> {
        let f = self.f;
        let mut out = Vec::new();
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            if a <= d && f.tree.end[a as usize] > d {
                break;
            }
            match f.tree.k(a) {
                K::Lambda => {
                    let place = match fb.closures.iter().find(|c| c.0 == a) {
                        Some(c) => c.1,
                        None => self.lambda_place(a),
                    };
                    match place {
                        Place::Once | Place::InPlace => {}
                        Place::Not => out.push((a, true)),
                        Place::Unknown => out.push((a, false)),
                    }
                }
                // A local class is made at any time; an object expression's initializers run
                // where it stands.
                K::Class => out.push((a, true)),
                K::ObjectDeclaration if f.tree.parent_of(a).is_none_or(|p| f.tree.k(p) != K::ObjectLiteral) => out.push((a, true)),
                K::Fun | K::PropertyAccessor | K::SecondaryConstructor => {
                    // An anonymous function passed to a call is as a lambda there.
                    match fb.closures.iter().find(|c| c.0 == a) {
                        Some((_, Place::Once | Place::InPlace)) => {}
                        Some((_, Place::Unknown)) => out.push((a, false)),
                        Some((_, Place::Not)) => out.push((a, true)),
                        None => out.push((a, f.name(a).is_some())),
                    }
                }
                _ => {}
            }
            p = f.tree.parent_of(a);
        }
        out.reverse();
        out
    }

    /// How a lambda the walk has not come to yet is run.
    fn lambda_place(&mut self, lambda: u32) -> Place {
        let f = self.f;
        let mut p = f.tree.parent_of(lambda);
        while let Some(a) = p {
            if !matches!(f.tree.k(a), K::Parenthesized | K::Labeled | K::Annotated) {
                break;
            }
            p = f.tree.parent_of(a);
        }
        let call = match p.map(|a| (a, f.tree.k(a))) {
            Some((a, K::LambdaArgument)) => f.tree.parent_of(a),
            Some((a, K::ValueArgument)) => f.tree.parent_of(a).and_then(|l| f.tree.parent_of(l)),
            _ => return Place::Not,
        };
        match call.filter(|&c| f.tree.k(c) == K::Call) {
            Some(c) => match self.call_kind(c) {
                CallKind::Scope => Place::Once,
                CallKind::InPlace => Place::InPlace,
                CallKind::Unknown | CallKind::Contract => Place::Unknown,
                _ => self.plain_place(c, lambda),
            },
            None => Place::Unknown,
        }
    }

    /// Whether a local `var` is stable at `at`: not where a closure that may run at any time
    /// writes it, nor in such a closure when it is written after the closure was made.
    fn capture_stab(&mut self, fb: &mut Fb, id: u32, d: u32, at: u32) -> Stab {
        let f = self.f;
        let name = fb.vars[id as usize].name.clone();
        let cands: Vec<(u32, u32)> = fb.writes.iter().filter(|w| w.2 && w.0 > d && name_b(f.text(w.1)) == &*name).map(|w| (w.0, w.1)).collect();
        if cands.is_empty() {
            return Stab::Stable;
        }
        let mut writes = Vec::new();
        for (w, t) in cands {
            if self.key_raw(fb, t) == KeyRes::Var(id) {
                writes.push(w);
            }
        }
        if writes.is_empty() {
            return Stab::Stable;
        }
        let cp = self.closures_between(fb, at, d);
        let mut out = Stab::Stable;
        for w in writes {
            let cw = self.closures_between(fb, w, d);
            match cw.first() {
                None => {
                    // Written in the body itself.
                    let Some(&(c, _)) = cp.first() else { continue };
                    if w > c || self.common_loop(w, c, d) {
                        out = worst(out, if cp.iter().all(|x| x.1) { Stab::Unstable } else { Stab::Unknown });
                    }
                }
                Some(&(c, sure)) => {
                    if cp.iter().any(|x| x.0 == c) {
                        out = worst(out, Stab::Unknown);
                    } else if at > c || self.common_loop(at, c, d) {
                        out = worst(out, if sure { Stab::Unstable } else { Stab::Unknown });
                    } else if !cp.is_empty() {
                        out = worst(out, Stab::Unknown);
                    }
                }
            }
        }
        out
    }

    /// Whether a loop inside the scope of `d` contains both nodes.
    fn common_loop(&self, a: u32, b: u32, d: u32) -> bool {
        let f = self.f;
        let mut p = f.tree.parent_of(b);
        while let Some(x) = p {
            if x <= d {
                break;
            }
            if matches!(f.tree.k(x), K::While | K::DoWhile | K::For) && a > x && a < f.tree.end[x as usize] {
                return true;
            }
            p = f.tree.parent_of(x);
        }
        false
    }

    /// The type of the value `id` read at `at`, and whether it is not the declared one.
    fn var_ft(&mut self, fb: &mut Fb, st: &State, id: u32, at: u32) -> (FlowTy, Info) {
        let info = st.info(fb, id);
        let eff = match self.stab_at(fb, id, at) {
            Stab::Stable => info,
            Stab::Unstable => DECL,
            Stab::Unknown => Info { null: if info.null == NullF::Decl { NullF::Decl } else { NullF::Unknown }, class: if info.class == ClassF::Decl { ClassF::Decl } else { ClassF::Unknown } },
        };
        let base = &fb.vars[id as usize].base;
        if eff.null == NullF::IsNull {
            return (FlowTy { ty: ty::with_null(cls("kotlin.Nothing"), Null::Nullable), nn: Nn::Nullable }, eff);
        }
        let ty = match &eff.class {
            ClassF::Decl => base.ty.clone(),
            ClassF::To(t) => t.clone(),
            ClassF::Unknown => Ty::Unknown,
        };
        let nn = match eff.null {
            NullF::Decl => base.nn,
            NullF::NotNull => Nn::NotNull,
            _ if base.nn == Nn::NotNull => Nn::NotNull,
            _ => Nn::Unknown,
        };
        let ft = FlowTy { ty, nn };
        (FlowTy { ty: ft.ty_marked(), nn }, eff)
    }

    /// A name, `this` or a member chain read as a value.
    fn fw_ref(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        self.mark(fb, e, st.reach);
        let safe = f.tree.k(e) == K::SafeQualified;
        match self.key_res(fb, e, st) {
            KeyRes::Var(id) => {
                fb.touched.push(id);
                let (mut ft, eff) = self.var_ft(fb, st, id, e);
                if let KeyRes::Var(raw) = self.key_raw(fb, e) {
                    // A local that stands for `o?.v` is `o.v` in what is found out about it,
                    // and has its own type: nullable, whatever `v` is.
                    let own = if raw != id { st.own.iter().find(|o| o.0 == raw).map(|o| o.1) } else { None };
                    if own.is_some_and(|o| o != Nn::NotNull) && eff.null != NullF::NotNull && eff.null != NullF::IsNull && ft.nn != Nn::Nullable {
                        let nn = if own == Some(Nn::Nullable) && eff.null == NullF::Decl && !matches!(ft.ty, Ty::Unknown) { Nn::Nullable } else { Nn::Unknown };
                        ft = FlowTy { ty: ft.ty, nn };
                        ft = FlowTy { ty: ft.ty_marked(), nn };
                    }
                }
                if safe {
                    // A safe call's type is nullable whatever its receiver is.
                    if eff.null != NullF::Decl {
                        ft.nn = Nn::Unknown;
                    } else if ft.nn != Nn::Unknown {
                        ft = FlowTy { ty: ty::with_null(ft.ty, Null::Nullable), nn: Nn::Nullable };
                    }
                }
                let plain = self.plain_type(e);
                let pf = FlowTy::of(plain);
                if ft != pf {
                    let class = ty::fq_of(&ft.ty) != ty::fq_of(&pf.ty) || matches!(ft.ty, Ty::Unknown) != matches!(pf.ty, Ty::Unknown);
                    let t = &mut self.flows[fb.tab];
                    t.refs.insert(e, ft.clone());
                    t.diffs.push((e, class));
                }
                if fb.vars[id as usize].loose {
                    self.flows[fb.tab].loose.push(e);
                }
                if is_nothing(&ft.ty) {
                    st.reach = Reach::Dead;
                }
            }
            KeyRes::NotVar => {
                let plain = self.plain_type(e);
                if is_nothing(&plain) {
                    st.reach = Reach::Dead;
                }
                // A member of a library, or of something that is no stable value. What a safe
                // call gives is nullable whatever the member is.
                let pf = FlowTy::of(plain);
                if !safe && matches!(pf.nn, Nn::NotNull | Nn::Nullable) && !self.member_exact(e) {
                    let t = &mut self.flows[fb.tab];
                    t.refs.insert(e, FlowTy { ty: pf.ty, nn: Nn::Unknown });
                    t.diffs.push((e, false));
                }
            }
            KeyRes::Lost => {
                let t = &mut self.flows[fb.tab];
                t.refs.insert(e, FlowTy::unknown());
                t.diffs.push((e, true));
            }
        }
    }

    /// Whether the resolver's word on a library's property being nullable is the compiler's:
    /// not for one of Java (a type variable filled in is a platform type, and an annotation may
    /// be one the compiler only warns about), nor for one whose type is inferred or depends on
    /// a receiver whose own type is not certain.
    fn member_exact(&mut self, e: u32) -> bool {
        let f = self.f;
        match f.tree.k(e) {
            K::NameRef => match self.resolve_value(e, f.text(e)) {
                Val::Member(m) => !(m.sig.decl.is_none() && m.sig.flags & flag::NULL_EXACT == 0 && self.is_java(&m.sig.owner)) && !matches!(m.sig.ret, Ty::Unknown) && self.states_type(&m.sig),
                Val::Top(sigs) => sigs.iter().all(|s| !matches!(s.ret, Ty::Unknown) && self.states_type(s)),
                Val::NodeMember(_) | Val::Local(_) => false,
                _ => true,
            },
            K::DotQualified => {
                let mut kids = f.tree.children(e);
                let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return false };
                let name = name_str(f.text(sel));
                match self.qualifier(recv) {
                    Qual::Value => {
                        let rt = self.ftype(recv).ty;
                        if !matches!(rt, Ty::Class { .. }) {
                            return false;
                        }
                        let (mems, _) = self.members(&rt, name);
                        match mems.iter().find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0) {
                            Some(m) => {
                                let m = m.clone();
                                if m.sig.decl.is_none() && self.is_java(&m.sig.owner) {
                                    m.sig.flags & flag::NULL_EXACT != 0
                                } else if matches!(m.sig.ret, Ty::Unknown) || !self.states_type(&m.sig) {
                                    false
                                } else {
                                    !mentions_param(&m.sig.ret) || self.reliable(recv, 0)
                                }
                            }
                            // A getter of Java read as a property, or an extension.
                            None => false,
                        }
                    }
                    Qual::Class(c) => !self.is_java(&c),
                    Qual::Package(_) => true,
                    Qual::Unknown(_) => false,
                }
            }
            _ => false,
        }
    }

    /// The type a member property of this file states, or that of its value where it states
    /// none (worked out as any expression's is here).
    fn node_ft(&mut self, n: u32) -> (FlowTy, bool) {
        let f = self.f;
        match f.tree.k(n) {
            K::Property => {
                if let Some(t) = super::stub::receiver_and_type(f, n).1 {
                    let t = self.type_of_ref(t);
                    return (self.stated_ft(n, t), false);
                }
                if f.tree.child(n, K::PropertyDelegate).is_some() {
                    return (FlowTy::unknown(), true);
                }
                match psi::initializer(f, n) {
                    Some(i) => {
                        let ft = self.ftype(i);
                        let loose = !self.reliable(i, 0);
                        (ft, loose)
                    }
                    None => (FlowTy::unknown(), true),
                }
            }
            K::ValueParameter => match f.tree.child(n, K::TypeReference) {
                Some(t) if !f.has_modifier(n, crate::kotlin::Soft::Vararg) => {
                    let t = self.type_of_ref(t);
                    (self.stated_ft(n, t), false)
                }
                _ => (FlowTy::unknown(), true),
            },
            _ => (FlowTy::unknown(), true),
        }
    }

    /// Whether a declaration of the project states its type (or is given a literal): one of
    /// another file that does not has the type the resolver worked out for it, which is its
    /// class and says nothing certain of `null`.
    fn states_type(&self, sig: &super::Sig) -> bool {
        match sig.decl {
            Some(id) => !matches!(self.w.decl(id).ret, super::stub::Hint::None | super::stub::Hint::CallOf(_)),
            None => true,
        }
    }

    /// The type of a member found on a receiver (`recv`: the receiver's expression, when there
    /// is one), and whether it is loose.
    fn member_ft(&mut self, m: &super::Mem, recv: Option<u32>) -> (FlowTy, bool) {
        if let Some(n) = self.node_of_sig(&m.sig) {
            if !mentions_param(&m.sig.ret) {
                return self.node_ft(n);
            }
        }
        if matches!(m.sig.ret, Ty::Unknown) {
            return (FlowTy::unknown(), true);
        }
        if !self.states_type(&m.sig) {
            let t = self.val_type(&Val::Member(m.clone()));
            return (FlowTy { ty: t, nn: Nn::Unknown }, true);
        }
        let ft = FlowTy::of(self.val_type(&Val::Member(m.clone())));
        if m.sig.decl.is_none() && self.is_java(&m.sig.owner) {
            // Of Java: what an annotation the compiler takes as it stands says.
            let exact = ft.nn == Nn::Platform || m.sig.flags & flag::NULL_EXACT != 0;
            return (if exact { ft } else { FlowTy { ty: ft.ty, nn: Nn::Unknown } }, true);
        }
        // A type parameter of the class: what the receiver's type says it is.
        let loose = mentions_param(&m.sig.ret) && recv.is_some_and(|r| !self.reliable(r, 0));
        (if loose { FlowTy { ty: ft.ty, nn: Nn::Unknown } } else { ft }, loose)
    }

    /// The type of a name, `this` or member chain without smart casts.
    /// The type of a name or `this` as declared, no smart cast applied; of anything else,
    /// `type_of`'s.
    pub fn plain_type(&mut self, e: u32) -> Ty {
        let f = self.f;
        match f.tree.k(e) {
            K::NameRef => {
                let v = self.resolve_value(e, f.text(e));
                match self.val_type(&v) { Ty::Unknown => self.implicit_java_type(e).unwrap_or(Ty::Unknown), t => t }
            }
            K::This => self.this_type(e),
            _ => self.type_of(e),
        }
    }

    // --- facts --------------------------------------------------------------------------------

    fn poison_links(&mut self, fb: &Fb, st: &mut State, id: u32) {
        if st.links.is_empty() {
            return;
        }
        let others: Vec<u32> = st.links.iter().filter_map(|&(a, b)| if a == id { Some(b) } else if b == id { Some(a) } else { None }).collect();
        for o in others {
            st.set(fb, o, UNKNOWN);
        }
    }

    fn meet_null(&mut self, fb: &mut Fb, st: &mut State, id: u32, n: NullF) {
        let mut i = st.info(fb, id);
        i.null = match (i.null, n) {
            (NullF::Decl, x) => x,
            (NullF::MaybeNn, NullF::NotNull) | (NullF::NotNull, NullF::NotNull) | (NullF::NotNull, NullF::MaybeNn) => NullF::NotNull,
            (NullF::MaybeNn, NullF::MaybeNn) => NullF::MaybeNn,
            (NullF::IsNull, NullF::IsNull) => NullF::IsNull,
            // A value already known not to be null tested for `null` (`x!!; if (x == null)`,
            // `x ?: d`): that branch cannot run, and the compiler keeps the smart cast after it.
            (NullF::NotNull, NullF::IsNull) => NullF::NotNull,
            _ => NullF::Unknown,
        };
        st.set(fb, id, i);
        self.poison_links(fb, st, id);
    }

    /// The value is of class `t` too. `exact`: `t` is already what it was narrowed to.
    fn meet_class(&mut self, fb: &mut Fb, st: &mut State, id: u32, t: &Ty, exact: bool) {
        let mut i = st.info(fb, id);
        let cur = match &i.class {
            ClassF::Decl => fb.vars[id as usize].base.ty.clone(),
            ClassF::To(c) => c.clone(),
            ClassF::Unknown => return,
        };
        let Ty::Class { fq: tfq, args, .. } = t else { return };
        let new = match &cur {
            Ty::Class { fq: cfq, .. } => {
                let t0 = ty::with_null(t.clone(), Null::NotNull);
                let c0 = ty::with_null(cur.clone(), Null::NotNull);
                if cfq == tfq || &**tfq == "kotlin.Any" || matches!(self.as_super(&c0, tfq), Ok(Some(_))) {
                    None
                } else if matches!(self.as_super(&t0, cfq), Ok(Some(_))) {
                    // Arguments that are not written out are not worked out.
                    let whole = exact || args.iter().all(|a| a.variance == ty::Variance::Inv && !matches!(a.ty, Ty::Unknown) && !mentions_param(&a.ty));
                    Some(ClassF::To(if whole { t0 } else { cls(tfq) }))
                } else {
                    Some(ClassF::Unknown)
                }
            }
            _ => Some(ClassF::Unknown),
        };
        if let Some(c) = new {
            i.class = c;
            st.set(fb, id, i);
            self.poison_links(fb, st, id);
        }
    }

    /// The value is not null (`maybe`: it may be known not to be).
    fn var_nn(&mut self, fb: &mut Fb, st: &mut State, id: u32, maybe: bool) {
        self.meet_null(fb, st, id, if maybe { NullF::MaybeNn } else { NullF::NotNull });
        // `o?.v` is not null: `o` is not either.
        let parent = fb.vars[id as usize].parent;
        if parent != NONE && !fb.vars[id as usize].path.is_empty() {
            self.var_nn(fb, st, parent, maybe);
        }
        if maybe {
            return;
        }
        if let Some(imp) = st.imps.iter().find(|(v, _)| *v == id).map(|(_, i)| i.clone()) {
            self.apply_imp(fb, st, &imp.nn);
        }
    }

    /// What follows from the expression `e` not being null.
    fn nn_implies(&mut self, fb: &mut Fb, e: u32, st: &mut State, maybe: bool) {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        match f.tree.k(e) {
            K::NameRef | K::This => {
                if let KeyRes::Var(id) = self.key_res(fb, e, st) {
                    self.var_nn(fb, st, id, maybe);
                }
            }
            K::Postfix if f.op_kind(e) == T::ExclExcl => {
                if let Some(c) = f.tree.first_child(e) {
                    self.nn_implies(fb, c, st, maybe);
                }
            }
            K::SafeQualified | K::DotQualified => {
                let mut kids = f.tree.children(e);
                let (Some(recv), Some(sel)) = (kids.next(), kids.next()) else { return };
                if f.tree.k(e) == K::SafeQualified {
                    self.nn_implies(fb, recv, st, maybe);
                }
                if f.tree.k(sel) == K::NameRef {
                    if let KeyRes::Var(id) = self.key_res(fb, e, st) {
                        self.var_nn(fb, st, id, maybe);
                    }
                }
            }
            K::BinaryWithType => {
                let (Some(x), Some(tr)) = (f.tree.first_child(e), f.tree.child(e, K::TypeReference)) else { return };
                if maybe {
                    self.nn_implies(fb, x, st, true);
                    return;
                }
                if f.op_kind(e) == T::AsSafe {
                    // `x as? T` is not null: x is a T, and not null.
                    self.type_fact(fb, st, Subj::Node(x), tr);
                }
                self.nn_implies(fb, x, st, false);
            }
            _ => {}
        }
    }

    /// What follows from the expression `e` being null.
    fn null_facts(&mut self, fb: &mut Fb, e: u32, st: &mut State) {
        let f = self.f;
        let e = psi::deparenthesize(f, e);
        let is_ref = match f.tree.k(e) {
            K::NameRef | K::This => true,
            K::DotQualified => f.tree.children(e).nth(1).is_some_and(|s| f.tree.k(s) == K::NameRef),
            _ => false,
        };
        if is_ref {
            if let KeyRes::Var(id) = self.key_res(fb, e, st) {
                self.meet_null(fb, st, id, NullF::IsNull);
            }
        }
    }

    /// A local is assigned the value of `rhs`: it stands for that value from here on, where
    /// that value is stable. Returns whether it does.
    fn bind_alias(&mut self, fb: &mut Fb, st: &mut State, id: u32, rhs: u32) -> bool {
        let f = self.f;
        st.own.retain(|o| o.0 != id);
        match self.key_res(fb, rhs, st) {
            KeyRes::Var(x) if x != id => match self.stab_at(fb, x, rhs) {
                Stab::Stable => {
                    st.vars.retain(|(v, _)| *v != id);
                    st.alias.push((id, x));
                    // `o?.v`: the local is `o.v` where `o` is known not to be `null`, and
                    // nullable where it could be.
                    let d = psi::deparenthesize(f, rhs);
                    let safe_inside = |mut c: u32| {
                        let mut found = false;
                        while matches!(f.tree.k(c), K::DotQualified | K::SafeQualified) {
                            found |= f.tree.k(c) == K::SafeQualified;
                            match f.tree.first_child(c) {
                                Some(r) => c = psi::deparenthesize(f, r),
                                None => break,
                            }
                        }
                        found
                    };
                    if f.tree.k(d) == K::SafeQualified {
                        let own = match f.tree.first_child(d) {
                            Some(r) if !safe_inside(psi::deparenthesize(f, r)) => match self.ftype(r).nn {
                                Nn::NotNull => Nn::NotNull,
                                Nn::Nullable => Nn::Nullable,
                                _ => Nn::Unknown,
                            },
                            _ => Nn::Unknown,
                        };
                        st.own.push((id, own));
                    } else if safe_inside(d) {
                        st.own.push((id, Nn::Unknown));
                    }
                    true
                }
                Stab::Unknown => {
                    st.links.push((id, x));
                    false
                }
                Stab::Unstable => false,
            },
            KeyRes::Lost => {
                st.set(fb, id, FOG);
                false
            }
            _ => false,
        }
    }

    /// What a local is after `id = rhs`, from the type of `rhs`.
    fn set_assigned(&mut self, fb: &mut Fb, st: &mut State, id: u32, rhs: u32, ft: &FlowTy) {
        let f = self.f;
        let base = fb.vars[id as usize].base.clone();
        let null = if base.nn == Nn::NotNull {
            NullF::Decl
        } else if f.tree.k(psi::deparenthesize(f, rhs)) == K::Null || (ty::is_class(&ft.ty, "kotlin.Nothing") && ft.nn == Nn::Nullable) {
            NullF::IsNull
        } else {
            match (ft.nn, base.nn) {
                (Nn::NotNull, _) => NullF::NotNull,
                (Nn::Nullable, Nn::Nullable) => NullF::Decl,
                _ => NullF::Unknown,
            }
        };
        let class = match (&base.ty, &ft.ty) {
            (Ty::Class { fq, .. }, _) if FINAL_BUILTINS.contains(&&**fq) => ClassF::Decl,
            (Ty::Class { fq: b, .. }, Ty::Class { fq: r, .. }) => {
                if b == r || &**r == "kotlin.Nothing" {
                    ClassF::Decl
                } else {
                    let r0 = ty::with_null(ft.ty.clone(), Null::NotNull);
                    if matches!(self.as_super(&r0, b), Ok(Some(_))) && !mentions_param(&r0) {
                        ClassF::To(r0)
                    } else {
                        ClassF::Unknown
                    }
                }
            }
            _ => ClassF::Unknown,
        };
        st.set(fb, id, Info { null, class });
    }

    /// The value `id` is assigned: what was known of it and of its members is forgotten, and a
    /// local that stood for it keeps what was known.
    fn reassign(&mut self, fb: &mut Fb, st: &mut State, id: u32) {
        st.alias.retain(|(a, _)| *a != id);
        let old = st.info(fb, id);
        let deps = st.vars.iter().any(|(v, i)| fb.under(*v, id) && *i != DECL);
        let aliases: Vec<u32> = st.alias.iter().filter(|(_, t)| *t == id).map(|(a, _)| *a).collect();
        st.alias.retain(|(_, t)| *t != id);
        for a in aliases {
            let mut kept = old.clone();
            // (Its own type is the safe call's, which says less than was known of it.)
            if kept.null == NullF::Decl && st.own.iter().any(|o| o.0 == a && o.1 != Nn::Nullable) {
                kept.null = NullF::Unknown;
            }
            st.set(fb, a, kept);
            if deps {
                st.murky.push(a);
            }
        }
        st.vars.retain(|(v, _)| *v != id && !fb.under(*v, id));
        st.imps.retain(|(v, _)| *v != id);
        st.links.retain(|(a, b)| *a != id && *b != id);
        st.murky.retain(|v| *v != id);
        for v in 0..fb.vars.len() as u32 {
            if v == id || fb.under(v, id) {
                fb.stamps[v as usize] += 1;
            }
        }
    }

    /// Where a loop or a closure that may run again starts: what it assigns is forgotten.
    fn drop_assigned(&mut self, fb: &mut Fb, st: &mut State, node: u32) {
        let f = self.f;
        let (lo, hi) = (node, f.tree.end[node as usize]);
        let inside: Vec<(u32, bool)> = fb.writes.iter().filter(|w| w.0 > lo && w.0 < hi).map(|w| (w.1, w.2)).collect();
        if inside.is_empty() {
            return;
        }
        let mut targets: Vec<u32> = Vec::new();
        for &(t, plain) in &inside {
            if plain {
                if let KeyRes::Var(id) = self.key_raw(fb, t) {
                    if !targets.contains(&id) {
                        targets.push(id);
                    }
                }
            }
        }
        for &id in &targets {
            self.reassign(fb, st, id);
        }
        // The compiler forgets by name: another value of a name assigned there is not known.
        for v in 0..fb.vars.len() as u32 {
            if targets.contains(&v) || fb.vars[v as usize].name.is_empty() {
                continue;
            }
            if inside.iter().any(|&(t, _)| name_b(f.text(t)) == &*fb.vars[v as usize].name) {
                fb.stamps[v as usize] += 1;
                if st.info(fb, v) != DECL || st.alias.iter().any(|(a, b)| *a == v || *b == v) {
                    self.reassign(fb, st, v);
                    st.set(fb, v, UNKNOWN);
                }
            }
        }
    }

    /// What is known where a `catch` or a `finally` starts, entered from anywhere in `blocks`.
    fn handler_entry(&mut self, fb: &mut Fb, before: &State, blocks: &[u32]) -> State {
        let f = self.f;
        let inside: Vec<(u32, u32)> = fb.writes.iter().filter(|w| w.2 && blocks.iter().any(|&b| w.0 > b && w.0 < f.tree.end[b as usize])).map(|w| (w.0, w.1)).collect();
        let mut st = before.clone();
        let mut vars: Vec<(u32, Option<Info>)> = Vec::new();
        for (n, target) in inside {
            let KeyRes::Var(id) = self.key_raw(fb, target) else { continue };
            let left = fb.assigned.iter().find(|a| a.0 == n && a.1 == id).and_then(|a| a.2.clone());
            match vars.iter().position(|v| v.0 == id) {
                None => {
                    // What it was before the `try`, where it stood for nothing else.
                    let was = if before.alias.iter().any(|p| p.0 == id) { None } else { Some(before.info(fb, id)) };
                    let joined = match (was, left) {
                        (Some(a), Some(b)) => Some(self.join_info(fb, id, &a, &b)),
                        _ => None,
                    };
                    vars.push((id, joined));
                }
                Some(i) => {
                    vars[i].1 = match (vars[i].1.take(), left) {
                        (Some(a), Some(b)) => Some(self.join_info(fb, id, &a, &b)),
                        _ => None,
                    };
                }
            }
        }
        for (id, info) in vars {
            self.reassign(fb, &mut st, id);
            st.set(fb, id, info.unwrap_or(UNKNOWN));
        }
        st
    }

    // --- joining ------------------------------------------------------------------------------

    /// The state where either of two paths may have been taken.
    fn merge(&mut self, fb: &Fb, a: State, b: State) -> State {
        if a.none {
            return b;
        }
        if b.none {
            return a;
        }
        use Reach::{Alive, Dead, Maybe};
        // Whether the code is reached after, and which of the two may be the only path there is.
        let (reach, origin, alone_a, alone_b) = match (a.reach, b.reach) {
            (Alive, Dead) => return a,
            (Dead, Alive) => return b,
            (Alive, Alive) => (Alive, 0, false, false),
            (Dead, Dead) => (Dead, 0, false, false),
            (Alive, Maybe) => (Alive, 0, true, false),
            (Maybe, Alive) => (Alive, 0, false, true),
            (Maybe, Dead) => (Maybe, a.origin, true, false),
            (Dead, Maybe) => (Maybe, b.origin, false, true),
            (Maybe, Maybe) if a.origin == b.origin => (Maybe, a.origin, false, false),
            (Maybe, Maybe) => (Maybe, fresh_origin(), true, true),
        };
        let mut out = State { reach, none: false, origin, vars: Vec::new(), imps: Vec::new(), alias: Vec::new(), links: a.links.clone(), murky: a.murky.clone(), own: a.own.clone() };
        for o in out.own.iter_mut() {
            if !b.own.contains(o) {
                o.1 = Nn::Unknown;
            }
        }
        for o in &b.own {
            if !out.own.iter().any(|x| x.0 == o.0) {
                out.own.push((o.0, Nn::Unknown));
            }
        }
        for l in &b.links {
            if !out.links.contains(l) {
                out.links.push(*l);
            }
        }
        for m in &b.murky {
            if !out.murky.contains(m) {
                out.murky.push(*m);
            }
        }
        for (id, rc) in &a.imps {
            if b.imps.iter().any(|(i2, r2)| i2 == id && Rc::ptr_eq(rc, r2)) {
                out.imps.push((*id, rc.clone()));
            }
        }
        let mut unaliased: Vec<u32> = Vec::new();
        for p in &a.alias {
            if b.alias.contains(p) {
                out.alias.push(*p);
            } else {
                unaliased.push(p.0);
            }
        }
        for p in &b.alias {
            if !a.alias.contains(p) {
                unaliased.push(p.0);
            }
        }
        let mut ids: Vec<u32> = a.vars.iter().map(|v| v.0).collect();
        for (id, _) in &b.vars {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        for id in ids {
            let (ia, ib) = (a.info(fb, id), b.info(fb, id));
            let i = if ia == ib {
                ia
            } else {
                // One of the paths may be the only one: it is that one alone, or both.
                let mut r = self.join_info(fb, id, &ia, &ib);
                if alone_a {
                    r = blend_info(&r, &ia);
                }
                if alone_b {
                    r = blend_info(&r, &ib);
                }
                r
            };
            out.set(fb, id, i);
        }
        for id in unaliased {
            out.set(fb, id, UNKNOWN);
        }
        out
    }

    fn join_info(&mut self, fb: &Fb, id: u32, a: &Info, b: &Info) -> Info {
        let base = &fb.vars[id as usize].base;
        let nullable = base.nn == Nn::Nullable;
        let null = match (a.null, b.null) {
            (x, y) if x == y => x,
            (NullF::IsNull, NullF::NotNull) | (NullF::NotNull, NullF::IsNull) | (NullF::IsNull, NullF::MaybeNn) | (NullF::MaybeNn, NullF::IsNull) => {
                if nullable {
                    NullF::Decl
                } else {
                    NullF::Unknown
                }
            }
            (NullF::Decl, _) | (_, NullF::Decl) => NullF::Decl,
            (NullF::NotNull, NullF::MaybeNn) | (NullF::MaybeNn, NullF::NotNull) => NullF::MaybeNn,
            _ => NullF::Unknown,
        };
        let class = if a.null == NullF::IsNull && b.null != NullF::IsNull {
            b.class.clone()
        } else if b.null == NullF::IsNull && a.null != NullF::IsNull {
            a.class.clone()
        } else {
            match (&a.class, &b.class) {
                (x, y) if x == y => x.clone(),
                (ClassF::Decl, _) | (_, ClassF::Decl) => ClassF::Decl,
                (ClassF::To(x), ClassF::To(y)) => {
                    let j = self.join(x, y);
                    match (&j, &base.ty) {
                        (Ty::Unknown, _) => ClassF::Unknown,
                        (Ty::Class { fq: jf, .. }, Ty::Class { fq: bf, .. }) if jf == bf => ClassF::Decl,
                        (Ty::Class { .. }, Ty::Class { .. }) => {
                            let j0 = ty::with_null(j.clone(), Null::NotNull);
                            let b0 = ty::with_null(base.ty.clone(), Null::NotNull);
                            let jfq = ty::fq_of(&j0).unwrap_or("").to_string();
                            let bfq = ty::fq_of(&b0).unwrap_or("").to_string();
                            if matches!(self.as_super(&b0, &jfq), Ok(Some(_))) {
                                ClassF::Decl
                            } else if matches!(self.as_super(&j0, &bfq), Ok(Some(_))) {
                                ClassF::To(j0)
                            } else {
                                ClassF::Unknown
                            }
                        }
                        _ => ClassF::Unknown,
                    }
                }
                _ => ClassF::Unknown,
            }
        };
        Info { null, class }
    }

    /// After a loop or a `try` that is not certainly reached and left alive: the compiler's
    /// rules for what such a construct leaves in dead code are not worked out here, so whatever
    /// differs from what was known before it is unknown.
    fn fuzz_changed(&mut self, fb: &Fb, st: &mut State, before: &State) {
        if before.reach == Reach::Alive && st.reach == Reach::Alive {
            return;
        }
        let mut ids: Vec<u32> = st.vars.iter().map(|x| x.0).collect();
        for (id, _) in &before.vars {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        for id in ids {
            if st.info(fb, id) != before.info(fb, id) {
                st.set(fb, id, UNKNOWN);
            }
        }
        let gone: Vec<(u32, u32)> = st.alias.iter().filter(|p| !before.alias.contains(p)).chain(before.alias.iter().filter(|p| !st.alias.contains(p))).copied().collect();
        for (a, _) in gone {
            st.alias.retain(|p| p.0 != a);
            st.set(fb, a, UNKNOWN);
        }
    }

    /// `v`, with what differs in `other` unknown.
    fn blend(&mut self, fb: &Fb, mut v: State, other: &State) -> State {
        let mut ids: Vec<u32> = v.vars.iter().map(|x| x.0).collect();
        for (id, _) in &other.vars {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        for id in ids {
            let (a, b) = (v.info(fb, id), other.info(fb, id));
            if a != b {
                v.set(fb, id, blend_info(&a, &b));
            }
        }
        v
    }
}

/// Whether a warning of the compiler is suppressed at a node: `@Suppress("NAME")` on a
/// declaration, on an expression or on the file around it, the name in any case, or
/// `@Suppress("warnings")`. The compiler then gives no warning, and a rule that reports the
/// compiler's warnings has nothing to report. (`@SuppressWarnings` is not read by it.)
pub fn compiler_suppressed(f: &crate::kotlin::KtFile, node: u32, name: &str) -> bool {
    let tree = f.tree;
    for_each_scope_annotation(f, node, |a| {
        if f.annotation_name(a) == b"Suppress" && tree.child(a, K::ValueArgumentList).is_some_and(|args| names_warning(f, args, name)) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_break()
}

/// Whether an annotation's arguments name the warning `name` (in any case) or `warnings` in a
/// string literal.
pub fn names_warning(f: &crate::kotlin::KtFile, args: u32, name: &str) -> bool {
    let tree = f.tree;
    tree.descendants(args).any(|s| {
        tree.k(s) == K::LiteralStringEntry && {
            let t = f.text(s);
            t == b"warnings" || t.eq_ignore_ascii_case(name.as_bytes())
        }
    })
}

/// Visits the annotation entries whose suppression covers a node, innermost first, until
/// `visit` breaks: those on the declarations and the annotated expressions around it (not the
/// expression an annotation is on, past them), and the file's.
pub fn for_each_scope_annotation<B>(f: &crate::kotlin::KtFile, node: u32, mut visit: impl FnMut(u32) -> ControlFlow<B>) -> ControlFlow<B> {
    let tree = f.tree;
    let mut n = node;
    loop {
        let range = match tree.k(n) {
            K::File => tree.child(n, K::FileAnnotationList).map(|l| tree.descendants(l)),
            // Only the annotations themselves, not the expression they are on.
            K::Annotated => Some(n + 1..tree.children(n).find(|&c| !matches!(tree.k(c), K::AnnotationEntry | K::Annotation)).unwrap_or(tree.end[n as usize])),
            _ => tree.child(n, K::ModifierList).map(|l| tree.descendants(l)),
        };
        for a in range.into_iter().flatten() {
            if tree.k(a) == K::AnnotationEntry {
                if let ControlFlow::Break(b) = visit(a) {
                    return ControlFlow::Break(b);
                }
            }
        }
        match tree.parent_of(n) {
            Some(p) => n = p,
            None => return ControlFlow::Continue(()),
        }
    }
}

/// Whether the candidates of a call all declare the same result.
fn same_result(cands: &[super::infer::Cand]) -> bool {
    match cands.split_first() {
        Some((c, rest)) => rest.iter().all(|o| o.sig.ret == c.sig.ret),
        None => false,
    }
}

fn fresh_origin() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// What is certain of a value that has one of two infos.
fn blend_info(a: &Info, b: &Info) -> Info {
    let null = match (a.null, b.null) {
        (x, y) if x == y => x,
        (NullF::Decl | NullF::MaybeNn | NullF::NotNull, NullF::Decl | NullF::MaybeNn | NullF::NotNull) => NullF::MaybeNn,
        _ => NullF::Unknown,
    };
    let class = if a.class == b.class { a.class.clone() } else { ClassF::Unknown };
    Info { null, class }
}
