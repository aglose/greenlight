//! The IR: a rule module, lowered.
//!
//! **Frozen interface (E0).** P-lower (`lower.rs`, `admit.rs`) produces a [`Program`]; P-eval
//! (`eval.rs`) runs it; P-detekt (`run.rs`, `detekt/`) starts a rule from its [`RuleEntry`]. The
//! three agree on this file and on nothing else. Changes are additive (a new variant, a new
//! field with a default) and made by P-lower together with P-eval, never silently: see
//! `docs/RULESRC.md`, "Changing a frozen interface". The language subset this IR covers is
//! `docs/RULESRC.md` section 5 (the corpus' first-release constructs).
//!
//! It replaces v0.2.4's tree-shaped draft (`Expr { loc, kind }` with boxed children): an arena
//! is immutable once built and shared by every worker thread behind an `Arc` (`Program` is
//! `Send + Sync`; run-time state lives in `value.rs` and `eval.rs`).
//!
//! Conventions:
//!
//! - **Names are resolved at lowering where Kotlin resolves them statically and the answer is
//!   the same at run time**: locals are [`VarRef`]s, `this` a [`ThisRef`], project functions
//!   [`Callee::Fun`] / [`Callee::Ext`], project classes [`ClassId`], builtins named without a
//!   receiver [`Callee::Builtin`]. What Kotlin dispatches virtually stays a name
//!   ([`Callee::Method`], [`Expr::Get`]) and is looked up on the receiver's run-time class.
//! - **Where Kotlin's static choice could differ from that dynamic lookup, lowering refuses**
//!   (`RefusalKind::StaticDispatch`) instead of emitting IR.
//! - **Whole or not at all, per body**: a body that uses something outside the subset is
//!   [`Body::Refused`]; the program still lowers, and admission refuses exactly the rules whose
//!   call graph reaches it. No expression means "unsupported here".
//! - **Every node has its place** ([`Pos`]), so a refusal or a stop names the source line.

use super::allow::{BuiltinClass, HostClass, RowId};
use super::psi::{PsiClass, VisitMethod};
use super::spec::{ApiGen, Refusal, SrcLoc};
use std::collections::HashMap;
use std::sync::Arc;

pub type Sym = u32;
pub type ExprId = u32;
pub type FunId = u32;
pub type ClassId = u32;
pub type GlobalId = u32;
pub type FileId = u16;
/// A loop of one function body (`for`, `while`, `do`), numbered in that body.
pub type LoopId = u16;
/// An index into `Program::refusals`.
pub type RefusalId = u32;

/// A compact source position: file of the module, 1-based line and column (UTF-16 columns, as
/// greenlight's lexer counts them).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Pos {
    pub file: FileId,
    pub line: u32,
    pub col: u32,
}

/// The lowered module.
#[derive(Debug, Default)]
pub struct Program {
    /// The detekt API generation of the module (`None` while unknown: then no rule is admitted).
    pub gen: Option<ApiGen>,
    /// Module files, relative to the project root, by `FileId` (`index::ModuleIndex::files`
    /// order).
    pub files: Vec<Arc<str>>,
    /// Interned names.
    pub syms: Vec<Arc<str>>,
    pub exprs: Vec<Node>,
    pub funs: Vec<Fun>,
    pub classes: Vec<Class>,
    pub globals: Vec<Global>,
    /// Constructs a body could not be lowered past (`Body::Refused`, `Class::init_refused`).
    pub refusals: Vec<Refusal>,
    /// (P-lower, additive) The static class lowering proved for an expression, where it knows
    /// one: a declared type (parameter, local, property, function result), a PSI member's
    /// declared return type, an element of a typed collection, a smart cast, `as`. Every value
    /// the expression has at run time is null or an instance of a subclass of it. Admission only
    /// narrows the rows a member call on it can reach (`admit`); evaluation ignores it (the
    /// run-time class dispatches).
    pub static_class: HashMap<ExprId, ClassRef>,
}

impl Program {
    pub fn expr(&self, e: ExprId) -> &Expr {
        &self.exprs[e as usize].expr
    }

    pub fn pos(&self, e: ExprId) -> Pos {
        self.exprs[e as usize].pos
    }

    pub fn sym(&self, s: Sym) -> &str {
        &self.syms[s as usize]
    }

    /// The interned name, if it is one (`Callee::Method` lookups by text).
    pub fn sym_of(&self, text: &str) -> Option<Sym> {
        self.syms.iter().position(|s| &**s == text).map(|i| i as Sym)
    }

    /// The `SrcLoc` of a position, for refusals and stops.
    pub fn loc(&self, p: Pos) -> SrcLoc {
        let file = self.files.get(p.file as usize).map(|f| f.to_string()).unwrap_or_default();
        SrcLoc { file, line: p.line, col: p.col }
    }

    /// The class of a fully qualified name (`a.b.Outer.Inner`).
    pub fn class_by_fq(&self, fq: &str) -> Option<ClassId> {
        self.classes.iter().position(|c| self.sym(c.fq) == fq).map(|i| i as ClassId)
    }
}

/// An expression with its position.
#[derive(Debug)]
pub struct Node {
    pub expr: Expr,
    pub pos: Pos,
}

/// A run-time class: what `is`, `as`, reified type arguments and dispatch test against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClassRef {
    /// A class, interface, object, companion or enum of the module.
    Project(ClassId),
    /// A PSI element class or interface (`KtCallExpression`, `KtElement`, `PsiElement`).
    Psi(PsiClass),
    /// A Kotlin or JDK type the stdlib models (`String`, `List`, `Regex`, …).
    Builtin(BuiltinClass),
    /// A detekt API or compiler helper type (`Rule`, `Entity`, `FqName`, `IElementType`, …).
    Host(HostClass),
}

/// A type as an `is` / `as` test or a reified type argument names it (generic arguments erased).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ty {
    pub class: ClassRef,
    pub nullable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Lit {
    Int(i32),
    Long(i64),
    Double(f64),
    Bool(bool),
    /// A UTF-16 unit.
    Char(u16),
    Str(Sym),
    Null,
    Unit,
}

/// A local variable: `depth` frames up the closure chain (0: the current frame), slot in it.
/// Lambdas and local functions read **and write** the enclosing frames' slots through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VarRef {
    pub depth: u16,
    pub slot: u16,
}

/// Which receiver of a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecvSlot {
    /// The dispatch receiver: the instance a member function runs on.
    Dispatch,
    /// The extension receiver (extension functions) or a lambda's receiver (`apply`, `with`,
    /// `run`, `buildString`).
    Extension,
}

/// A `this` (or `this@label`): `depth` frames up, which receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThisRef {
    pub depth: u16,
    pub slot: RecvSlot,
}

/// Who a call or property access is made on.
#[derive(Clone, Debug, PartialEq)]
pub enum Recv {
    /// No receiver: a top-level, local or builtin function.
    None,
    Expr(ExprId),
    This(ThisRef),
    /// Implicit receivers Kotlin resolves statically and lowering cannot pick from (the
    /// receiver of a lambda with a library receiver type inside a member): try each in order; the
    /// first whose run-time class has the member wins. Lowering emits this only where each
    /// candidate's static and run-time answers agree.
    Implicit(Box<[ThisRef]>),
    /// An object or companion: `Obj.f()`, `Companion.X`.
    Object(ClassId),
    /// A holder of static members: `KtTokens.PRIVATE_KEYWORD`, `Entity.from(…)`.
    Static(HostClass),
    /// `super.f()` / `super<T>.f()`: non-virtual, looked up from the superclass of the frame's
    /// class. When no project class up the chain declares the member, it is the host base's
    /// (`Rule.visitX` = the walker's default body, `Rule.preVisit` = nothing).
    Super { this: ThisRef, qualifier: Option<ClassRef> },
}

/// A call argument. Named arguments are placed by the callee (`Fun::params` or the row's
/// `params`); defaults are evaluated by the callee.
#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    pub name: Option<Sym>,
    pub value: ExprId,
    /// `*array` (refused until vararg is in the subset; kept for the refusal's place).
    pub spread: bool,
}

/// What a call calls.
#[derive(Clone, Debug, PartialEq)]
pub enum Callee {
    /// A project function, statically: top-level, local, private or final member, or the one
    /// extension in scope.
    Fun(FunId),
    /// Project extension functions of this name and arity in scope, most specific receiver
    /// first; the first whose receiver type the run-time receiver is an instance of is called.
    /// Admission guarantees Kotlin would have chosen the same one.
    Ext(Box<[FunId]>),
    /// A member looked up on the receiver's run-time class: project methods (virtual), then the
    /// builtin table's rows for that class and its supertypes (`allow::Table::member`).
    Method(Sym),
    /// A builtin resolved statically: a top-level stdlib or psiUtil function, a constructor of a
    /// builtin or host class (`Regex(…)`, `Finding(…)`), a static member through
    /// `Recv::Static` (`Entity.from`).
    Builtin(RowId),
    /// A project class's primary constructor.
    Ctor(ClassId),
    /// Call the receiver, a function value (`f(x)`, `f.invoke(x)`).
    Invoke,
}

/// A part of a string template.
#[derive(Clone, Debug, PartialEq)]
pub enum TemplatePart {
    Str(Sym),
    /// `$x` / `${e}`: the value's `toString()` (`Host::to_kstring`).
    Expr(ExprId),
}

/// Binary operators. Primitive operands (`Int`, `Long`, `Double`, `Char`, `Boolean`, `String`
/// `+` and comparisons) take the evaluator's fast path; any other left operand calls the
/// operator's member (`plus`, `minus`, `times`, `div`, `rem`, `compareTo`, `contains`,
/// `rangeTo`, `rangeUntil`) through `Callee::Method` semantics, so `setOf(a) + list`,
/// `"a" in names` and `x..y` are builtin rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Lt,
    Le,
    Gt,
    Ge,
    /// `==` (`equals`, null-safe).
    Eq,
    Ne,
    /// `===`.
    Same,
    NotSame,
    /// `..`
    RangeTo,
    /// `..<` and `until`.
    RangeUntil,
    /// `in`: `contains` on the right operand.
    In,
    NotIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
    Plus,
}

/// `x += v`: Kotlin calls `plusAssign` on a `val` of a mutable collection, and assigns `x + v`
/// otherwise. Lowering knows which from the declaration; where it cannot, it refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AugMode {
    Mutate,
    Reassign,
}

/// Something assignable.
#[derive(Clone, Debug, PartialEq)]
pub enum LValue {
    Local(VarRef),
    /// A backing field of the frame's own instance (`field`, a property without accessors).
    Field { this: ThisRef, field: u16 },
    /// A property of a receiver (setter or field, by run-time class).
    Prop { recv: Recv, name: Sym },
    Global(GlobalId),
    /// `a[i] = v` (`set`).
    Index { recv: ExprId, index: Box<[ExprId]> },
}

/// A `for` loop's, a lambda parameter's or a `val (a, b)`'s binding.
#[derive(Clone, Debug, PartialEq)]
pub enum Binding {
    Slot(u16),
    /// `(a, _, c)`: `componentN` into each slot; `None` for `_`.
    Destructure(Box<[Option<u16>]>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum WhenCond {
    /// With a subject: `subject == value`; without: a Boolean condition.
    Value(ExprId),
    Is { ty: Ty, negated: bool },
    In { range: ExprId, negated: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct WhenBranch {
    /// Any one holding takes the branch (`is A, is B ->`).
    pub conds: Box<[WhenCond]>,
    /// The `if` guard of a branch (Kotlin 2.1+).
    pub guard: Option<ExprId>,
    pub body: ExprId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct When {
    /// Evaluated once.
    pub subject: Option<ExprId>,
    /// `when (val x = …)`: the slot the subject is stored in.
    pub subject_slot: Option<u16>,
    pub branches: Box<[WhenBranch]>,
    pub els: Option<ExprId>,
}

/// What a `return` returns from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnTarget {
    /// The innermost named function (or anonymous `fun`) around it: a non-local return when it is
    /// written inside lambdas (`forEach { … ?: return }`). The evaluator unwinds to the frame of
    /// that function in the closure chain; builtins pass the unwind through.
    Fun(FunId),
    /// `return@label` out of a lambda (`return@forEach`, `return@mapNotNull null`).
    Lambda(FunId),
}

/// The loop a `break` / `continue` leaves: loop `id` of function `owner`'s body. Written inside
/// a lambda passed to an inline function, it is non-local (`?: run { …; continue }`,
/// `forEach { if (x) continue }` in Kotlin 2.2): the evaluator unwinds to `owner`'s frame in the
/// closure chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopRef {
    pub owner: FunId,
    pub id: LoopId,
}

/// What a callable reference names.
#[derive(Clone, Debug, PartialEq)]
pub enum RefTarget {
    /// `::f` (top-level or local project function).
    Fun(FunId),
    /// `::RuleA` (constructor).
    Ctor(ClassId),
    /// `x::f`, `this::check`: a member of the receiver's run-time class, bound now.
    Bound { recv: ExprId, name: Sym },
    /// `String::isBlank`, `Char::isLetter`, `KtElement::getText`: the first argument is the
    /// receiver.
    Unbound { class: ClassRef, name: Sym },
    /// `::listOf`-style reference to a builtin row.
    Builtin(RowId),
    /// `X::class` (only `.simpleName` and `.java` of it are admitted).
    Class(ClassRef),
}

/// The expressions. Statements are expressions whose value is `Unit`.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Lit(Lit),
    Template(Box<[TemplatePart]>),

    Local(VarRef),
    /// `val x = init` / `var x` (uninitialised: read before write is a stop).
    /// `delegated`: `val x by lazy { … }`: the slot holds the delegate; reads are
    /// [`Expr::DelegatedLocal`].
    Let { slot: u16, init: Option<ExprId>, delegated: bool },
    /// A read of a delegated local: the delegate's `getValue`.
    DelegatedLocal(VarRef),
    /// `val (a, b) = init`.
    Destructure { binding: Binding, init: ExprId },
    /// A local `fun`: its closure into a slot (it may be recursive: the slot is set first).
    LocalFun { slot: u16, fun: FunId },
    Assign { target: LValue, value: ExprId },
    AugAssign { target: LValue, op: BinOp, value: ExprId, mode: AugMode },
    /// `++x`, `x--`.
    IncDec { target: LValue, delta: i8, prefix: bool },

    This(ThisRef),
    /// A backing field of the frame's own instance.
    Field { this: ThisRef, field: u16 },
    /// A property, looked up on the receiver's run-time class: a project property (getter,
    /// field, delegate) or a builtin property row (`text`, `size`, `parent`). `safe`: `?.`.
    Get { recv: Recv, name: Sym, safe: bool },
    Global(GlobalId),
    /// An object or companion instance (created once per evaluator, on first use).
    Object(ClassId),
    /// A project enum's entry.
    EnumEntry { class: ClassId, ordinal: u32 },
    /// A static builtin constant (`KtTokens.PRIVATE_KEYWORD`, `Config.empty`, `Debt.FIVE_MINS`).
    Constant(RowId),

    /// A call. `safe`: `?.` (a null receiver gives null, arguments unevaluated). `type_args`:
    /// reified type arguments (`getStrictParentOfType<KtClass>()`, `filterIsInstance<T>()`).
    Call { callee: Callee, recv: Recv, safe: bool, args: Box<[Arg]>, type_args: Box<[Ty]> },
    /// A lambda or anonymous function: a closure over the current frame.
    Lambda(FunId),
    CallableRef(RefTarget),

    Block(Box<[ExprId]>),
    If { cond: ExprId, then: ExprId, els: Option<ExprId> },
    When(Box<When>),
    /// `for (binding in iter)`: over a range, a collection, a map (`Map.Entry`), a sequence, a
    /// string (chars), `withIndex()`.
    For { binding: Binding, iter: ExprId, body: ExprId, id: LoopId },
    While { cond: ExprId, body: ExprId, do_while: bool, id: LoopId },
    Break(LoopRef),
    Continue(LoopRef),
    Return { target: ReturnTarget, value: Option<ExprId> },
    /// `throw e`: always a stop (no `try` in the subset).
    Throw(ExprId),

    Binary { op: BinOp, l: ExprId, r: ExprId },
    /// `&&` (`and = true`) and `||`, short-circuit.
    Logic { and: bool, l: ExprId, r: ExprId },
    Unary { op: UnOp, e: ExprId },
    /// `l ?: r`: `r` only when `l` is null (`r` may be `return`, `continue`, `throw`, …).
    Elvis { l: ExprId, r: ExprId },
    /// `e!!`: a stop (`NullPointerException`) on null.
    NotNull(ExprId),
    Is { e: ExprId, ty: Ty, negated: bool },
    /// `as` (a stop, `ClassCastException`, on a mismatch) and `as?` (`safe`: null instead).
    As { e: ExprId, ty: Ty, safe: bool },
    /// `a[i]` (`get`).
    Index { recv: ExprId, index: Box<[ExprId]> },
}

/// A function body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Expr(ExprId),
    /// `abstract` or an interface method without a body.
    Abstract,
    /// Lowering stopped at `Program::refusals[id]`.
    Refused(RefusalId),
    /// (prototype) Compiled from Kotlin to Rust (`codegen.rs`).
    Native(NativeFn),
}

/// (prototype) A function body written in Rust: receivers `[dispatch, extension]`, placed arguments.
#[derive(Clone, Copy)]
pub struct NativeFn(pub fn(&mut super::eval::Interp<'_>, [Option<super::value::Value>; 2], &[Option<super::value::Value>]) -> super::value::Res<super::value::Value>);

impl std::fmt::Debug for NativeFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NativeFn")
    }
}

impl PartialEq for NativeFn {
    fn eq(&self, o: &NativeFn) -> bool {
        self.0 as usize == o.0 as usize
    }
}

impl Eq for NativeFn {}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunKind {
    TopLevel,
    Member,
    Local,
    Lambda,
    /// `fun(x) { … }` as an expression.
    Anonymous,
    Getter,
    Setter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: Sym,
    pub slot: u16,
    /// Evaluated in the callee's frame when the argument is left out.
    pub default: Option<ExprId>,
    /// The declared type, where an extension receiver or admission needs it.
    pub ty: Option<Ty>,
    /// A destructured lambda parameter `(a, b) ->`.
    pub destructure: Option<Binding>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub open: bool,
    pub abstract_: bool,
    pub override_: bool,
    pub private: bool,
    pub protected: bool,
    pub internal: bool,
    pub inline: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fun {
    pub name: Sym,
    pub kind: FunKind,
    /// The class a member belongs to.
    pub owner: Option<ClassId>,
    /// An extension function's receiver type.
    pub receiver: Option<Ty>,
    pub params: Box<[Param]>,
    /// Slots of its frame (parameters first).
    pub frame_size: u16,
    pub body: Body,
    pub mods: Mods,
    /// The label `return@label` uses: a lambda's (`forEach`, `label@`), a function's own name.
    pub label: Option<Sym>,
    pub pos: Pos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    Object,
    Companion,
    Enum,
    /// An enum entry with a body.
    EnumEntry,
    /// `object : X {}` as an expression.
    Anonymous,
}

/// A supertype.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuperRef {
    Project(ClassId),
    /// A detekt API base (`Rule`, `RuleSetProvider`, `DetektVisitor`) or library class.
    Host(HostClass),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: Sym,
    pub mutable: bool,
    pub lateinit: bool,
}

/// One step of a constructor after the superclass's, in declaration order (Kotlin runs property
/// initialisers and `init` blocks interleaved, top to bottom).
#[derive(Clone, Debug, PartialEq)]
pub enum InitStep {
    /// A property initialiser (constructor `val` parameters come first, as Kotlin stores them).
    Field { field: u16, init: ExprId },
    /// `by lazy { }`, `by config(…)`: the delegate object, stored in the field; reads go through
    /// its `getValue` (`Prop::delegated`).
    Delegate { field: u16, delegate: ExprId },
    /// `init { }`.
    Block(ExprId),
    /// (prototype) The whole constructor, superclass call included.
    Native(NativeFn),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub name: Sym,
    pub field: Option<u16>,
    pub getter: Option<FunId>,
    pub setter: Option<FunId>,
    pub delegated: bool,
    pub mods: Mods,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnumEntry {
    pub name: Sym,
    pub args: Box<[Arg]>,
    /// An entry with a body is a subclass.
    pub class: Option<ClassId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    pub name: Sym,
    pub fq: Sym,
    pub kind: ClassKind,
    pub data: bool,
    pub sealed: bool,
    pub mods: Mods,
    pub outer: Option<ClassId>,
    /// `inner class`: holds its outer instance.
    pub inner: bool,
    pub superclass: Option<SuperRef>,
    pub interfaces: Box<[SuperRef]>,
    /// Arguments to the superclass constructor, evaluated in the constructor's frame.
    pub super_args: Box<[Arg]>,
    pub ctor_params: Box<[Param]>,
    /// Slots of the constructor's frame.
    pub ctor_frame: u16,
    /// Backing fields, the project superclass's first (`value::Obj::fields` order).
    pub fields: Box<[Field]>,
    pub init: Box<[InitStep]>,
    /// Set when the constructor or an initialiser could not be lowered.
    pub init_refused: Option<RefusalId>,
    pub methods: Box<[FunId]>,
    pub props: Box<[Prop]>,
    pub companion: Option<ClassId>,
    pub entries: Box<[EnumEntry]>,
    /// Annotations as written (simple names): `RequiresTypeResolution`, `AutoService`.
    pub annotations: Box<[Sym]>,
    pub pos: Pos,
}

/// A top-level property, or a property of an object or companion (then the value lives on the
/// object, and this is its global slot for `const` / file-level reads).
#[derive(Clone, Debug, PartialEq)]
pub struct Global {
    pub name: Sym,
    pub fq: Sym,
    pub const_: bool,
    pub mutable: bool,
    /// Initialised on first read, once per evaluator (per rule instance and file).
    pub init: Body,
    pub delegate: bool,
    pub getter: Option<FunId>,
    /// Slots of the initialiser's frame.
    pub frame_size: u16,
    pub pos: Pos,
}

/// The detekt file hooks a rule class may override (besides `visit*` methods).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileHook {
    PreVisit,
    /// `visit(root)`; the default is `root.accept(this)`.
    Visit,
    PostVisit,
    /// 1.x only: `visitCondition(root)`; the default is "active and the file is in scope", which
    /// the engine has already decided, so the default is `true`.
    VisitCondition,
}

/// How the run makes a rule instance for one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factory {
    /// `RuleA(config)`, `::RuleA`, `{ RuleA(it) }`: the primary constructor with the config as
    /// its one argument (2.x: the rule's `Config`; 1.x: the rule set's), the rest defaults.
    Ctor(ClassId),
    /// A provider lambda `{ config -> RuleA(config, x) }` lowered as a function of the config.
    Fun(FunId),
}

/// An admitted rule, ready to run: produced by P-lower with the `Program`, consumed by
/// P-detekt. (`load::LoadedModule::rules[set][rule]` holds one per inventory rule.)
#[derive(Clone, Debug, PartialEq)]
pub struct RuleEntry {
    /// The rule's class.
    pub class: ClassId,
    pub factory: Factory,
    /// Each `visit*` method the class or a project base overrides, with the most derived
    /// override. The walker (`psi::visit`) asks for exactly these.
    pub visits: Box<[(VisitMethod, FunId)]>,
    /// Overridden file hooks.
    pub hooks: Box<[(FileHook, FunId)]>,
    /// (Typed rules) The first place in what the rule reaches that throws by design (`throw`,
    /// `!!`, an index, `error` / `check` / `require` / `checkNotNull` / `requireNotNull` / `TODO`),
    /// described: code greenlight skips where it withholds (`run.rs`) may throw there in detekt,
    /// which then fails the run.
    pub throws: Option<String>,
}

impl RuleEntry {
    pub fn visit(&self, m: VisitMethod) -> Option<FunId> {
        self.visits.iter().find(|(v, _)| *v == m).map(|(_, f)| *f)
    }

    pub fn hook(&self, h: FileHook) -> Option<FunId> {
        self.hooks.iter().find(|(k, _)| *k == h).map(|(_, f)| *f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_name_their_file() {
        let p = Program { files: vec![Arc::from("m/src/main/kotlin/R.kt")], ..Program::default() };
        let l = p.loc(Pos { file: 0, line: 3, col: 7 });
        assert_eq!((l.file.as_str(), l.line, l.col), ("m/src/main/kotlin/R.kt", 3, 7));
        assert_eq!(p.loc(Pos { file: 9, line: 1, col: 1 }).file, "");
    }

    #[test]
    fn a_program_is_shared_across_threads() {
        fn shared<T: Send + Sync>() {}
        shared::<Program>();
        shared::<RuleEntry>();
    }
}
