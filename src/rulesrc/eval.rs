//! The evaluator. **Frozen interface (E0); owner: P-eval.** A tree-walking interpreter over
//! `ir::Program`, one `Interp` per rule instance per file (detekt makes one rule instance per
//! file), on the worker thread that checks the file.
//!
//! Frozen: `Interp`'s public functions (what P-detekt calls), its `allow::Host` implementation
//! (what rows call) and `RuleVisitor` (what the walker calls). Everything else is P-eval's to
//! design. Semantics the evaluator owns (`docs/RULESRC.md`, "Evaluator"): dispatch on the
//! run-time class (`Value::Psi` carries the element's PSI class through `PsiView::class`);
//! virtual members across project base classes and the host base (`Rule`); objects, companions
//! and globals initialised on first use, once per `Interp`; closures that read and write
//! enclosing locals; non-local `return`, labelled `break` / `continue`; `when`, `if`, loops;
//! 32-bit wrapping `Int`; UTF-16 strings; exceptions as stops; budgets.
//!
//! ## How the IR is read (conventions the lowering relies on)
//!
//! - **Frames.** Every call of a project function (`Fun`), every constructor, global initialiser
//!   and enum initialisation gets a `Frame` of its `frame_size` / `ctor_frame` slots. A lambda's
//!   or local function's frame has the frame it was created in as `parent`; `VarRef { depth }` and
//!   `ThisRef { depth }` count frames up that chain. Blocks do not make frames.
//! - **Results.** A lambda's value is its body's. A named function (top-level, member, local,
//!   accessor, anonymous `fun`) whose body is an `Expr::Block` returns `Unit` unless a `return`
//!   says otherwise (a block body); any other body is an expression body.
//! - **Receivers.** A member function's frame has its instance in `this[Dispatch]`; an extension
//!   function's or a lambda with receiver's frame has the receiver in `this[Extension]`. A member
//!   (or member extension) called without a dispatch receiver (`Recv::None`) gets the nearest
//!   enclosing instance of its class up the closure chain.
//! - **Local functions.** `Expr::LocalFun` stores the closure in its slot; a call of it may be
//!   `Callee::Invoke` on that slot or `Callee::Fun(f)` (the evaluator finds the closure in the
//!   enclosing frames' slots).
//! - **Non-local control flow.** `return` finds the frame of its target function up the closure
//!   chain and unwinds to it (`Unwind::Return`); `break` / `continue` find the frame of the loop's
//!   owner function (or, for loops in constructors and initialisers, the nearest frame of no
//!   function). Builtins pass every `Unwind` through.
//! - **Rows.** A member call looks up the receiver's project class first (most derived first,
//!   class chain before interfaces, abstract declarations skipped), then the table's rows for the
//!   run-time class (`Table::member`, most specific owner: rows of a host base class, such as
//!   detekt's `Rule`, receive the project instance as `Args::recv`, its host part in
//!   `Obj::base`), then the members every value has (`toString`, `equals`, `hashCode`,
//!   `componentN` of pairs, entries and data classes, `compareTo` of primitives and enums,
//!   `invoke` of function values). An extension row whose receiver may be null is called through
//!   `Callee::Builtin(row)` with `Recv::Expr`: the row gets `Value::Null`; `Callee::Method` on a
//!   null receiver without `?.` is a `NullPointerException` stop.
//! - **Host constructors.** A class whose superclass is a host class calls that class's
//!   constructor row (`MemberKind::Constructor`, owner `Class(Host(h))`, by arity) with the
//!   project instance as `Args::recv`; a `Value::Host` it returns becomes `Obj::base`.
//! - **Delegates.** `by lazy` (`value::LazyVal`) is read natively; any other delegate through
//!   its `getValue` member with `(thisRef, name as String)` (`thisRef` null for locals and
//!   globals), and written through `setValue(thisRef, name, value)`.
//!
//! ## Where it stops instead of guessing (never over-report)
//!
//! A read of a property before its initialiser ran (the JVM's default value), a top-level
//! property read while an earlier one of its file initialises, an object or enum used during its
//! own initialisation, `is` / `as` against a mutable collection type (`listOf` results are
//! `MutableList`s on the JVM), `toString` / `hashCode` of an identity object, `===` on equal
//! strings or boxed numbers outside the cache, a loop over a collection the body resizes, and a
//! variable declared again (a loop iteration) while a closure that captured its slot is still
//! alive (Kotlin gives each iteration a fresh variable; frames here are reused).

#![allow(dead_code)]

use super::admit;
use super::allow::{Args, BuiltinClass, Host, HostClass, MemberKind, Owner, Row, RowId, RowStatus, Table};
use super::detekt::analysis::{KaParamSymbolVal, KaSymbolVal};
use super::ir::{
    Arg, AugMode, BinOp, Binding, Body, Callee, ClassId, ClassKind, ClassRef, Expr, ExprId, Factory, FunId, FunKind, GlobalId, InitStep, LValue, Lit, LoopRef, Param, Pos, Program, Recv, RecvSlot, RefTarget, ReturnTarget, RuleEntry, SuperRef, Sym, TemplatePart, ThisRef, Ty, UnOp, When, WhenCond,
};
use super::psi::{visit, FileCx, PsiId, VisitMethod, VisitorHost};
use super::shared::{self, Root, Snapshot};
use super::spec::{ApiGen, Budget, Budgets, Stop, StopKind, BUDGETS};
use super::types::{KaCall, KaFnCall, KaSym, KaTy, Types};
use super::value::{check_size, host_as, HostValue, java_double_to_string, java_string_hash, Closure, EntryVal, Env, Frame, FunVal, IndexedVal, IntRange, KStr, LazyVal, MapVal, Obj, Res, SeqIter, SetVal, ThrowableVal, Unwind, Value};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

/// What an unassigned slot or field holds: a value no Kotlin expression produces.
const UNINIT: Value = Value::Class(ClassRef::Builtin(BuiltinClass::Nothing));

fn is_uninit(v: &Value) -> bool {
    matches!(v, Value::Class(ClassRef::Builtin(BuiltinClass::Nothing)))
}

/// `Owner.name` of a row, for a stop.
fn row_owner_name(row: &Row) -> String {
    match row.owner {
        Owner::Class(c) => format!("{}.{}", admit::class_name(c), row.name),
        Owner::TopLevel(_) => row.name.to_string(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Init {
    No,
    Running,
    Done,
}

/// Call arguments as written: an optional name and the value, in source order.
pub(super) type CallArgs = Vec<(Option<Sym>, Value)>;

fn positional(args: &[Value]) -> CallArgs {
    args.iter().map(|v| (None, v.clone())).collect()
}

/// A `KaType`, `KaSession`, `KaSymbol`, `KtReference`, `KaCallInfo`, `KaVariableAccessCall`,
/// `KaFunctionCall`, `KaFunctionSymbol` or `KaVariableSignature` (`detekt/analysis.rs`): what the
/// compiler's `equals` and `hashCode` say of them is not modelled (two symbols are compared by
/// the declaration they stand for, `equals_inner`).
fn ka_unmodelled(h: &Rc<dyn HostValue>) -> bool {
    matches!(
        h.class(),
        ClassRef::Host(HostClass::KaType | HostClass::KaSession | HostClass::KaSymbol | HostClass::KaVariableSymbol | HostClass::KtReference | HostClass::KaCallInfo | HostClass::KaVariableAccessCall | HostClass::KaFunctionCall | HostClass::KaFunctionSymbol | HostClass::KaConstructorSymbol | HostClass::KaVariableSignature)
    )
}

/// An assignable place, its receiver and indices evaluated once.
enum Place {
    Local(Env, u16),
    Field(Rc<Obj>, u16),
    Prop(Value, Sym),
    Global(GlobalId),
    Index(Value, Vec<Value>),
}

/// The evaluator of one rule instance on one file (or on no file, for the inventory).
pub struct Interp<'a> {
    pub program: &'a Program,
    pub table: &'static Table,
    gen: ApiGen,
    file: Option<FileCx<'a>>,
    budgets: Budgets,
    steps: u64,
    depth: u32,
    /// Lazily initialised globals and objects, by id.
    globals: Vec<Option<Value>>,
    objects: Vec<Option<Value>>,
    /// The position being evaluated, for stops.
    pub(super) pos: Pos,
    global_init: Vec<Init>,
    object_init: Vec<Init>,
    /// Globals whose initialiser is running, innermost last.
    initialising: Vec<GlobalId>,
    enums: Vec<Option<Rc<[Value]>>>,
    enum_init: Vec<Init>,
    pub(super) next_frame: u32,
    strs: Vec<Option<KStr>>,
    /// Classes in lookup order (the class, its superclass chain, then interfaces), by class.
    lineages: RefCell<Vec<Option<Rc<[ClassId]>>>>,
    /// Precomputed visitor override tables per project class: `(overrides[m], chain_may_override[m])`.
    overrides: crate::sem::fx::FxMap<ClassId, (Rc<[Option<FunId>]>, Rc<[bool]>)>,
    /// Slots of each live frame that closures created over it read.
    captured: crate::sem::fx::FxMap<u32, Vec<u16>>,
    /// Slots of an enclosing frame (depth 1) a lambda or local function reads, by function.
    free_slots: crate::sem::fx::FxMap<FunId, Rc<[u16]>>,
    /// Nesting of `equals` / `hashCode` / `toString` / `compareTo` over nested values.
    nest: u32,
    /// The globals, objects and enums initialised so far, each with what it was when its
    /// initialisation finished (`shared.rs`).
    roots: Vec<(Root, Snapshot)>,
    /// What each `lazy { }` computed while a root existed, when it computed it, by address.
    lazy_done: HashMap<usize, Snapshot>,
    /// A typed rule's resolver (`types::Types`): `returnType` asks it.
    types: Option<&'a mut dyn Types>,
    /// The analysis sessions open (`analyze`), innermost last, and the next id.
    sessions: Vec<u32>,
    next_session: u32,
    /// The rule instance whose visits are withheld node by node on a `TypeUnknown` stop
    /// (`RuleVisitor::call_override`), for a typed rule.
    withhold: Option<Value>,
    /// How many nodes' visits were withheld.
    withheld: u32,
    /// For each visit being withheld-checked (innermost last), the finding ranges of the visits
    /// it made that finished.
    done_visits: Vec<Vec<(usize, usize)>>,
}

/// What a rule did to the state detekt shares across files (`Interp::shared_check`).
pub struct SharedCheck {
    /// The first root that is not as its initialisation left it.
    pub changed: Option<String>,
    /// The first root read that something could change (another rule, in detekt).
    pub reads_mutable: Option<String>,
}

impl<'a> Interp<'a> {
    pub fn new(program: &'a Program, gen: ApiGen, file: Option<FileCx<'a>>) -> Interp<'a> {
        let (g, c) = (program.globals.len(), program.classes.len());
        Interp {
            program,
            table: Table::global(),
            gen,
            file,
            budgets: BUDGETS,
            steps: 0,
            depth: 0,
            globals: vec![None; g],
            objects: vec![None; c],
            pos: Pos::default(),
            global_init: vec![Init::No; g],
            object_init: vec![Init::No; c],
            initialising: Vec::new(),
            enums: vec![None; c],
            enum_init: vec![Init::No; c],
            next_frame: 0,
            strs: Vec::new(),
            lineages: RefCell::new(vec![None; c]),
            overrides: crate::sem::fx::FxMap::default(),
            captured: Default::default(),
            free_slots: Default::default(),
            nest: 0,
            roots: Vec::new(),
            lazy_done: HashMap::new(),
            types: None,
            sessions: Vec::new(),
            next_session: 0,
            withhold: None,
            withheld: 0,
            done_visits: Vec::new(),
        }
    }

    /// The same with a resolver for the Analysis API subset (a typed rule in the second pass).
    pub fn with_types(mut self, types: &'a mut dyn Types) -> Interp<'a> {
        self.types = Some(types);
        self
    }

    /// Withhold, node by node, the visits of `rule` (an instance) that stop `TypeUnknown`.
    pub fn withhold_nodes(&mut self, rule: Value) {
        self.withhold = Some(rule);
    }

    /// How many nodes' visits were withheld so far.
    pub fn withheld(&self) -> u32 {
        self.withheld
    }

    /// The same with other budgets (tests).
    pub fn with_budgets(mut self, budgets: Budgets) -> Interp<'a> {
        self.budgets = budgets;
        self
    }

    /// The same with another builtin table (tests, and packages proving their rows).
    pub fn with_table(mut self, table: &'static Table) -> Interp<'a> {
        self.table = table;
        self
    }

    /// Steps spent so far (for `check --stats`).
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// A rule instance: `entry.factory` run (the provider's lambda or the constructor), with the
    /// rule's `Config` as its argument where it takes one. The value is an `Obj` whose
    /// `base` holds the detekt host part (`detekt::RuleBase`), set by the host constructor rows.
    pub fn instantiate(&mut self, entry: &RuleEntry, config: Value) -> Res<Value> {
        match entry.factory {
            Factory::Ctor(c) => self.construct(c, &[config]),
            Factory::Fun(f) => self.call_fun(f, [None, None], &[config]),
        }
    }

    /// `Class(args)`: primary constructor, superclass constructor (project or host) first, then
    /// property initialisers and `init` blocks in declaration order.
    pub fn construct(&mut self, class: ClassId, args: &[Value]) -> Res<Value> {
        self.construct_args(class, positional(args))
    }

    /// Call a project function with its receivers (`[dispatch, extension]`) and positional
    /// arguments (defaults filled by the callee).
    pub fn call_fun(&mut self, fun: FunId, this: [Option<Value>; 2], args: &[Value]) -> Res<Value> {
        let Some(f) = self.program.funs.get(fun as usize) else { return Err(self.stop(Stop::unsupported("no such function"))) };
        let lambda = matches!(f.kind, FunKind::Lambda);
        let placed = self.place_params(&f.params, positional(args), lambda)?;
        self.invoke_fun(fun, this, None, placed)
    }

    /// An object's or companion's instance, created on first use.
    pub fn object(&mut self, class: ClassId) -> Res<Value> {
        let c = class as usize;
        if let Some(v) = self.objects.get(c).and_then(|o| o.clone()) {
            return Ok(v);
        }
        if c >= self.objects.len() {
            return Err(self.stop(Stop::unsupported("no such object")));
        }
        if self.object_init[c] == Init::Running {
            return Err(self.stop(Stop::unsupported("an object used during its own initialisation")));
        }
        self.object_init[c] = Init::Running;
        let fields = self.program.classes[c].fields.len();
        let obj = Rc::new(Obj { class, fields: RefCell::new(vec![UNINIT; fields]), base: RefCell::new(None), ordinal: None });
        self.init_obj(class, &obj, Vec::new(), None)?;
        let v = Value::Obj(obj);
        self.objects[c] = Some(v.clone());
        self.object_init[c] = Init::Done;
        self.root_done(Root::Object(class));
        Ok(v)
    }

    /// A global's value, initialised on first use.
    pub fn global(&mut self, g: GlobalId) -> Res<Value> {
        let p = self.program;
        let Some(gl) = p.globals.get(g as usize) else { return Err(self.stop(Stop::unsupported("no such global"))) };
        if let Some(getter) = gl.getter {
            return self.invoke_fun(getter, [None, None], None, Vec::new());
        }
        let gi = g as usize;
        let v = match self.globals[gi].clone() {
            Some(v) => v,
            None => {
                if self.global_init[gi] == Init::Running {
                    return Err(self.stop(Stop::unsupported(format!("top-level property {} read during its own initialisation", p.sym(gl.name)))));
                }
                if !gl.const_ {
                    // The JVM initialises a file's properties in declaration order: one declared
                    // later than a property being initialised still holds its default value.
                    let later = self.initialising.iter().any(|&o| {
                        let og = &p.globals[o as usize];
                        og.pos.file == gl.pos.file && (og.pos.line, og.pos.col) < (gl.pos.line, gl.pos.col)
                    });
                    if later {
                        return Err(self.stop(Stop::unsupported(format!("{} read before the JVM initialises it", p.sym(gl.name)))));
                    }
                }
                let body = match gl.init {
                    Body::Native(_) => 0,
                    Body::Expr(x) => x,
                    Body::Abstract => return Err(self.stop(Stop::unsupported("a global without an initialiser"))),
                    Body::Refused(_) => return Err(self.stop(Stop::unsupported("a refused global initialiser was reached"))),
                };
                self.global_init[gi] = Init::Running;
                self.initialising.push(g);
                let env = self.frame(gl.frame_size, [None, None], None, None);
                let r = match gl.init {
                    Body::Native(n) => (n.0)(self, [None, None], &[]),
                    _ => self.eval(&env, body),
                };
                self.initialising.pop();
                self.release(&env);
                let v = r?;
                self.globals[gi] = Some(v.clone());
                self.global_init[gi] = Init::Done;
                if !gl.const_ {
                    self.root_done(Root::Global(g));
                }
                v
            }
        };
        if gl.delegate {
            let name = p.sym(gl.name).to_string();
            return self.delegate_get(&v, Value::Null, &name);
        }
        Ok(v)
    }

    /// What a root holds now (`None` before it is initialised).
    fn root_values(&self, r: Root) -> Option<Vec<Value>> {
        match r {
            Root::Global(g) => self.globals.get(g as usize)?.clone().map(|v| vec![v]),
            Root::Object(c) => self.objects.get(c as usize)?.clone().map(|v| vec![v]),
            Root::Enum(c) => self.enums.get(c as usize)?.as_ref().map(|es| es.to_vec()),
        }
    }

    /// A root finished initialising: remember what it holds.
    fn root_done(&mut self, r: Root) {
        if let Some(vs) = self.root_values(r) {
            let s = Snapshot::of(self.program, &vs);
            self.roots.push((r, s));
        }
    }

    /// Whether a global, object or enum the rule reached is a `var` or holds something one visit
    /// can change and a later one read (`Snapshot::carries`): then a node withheld on its own may
    /// have changed what the rest of the file saw (`withheld_visit`).
    pub fn roots_carry(&self) -> bool {
        self.roots.iter().any(|(r, then)| {
            matches!(*r, Root::Global(g) if self.program.globals[g as usize].mutable) || then.carries || Snapshot::of(self.program, &self.root_values(*r).unwrap_or_default()).carries
        })
    }

    /// After the rule is done with the file: whether it left a global, an object or an enum's
    /// entries other than their initialisation did (detekt keeps them for the next file: a stop,
    /// `shared.rs`), and whether it read one that could change.
    pub fn shared_check(&self) -> SharedCheck {
        let mut out = SharedCheck { changed: None, reads_mutable: None };
        for (r, then) in &self.roots {
            let now = Snapshot::of(self.program, &self.root_values(*r).unwrap_or_default());
            if out.changed.is_none() && !then.same(&now, &self.lazy_done) {
                out.changed = Some(r.describe(self.program));
            }
            if out.reads_mutable.is_none() && (now.mutable || then.mutable) {
                out.reads_mutable = Some(r.describe(self.program));
            }
        }
        out
    }

    /// The stop an `Unwind` that escaped a whole entry point stands for (`return`, `break` and
    /// `continue` cannot escape a function the evaluator called: that is an evaluator bug,
    /// reported as `Unsupported`).
    pub fn into_stop(u: Unwind) -> Stop {
        match u {
            Unwind::Stop(s) => *s,
            _ => Stop::unsupported("control flow escaped its function"),
        }
    }

    /// The override of visitor method `m` a project class has (its own or a project base's).
    /// Precomputes and caches the visitor override table and delegate-chain bitset for `class`.
    /// Prototype: `Table::member`, remembered per thread for a class that is not the project's.
    #[inline]
    fn row_for(&self, cls: ClassRef, name: &str, n: usize) -> Option<RowId> {
        thread_local! { static M: RefCell<crate::sem::fx::FxMap<(ClassRef, usize, usize, bool), Option<RowId>>> = RefCell::new(Default::default()); }
        if matches!(cls, ClassRef::Project(_)) {
            return self.table.member(cls, name, n, self.gen, &|a, b| self.is_subclass(a, b));
        }
        let key = (cls, name.as_ptr() as usize, name.len() << 8 | n, self.gen == ApiGen::V2);
        if let Some(r) = M.with(|m| m.borrow().get(&key).copied()) { return r; }
        let r = self.table.member(cls, name, n, self.gen, &|a, b| self.is_subclass(a, b));
        M.with(|m| m.borrow_mut().insert(key, r));
        r
    }

    fn visit_table(&mut self, class: ClassId) -> (Rc<[Option<FunId>]>, Rc<[bool]>) {
        type Pair = (Rc<[Option<FunId>]>, Rc<[bool]>);
        thread_local! { static M: RefCell<crate::sem::fx::FxMap<(usize, ClassId, bool), Pair>> = RefCell::new(Default::default()); }
        let key = (self.program as *const Program as usize, class, self.gen == ApiGen::V2);
        if let Some(p) = M.with(|m| m.borrow().get(&key).cloned()) { return p; }
        let p = self.visit_table_slow(class);
        M.with(|m| m.borrow_mut().insert(key, p.clone()));
        p
    }

    fn visit_table_slow(&mut self, class: ClassId) -> (Rc<[Option<FunId>]>, Rc<[bool]>) {
        if let Some(pair) = self.overrides.get(&class) {
            return (pair.0.clone(), pair.1.clone());
        }
        let tbl = visit::table(self.gen);
        let n = tbl.len();
        let mut ov: Vec<Option<FunId>> = vec![None; n];
        let p = self.program;
        for &c in self.lineage(class).iter() {
            for &f in &p.classes[c as usize].methods {
                let fun = &p.funs[f as usize];
                if fun.mods.override_ && fun.params.len() == 1 && fun.receiver.is_none() && !matches!(fun.body, Body::Abstract) {
                    if let Some(m) = visit::by_name(self.gen, p.sym(fun.name)) {
                        ov[m.0 as usize].get_or_insert(f);
                    }
                }
            }
        }
        let mut chain = vec![false; n];
        for i in 0..n {
            let mut cur = i;
            loop {
                if visit::reachable(self.gen, VisitMethod(cur as u16)) && ov[cur].is_some() {
                    chain[i] = true;
                    break;
                }
                match tbl[cur].default {
                    visit::Default::Delegate(d) => cur = d as usize,
                    visit::Default::AcceptChildren | visit::Default::Nothing => break,
                }
            }
        }
        let pair = (Rc::<[Option<FunId>]>::from(ov), Rc::<[bool]>::from(chain));
        self.overrides.insert(class, (pair.0.clone(), pair.1.clone()));
        pair
    }

    pub fn visit_override(&mut self, class: ClassId, m: VisitMethod) -> Option<FunId> {
        let (ov, _) = self.visit_table(class);
        ov.get(m.0 as usize).copied().flatten()
    }

    /// Evaluate one expression in a fresh frame of `slots` slots (tests).
    #[cfg(test)]
    pub(crate) fn eval_in_new_frame(&mut self, e: ExprId, slots: u16) -> Res<Value> {
        let env = self.frame(slots, [None, None], None, None);
        let r = self.eval(&env, e);
        self.release(&env);
        r
    }

    // -----------------------------------------------------------------------------------------
    // Frames
    // -----------------------------------------------------------------------------------------

    fn frame(&mut self, size: u16, this: [Option<Value>; 2], parent: Option<Env>, fun: Option<FunId>) -> Env {
        self.next_frame += 1;
        Rc::new(Frame { slots: RefCell::new(vec![UNINIT; size as usize]), this, parent, id: self.next_frame, fun })
    }

    fn enter(&mut self) -> Res<()> {
        if self.depth >= self.budgets.depth {
            return Err(self.stop(Stop::new(StopKind::Budget(Budget::Depth), format!("{} nested calls", self.depth))));
        }
        self.depth += 1;
        Ok(())
    }

    /// How many references to `env` its own slots hold (closures created over it and stored in
    /// it, directly or as a pending `lazy`): references that die with it.
    fn internal_refs(env: &Env) -> usize {
        let closure_of = |v: &Value| -> bool {
            match v {
                Value::Fun(f) if Rc::strong_count(f) == 1 => matches!(&**f, FunVal::Closure(c) if Rc::ptr_eq(&c.env, env)),
                _ => false,
            }
        };
        env.slots
            .borrow()
            .iter()
            .filter(|v| match v {
                Value::Host(h) if Rc::strong_count(h) == 1 => match h.as_any().downcast_ref::<LazyVal>() {
                    Some(l) => match &*l.state.borrow() {
                        super::value::LazyState::Init(f) => closure_of(f),
                        _ => false,
                    },
                    None => false,
                },
                v => closure_of(v),
            })
            .count()
    }

    /// Whether a closure that outlives the current statement holds `env`.
    fn shared(env: &Env) -> bool {
        Rc::strong_count(env) > 1 && Rc::strong_count(env) > 1 + Self::internal_refs(env)
    }

    /// A frame's function returned: break the cycles its own closures make with it (when nothing
    /// else holds it) and forget its captures.
    fn release(&mut self, env: &Env) {
        self.captured.remove(&env.id);
        if Rc::strong_count(env) == 1 {
            return;
        }
        let internal = Self::internal_refs(env);
        if internal > 0 && Rc::strong_count(env) == 1 + internal {
            env.slots.borrow_mut().clear();
        }
    }

    /// `val x = v` (again, on a loop's next iteration): a closure still alive that captured the
    /// slot would see the new variable, where Kotlin's sees the old one.
    fn declare(&mut self, env: &Env, slot: u16, v: Value) -> Res<()> {
        let fresh = env.slots.borrow().get(slot as usize).is_none_or(is_uninit);
        if !fresh && self.captured.get(&env.id).is_some_and(|s| s.contains(&slot)) && Self::shared(env) {
            return Err(self.stop(Stop::unsupported("a variable declared again while a closure over the previous one is alive")));
        }
        self.set_slot(env, slot, v)
    }

    fn set_slot(&mut self, env: &Env, slot: u16, v: Value) -> Res<()> {
        let mut slots = env.slots.borrow_mut();
        match slots.get_mut(slot as usize) {
            Some(s) => {
                *s = v;
                Ok(())
            }
            None => {
                drop(slots);
                Err(self.stop(Stop::unsupported("a slot outside its frame")))
            }
        }
    }

    fn frame_at<'e>(&self, env: &'e Env, depth: u16) -> Res<&'e Env> {
        let mut f = env;
        for _ in 0..depth {
            match &f.parent {
                Some(p) => f = p,
                None => return Err(self.stop(Stop::unsupported("a variable outside the closure chain"))),
            }
        }
        Ok(f)
    }

    fn read_local(&self, env: &Env, depth: u16, slot: u16) -> Res<Value> {
        let f = self.frame_at(env, depth)?;
        let v = f.slots.borrow().get(slot as usize).cloned();
        match v {
            Some(v) if !is_uninit(&v) => Ok(v),
            _ => Err(self.stop(Stop::unsupported("a local read before it is assigned"))),
        }
    }

    fn this_val(&self, env: &Env, t: ThisRef) -> Res<Value> {
        let f = self.frame_at(env, t.depth)?;
        let i = match t.slot {
            RecvSlot::Dispatch => 0,
            RecvSlot::Extension => 1,
        };
        match &f.this[i] {
            Some(v) => Ok(v.clone()),
            None => Err(self.stop(Stop::unsupported("no receiver for this"))),
        }
    }

    fn this_obj(&self, env: &Env, t: ThisRef) -> Res<Rc<Obj>> {
        match self.this_val(env, t)? {
            Value::Obj(o) => Ok(o),
            _ => Err(self.stop(Stop::unsupported("a field of a value that is not a project instance"))),
        }
    }

    pub(super) fn read_field(&self, o: &Obj, field: u16) -> Res<Value> {
        let v = o.fields.borrow().get(field as usize).cloned();
        match v {
            Some(v) if !is_uninit(&v) => Ok(v),
            Some(_) => {
                let f = self.program.classes.get(o.class as usize).and_then(|c| c.fields.get(field as usize));
                match f {
                    Some(f) if f.lateinit => Err(self.stop(Stop::exception("UninitializedPropertyAccessException", format!("lateinit property {} has not been initialized", self.program.sym(f.name))))),
                    Some(f) => Err(self.stop(Stop::unsupported(format!("property {} read before its initialiser ran", self.program.sym(f.name))))),
                    None => Err(self.stop(Stop::unsupported("a field read before its initialiser ran"))),
                }
            }
            None => Err(self.stop(Stop::unsupported("a field outside its object"))),
        }
    }

    /// The frame of function `f` up the closure chain (the target of a non-local `return`).
    fn fun_frame(&self, env: &Env, f: FunId) -> Res<u32> {
        let mut cur = Some(env);
        while let Some(fr) = cur {
            if fr.fun == Some(f) {
                return Ok(fr.id);
            }
            cur = fr.parent.as_ref();
        }
        Err(self.stop(Stop::unsupported("a return whose function is not running")))
    }

    fn loop_frame(&self, env: &Env, l: LoopRef) -> Res<u32> {
        let mut cur = Some(env);
        while let Some(fr) = cur {
            if fr.fun == Some(l.owner) {
                return Ok(fr.id);
            }
            cur = fr.parent.as_ref();
        }
        let mut cur = Some(env);
        while let Some(fr) = cur {
            if fr.fun.is_none() {
                return Ok(fr.id);
            }
            cur = fr.parent.as_ref();
        }
        Err(self.stop(Stop::unsupported("a break or continue whose loop is not running")))
    }

    /// The closure of local function `f` in the enclosing frames' slots: its environment.
    fn local_env(&self, env: &Env, f: FunId) -> Option<Env> {
        let mut cur = Some(env);
        while let Some(fr) = cur {
            for v in fr.slots.borrow().iter() {
                if let Value::Fun(fv) = v {
                    if let FunVal::Closure(c) = &**fv {
                        if c.fun == f {
                            return Some(c.env.clone());
                        }
                    }
                }
            }
            cur = fr.parent.as_ref();
        }
        None
    }

    /// The nearest enclosing instance of `class` (a member called without a receiver).
    fn implicit_this(&self, env: &Env, class: ClassId) -> Option<Value> {
        let mut cur = Some(env);
        while let Some(fr) = cur {
            for v in fr.this.iter().flatten() {
                if let Value::Obj(o) = v {
                    if self.is_subclass(ClassRef::Project(o.class), ClassRef::Project(class)) {
                        return Some(v.clone());
                    }
                }
            }
            cur = fr.parent.as_ref();
        }
        None
    }

    /// A closure over `env`: remember which of its slots the function reads.
    fn closure(&mut self, env: &Env, fun: FunId) -> Value {
        let free = self.free_slots_of(fun);
        if !free.is_empty() {
            let e = self.captured.entry(env.id).or_default();
            for s in free.iter() {
                if !e.contains(s) {
                    e.push(*s);
                }
            }
        }
        Value::Fun(Rc::new(FunVal::Closure(Closure { fun, env: env.clone() })))
    }

    fn free_slots_of(&mut self, fun: FunId) -> Rc<[u16]> {
        if let Some(s) = self.free_slots.get(&fun) {
            return s.clone();
        }
        let mut out = Vec::new();
        free_slots(self.program, fun, 1, &mut out, 0);
        out.sort_unstable();
        out.dedup();
        let s: Rc<[u16]> = out.into();
        self.free_slots.insert(fun, s.clone());
        s
    }

    fn kstr(&mut self, s: Sym) -> KStr {
        let i = s as usize;
        if self.strs.len() <= i {
            self.strs.resize(self.program.syms.len().max(i + 1), None);
        }
        if let Some(k) = &self.strs[i] {
            return k.clone();
        }
        let k = KStr::new(self.program.sym(s));
        self.strs[i] = Some(k.clone());
        k
    }

    // -----------------------------------------------------------------------------------------
    // Classes
    // -----------------------------------------------------------------------------------------

    /// The class, its project superclasses, then every project interface (breadth first).
    fn lineage(&self, c: ClassId) -> Rc<[ClassId]> {
        if let Some(Some(l)) = self.lineages.borrow().get(c as usize) {
            return l.clone();
        }
        let p = self.program;
        let mut out = Vec::new();
        let mut cur = Some(c);
        while let Some(k) = cur {
            if out.contains(&k) || k as usize >= p.classes.len() {
                break;
            }
            out.push(k);
            cur = match p.classes[k as usize].superclass {
                Some(SuperRef::Project(s)) => Some(s),
                _ => None,
            };
        }
        let mut i = 0;
        while i < out.len() {
            for s in p.classes[out[i] as usize].interfaces.iter() {
                if let SuperRef::Project(x) = s {
                    if !out.contains(x) && (*x as usize) < p.classes.len() {
                        out.push(*x);
                    }
                }
            }
            i += 1;
        }
        let l: Rc<[ClassId]> = out.into();
        if let Some(slot) = self.lineages.borrow_mut().get_mut(c as usize) {
            *slot = Some(l.clone());
        }
        l
    }

    /// The host classes a project class extends or implements.
    fn host_supers(&self, c: ClassId) -> Vec<HostClass> {
        let p = self.program;
        let mut out = Vec::new();
        for &k in self.lineage(c).iter() {
            let cls = &p.classes[k as usize];
            for s in cls.superclass.iter().chain(cls.interfaces.iter()) {
                if let SuperRef::Host(h) = s {
                    out.push(*h);
                }
            }
        }
        out
    }

    fn enum_class(&self, c: ClassId) -> Option<ClassId> {
        let p = self.program;
        let cls = p.classes.get(c as usize)?;
        match cls.kind {
            ClassKind::Enum => Some(c),
            ClassKind::EnumEntry => match cls.superclass {
                Some(SuperRef::Project(s)) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a call with these arguments fits `params` (positional first, then names).
    fn fits(&self, params: &[Param], args: &CallArgs) -> bool {
        let npos = args.iter().take_while(|(n, _)| n.is_none()).count();
        if npos > params.len() {
            return false;
        }
        let mut given = vec![false; params.len()];
        for g in given.iter_mut().take(npos) {
            *g = true;
        }
        for (n, _) in &args[npos..] {
            let Some(n) = n else { return false };
            match params.iter().position(|p| p.name == *n) {
                Some(i) if !given[i] => given[i] = true,
                _ => return false,
            }
        }
        params.iter().zip(given).all(|(p, g)| g || p.default.is_some())
    }

    /// The project method `name` a call with `args` reaches on an instance of `c` (virtual).
    fn find_method(&self, c: ClassId, name: &str, args: &CallArgs) -> Option<FunId> {
        let p = self.program;
        for &k in self.lineage(c).iter() {
            for &f in p.classes[k as usize].methods.iter() {
                let fun = &p.funs[f as usize];
                if fun.receiver.is_none() && !matches!(fun.body, Body::Abstract) && p.sym(fun.name) == name && self.fits(&fun.params, args) {
                    return Some(f);
                }
            }
        }
        None
    }

    fn find_method_from(&self, start: ClassId, name: &str, args: &CallArgs) -> Option<FunId> {
        self.find_method(start, name, args)
    }

    /// `find_method` where Kotlin would choose among candidates by the declared types of the
    /// arguments: the project overloads of one name and arity that declare different parameter
    /// types, or one beside a member of the host class (`report(KtExpression)` and the inherited
    /// `report(Finding)`). The arguments' run-time classes decide; they are subclasses of the
    /// static types, so a candidate the run-time class does not fit cannot be the static choice,
    /// and when exactly one fits it is. A candidate with a parameter type the evaluator does not
    /// know, a null argument, or several fitting candidates stops the rule.
    fn find_overload(&self, recv: &Value, c: ClassId, name: &str, args: &CallArgs) -> Res<Option<FunId>> {
        let p = self.program;
        let mut cands: Vec<FunId> = Vec::new();
        for &k in self.lineage(c).iter() {
            for &f in p.classes[k as usize].methods.iter() {
                let fun = &p.funs[f as usize];
                if fun.receiver.is_none() && !matches!(fun.body, Body::Abstract) && p.sym(fun.name) == name && self.fits(&fun.params, args) {
                    cands.push(f);
                }
            }
        }
        let sig = |f: FunId| p.funs[f as usize].params.iter().map(|q| q.ty).collect::<Vec<_>>();
        let mut distinct: Vec<FunId> = Vec::new();
        for &f in &cands {
            if !distinct.iter().any(|&g| sig(g) == sig(f)) {
                distinct.push(f);
            }
        }
        let host = || self.table.member(self.class_of(recv), name, args.len(), self.gen, &|a, b| self.is_subclass(a, b)).is_some_and(|row| self.table.row(row).owner != Owner::Class(ClassRef::Builtin(BuiltinClass::Any)));
        if distinct.is_empty() || (distinct.len() == 1 && (args.is_empty() || !host())) {
            return Ok(distinct.first().copied());
        }
        let mut fitting = Vec::new();
        for &f in &distinct {
            let fun = &p.funs[f as usize];
            let mut all = true;
            for (i, (aname, v)) in args.iter().enumerate() {
                let param = match aname {
                    None => fun.params.get(i),
                    Some(n) => fun.params.iter().find(|q| q.name == *n),
                };
                let (Some(param), false) = (param, v.is_null()) else {
                    return Err(self.stop(Stop::unsupported(format!("the overloads of {name} cannot be told apart by a null argument"))));
                };
                let Some(ty) = &param.ty else {
                    return Err(self.stop(Stop::unsupported(format!("the overloads of {name} have a parameter type the evaluator does not know"))));
                };
                if !self.is_instance(v, ty) {
                    all = false;
                    break;
                }
            }
            if all {
                fitting.push(f);
            }
        }
        match fitting.len() {
            0 | 1 => Ok(fitting.first().copied()),
            _ => Err(self.stop(Stop::unsupported(format!("several overloads of {name} accept these arguments")))),
        }
    }

    /// The property `name` of a project class (most derived first).
    fn find_prop(&self, c: ClassId, name: &str) -> Option<(ClassId, usize)> {
        let p = self.program;
        for &k in self.lineage(c).iter() {
            if let Some(i) = p.classes[k as usize].props.iter().position(|pr| p.sym(pr.name) == name) {
                return Some((k, i));
            }
        }
        None
    }

    // -----------------------------------------------------------------------------------------
    // Construction
    // -----------------------------------------------------------------------------------------

    pub(super) fn construct_args(&mut self, class: ClassId, args: CallArgs) -> Res<Value> {
        let p = self.program;
        let Some(cls) = p.classes.get(class as usize) else { return Err(self.stop(Stop::unsupported("no such class"))) };
        match cls.kind {
            ClassKind::Interface => return Err(self.stop(Stop::unsupported("an interface constructed"))),
            ClassKind::Object | ClassKind::Companion => return self.object(class),
            _ => {}
        }
        let placed = self.place_params(&cls.ctor_params, args, false)?;
        let obj = Rc::new(Obj { class, fields: RefCell::new(vec![UNINIT; cls.fields.len()]), base: RefCell::new(None), ordinal: None });
        self.init_obj(class, &obj, placed, None)?;
        Ok(Value::Obj(obj))
    }

    /// Run class `c`'s constructor on `obj`: parameters, the superclass's constructor (with
    /// `super_override` instead of `super_args` for an enum entry with a body), then the
    /// initialisers in declaration order.
    pub(super) fn init_obj(&mut self, c: ClassId, obj: &Rc<Obj>, args: Vec<Option<Value>>, super_override: Option<CallArgs>) -> Res<()> {
        let p = self.program;
        let cls = &p.classes[c as usize];
        if cls.init_refused.is_some() {
            return Err(self.stop(Stop::unsupported(format!("a refused constructor of {} was reached", p.sym(cls.name)))));
        }
        self.enter()?;
        let this = Value::Obj(obj.clone());
        let env = self.frame(cls.ctor_frame, [Some(this.clone()), None], None, None);
        let r = self.init_body(c, obj, &this, &env, args, super_override);
        self.depth -= 1;
        self.release(&env);
        r
    }

    fn init_body(&mut self, c: ClassId, obj: &Rc<Obj>, this: &Value, env: &Env, args: Vec<Option<Value>>, super_override: Option<CallArgs>) -> Res<()> {
        let p = self.program;
        let cls = &p.classes[c as usize];
        if let Some(InitStep::Native(n)) = cls.init.first() {
            (n.0)(self, [Some(this.clone()), None], &args)?;
            return Ok(());
        }
        self.bind_params(&cls.ctor_params, env, args, false)?;
        match cls.superclass {
            Some(SuperRef::Project(s)) => {
                let a = match super_override {
                    Some(a) => a,
                    None => self.eval_args(env, &cls.super_args)?,
                };
                let placed = self.place_params(&p.classes[s as usize].ctor_params, a, false)?;
                self.init_obj(s, obj, placed, None)?;
            }
            Some(SuperRef::Host(h)) => {
                let a = self.eval_args(env, &cls.super_args)?;
                self.host_ctor(h, this, a)?;
            }
            None => {}
        }
        for step in cls.init.iter() {
            match step {
                InitStep::Field { field, init } | InitStep::Delegate { field, delegate: init } => {
                    let v = self.eval(env, *init)?;
                    match obj.fields.borrow_mut().get_mut(*field as usize) {
                        Some(f) => *f = v,
                        None => return Err(self.stop(Stop::unsupported("a field outside its object"))),
                    }
                }
                InitStep::Block(b) => {
                    self.eval(env, *b)?;
                }
                InitStep::Native(_) => {}
            }
        }
        Ok(())
    }

    /// The host superclass's constructor row; its `Value::Host` becomes `Obj::base`.
    pub(super) fn host_ctor(&mut self, h: HostClass, this: &Value, args: CallArgs) -> Res<()> {
        let t = self.table;
        let owner = Owner::Class(ClassRef::Host(h));
        let row = t.rows().iter().position(|r| r.owner == owner && r.kind == MemberKind::Constructor && r.gens.has(self.gen) && r.arity.takes(args.len()));
        let Some(row) = row else {
            if args.is_empty() {
                return Ok(());
            }
            return Err(self.stop(Stop::unsupported(format!("no constructor row for {h:?} with {} arguments", args.len()))));
        };
        let v = self.call_row(row as RowId, Some(this.clone()), args, &[])?;
        if let (Value::Host(b), Value::Obj(o)) = (v, this) {
            *o.base.borrow_mut() = Some(b);
        }
        Ok(())
    }

    pub(super) fn enum_entries(&mut self, c: ClassId) -> Res<Rc<[Value]>> {
        let ci = c as usize;
        if let Some(Some(es)) = self.enums.get(ci) {
            return Ok(es.clone());
        }
        let p = self.program;
        let Some(cls) = p.classes.get(ci) else { return Err(self.stop(Stop::unsupported("no such enum"))) };
        if self.enum_init[ci] == Init::Running {
            return Err(self.stop(Stop::unsupported("an enum used during its own initialisation")));
        }
        self.enum_init[ci] = Init::Running;
        let mut out = Vec::with_capacity(cls.entries.len());
        for (i, en) in cls.entries.iter().enumerate() {
            let env = self.frame(0, [None, None], None, None);
            let args = self.eval_args(&env, &en.args)?;
            let target = en.class.unwrap_or(c);
            let fields = p.classes[target as usize].fields.len().max(cls.fields.len());
            let obj = Rc::new(Obj { class: target, fields: RefCell::new(vec![UNINIT; fields]), base: RefCell::new(None), ordinal: Some(i as u32) });
            if target == c {
                let placed = self.place_params(&cls.ctor_params, args, false)?;
                self.init_obj(c, &obj, placed, None)?;
            } else {
                let sub = &p.classes[target as usize];
                let over = if sub.super_args.is_empty() { Some(args) } else { None };
                self.init_obj(target, &obj, Vec::new(), over)?;
            }
            out.push(Value::Obj(obj));
        }
        let es: Rc<[Value]> = out.into();
        self.enums[ci] = Some(es.clone());
        self.enum_init[ci] = Init::Done;
        self.root_done(Root::Enum(c));
        Ok(es)
    }

    /// `entries`, `values()`, `valueOf(name)` of a project enum.
    pub(super) fn enum_static(&mut self, c: ClassId, name: &str, args: &CallArgs) -> Res<Option<Value>> {
        match (name, args.len()) {
            ("entries", 0) | ("values", 0) => {
                let es = self.enum_entries(c)?;
                Ok(Some(Value::list(es.to_vec())))
            }
            ("valueOf", 1) => {
                let Value::Str(s) = &args[0].1 else { return Ok(None) };
                let es = self.enum_entries(c)?;
                let p = self.program;
                for e in es.iter() {
                    if let Value::Obj(o) = e {
                        let n = o.ordinal.and_then(|i| p.classes[c as usize].entries.get(i as usize)).map(|en| p.sym(en.name));
                        if n.is_some() && n == s.as_str() {
                            return Ok(Some(e.clone()));
                        }
                    }
                }
                Err(self.stop(Stop::exception("IllegalArgumentException", format!("No enum constant {}", s.to_string_lossy()))))
            }
            _ => Ok(None),
        }
    }

    fn enum_name(&self, o: &Obj) -> Option<&'a str> {
        let p = self.program;
        let e = self.enum_class(o.class)?;
        let en = p.classes[e as usize].entries.get(o.ordinal? as usize)?;
        Some(p.sym(en.name))
    }

    // -----------------------------------------------------------------------------------------
    // Calls
    // -----------------------------------------------------------------------------------------

    /// Place call arguments on `params`: positional first, then by name; a lambda ignores
    /// arguments it declares no parameter for.
    pub(super) fn place_params(&self, params: &[Param], args: CallArgs, lambda: bool) -> Res<Vec<Option<Value>>> {
        let mut out: Vec<Option<Value>> = vec![None; params.len()];
        let (count, mut named) = (args.len(), false);
        for (k, (name, v)) in args.into_iter().enumerate() {
            match name {
                None => {
                    let next = positional_slot(k, count, named, &v, params.len());
                    if next >= out.len() {
                        if lambda {
                            continue;
                        }
                        return Err(self.stop(Stop::unsupported("more arguments than parameters")));
                    }
                    out[next] = Some(v);
                }
                Some(n) => match params.iter().position(|p| p.name == n) {
                    Some(i) => {
                        named = true;
                        out[i] = Some(v)
                    }
                    None => return Err(self.stop(Stop::unsupported(format!("no parameter {}", self.program.sym(n))))),
                },
            }
        }
        Ok(out)
    }

    fn bind_params(&mut self, params: &[Param], env: &Env, args: Vec<Option<Value>>, lambda: bool) -> Res<()> {
        let mut args = args.into_iter();
        for prm in params.iter() {
            let v = match args.next().flatten() {
                Some(v) => v,
                None => match prm.default {
                    Some(d) => self.eval(env, d)?,
                    // Lowering gives a lambda without a parameter list the implicit `it` unless
                    // it knows the lambda is called with none; Kotlin calls a `() -> T` lambda
                    // with none, and then its body does not read `it` (the slot stays unset: a
                    // read would stop).
                    None if lambda && prm.destructure.is_none() && self.program.sym(prm.name) == "it" => continue,
                    None => return Err(self.stop(Stop::unsupported(format!("no argument for {}", self.program.sym(prm.name))))),
                },
            };
            match &prm.destructure {
                Some(b) => {
                    self.set_slot(env, prm.slot, v.clone())?;
                    self.bind(env, b, v)?;
                }
                None => self.set_slot(env, prm.slot, v)?,
            }
        }
        Ok(())
    }

    /// Call project function `fun` with placed arguments, in a new frame under `parent`.
    fn invoke_fun(&mut self, fun: FunId, this: [Option<Value>; 2], parent: Option<Env>, args: Vec<Option<Value>>) -> Res<Value> {
        let p = self.program;
        let Some(f) = p.funs.get(fun as usize) else { return Err(self.stop(Stop::unsupported("no such function"))) };
        let body = match f.body {
            Body::Expr(b) => b,
            Body::Abstract => return Err(self.stop(Stop::unsupported(format!("abstract {} called", p.sym(f.name))))),
            Body::Refused(_) => return Err(self.stop(Stop::unsupported(format!("refused {} reached", p.sym(f.name))))),
            Body::Native(n) => {
                self.enter()?;
                let r = (n.0)(self, this, &args);
                self.depth -= 1;
                return r;
            }
        };
        self.enter()?;
        let env = self.frame(f.frame_size, this, parent, Some(fun));
        let lambda = f.kind == FunKind::Lambda;
        let r = match self.bind_params(&f.params, &env, args, lambda) {
            Ok(()) => self.eval(&env, body),
            Err(u) => Err(u),
        };
        self.depth -= 1;
        self.release(&env);
        match r {
            Ok(v) => Ok(if !lambda && matches!(p.expr(body), Expr::Block(_)) { Value::Unit } else { v }),
            Err(Unwind::Return { frame, value }) if frame == env.id => Ok(value),
            Err(u) => Err(u),
        }
    }

    /// Call a function value, with a receiver for a lambda with receiver.
    fn invoke_value(&mut self, f: &Value, recv: Option<Value>, args: &[Value]) -> Res<Value> {
        let fv = match f {
            Value::Fun(fv) => fv.clone(),
            Value::Obj(_) => {
                let mut a = positional(args);
                if let Some(r) = recv {
                    a.insert(0, (None, r));
                }
                return self.member_call(f.clone(), "invoke", a, &[]);
            }
            _ => return Err(self.stop(Stop::unsupported("a call of a value that is not a function"))),
        };
        match &*fv {
            FunVal::Closure(c) => {
                let p = self.program;
                let fun = &p.funs[c.fun as usize];
                match fun.kind {
                    FunKind::Lambda | FunKind::Anonymous => {
                        let placed = self.place_params(&fun.params, positional(args), true)?;
                        self.invoke_fun(c.fun, [None, recv], Some(c.env.clone()), placed)
                    }
                    _ => {
                        let mut rest: Vec<Value> = args.to_vec();
                        let mut first = || -> Option<Value> { recv.clone().or_else(|| if rest.is_empty() { None } else { Some(rest.remove(0)) }) };
                        let this = if fun.receiver.is_some() {
                            [None, first()]
                        } else if fun.owner.is_some() && fun.kind == FunKind::Member {
                            [first(), None]
                        } else {
                            [None, None]
                        };
                        let placed = self.place_params(&fun.params, positional(&rest), false)?;
                        let parent = if fun.kind == FunKind::Local { Some(c.env.clone()) } else { None };
                        self.invoke_fun(c.fun, this, parent, placed)
                    }
                }
            }
            FunVal::Builtin { id, bound } => {
                let row = self.table.row(*id);
                let mut rest: Vec<Value> = args.to_vec();
                let r = match (bound, recv) {
                    (Some(b), _) => Some(b.clone()),
                    (None, Some(r)) => Some(r),
                    (None, None) if matches!(row.owner, Owner::Class(_)) && !matches!(row.kind, MemberKind::Constructor | MemberKind::Static | MemberKind::Constant) && !rest.is_empty() => Some(rest.remove(0)),
                    _ => None,
                };
                self.call_row(*id, r, positional(&rest), &[])
            }
            FunVal::Member { name, bound } => {
                let mut rest: Vec<Value> = args.to_vec();
                let r = match (bound, recv) {
                    (Some(b), _) => b.clone(),
                    (None, Some(r)) => r,
                    (None, None) if !rest.is_empty() => rest.remove(0),
                    _ => return Err(self.stop(Stop::unsupported("a member reference called without a receiver"))),
                };
                let name = self.program.sym(*name);
                if r.is_null() {
                    return Err(self.stop(Stop::exception("NullPointerException", format!("{name} on null"))));
                }
                if rest.is_empty() && !self.has_method(&r, name, 0) {
                    return self.get_member_val(r, name);
                }
                self.member_call(r, name, positional(&rest), &[])
            }
            FunVal::Ctor(c) => self.construct(*c, args),
            FunVal::Native { f, .. } => f(self, recv, args),
        }
    }

    /// Whether a value has a callable member `name` of that arity (project or row).
    pub(super) fn has_method(&self, v: &Value, name: &str, n: usize) -> bool {
        let args: CallArgs = vec![(None, Value::Unit); n];
        if let Value::Obj(o) = v {
            if self.find_method(o.class, name, &args).is_some() {
                return true;
            }
        }
        self.table.member(self.class_of(v), name, n, self.gen, &|a, b| self.is_subclass(a, b)).is_some_and(|r| self.table.row(r).kind != MemberKind::Property)
    }

    /// Whether a value has a property `name` (project or row).
    pub(super) fn has_prop(&self, v: &Value, name: &str) -> bool {
        if let Value::Obj(o) = v {
            if self.find_prop(o.class, name).is_some() {
                return true;
            }
        }
        self.table.member(self.class_of(v), name, 0, self.gen, &|a, b| self.is_subclass(a, b)).is_some()
    }

    pub(super) fn call_row(&mut self, id: RowId, recv: Option<Value>, args: CallArgs, type_args: &[Ty]) -> Res<Value> {
        let t = self.table;
        let row = t.row(id);
        // Only a proven row runs, whatever admission decided: a receiver class lowering inferred
        // too narrowly must never reach a row that is pending or refused.
        match &row.status {
            RowStatus::Verified => {}
            RowStatus::Unverified => return Err(self.stop(Stop::unsupported(format!("{} is not verified (pending)", row_owner_name(row))))),
            RowStatus::Refused(k) => return Err(self.stop(Stop::unsupported(format!("{} is refused ({})", row_owner_name(row), k.id())))),
        }
        let mut placed: Vec<Option<Value>> = Vec::with_capacity(args.len().max(row.params.len()));
        let (count, mut named) = (args.len(), false);
        for (k, (name, v)) in args.into_iter().enumerate() {
            let i = match name {
                None => positional_slot(k, count, named, &v, row.params.len()),
                Some(n) => {
                    named = true;
                    let n = self.program.sym(n);
                    match row.params.iter().position(|p| *p == n) {
                        Some(i) => i,
                        None => return Err(self.stop(Stop::unsupported(format!("{} has no parameter {n}", row.name)))),
                    }
                }
            };
            if placed.len() <= i {
                placed.resize(i + 1, None);
            }
            placed[i] = Some(v);
        }
        let at = self.pos;
        let r = (row.f)(self, Args { recv, args: &placed, type_args, at, data: row.data });
        self.pos = at;
        r
    }

    /// `recv.name(args)`, dispatched on the run-time class.
    pub(super) fn member_call(&mut self, recv: Value, name: &str, args: CallArgs, type_args: &[Ty]) -> Res<Value> {
        if let Value::Obj(o) = &recv {
            if let Some(f) = self.find_overload(&recv, o.class, name, &args)? {
                let placed = self.place_params(&self.program.funs[f as usize].params, args, false)?;
                return self.invoke_fun(f, [Some(recv.clone()), None], None, placed);
            }
            if let Some(v) = self.obj_native(&recv, o, name, &args)? {
                return Ok(v);
            }
            if let Some(m) = visit::by_name(self.gen, name) {
                if let [(None, Value::Psi(n))] = args.as_slice() {
                    let hosts = self.host_supers(o.class);
                    if hosts.iter().any(|h| matches!(h, HostClass::Rule | HostClass::BaseRule | HostClass::Visitor)) {
                        let n = *n;
                        self.default_visit(m, n, &recv)?;
                        return Ok(Value::Unit);
                    }
                }
            }
        }
        if let Value::Fun(_) = &recv {
            if name == "invoke" {
                let a: Vec<Value> = args.into_iter().map(|(_, v)| v).collect();
                return self.invoke_value(&recv, None, &a);
            }
        }
        let cls = self.class_of(&recv);
        let n = args.len();
        let t = self.table;
        if let Some(row) = self.row_for(cls, name, n) {
            return self.call_row(row, Some(recv), args, type_args);
        }
        if let Some(v) = self.any_native(&recv, name, &args)? {
            return Ok(v);
        }
        let cn = self.class_name(cls);
        Err(self.stop(Stop::unsupported(format!("no member {cn}.{name} with {n} arguments"))))
    }

    /// Members the evaluator answers for project instances: data classes' `copy` /
    /// `componentN`, enums' `compareTo`.
    fn obj_native(&mut self, recv: &Value, o: &Rc<Obj>, name: &str, args: &CallArgs) -> Res<Option<Value>> {
        let p = self.program;
        let cls = &p.classes[o.class as usize];
        if cls.data {
            if name == "copy" {
                let mut a: Vec<Option<Value>> = vec![None; cls.ctor_params.len()];
                let mut next = 0;
                for (n, v) in args.iter() {
                    let i = match n {
                        None => {
                            next += 1;
                            next - 1
                        }
                        Some(n) => match cls.ctor_params.iter().position(|pr| pr.name == *n) {
                            Some(i) => i,
                            None => return Ok(None),
                        },
                    };
                    if i >= a.len() {
                        return Ok(None);
                    }
                    a[i] = Some(v.clone());
                }
                for (i, pr) in cls.ctor_params.iter().enumerate() {
                    if a[i].is_none() {
                        let pn = p.sym(pr.name);
                        a[i] = Some(self.get_member_val(recv.clone(), pn)?);
                    }
                }
                let a: CallArgs = a.into_iter().map(|v| (None, v.unwrap_or(Value::Null))).collect();
                return self.construct_args(o.class, a).map(Some);
            }
            if let Some(n) = name.strip_prefix("component").and_then(|n| n.parse::<usize>().ok()) {
                if args.is_empty() && n >= 1 && n <= cls.ctor_params.len() {
                    let pn = p.sym(cls.ctor_params[n - 1].name);
                    return self.get_member_val(recv.clone(), pn).map(Some);
                }
            }
        }
        if o.ordinal.is_some() && name == "compareTo" && args.len() == 1 {
            if let Value::Obj(b) = &args[0].1 {
                if let (Some(x), Some(y)) = (o.ordinal, b.ordinal) {
                    return Ok(Some(Value::Int(x as i32 - y as i32)));
                }
            }
        }
        Ok(None)
    }

    /// Members every value has, when neither the project nor the table answers.
    fn any_native(&mut self, recv: &Value, name: &str, args: &CallArgs) -> Res<Option<Value>> {
        match (name, args.len()) {
            ("toString", 0) => Ok(Some(Value::Str(self.to_kstring(recv)?))),
            ("equals", 1) => Ok(Some(Value::Bool(self.equals(recv, &args[0].1)?))),
            ("hashCode", 0) => match self.java_hash(recv)? {
                (h, true) => Ok(Some(Value::Int(h))),
                (_, false) => Err(self.stop(Stop::unsupported("hashCode of an identity object"))),
            },
            ("compareTo", 1) => {
                let b = &args[0].1;
                let r = match (recv, b) {
                    // `String.compareTo` is Java's (a difference); `Char.compareTo` compiles to
                    // `Intrinsics.compare` (-1, 0, 1), as do the numbers'.
                    (Value::Str(x), Value::Str(y)) => java_string_compare(x, y),
                    _ => match self.compare(recv, b)? {
                        Ordering::Less => -1,
                        Ordering::Equal => 0,
                        Ordering::Greater => 1,
                    },
                };
                Ok(Some(Value::Int(r)))
            }
            (n, 0) if n.starts_with("component") => match n["component".len()..].parse::<usize>() {
                Ok(i) if i >= 1 => self.native_component(recv, i),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    fn native_component(&mut self, v: &Value, n: usize) -> Res<Option<Value>> {
        Ok(match (v, n) {
            (Value::Pair(p), 1) => Some(p.0.clone()),
            (Value::Pair(p), 2) => Some(p.1.clone()),
            (Value::Triple(t), 1) => Some(t.0.clone()),
            (Value::Triple(t), 2) => Some(t.1.clone()),
            (Value::Triple(t), 3) => Some(t.2.clone()),
            (Value::List(l), n) => {
                let l = l.borrow();
                match l.items.get(n - 1) {
                    Some(v) => Some(v.clone()),
                    None => {
                        let len = l.items.len();
                        drop(l);
                        return Err(self.stop(Stop::exception("IndexOutOfBoundsException", format!("Index {} out of bounds for length {len}", n - 1))));
                    }
                }
            }
            (Value::Host(_), _) => {
                if let Some(e) = host_as::<EntryVal>(v) {
                    match n {
                        1 => Some(e.key.clone()),
                        2 => Some(e.value.clone()),
                        _ => None,
                    }
                } else if let Some(e) = host_as::<IndexedVal>(v) {
                    match n {
                        1 => Some(Value::Int(e.index)),
                        2 => Some(e.value.clone()),
                        _ => None,
                    }
                } else {
                    None
                }
            }
            _ => None,
        })
    }

    /// `componentN()` for destructuring.
    pub(super) fn component(&mut self, v: &Value, n: usize) -> Res<Value> {
        let name = format!("component{n}");
        if let Value::Obj(_) = v {
            return self.member_call(v.clone(), &name, Vec::new(), &[]);
        }
        if let Some(x) = self.native_component(v, n)? {
            return Ok(x);
        }
        self.member_call(v.clone(), &name, Vec::new(), &[])
    }

    /// `recv.name` (a property), dispatched on the run-time class.
    pub(super) fn get_member_val(&mut self, recv: Value, name: &str) -> Res<Value> {
        if let Value::Obj(o) = &recv {
            if let Some((k, i)) = self.find_prop(o.class, name) {
                return self.read_prop(&recv, o, k, i);
            }
            if o.ordinal.is_some() {
                match name {
                    "name" => {
                        if let Some(n) = self.enum_name(o) {
                            return Ok(Value::str(n));
                        }
                    }
                    "ordinal" => return Ok(Value::Int(o.ordinal.unwrap_or(0) as i32)),
                    _ => {}
                }
            }
        }
        let cls = self.class_of(&recv);
        let t = self.table;
        if let Some(row) = self.row_for(cls, name, 0) {
            return self.call_row(row, Some(recv), Vec::new(), &[]);
        }
        let native = match (&recv, name) {
            (Value::Pair(p), "first") => Some(p.0.clone()),
            (Value::Pair(p), "second") => Some(p.1.clone()),
            (Value::Triple(t), "first") => Some(t.0.clone()),
            (Value::Triple(t), "second") => Some(t.1.clone()),
            (Value::Triple(t), "third") => Some(t.2.clone()),
            (Value::Host(_), "key") => host_as::<EntryVal>(&recv).map(|e| e.key.clone()),
            (Value::Host(_), "value") => host_as::<EntryVal>(&recv).map(|e| e.value.clone()).or_else(|| host_as::<IndexedVal>(&recv).map(|e| e.value.clone())),
            (Value::Host(_), "index") => host_as::<IndexedVal>(&recv).map(|e| Value::Int(e.index)),
            _ => None,
        };
        if let Some(v) = native {
            return Ok(v);
        }
        let cn = self.class_name(cls);
        Err(self.stop(Stop::unsupported(format!("no property {cn}.{name}"))))
    }

    fn read_prop(&mut self, recv: &Value, o: &Rc<Obj>, class: ClassId, i: usize) -> Res<Value> {
        let p = self.program;
        let prop = &p.classes[class as usize].props[i];
        if prop.delegated {
            let Some(f) = prop.field else { return Err(self.stop(Stop::unsupported("a delegated property without a field"))) };
            let d = self.read_field(o, f)?;
            let name = p.sym(prop.name).to_string();
            return self.delegate_get(&d, recv.clone(), &name);
        }
        if let Some(g) = prop.getter {
            return self.invoke_fun(g, [Some(recv.clone()), None], None, Vec::new());
        }
        match prop.field {
            Some(f) => self.read_field(o, f),
            None => Err(self.stop(Stop::unsupported("a property without a getter or field"))),
        }
    }

    pub(super) fn set_member_val(&mut self, recv: Value, name: Sym, v: Value) -> Res<()> {
        let p = self.program;
        let n = p.sym(name);
        if recv.is_null() {
            return Err(self.stop(Stop::exception("NullPointerException", format!("set {n} on null"))));
        }
        if let Value::Obj(o) = &recv {
            if let Some((k, i)) = self.find_prop(o.class, n) {
                let prop = &p.classes[k as usize].props[i];
                if prop.delegated {
                    let Some(f) = prop.field else { return Err(self.stop(Stop::unsupported("a delegated property without a field"))) };
                    let d = self.read_field(o, f)?;
                    self.member_call(d, "setValue", vec![(None, recv.clone()), (None, Value::str(n)), (None, v)], &[])?;
                    return Ok(());
                }
                if let Some(s) = prop.setter {
                    self.invoke_fun(s, [Some(recv.clone()), None], None, vec![Some(v)])?;
                    return Ok(());
                }
                if let Some(f) = prop.field {
                    if let Some(slot) = o.fields.borrow_mut().get_mut(f as usize) {
                        *slot = v;
                        return Ok(());
                    }
                }
            }
        }
        Err(self.stop(Stop::unsupported(format!("no settable property {n}"))))
    }

    pub(super) fn delegate_get(&mut self, d: &Value, this_ref: Value, name: &str) -> Res<Value> {
        if let Value::Host(h) = d {
            if let Some(l) = h.as_any().downcast_ref::<LazyVal>() {
                return l.get(self);
            }
        }
        self.member_call(d.clone(), "getValue", vec![(None, this_ref), (None, Value::str(name))], &[])
    }

    /// `super.name(args)` from the frame `this` names: non-virtual, from the superclass of the
    /// class whose member that frame runs; the host base's member when no project class has it.
    pub(super) fn super_call(&mut self, env: &Env, this: ThisRef, qualifier: Option<ClassRef>, name: &str, args: CallArgs, type_args: &[Ty], prop: bool) -> Res<Value> {
        let p = self.program;
        let recv = self.this_val(env, this)?;
        let frame = self.frame_at(env, this.depth)?;
        let owner = frame.fun.and_then(|f| p.funs[f as usize].owner);
        let (start, host) = match qualifier {
            Some(ClassRef::Project(q)) => (Some(q), None),
            Some(ClassRef::Host(h)) => (None, Some(h)),
            Some(_) => (None, None),
            None => match owner.and_then(|c| p.classes[c as usize].superclass) {
                Some(SuperRef::Project(s)) => (Some(s), None),
                Some(SuperRef::Host(h)) => (None, Some(h)),
                None => (None, None),
            },
        };
        if let (Some(s), Value::Obj(o)) = (start, &recv) {
            if prop {
                if let Some((k, i)) = self.find_prop(s, name) {
                    let o = o.clone();
                    return self.read_prop(&recv, &o, k, i);
                }
            } else if let Some(f) = self.find_method_from(s, name, &args) {
                let placed = self.place_params(&p.funs[f as usize].params, args, false)?;
                return self.invoke_fun(f, [Some(recv.clone()), None], None, placed);
            }
        }
        let host = host.or_else(|| start.and_then(|s| self.host_supers(s).first().copied()));
        if !prop {
            if let (Some(m), [(None, Value::Psi(n))]) = (visit::by_name(self.gen, name), args.as_slice()) {
                let n = *n;
                self.default_visit(m, n, &recv)?;
                return Ok(Value::Unit);
            }
        }
        if let Some(h) = host {
            let t = self.table;
            if let Some(row) = t.member(ClassRef::Host(h), name, args.len(), self.gen, &|a, b| self.is_subclass(a, b)) {
                return self.call_row(row, Some(recv), args, type_args);
            }
        }
        match (name, args.len()) {
            ("toString", 0) | ("equals", 1) | ("hashCode", 0) => Err(self.stop(Stop::unsupported(format!("super.{name} of Any (identity)")))),
            _ => Err(self.stop(Stop::unsupported(format!("no super member {name}")))),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Expressions
    // -----------------------------------------------------------------------------------------

    fn eval(&mut self, env: &Env, e: ExprId) -> Res<Value> {
        self.steps += 1;
        let p = self.program;
        let Some(node) = p.exprs.get(e as usize) else { return Err(self.stop(Stop::unsupported("no such expression"))) };
        self.pos = node.pos;
        if self.steps > self.budgets.steps {
            return Err(self.stop(Stop::new(StopKind::Budget(Budget::Steps), "")));
        }
        if let Some(c) = admit::construct_of(p, &node.expr) {
            if !admit::construct_verified(c) {
                return Err(self.stop(Stop::unsupported(format!("{c:?} is not a verified language construct"))));
            }
        }
        match &node.expr {
            Expr::Lit(l) => Ok(match l {
                Lit::Int(i) => Value::Int(*i),
                Lit::Long(l) => Value::Long(*l),
                Lit::Double(d) => Value::Double(*d),
                Lit::Bool(b) => Value::Bool(*b),
                Lit::Char(c) => Value::Char(*c),
                Lit::Str(s) => Value::Str(self.kstr(*s)),
                Lit::Null => Value::Null,
                Lit::Unit => Value::Unit,
            }),
            Expr::Template(parts) => self.eval_template(env, parts),
            Expr::Local(v) => self.read_local(env, v.depth, v.slot),
            Expr::Let { slot, init, delegated: _ } => {
                let v = match init {
                    Some(i) => self.eval(env, *i)?,
                    None => UNINIT,
                };
                self.declare(env, *slot, v)?;
                Ok(Value::Unit)
            }
            Expr::DelegatedLocal(v) => {
                let d = self.read_local(env, v.depth, v.slot)?;
                self.delegate_get(&d, Value::Null, "")
            }
            Expr::Destructure { binding, init } => {
                let v = self.eval(env, *init)?;
                self.bind(env, binding, v)?;
                Ok(Value::Unit)
            }
            Expr::LocalFun { slot, fun } => {
                let c = self.closure(env, *fun);
                self.declare(env, *slot, c)?;
                Ok(Value::Unit)
            }
            Expr::Assign { target, value } => {
                let place = self.place(env, target)?;
                let v = self.eval(env, *value)?;
                self.pos = node.pos;
                self.store(place, v)?;
                Ok(Value::Unit)
            }
            Expr::AugAssign { target, op, value, mode } => self.eval_aug(env, node.pos, target, *op, *value, *mode),
            Expr::IncDec { target, delta, prefix } => self.eval_incdec(env, node.pos, target, *delta, *prefix),
            Expr::This(t) => self.this_val(env, *t),
            Expr::Field { this, field } => {
                let o = self.this_obj(env, *this)?;
                self.read_field(&o, *field)
            }
            Expr::Get { recv, name, safe } => self.eval_get(env, node.pos, recv, *name, *safe),
            Expr::Global(g) => self.global(*g),
            Expr::Object(c) => self.object(*c),
            Expr::EnumEntry { class, ordinal } => {
                let es = self.enum_entries(*class)?;
                match es.get(*ordinal as usize) {
                    Some(v) => Ok(v.clone()),
                    None => Err(self.stop(Stop::unsupported("no such enum entry"))),
                }
            }
            Expr::Constant(row) => self.call_row(*row, None, Vec::new(), &[]),
            Expr::Call { callee, recv, safe, args, type_args } => self.eval_call(env, node.pos, callee, recv, *safe, args, type_args),
            Expr::Lambda(f) => Ok(self.closure(env, *f)),
            Expr::CallableRef(t) => self.callable_ref(env, t),
            Expr::Block(items) => {
                let mut v = Value::Unit;
                for x in items.iter() {
                    v = self.eval(env, *x)?;
                }
                Ok(v)
            }
            Expr::If { cond, then, els } => {
                if self.eval_bool(env, *cond)? {
                    self.eval(env, *then)
                } else if let Some(x) = els {
                    self.eval(env, *x)
                } else {
                    Ok(Value::Unit)
                }
            }
            Expr::When(w) => self.eval_when(env, w),
            Expr::For { binding, iter, body, id } => self.eval_for(env, binding, *iter, *body, *id),
            Expr::While { cond, body, do_while, id } => self.eval_while(env, *cond, *body, *do_while, *id),
            Expr::Break(l) => {
                let frame = self.loop_frame(env, *l)?;
                Err(Unwind::Break { frame, id: l.id })
            }
            Expr::Continue(l) => {
                let frame = self.loop_frame(env, *l)?;
                Err(Unwind::Continue { frame, id: l.id })
            }
            Expr::Return { target, value } => {
                let v = match value {
                    Some(x) => self.eval(env, *x)?,
                    None => Value::Unit,
                };
                let (ReturnTarget::Fun(f) | ReturnTarget::Lambda(f)) = *target;
                self.pos = node.pos;
                let frame = self.fun_frame(env, f)?;
                Err(Unwind::Return { frame, value: v })
            }
            Expr::Throw(x) => {
                let v = self.eval(env, *x)?;
                self.pos = node.pos;
                Err(self.throw_stop(&v))
            }
            Expr::Binary { op, l, r } => {
                let a = self.eval(env, *l)?;
                let b = self.eval(env, *r)?;
                self.pos = node.pos;
                self.binop(*op, a, b)
            }
            Expr::Logic { and, l, r } => {
                let a = self.eval_bool(env, *l)?;
                if a != *and {
                    return Ok(Value::Bool(a));
                }
                Ok(Value::Bool(self.eval_bool(env, *r)?))
            }
            Expr::Unary { op, e } => {
                let v = self.eval(env, *e)?;
                self.pos = node.pos;
                self.unop(*op, v)
            }
            Expr::Elvis { l, r } => {
                let v = self.eval(env, *l)?;
                if v.is_null() {
                    self.eval(env, *r)
                } else {
                    Ok(v)
                }
            }
            Expr::NotNull(x) => {
                let v = self.eval(env, *x)?;
                if v.is_null() {
                    self.pos = node.pos;
                    return Err(self.stop(Stop::exception("NullPointerException", "!! on null")));
                }
                Ok(v)
            }
            Expr::Is { e, ty, negated } => {
                let v = self.eval(env, *e)?;
                self.pos = node.pos;
                Ok(Value::Bool(self.is_check(&v, ty)? != *negated))
            }
            Expr::As { e, ty, safe } => {
                let v = self.eval(env, *e)?;
                self.pos = node.pos;
                self.eval_as(v, ty, *safe)
            }
            Expr::Index { recv, index } => {
                let r = self.eval(env, *recv)?;
                let mut idx = Vec::with_capacity(index.len());
                for i in index.iter() {
                    idx.push(self.eval(env, *i)?);
                }
                self.pos = node.pos;
                self.index_get(r, idx)
            }
        }
    }

    /// A safe let whose only expression is a string literal or template has a String?
    /// result. Inspect the body without executing it, even when its receiver was null.
    /// Do not guess for other bodies: orEmpty also exists on nullable collections.
    pub(super) fn string_let(&self, e: ExprId) -> bool {
        let p = self.program;
        let Expr::Call { callee: Callee::Method(name), safe: true, args, type_args, .. } = p.expr(e) else { return false };
        if p.sym(*name) != "let" || args.len() != 1 || !type_args.is_empty() || !self.let_is_stdlib(*name) {
            return false;
        }
        let Expr::Lambda(f) = p.expr(args[0].value) else { return false };
        let Body::Expr(body) = p.funs[*f as usize].body else { return false };
        let result = match p.expr(body) {
            Expr::Block(items) if items.len() == 1 => p.expr(items[0]),
            expr => expr,
        };
        matches!(result, Expr::Lit(Lit::Str(_)) | Expr::Template(_))
    }

    /// Whether a `let` call can only be the standard library's: the module declares no function
    /// or property of that name. A member, an extension or a local `let` is chosen before it and has
    /// its own result type (a member `let` returning a `List` makes `orEmpty()` an empty list).
    fn let_is_stdlib(&self, let_: Sym) -> bool {
        let p = self.program;
        !p.funs.iter().any(|f| f.name == let_ && !matches!(f.kind, FunKind::Lambda | FunKind::Anonymous))
            && !p.classes.iter().any(|c| c.props.iter().any(|q| q.name == let_) || c.fields.iter().any(|q| q.name == let_))
            && !p.globals.iter().any(|g| g.name == let_)
    }

    /// Whether `e` is `x.name` on a local or `this` that holds a PSI element: PSI's `getName()`
    /// is `String?` (a `String` is what `orEmpty` makes of a null). A null of any other origin
    /// has no static type here (`String?` or `List?`).
    fn psi_name_member(&mut self, env: &Env, e: ExprId) -> Res<bool> {
        let p = self.program;
        let Expr::Get { recv: Recv::Expr(r), name, safe: false } = p.expr(e) else { return Ok(false) };
        if p.sym(*name) != "name" || !matches!(p.expr(*r), Expr::Local(_) | Expr::This(_)) {
            return Ok(false);
        }
        Ok(matches!(self.eval(env, *r)?, Value::Psi(_)))
    }

    fn eval_bool(&mut self, env: &Env, e: ExprId) -> Res<bool> {
        match self.eval(env, e)? {
            Value::Bool(b) => Ok(b),
            _ => Err(self.stop(Stop::unsupported("a condition that is not a Boolean"))),
        }
    }

    #[inline(never)]
    fn eval_template(&mut self, env: &Env, parts: &[TemplatePart]) -> Res<Value> {
        let mut out: Vec<KStr> = Vec::with_capacity(parts.len());
        for part in parts {
            out.push(match part {
                TemplatePart::Str(s) => self.kstr(*s),
                TemplatePart::Expr(x) => {
                    let v = self.eval(env, *x)?;
                    self.to_kstring(&v)?
                }
            });
        }
        let len: usize = out.iter().map(|s| s.len() as usize).sum();
        check_size(self, len)?;
        if out.iter().all(|s| s.as_str().is_some()) {
            let mut s = String::new();
            for k in &out {
                s.push_str(k.as_str().unwrap_or(""));
            }
            return Ok(Value::Str(KStr::new(&s)));
        }
        let mut u: Vec<u16> = Vec::with_capacity(len);
        for k in &out {
            u.extend_from_slice(&k.units());
        }
        Ok(Value::Str(KStr::from_units(&u)))
    }

    #[inline(never)]
    fn eval_args(&mut self, env: &Env, args: &[Arg]) -> Res<CallArgs> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            if a.spread {
                return Err(self.stop(Stop::unsupported("a spread argument")));
            }
            let v = self.eval(env, a.value)?;
            out.push((a.name, v));
        }
        Ok(out)
    }

    /// A receiver's value (`Recv::Implicit` and `Recv::Super` are resolved by their callers).
    fn recv_value(&mut self, env: &Env, recv: &Recv) -> Res<Option<Value>> {
        Ok(match recv {
            Recv::None => None,
            Recv::Expr(x) => Some(self.eval(env, *x)?),
            Recv::This(t) => Some(self.this_val(env, *t)?),
            Recv::Object(c) => Some(self.object(*c)?),
            Recv::Static(_) => None,
            Recv::Implicit(ts) => match ts.first() {
                Some(t) => Some(self.this_val(env, *t)?),
                None => None,
            },
            Recv::Super { this, .. } => Some(self.this_val(env, *this)?),
        })
    }

    fn is_enum_class(&self, c: ClassId) -> bool {
        self.program.classes.get(c as usize).is_some_and(|k| k.kind == ClassKind::Enum)
    }

    #[inline(never)]
    fn eval_get(&mut self, env: &Env, at: Pos, recv: &Recv, name: Sym, safe: bool) -> Res<Value> {
        let p = self.program;
        let n = p.sym(name);
        match recv {
            Recv::Object(c) if self.is_enum_class(*c) => {
                if let Some(v) = self.enum_static(*c, n, &Vec::new())? {
                    return Ok(v);
                }
                return Err(self.stop(Stop::unsupported(format!("no static member {n} of an enum"))));
            }
            Recv::Static(h) => {
                let t = self.table;
                return match t.member(ClassRef::Host(*h), n, 0, self.gen, &|a, b| self.is_subclass(a, b)) {
                    Some(row) => self.call_row(row, None, Vec::new(), &[]),
                    None => Err(self.stop(Stop::unsupported(format!("no static member {h:?}.{n}")))),
                };
            }
            Recv::Implicit(ts) => {
                for t in ts.iter() {
                    let v = self.this_val(env, *t)?;
                    if self.has_prop(&v, n) {
                        self.pos = at;
                        return self.get_member_val(v, n);
                    }
                }
                return Err(self.stop(Stop::unsupported(format!("no implicit receiver has {n}"))));
            }
            Recv::Super { this, qualifier } => return self.super_call(env, *this, *qualifier, n, Vec::new(), &[], true),
            Recv::None => return Err(self.stop(Stop::unsupported(format!("a property {n} without a receiver")))),
            _ => {}
        }
        let Some(v) = self.recv_value(env, recv)? else { return Err(self.stop(Stop::unsupported("no receiver"))) };
        self.pos = at;
        if v.is_null() {
            if safe {
                return Ok(Value::Null);
            }
            return Err(self.stop(Stop::exception("NullPointerException", format!(".{n} on null"))));
        }
        self.get_member_val(v, n)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn eval_call(&mut self, env: &Env, at: Pos, callee: &Callee, recv: &Recv, safe: bool, args: &[Arg], type_args: &[Ty]) -> Res<Value> {
        let p = self.program;
        match callee {
            Callee::Method(name) => {
                let n = p.sym(*name);
                let v = match recv {
                    Recv::Implicit(ts) => {
                        let mut found = None;
                        for t in ts.iter() {
                            let v = self.this_val(env, *t)?;
                            if self.has_method(&v, n, args.len()) {
                                found = Some(v);
                                break;
                            }
                        }
                        match found {
                            Some(v) => v,
                            None => return Err(self.stop(Stop::unsupported(format!("no implicit receiver has {n}")))),
                        }
                    }
                    Recv::Super { this, qualifier } => {
                        let a = self.eval_args(env, args)?;
                        self.pos = at;
                        return self.super_call(env, *this, *qualifier, n, a, type_args, false);
                    }
                    Recv::Object(c) if self.is_enum_class(*c) => {
                        let a = self.eval_args(env, args)?;
                        self.pos = at;
                        if let Some(v) = self.enum_static(*c, n, &a)? {
                            return Ok(v);
                        }
                        return Err(self.stop(Stop::unsupported(format!("no static member {n} of an enum"))));
                    }
                    Recv::Static(h) => {
                        let a = self.eval_args(env, args)?;
                        self.pos = at;
                        let t = self.table;
                        return match t.member(ClassRef::Host(*h), n, a.len(), self.gen, &|x, y| self.is_subclass(x, y)) {
                            Some(row) => self.call_row(row, None, a, type_args),
                            None => Err(self.stop(Stop::unsupported(format!("no static member {h:?}.{n}")))),
                        };
                    }
                    Recv::None => return Err(self.stop(Stop::unsupported(format!("a method {n} without a receiver")))),
                    _ => match self.recv_value(env, recv)? {
                        Some(v) => v,
                        None => return Err(self.stop(Stop::unsupported("no receiver"))),
                    },
                };
                if v.is_null() {
                    if safe {
                        return Ok(Value::Null);
                    }
                    // The scope functions are extensions of `T` (nullable too): `null.let { it == null }` is
                    // valid Kotlin and calls the block with null.
                    // `element.name.orEmpty()` with no name: `name` is a `String?`, so the empty String.
                    if n == "orEmpty" && args.is_empty() {
                        // Prototype: The static type, from the resolver, where the run-time value does not tell.
                        if let Some(o) = oracle() {
                            let l = self.program.loc(at);
                            match o.get(&format!("{}:{}:{}", l.file.rsplit('/').next().unwrap_or(""), l.line, l.col)).map(|s| s.as_str()) {
                                Some("S") => return Ok(Value::Str(KStr::new(""))),
                                Some("L") => return Ok(Value::list(Vec::new())),
                                _ => {}
                            }
                        }
                        if let Recv::Expr(e) = recv {
                            if self.string_let(*e) || self.psi_name_member(env, *e)? {
                                return Ok(Value::Str(KStr::new("")));
                            }
                        }
                    }
                    if !matches!(n, "let" | "also" | "apply" | "run" | "takeIf" | "takeUnless") {
                        self.pos = at;
                        return Err(self.stop(Stop::exception("NullPointerException", format!(".{n}() on null"))));
                    }
                }
                let a = self.eval_args(env, args)?;
                self.pos = at;
                self.member_call(v, n, a, type_args)
            }
            Callee::Fun(f) => {
                let fun = &p.funs[*f as usize];
                let rv = self.recv_value(env, recv)?;
                if safe && rv.as_ref().is_some_and(|v| v.is_null()) {
                    return Ok(Value::Null);
                }
                let a = self.eval_args(env, args)?;
                self.pos = at;
                let this = if fun.receiver.is_some() {
                    let d = fun.owner.and_then(|c| self.implicit_this(env, c));
                    [d, rv]
                } else if let Some(c) = fun.owner {
                    let d = match rv {
                        Some(v) => Some(v),
                        None => self.implicit_this(env, c),
                    };
                    [d, None]
                } else {
                    [None, None]
                };
                let parent = if fun.kind == FunKind::Local {
                    match self.local_env(env, *f) {
                        Some(e) => Some(e),
                        None => return Err(self.stop(Stop::unsupported("a local function called outside its scope"))),
                    }
                } else {
                    None
                };
                let placed = self.place_params(&fun.params, a, fun.kind == FunKind::Lambda)?;
                self.invoke_fun(*f, this, parent, placed)
            }
            Callee::Ext(cands) => {
                let Some(rv) = self.recv_value(env, recv)? else { return Err(self.stop(Stop::unsupported("an extension call without a receiver"))) };
                if safe && rv.is_null() {
                    return Ok(Value::Null);
                }
                let a = self.eval_args(env, args)?;
                self.pos = at;
                let pick = cands.iter().copied().find(|&f| match &p.funs[f as usize].receiver {
                    Some(ty) => self.is_instance(&rv, ty),
                    None => false,
                });
                let Some(f) = pick else { return Err(self.stop(Stop::unsupported("no extension candidate takes this receiver"))) };
                let fun = &p.funs[f as usize];
                let d = fun.owner.and_then(|c| self.implicit_this(env, c));
                let placed = self.place_params(&fun.params, a, false)?;
                self.invoke_fun(f, [d, Some(rv)], None, placed)
            }
            Callee::Builtin(row) => {
                let rv = match recv {
                    Recv::Static(_) | Recv::None => None,
                    _ => self.recv_value(env, recv)?,
                };
                if safe && rv.as_ref().is_some_and(|v| v.is_null()) {
                    return Ok(Value::Null);
                }
                let a = self.eval_args(env, args)?;
                self.pos = at;
                self.call_row(*row, rv, a, type_args)
            }
            Callee::Ctor(c) => {
                let a = self.eval_args(env, args)?;
                self.pos = at;
                self.construct_args(*c, a)
            }
            Callee::Invoke => {
                let Some(fv) = self.recv_value(env, recv)? else { return Err(self.stop(Stop::unsupported("an invoke without a function"))) };
                if fv.is_null() {
                    if safe {
                        return Ok(Value::Null);
                    }
                    return Err(self.stop(Stop::exception("NullPointerException", "invoke on null")));
                }
                let a = self.eval_args(env, args)?;
                self.pos = at;
                if a.iter().any(|(n, _)| n.is_some()) {
                    if let Value::Fun(f) = &fv {
                        if let FunVal::Closure(c) = &**f {
                            let fun = &p.funs[c.fun as usize];
                            if fun.kind == FunKind::Local {
                                let placed = self.place_params(&fun.params, a, false)?;
                                return self.invoke_fun(c.fun, [None, None], Some(c.env.clone()), placed);
                            }
                        }
                    }
                    return Err(self.stop(Stop::unsupported("named arguments to a function value")));
                }
                let vals: Vec<Value> = a.into_iter().map(|(_, v)| v).collect();
                self.invoke_value(&fv, None, &vals)
            }
        }
    }

    #[inline(never)]
    fn callable_ref(&mut self, env: &Env, t: &RefTarget) -> Res<Value> {
        let p = self.program;
        Ok(match t {
            RefTarget::Fun(f) => {
                let fun = &p.funs[*f as usize];
                match fun.kind {
                    FunKind::Local => match self.local_env(env, *f) {
                        Some(e) => Value::Fun(Rc::new(FunVal::Closure(Closure { fun: *f, env: e }))),
                        None => return Err(self.stop(Stop::unsupported("a reference to a local function outside its scope"))),
                    },
                    FunKind::Lambda | FunKind::Anonymous => self.closure(env, *f),
                    _ => {
                        let e = self.frame(0, [None, None], None, None);
                        Value::Fun(Rc::new(FunVal::Closure(Closure { fun: *f, env: e })))
                    }
                }
            }
            RefTarget::Ctor(c) => Value::Fun(Rc::new(FunVal::Ctor(*c))),
            RefTarget::Bound { recv, name } => {
                let v = self.eval(env, *recv)?;
                Value::Fun(Rc::new(FunVal::Member { name: *name, bound: Some(v) }))
            }
            RefTarget::Unbound { name, .. } => Value::Fun(Rc::new(FunVal::Member { name: *name, bound: None })),
            RefTarget::Builtin(row) => Value::Fun(Rc::new(FunVal::Builtin { id: *row, bound: None })),
            RefTarget::Class(c) => Value::Class(*c),
        })
    }

    /// Bind a `for` / lambda / `val (a, b)` binding.
    fn bind(&mut self, env: &Env, b: &Binding, v: Value) -> Res<()> {
        match b {
            Binding::Slot(s) => self.declare(env, *s, v),
            Binding::Destructure(slots) => {
                for (i, s) in slots.iter().enumerate() {
                    if let Some(s) = s {
                        let c = self.component(&v, i + 1)?;
                        self.declare(env, *s, c)?;
                    }
                }
                Ok(())
            }
        }
    }

    #[inline(never)]
    fn eval_when(&mut self, env: &Env, w: &When) -> Res<Value> {
        let subject = match w.subject {
            Some(s) => {
                let v = self.eval(env, s)?;
                if let Some(slot) = w.subject_slot {
                    self.declare(env, slot, v.clone())?;
                }
                Some(v)
            }
            None => None,
        };
        for br in w.branches.iter() {
            let mut hit = false;
            for c in br.conds.iter() {
                hit = match (c, &subject) {
                    (WhenCond::Value(x), Some(s)) => {
                        let v = self.eval(env, *x)?;
                        self.eq_op(s, &v)?
                    }
                    (WhenCond::Value(x), None) => self.eval_bool(env, *x)?,
                    (WhenCond::Is { ty, negated }, Some(s)) => self.is_check(s, ty)? != *negated,
                    (WhenCond::In { range, negated }, Some(s)) => {
                        let r = self.eval(env, *range)?;
                        self.contains(&r, s)? != *negated
                    }
                    _ => return Err(self.stop(Stop::unsupported("a when condition without a subject"))),
                };
                if hit {
                    break;
                }
            }
            if !hit {
                continue;
            }
            if let Some(g) = br.guard {
                if !self.eval_bool(env, g)? {
                    continue;
                }
            }
            return self.eval(env, br.body);
        }
        match w.els {
            Some(x) => self.eval(env, x),
            None => Ok(Value::Unit),
        }
    }

    /// One iteration's body: `Ok(true)` to go on, `Ok(false)` on its loop's `break`.
    fn loop_body(&mut self, env: &Env, body: ExprId, id: u16) -> Res<bool> {
        match self.eval(env, body) {
            Ok(_) => Ok(true),
            Err(Unwind::Break { frame, id: l }) if frame == env.id && l == id => Ok(false),
            Err(Unwind::Continue { frame, id: l }) if frame == env.id && l == id => Ok(true),
            Err(u) => Err(u),
        }
    }

    #[inline(never)]
    fn eval_for(&mut self, env: &Env, binding: &Binding, iter: ExprId, body: ExprId, id: u16) -> Res<Value> {
        let it = self.eval(env, iter)?;
        match &it {
            Value::Range(r) => {
                for i in r.iter() {
                    self.bind(env, binding, Value::Int(i))?;
                    if !self.loop_body(env, body, id)? {
                        break;
                    }
                }
            }
            Value::List(_) | Value::Set(_) | Value::Map(_) => {
                let len = |v: &Value| match v {
                    Value::List(l) => l.borrow().items.len(),
                    Value::Set(s) => s.borrow().items.len(),
                    Value::Map(m) => m.borrow().keys.len(),
                    _ => 0,
                };
                let n0 = len(&it);
                let mut i = 0;
                loop {
                    if len(&it) != n0 {
                        return Err(self.stop(Stop::unsupported("a collection resized while a for loop iterates it")));
                    }
                    if i >= n0 {
                        break;
                    }
                    let v = match &it {
                        Value::List(l) => l.borrow().items[i].clone(),
                        Value::Set(s) => s.borrow().items[i].clone(),
                        Value::Map(m) => {
                            let m = m.borrow();
                            Value::Host(Rc::new(EntryVal { key: m.keys[i].clone(), value: m.values[i].clone() }))
                        }
                        _ => Value::Unit,
                    };
                    i += 1;
                    self.bind(env, binding, v)?;
                    if !self.loop_body(env, body, id)? {
                        break;
                    }
                }
            }
            Value::Str(s) => {
                let units = s.units().into_owned();
                for u in units {
                    self.bind(env, binding, Value::Char(u))?;
                    if !self.loop_body(env, body, id)? {
                        break;
                    }
                }
            }
            Value::Seq(s) => {
                let mut si = SeqIter::new(s);
                while let Some(v) = si.next(self)? {
                    self.bind(env, binding, v)?;
                    if !self.loop_body(env, body, id)? {
                        break;
                    }
                }
            }
            _ => {
                let cn = self.class_name(self.class_of(&it));
                return Err(self.stop(Stop::unsupported(format!("a for loop over {cn}"))));
            }
        }
        Ok(Value::Unit)
    }

    #[inline(never)]
    fn eval_while(&mut self, env: &Env, cond: ExprId, body: ExprId, do_while: bool, id: u16) -> Res<Value> {
        if do_while {
            loop {
                if !self.loop_body(env, body, id)? {
                    break;
                }
                if !self.eval_bool(env, cond)? {
                    break;
                }
            }
        } else {
            while self.eval_bool(env, cond)? {
                if !self.loop_body(env, body, id)? {
                    break;
                }
            }
        }
        Ok(Value::Unit)
    }

    // -----------------------------------------------------------------------------------------
    // Assignment
    // -----------------------------------------------------------------------------------------

    fn place(&mut self, env: &Env, lv: &LValue) -> Res<Place> {
        Ok(match lv {
            LValue::Local(v) => Place::Local(self.frame_at(env, v.depth)?.clone(), v.slot),
            LValue::Field { this, field } => Place::Field(self.this_obj(env, *this)?, *field),
            LValue::Prop { recv, name } => {
                let v = match recv {
                    Recv::Implicit(ts) => {
                        let n = self.program.sym(*name);
                        let mut found = None;
                        for t in ts.iter() {
                            let v = self.this_val(env, *t)?;
                            if self.has_prop(&v, n) {
                                found = Some(v);
                                break;
                            }
                        }
                        match found {
                            Some(v) => v,
                            None => return Err(self.stop(Stop::unsupported(format!("no implicit receiver has {n}")))),
                        }
                    }
                    _ => match self.recv_value(env, recv)? {
                        Some(v) => v,
                        None => return Err(self.stop(Stop::unsupported("an assignment without a receiver"))),
                    },
                };
                Place::Prop(v, *name)
            }
            LValue::Global(g) => Place::Global(*g),
            LValue::Index { recv, index } => {
                let r = self.eval(env, *recv)?;
                let mut idx = Vec::with_capacity(index.len());
                for i in index.iter() {
                    idx.push(self.eval(env, *i)?);
                }
                Place::Index(r, idx)
            }
        })
    }

    fn load(&mut self, place: &Place) -> Res<Value> {
        match place {
            Place::Local(f, s) => self.read_local(f, 0, *s),
            Place::Field(o, f) => self.read_field(o, *f),
            Place::Prop(v, n) => {
                let n = self.program.sym(*n);
                if v.is_null() {
                    return Err(self.stop(Stop::exception("NullPointerException", format!(".{n} on null"))));
                }
                self.get_member_val(v.clone(), n)
            }
            Place::Global(g) => self.global(*g),
            Place::Index(r, i) => self.index_get(r.clone(), i.clone()),
        }
    }

    fn store(&mut self, place: Place, v: Value) -> Res<()> {
        match place {
            Place::Local(f, s) => self.set_slot(&f, s, v),
            Place::Field(o, f) => match o.fields.borrow_mut().get_mut(f as usize) {
                Some(x) => {
                    *x = v;
                    Ok(())
                }
                None => Err(self.stop(Stop::unsupported("a field outside its object"))),
            },
            Place::Prop(r, n) => self.set_member_val(r, n, v),
            Place::Global(g) => {
                let gi = g as usize;
                if gi >= self.globals.len() {
                    return Err(self.stop(Stop::unsupported("no such global")));
                }
                if self.program.globals[gi].delegate || self.program.globals[gi].getter.is_some() {
                    return Err(self.stop(Stop::unsupported("an assignment to a delegated or computed top-level property")));
                }
                self.globals[gi] = Some(v);
                self.global_init[gi] = Init::Done;
                Ok(())
            }
            Place::Index(r, i) => self.index_set(r, i, v),
        }
    }

    #[inline(never)]
    fn eval_aug(&mut self, env: &Env, at: Pos, target: &LValue, op: BinOp, value: ExprId, mode: AugMode) -> Res<Value> {
        let place = self.place(env, target)?;
        let cur = self.load(&place)?;
        let v = self.eval(env, value)?;
        self.pos = at;
        match mode {
            AugMode::Mutate => {
                let name = match op {
                    BinOp::Add => "plusAssign",
                    BinOp::Sub => "minusAssign",
                    BinOp::Mul => "timesAssign",
                    BinOp::Div => "divAssign",
                    BinOp::Rem => "remAssign",
                    _ => return Err(self.stop(Stop::unsupported("a compound assignment operator"))),
                };
                if cur.is_null() {
                    return Err(self.stop(Stop::exception("NullPointerException", format!("{name} on null"))));
                }
                self.member_call(cur, name, vec![(None, v)], &[])?;
            }
            AugMode::Reassign => {
                let n = self.binop(op, cur, v)?;
                self.store(place, n)?;
            }
        }
        Ok(Value::Unit)
    }

    #[inline(never)]
    fn eval_incdec(&mut self, env: &Env, at: Pos, target: &LValue, delta: i8, prefix: bool) -> Res<Value> {
        let place = self.place(env, target)?;
        let old = self.load(&place)?;
        self.pos = at;
        let d = delta as i32;
        let new = match &old {
            Value::Int(i) => Value::Int(i.wrapping_add(d)),
            Value::Long(l) => Value::Long(l.wrapping_add(d as i64)),
            Value::Double(x) => Value::Double(x + d as f64),
            Value::Char(c) => Value::Char((*c as i32).wrapping_add(d) as u16),
            _ => {
                let name = if delta > 0 { "inc" } else { "dec" };
                self.member_call(old.clone(), name, Vec::new(), &[])?
            }
        };
        self.store(place, new.clone())?;
        Ok(if prefix { new } else { old })
    }

    #[inline(never)]
    pub(super) fn index_get(&mut self, r: Value, idx: Vec<Value>) -> Res<Value> {
        match (&r, idx.as_slice()) {
            (Value::List(l), [Value::Int(i)]) => {
                let l = l.borrow();
                match usize::try_from(*i).ok().and_then(|i| l.items.get(i)) {
                    Some(v) => Ok(v.clone()),
                    None => {
                        let len = l.items.len();
                        drop(l);
                        Err(self.stop(Stop::exception("IndexOutOfBoundsException", format!("Index {i} out of bounds for length {len}"))))
                    }
                }
            }
            (Value::Map(m), [k]) => Ok(MapVal::get(m, self, k)?.unwrap_or(Value::Null)),
            (Value::Str(s), [Value::Int(i)]) => match u32::try_from(*i).ok().and_then(|i| s.unit_at(i)) {
                Some(u) => Ok(Value::Char(u)),
                None => Err(self.stop(Stop::exception("StringIndexOutOfBoundsException", format!("index {i}, length {}", s.len())))),
            },
            (Value::Null, _) => Err(self.stop(Stop::exception("NullPointerException", "[] on null"))),
            _ => {
                let a = idx.into_iter().map(|v| (None, v)).collect();
                self.member_call(r, "get", a, &[])
            }
        }
    }

    pub(super) fn index_set(&mut self, r: Value, idx: Vec<Value>, v: Value) -> Res<()> {
        match (&r, idx.as_slice()) {
            (Value::List(l), [Value::Int(i)]) => {
                let mut l = l.borrow_mut();
                if l.read_only {
                    drop(l);
                    return Err(self.stop(Stop::exception("UnsupportedOperationException", "set on a read-only list")));
                }
                let len = l.items.len();
                match usize::try_from(*i).ok().and_then(|i| l.items.get_mut(i)) {
                    Some(x) => {
                        *x = v;
                        Ok(())
                    }
                    None => {
                        drop(l);
                        Err(self.stop(Stop::exception("IndexOutOfBoundsException", format!("Index {i} out of bounds for length {len}"))))
                    }
                }
            }
            (Value::Map(m), [k]) => {
                if m.borrow().read_only {
                    return Err(self.stop(Stop::exception("UnsupportedOperationException", "put on a read-only map")));
                }
                MapVal::put(m, self, k.clone(), v)?;
                Ok(())
            }
            (Value::Null, _) => Err(self.stop(Stop::exception("NullPointerException", "[]= on null"))),
            _ => {
                let mut a: CallArgs = idx.into_iter().map(|v| (None, v)).collect();
                a.push((None, v));
                self.member_call(r, "set", a, &[])?;
                Ok(())
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Operators
    // -----------------------------------------------------------------------------------------

    pub(super) fn throw_stop(&self, v: &Value) -> Unwind {
        match host_as::<ThrowableVal>(v) {
            Some(t) => self.stop(Stop::exception(t.name, t.message.as_ref().map(|m| m.to_string_lossy()).unwrap_or_default())),
            None => self.stop(Stop::exception("Throwable", "throw")),
        }
    }

    /// `is` against a type the run-time class answers exactly.
    pub(super) fn is_check(&self, v: &Value, ty: &Ty) -> Res<bool> {
        if matches!(ty.class, ClassRef::Builtin(BuiltinClass::MutableList | BuiltinClass::MutableSet | BuiltinClass::MutableMap)) && !v.is_null() {
            return Err(self.stop(Stop::unsupported("is / as against a mutable collection type (read-only lists are mutable on the JVM)")));
        }
        if ty.class == ClassRef::Host(HostClass::KaConstructorSymbol) {
            if let Some(symbol) = host_as::<super::detekt::analysis::KaFunctionSymbolVal>(v) {
                if symbol.call.callable_id == super::types::KaCallableId::Unknown {
                    return Err(self.stop(Stop::type_unknown("cannot determine the constructor owner")));
                }
            }
        }
        Ok(self.is_instance(v, ty))
    }

    pub(super) fn eval_as(&self, v: Value, ty: &Ty, safe: bool) -> Res<Value> {
        if self.is_check(&v, ty)? {
            return Ok(v);
        }
        if safe {
            return Ok(Value::Null);
        }
        if v.is_null() {
            return Err(self.stop(Stop::exception("NullPointerException", format!("null cannot be cast to non-null type {}", self.class_name(ty.class)))));
        }
        Err(self.stop(Stop::exception("ClassCastException", format!("{} cannot be cast to {}", self.class_name(self.class_of(&v)), self.class_name(ty.class)))))
    }

    pub(super) fn unop(&mut self, op: UnOp, v: Value) -> Res<Value> {
        Ok(match (op, &v) {
            (UnOp::Not, Value::Bool(b)) => Value::Bool(!b),
            (UnOp::Neg, Value::Int(i)) => Value::Int(i.wrapping_neg()),
            (UnOp::Neg, Value::Long(l)) => Value::Long(l.wrapping_neg()),
            (UnOp::Neg, Value::Double(d)) => Value::Double(-d),
            (UnOp::Plus, Value::Int(_) | Value::Long(_) | Value::Double(_)) => v,
            _ => {
                let name = match op {
                    UnOp::Not => "not",
                    UnOp::Neg => "unaryMinus",
                    UnOp::Plus => "unaryPlus",
                };
                return self.member_call(v, name, Vec::new(), &[]);
            }
        })
    }

    /// `==`: IEEE for two `Double`s, `equals` otherwise.
    pub(super) fn eq_op(&mut self, a: &Value, b: &Value) -> Res<bool> {
        match (a, b) {
            (Value::Double(x), Value::Double(y)) => Ok(x == y),
            _ => self.equals(a, b),
        }
    }

    /// `===`: identity; a stop where the JVM's answer depends on boxing or interning.
    fn identical(&self, a: &Value, b: &Value) -> Res<bool> {
        let unknown = match (a, b) {
            (Value::Str(x), Value::Str(y)) => x == y && !x.is_empty(),
            (Value::Int(x), Value::Int(y)) => x == y && !(-128..=127).contains(x),
            (Value::Long(x), Value::Long(y)) => x == y && !(-128..=127).contains(x),
            (Value::Char(x), Value::Char(y)) => x == y && *x > 127,
            (Value::Double(x), Value::Double(y)) => x.to_bits() == y.to_bits(),
            _ => false,
        };
        if unknown {
            return Err(self.stop(Stop::unsupported("=== on equal boxed values or strings")));
        }
        Ok(a.same(b))
    }

    #[inline(never)]
    pub(super) fn binop(&mut self, op: BinOp, a: Value, b: Value) -> Res<Value> {
        use Value::*;
        match op {
            BinOp::Eq => return Ok(Bool(self.eq_op(&a, &b)?)),
            BinOp::Ne => return Ok(Bool(!self.eq_op(&a, &b)?)),
            BinOp::Same => return Ok(Bool(self.identical(&a, &b)?)),
            BinOp::NotSame => return Ok(Bool(!self.identical(&a, &b)?)),
            BinOp::In => return Ok(Bool(self.contains(&b, &a)?)),
            BinOp::NotIn => return Ok(Bool(!self.contains(&b, &a)?)),
            BinOp::RangeTo => {
                return match (&a, &b) {
                    (Int(x), Int(y)) => Ok(Range(IntRange { first: *x, last: *y, step: 1 })),
                    _ => self.member_call(a, "rangeTo", vec![(None, b)], &[]),
                }
            }
            BinOp::RangeUntil => {
                return match (&a, &b) {
                    (Int(x), Int(y)) => Ok(Range(if *y == i32::MIN { IntRange::EMPTY } else { IntRange { first: *x, last: y - 1, step: 1 } })),
                    _ => self.member_call(a, "rangeUntil", vec![(None, b)], &[]),
                }
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let ord = match (&a, &b) {
                    (Int(x), Int(y)) => Some(x.cmp(y)),
                    (Int(_) | Long(_), Int(_) | Long(_)) => Some(as_long(&a).cmp(&as_long(&b))),
                    (Double(_), Int(_) | Long(_) | Double(_)) | (Int(_) | Long(_), Double(_)) => as_double(&a).partial_cmp(&as_double(&b)),
                    (Char(x), Char(y)) => Some(x.cmp(y)),
                    (Str(x), Str(y)) => Some(x.cmp(y)),
                    (Bool(x), Bool(y)) => Some(x.cmp(y)),
                    _ => Some(self.compare(&a, &b)?),
                };
                let r = match ord {
                    None => false,
                    Some(o) => match op {
                        BinOp::Lt => o == Ordering::Less,
                        BinOp::Le => o != Ordering::Greater,
                        BinOp::Gt => o == Ordering::Greater,
                        _ => o != Ordering::Less,
                    },
                };
                return Ok(Bool(r));
            }
            _ => {}
        }
        // Arithmetic.
        match (&a, &b) {
            (Int(x), Int(y)) => {
                let (x, y) = (*x, *y);
                Ok(Int(match op {
                    BinOp::Add => x.wrapping_add(y),
                    BinOp::Sub => x.wrapping_sub(y),
                    BinOp::Mul => x.wrapping_mul(y),
                    BinOp::Div | BinOp::Rem if y == 0 => return Err(self.stop(Stop::exception("ArithmeticException", "/ by zero"))),
                    BinOp::Div => x.wrapping_div(y),
                    _ => x.wrapping_rem(y),
                }))
            }
            (Int(_) | Long(_), Int(_) | Long(_)) => {
                let (x, y) = (as_long(&a), as_long(&b));
                Ok(Long(match op {
                    BinOp::Add => x.wrapping_add(y),
                    BinOp::Sub => x.wrapping_sub(y),
                    BinOp::Mul => x.wrapping_mul(y),
                    BinOp::Div | BinOp::Rem if y == 0 => return Err(self.stop(Stop::exception("ArithmeticException", "/ by zero"))),
                    BinOp::Div => x.wrapping_div(y),
                    _ => x.wrapping_rem(y),
                }))
            }
            (Double(_), Int(_) | Long(_) | Double(_)) | (Int(_) | Long(_), Double(_)) => {
                let (x, y) = (as_double(&a), as_double(&b));
                Ok(Double(match op {
                    BinOp::Add => x + y,
                    BinOp::Sub => x - y,
                    BinOp::Mul => x * y,
                    BinOp::Div => x / y,
                    _ => x % y,
                }))
            }
            (Char(c), Int(n)) if matches!(op, BinOp::Add | BinOp::Sub) => {
                let n = if op == BinOp::Add { *n } else { n.wrapping_neg() };
                Ok(Char((*c as i32).wrapping_add(n) as u16))
            }
            (Char(c), Str(t)) if op == BinOp::Add && oracle().is_some() => Ok(Str(KStr::from_units(&[*c]).concat(t))),
            (Char(x), Char(y)) if op == BinOp::Sub => Ok(Int(*x as i32 - *y as i32)),
            (Str(s), _) if op == BinOp::Add => {
                let t = match &b {
                    Char(c) => KStr::from_units(&[*c]),
                    _ => self.to_kstring(&b)?,
                };
                check_size(self, s.len() as usize + t.len() as usize)?;
                Ok(Str(s.concat(&t)))
            }
            (Null, Str(t)) if op == BinOp::Add => Ok(Str(KStr::new("null").concat(t))),
            _ => {
                let name = match op {
                    BinOp::Add => "plus",
                    BinOp::Sub => "minus",
                    BinOp::Mul => "times",
                    BinOp::Div => "div",
                    _ => "rem",
                };
                if a.is_null() {
                    return Err(self.stop(Stop::exception("NullPointerException", format!("{name} on null"))));
                }
                self.member_call(a, name, vec![(None, b)], &[])
            }
        }
    }

    /// `v in container`.
    pub(super) fn contains(&mut self, container: &Value, v: &Value) -> Res<bool> {
        match (container, v) {
            (Value::Range(r), Value::Int(i)) => Ok(r.contains(*i)),
            (Value::List(l), _) => {
                let items = l.borrow().items.clone();
                for x in &items {
                    if self.equals(v, x)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Value::Set(s), _) => Ok(SetVal::index_of(s, self, v)?.is_some()),
            (Value::Map(m), _) => Ok(MapVal::index_of(m, self, v)?.is_some()),
            (Value::Str(s), Value::Str(t)) => Ok(kstr_contains(s, t)),
            (Value::Str(s), Value::Char(c)) => Ok(s.units().contains(c)),
            (Value::Null, _) => Err(self.stop(Stop::exception("NullPointerException", "in on null"))),
            _ => match self.member_call(container.clone(), "contains", vec![(None, v.clone())], &[])? {
                Value::Bool(b) => Ok(b),
                _ => Err(self.stop(Stop::unsupported("contains returned a non-Boolean"))),
            },
        }
    }

    // -----------------------------------------------------------------------------------------
    // Identity, equality, hashing, strings
    // -----------------------------------------------------------------------------------------

    fn nested(&mut self) -> Res<()> {
        if self.nest >= self.budgets.depth {
            return Err(self.stop(Stop::new(StopKind::Budget(Budget::Depth), "nested values")));
        }
        self.nest += 1;
        Ok(())
    }

    /// `hashCode()` as Java computes it, and whether that is Java's exactly (`false`: an
    /// identity hash, consistent with identity `equals` but not the JVM's number).
    /// `==` where a side is an Analysis API value (`ka_unmodelled`): two symbols are equal when
    /// they stand for the same declaration (never by name), each in a session still open; any
    /// other comparison stops. A parameter of a function declared outside the file
    /// (`KaParamSymbolVal` with an identity) is `==` to no declaration of the file, and to
    /// another only of the same call, by index (`PROBE-FINDINGS.md` section 11.11). Out of
    /// line: `equals_inner` recurses through nested values.
    #[inline(never)]
    fn ka_equals(&self, a: &Value, b: &Value) -> Res<bool> {
        let file = |v: &Value| host_as::<KaSymbolVal>(v).map(|s| (s.session, s.node));
        let outside = |v: &Value| host_as::<KaParamSymbolVal>(v).map(|s| (s.session, s.ident));
        let answer = match (file(a), file(b), outside(a), outside(b)) {
            (Some((s, x)), Some((t, y)), _, _) => Some((s, t, x == y)),
            (Some((s, _)), _, _, Some((t, Some(_)))) | (_, Some((t, _)), Some((s, Some(_))), _) => Some((s, t, false)),
            (_, _, Some((s, Some((c, i)))), Some((t, Some((d, j))))) if c == d => Some((s, t, i == j)),
            _ => None,
        };
        if let Some((s, t, eq)) = answer {
            if !self.session_live(s) || !self.session_live(t) {
                return Err(self.stop(Stop::unsupported("a symbol used after its analysis session ended")));
            }
            return Ok(eq);
        }
        // A parameter symbol whose declaration greenlight does not know well enough to compare.
        if outside(a).is_some() || outside(b).is_some() {
            return Err(self.stop(Stop::type_unknown("== of a parameter symbol whose declaration greenlight does not know for certain")));
        }
        Err(self.stop(Stop::unsupported(format!("== of a {} and a {}", self.class_name(self.class_of(a)), self.class_name(self.class_of(b))))))
    }

    fn java_hash(&mut self, v: &Value) -> Res<(i32, bool)> {
        self.nested()?;
        let r = self.java_hash_inner(v);
        self.nest -= 1;
        r
    }

    fn java_hash_inner(&mut self, v: &Value) -> Res<(i32, bool)> {
        fn ident<T: ?Sized>(r: &Rc<T>) -> (i32, bool) {
            let p = Rc::as_ptr(r) as *const u8 as usize;
            (((p >> 4) as u32 ^ (p >> 36) as u32) as i32, false)
        }
        Ok(match v {
            Value::Null => (0, true),
            Value::Unit => (0x554e4954, false),
            Value::Bool(b) => (if *b { 1231 } else { 1237 }, true),
            Value::Int(i) => (*i, true),
            Value::Long(l) => ((*l ^ ((*l as u64) >> 32) as i64) as i32, true),
            Value::Double(d) => {
                let bits = if d.is_nan() { 0x7ff8_0000_0000_0000u64 } else { d.to_bits() };
                ((bits ^ (bits >> 32)) as i32, true)
            }
            Value::Char(c) => (*c as i32, true),
            Value::Str(s) => (java_string_hash(s), true),
            Value::Psi(n) => (*n as i32 ^ 0x5051_0000, false),
            Value::ElementType(t) => (t.0 as i32, false),
            Value::Class(c) => ((format!("{c:?}").len() as i32).wrapping_mul(7919), false),
            Value::Obj(o) => {
                if let Some(f) = self.find_method(o.class, "hashCode", &Vec::new()) {
                    return match self.invoke_fun(f, [Some(v.clone()), None], None, Vec::new())? {
                        Value::Int(h) => Ok((h, true)),
                        _ => Err(self.stop(Stop::unsupported("hashCode returned a non-Int"))),
                    };
                }
                let p = self.program;
                let cls = &p.classes[o.class as usize];
                if cls.data && cls.kind == ClassKind::Class {
                    let mut h: i32 = 0;
                    let mut exact = true;
                    for (i, pr) in cls.ctor_params.iter().enumerate() {
                        let x = self.get_member_val(v.clone(), p.sym(pr.name))?;
                        let (xh, e) = self.java_hash(&x)?;
                        exact &= e;
                        h = if i == 0 { xh } else { h.wrapping_mul(31).wrapping_add(xh) };
                    }
                    (h, exact)
                } else {
                    ident(o)
                }
            }
            Value::List(l) => {
                let items = l.borrow().items.clone();
                let (mut h, mut exact) = (1i32, true);
                for x in &items {
                    let (xh, e) = self.java_hash(x)?;
                    exact &= e;
                    h = h.wrapping_mul(31).wrapping_add(xh);
                }
                (h, exact)
            }
            Value::Set(s) => {
                let items = s.borrow().items.clone();
                let (mut h, mut exact) = (0i32, true);
                for x in &items {
                    let (xh, e) = self.java_hash(x)?;
                    exact &= e;
                    h = h.wrapping_add(xh);
                }
                (h, exact)
            }
            Value::Map(m) => {
                let (keys, values) = {
                    let m = m.borrow();
                    (m.keys.clone(), m.values.clone())
                };
                let (mut h, mut exact) = (0i32, true);
                for (k, x) in keys.iter().zip(values.iter()) {
                    let (kh, e1) = self.java_hash(k)?;
                    let (vh, e2) = self.java_hash(x)?;
                    exact &= e1 && e2;
                    h = h.wrapping_add(kh ^ vh);
                }
                (h, exact)
            }
            Value::Pair(pr) => {
                let (a, e1) = self.java_hash(&pr.0)?;
                let (b, e2) = self.java_hash(&pr.1)?;
                (a.wrapping_mul(31).wrapping_add(b), e1 && e2)
            }
            Value::Triple(t) => {
                let (a, e1) = self.java_hash(&t.0)?;
                let (b, e2) = self.java_hash(&t.1)?;
                let (c, e3) = self.java_hash(&t.2)?;
                (a.wrapping_mul(31).wrapping_add(b).wrapping_mul(31).wrapping_add(c), e1 && e2 && e3)
            }
            Value::Range(r) => {
                if r.step == 1 {
                    (if r.is_empty() { -1 } else { r.first.wrapping_mul(31).wrapping_add(r.last) }, true)
                } else {
                    (if r.is_empty() { -1 } else { r.first.wrapping_mul(31).wrapping_add(r.last).wrapping_mul(31).wrapping_add(r.step) }, true)
                }
            }
            Value::Seq(s) => ident(s),
            Value::Fun(f) => ident(f),
            Value::Host(h) => {
                if ka_unmodelled(h) {
                    return Err(self.stop(Stop::unsupported(format!("hashCode of a {}", self.class_name(h.class())))));
                }
                if let Some(e) = host_as::<EntryVal>(v) {
                    let (k, e1) = self.java_hash(&e.key.clone())?;
                    let (x, e2) = self.java_hash(&e.value.clone())?;
                    (k ^ x, e1 && e2)
                } else if let Some(e) = host_as::<IndexedVal>(v) {
                    let (x, e2) = self.java_hash(&e.value.clone())?;
                    (e.index.wrapping_mul(31).wrapping_add(x), e2)
                } else if let Some(x) = h.host_hash() {
                    ((x ^ (x >> 32)) as i32, false)
                } else {
                    ident(h)
                }
            }
        })
    }

    /// `visitor.m(node)` of a typed rule: a `TypeUnknown` stop withholds the node (what the call
    /// reported is dropped, and the walk goes on) when the rule and the visitor hold nothing a
    /// visit can change and a later one read (`Snapshot::carries`) and nothing they hold changed
    /// during the call; otherwise the stop goes on (the file is withheld, `run.rs`).
    fn withheld_visit(&mut self, f: FunId, visitor: &Value, node: PsiId) -> Res<()> {
        let Some(rule) = self.withhold.clone() else {
            self.invoke_fun(f, [Some(visitor.clone()), None], None, vec![Some(Value::Psi(node))])?;
            return Ok(());
        };
        let Some(mark) = super::detekt::findings_len(&rule) else {
            self.invoke_fun(f, [Some(visitor.clone()), None], None, vec![Some(Value::Psi(node))])?;
            return Ok(());
        };
        let held = [rule.clone(), visitor.clone()];
        let before = Snapshot::of(self.program, &held);
        // The findings of the visits this one makes that finished (its children's): kept when
        // this one is withheld, as detekt reports them whatever this node's own code does next.
        self.done_visits.push(Vec::new());
        let r = self.invoke_fun(f, [Some(visitor.clone()), None], None, vec![Some(Value::Psi(node))]);
        let children = self.done_visits.pop().unwrap_or_default();
        let end = match r {
            Err(Unwind::Stop(stop)) if stop.kind == StopKind::TypeUnknown => {
                let all = super::detekt::take_findings(&rule, mark);
                // The ranges are disjoint, in order, and within what was taken.
                let kept: Vec<_> = children.iter().flat_map(|&(from, to)| all[(from - mark).min(all.len())..(to - mark).min(all.len())].iter().cloned()).collect();
                let after = Snapshot::of(self.program, &held);
                // What the rest of this visit would have done (detekt runs it) is not known: only
                // a rule and visitor with nothing a visit can leave for a later one to read (no
                // `var`, mutable collection or closure state) are the same as detekt's after it.
                // Otherwise the stop goes on, and the file is withheld whole (`run.rs`; shared
                // roots are checked there, at the end of the file).
                if before.carries || after.carries || !before.same(&after, &self.lazy_done) {
                    return Err(Unwind::Stop(stop));
                }
                self.withheld += 1;
                super::detekt::push_findings(&rule, kept);
                super::detekt::findings_len(&rule).unwrap_or(mark)
            }
            Err(u) => return Err(u),
            Ok(_) => super::detekt::findings_len(&rule).unwrap_or(mark),
        };
        if let Some(parent) = self.done_visits.last_mut() {
            parent.push((mark, end));
        }
        Ok(())
    }

    fn equals_inner(&mut self, a: &Value, b: &Value) -> Res<bool> {
        use Value::*;
        Ok(match (a, b) {
            (Null, Null) | (Unit, Unit) => true,
            (Null, _) | (_, Null) => false,
            (Bool(x), Bool(y)) => x == y,
            (Int(x), Int(y)) => x == y,
            (Long(x), Long(y)) => x == y,
            (Double(x), Double(y)) => java_double_bits(*x) == java_double_bits(*y),
            (Char(x), Char(y)) => x == y,
            (Str(x), Str(y)) => x == y,
            (Psi(x), Psi(y)) => x == y,
            (ElementType(x), ElementType(y)) => x == y,
            (Class(x), Class(y)) => x == y,
            (Obj(o), _) => {
                if let Some(f) = self.find_method(o.class, "equals", &vec![(None, b.clone())]) {
                    return match self.invoke_fun(f, [Some(a.clone()), None], None, vec![Some(b.clone())])? {
                        Bool(r) => Ok(r),
                        _ => Err(self.stop(Stop::unsupported("equals returned a non-Boolean"))),
                    };
                }
                let Obj(q) = b else { return Ok(false) };
                if Rc::ptr_eq(o, q) {
                    return Ok(true);
                }
                let p = self.program;
                let cls = &p.classes[o.class as usize];
                if !(cls.data && cls.kind == ClassKind::Class) || o.class != q.class {
                    return Ok(false);
                }
                for pr in cls.ctor_params.iter() {
                    let n = p.sym(pr.name);
                    let x = self.get_member_val(a.clone(), n)?;
                    let y = self.get_member_val(b.clone(), n)?;
                    if !self.equals(&x, &y)? {
                        return Ok(false);
                    }
                }
                true
            }
            (List(x), List(y)) => {
                if Rc::ptr_eq(x, y) {
                    return Ok(true);
                }
                let (xs, ys) = (x.borrow().items.clone(), y.borrow().items.clone());
                if xs.len() != ys.len() {
                    return Ok(false);
                }
                for (u, v) in xs.iter().zip(ys.iter()) {
                    if !self.equals(u, v)? {
                        return Ok(false);
                    }
                }
                true
            }
            (Set(x), Set(y)) => {
                if Rc::ptr_eq(x, y) {
                    return Ok(true);
                }
                let xs = x.borrow().items.clone();
                if xs.len() != y.borrow().items.len() {
                    return Ok(false);
                }
                for u in &xs {
                    if SetVal::index_of(y, self, u)?.is_none() {
                        return Ok(false);
                    }
                }
                true
            }
            (Map(x), Map(y)) => {
                if Rc::ptr_eq(x, y) {
                    return Ok(true);
                }
                let (ks, vs) = {
                    let m = x.borrow();
                    (m.keys.clone(), m.values.clone())
                };
                if ks.len() != y.borrow().keys.len() {
                    return Ok(false);
                }
                for (k, v) in ks.iter().zip(vs.iter()) {
                    match MapVal::index_of(y, self, k)? {
                        None => return Ok(false),
                        Some(i) => {
                            let w = y.borrow().values[i].clone();
                            if !self.equals(v, &w)? {
                                return Ok(false);
                            }
                        }
                    }
                }
                true
            }
            (Pair(x), Pair(y)) => self.equals(&x.0, &y.0)? && self.equals(&x.1, &y.1)?,
            (Triple(x), Triple(y)) => self.equals(&x.0, &y.0)? && self.equals(&x.1, &y.1)? && self.equals(&x.2, &y.2)?,
            (Range(x), Range(y)) => (x.is_empty() && y.is_empty()) || x == y,
            (Seq(x), Seq(y)) => Rc::ptr_eq(x, y),
            (Fun(x), Fun(y)) => Rc::ptr_eq(x, y),
            (Host(x), Host(y)) => {
                if ka_unmodelled(x) || ka_unmodelled(y) {
                    return self.ka_equals(a, b);
                }
                if Rc::ptr_eq(x, y) {
                    return Ok(true);
                }
                if let (Some(e), Some(f)) = (host_as::<EntryVal>(a), host_as::<EntryVal>(b)) {
                    let (ek, ev, fk, fv) = (e.key.clone(), e.value.clone(), f.key.clone(), f.value.clone());
                    return Ok(self.equals(&ek, &fk)? && self.equals(&ev, &fv)?);
                }
                if let (Some(e), Some(f)) = (host_as::<IndexedVal>(a), host_as::<IndexedVal>(b)) {
                    let (i, j, ev, fv) = (e.index, f.index, e.value.clone(), f.value.clone());
                    return Ok(i == j && self.equals(&ev, &fv)?);
                }
                x.host_eq(&**y) == Some(true)
            }
            _ => false,
        })
    }

    fn to_kstring_inner(&mut self, v: &Value) -> Res<KStr> {
        Ok(match v {
            Value::Str(s) => s.clone(),
            Value::Null => KStr::new("null"),
            Value::Unit => KStr::new("kotlin.Unit"),
            Value::Bool(b) => KStr::new(if *b { "true" } else { "false" }),
            Value::Int(i) => KStr::new(&i.to_string()),
            Value::Long(l) => KStr::new(&l.to_string()),
            Value::Double(d) => KStr::new(&java_double_to_string(*d)),
            Value::Char(c) => KStr::from_units(&[*c]),
            Value::ElementType(t) => KStr::new(t.info().debug),
            Value::Psi(_) => return Err(self.stop(Stop::unsupported("toString of a PSI element (psi-toString)"))),
            Value::Class(_) | Value::Seq(_) | Value::Fun(_) => return Err(self.stop(Stop::unsupported(format!("toString of {}", self.class_name(self.class_of(v)))))),
            Value::Obj(o) => {
                if let Some(f) = self.find_method(o.class, "toString", &Vec::new()) {
                    return match self.invoke_fun(f, [Some(v.clone()), None], None, Vec::new())? {
                        Value::Str(s) => Ok(s),
                        Value::Null => Ok(KStr::new("null")),
                        _ => Err(self.stop(Stop::unsupported("toString returned a non-String"))),
                    };
                }
                if let Some(n) = self.enum_name(o) {
                    return Ok(KStr::new(n));
                }
                let p = self.program;
                let cls = &p.classes[o.class as usize];
                if cls.data && cls.kind == ClassKind::Class {
                    let mut parts: Vec<KStr> = vec![KStr::new(&format!("{}(", p.sym(cls.name)))];
                    for (i, pr) in cls.ctor_params.iter().enumerate() {
                        let n = p.sym(pr.name);
                        let x = self.get_member_val(v.clone(), n)?;
                        let s = self.to_kstring(&x)?;
                        parts.push(KStr::new(&format!("{}{n}=", if i == 0 { "" } else { ", " })));
                        parts.push(s);
                    }
                    parts.push(KStr::new(")"));
                    return Ok(concat_all(&parts));
                }
                if cls.data && matches!(cls.kind, ClassKind::Object | ClassKind::Companion) {
                    return Ok(KStr::new(p.sym(cls.name)));
                }
                return Err(self.stop(Stop::unsupported(format!("toString of {} (an identity hash)", p.sym(cls.name)))));
            }
            Value::List(l) => {
                let items = l.borrow().items.clone();
                self.join_kstr("[", &items, "]")?
            }
            Value::Set(s) => {
                let items = s.borrow().items.clone();
                self.join_kstr("[", &items, "]")?
            }
            Value::Map(m) => {
                let (ks, vs) = {
                    let m = m.borrow();
                    (m.keys.clone(), m.values.clone())
                };
                let mut parts = vec![KStr::new("{")];
                for (i, (k, x)) in ks.iter().zip(vs.iter()).enumerate() {
                    if i > 0 {
                        parts.push(KStr::new(", "));
                    }
                    parts.push(self.to_kstring(k)?);
                    parts.push(KStr::new("="));
                    parts.push(self.to_kstring(x)?);
                }
                parts.push(KStr::new("}"));
                concat_all(&parts)
            }
            Value::Pair(p) => {
                let (a, b) = (self.to_kstring(&p.0)?, self.to_kstring(&p.1)?);
                concat_all(&[KStr::new("("), a, KStr::new(", "), b, KStr::new(")")])
            }
            Value::Triple(t) => {
                let (a, b, c) = (self.to_kstring(&t.0)?, self.to_kstring(&t.1)?, self.to_kstring(&t.2)?);
                concat_all(&[KStr::new("("), a, KStr::new(", "), b, KStr::new(", "), c, KStr::new(")")])
            }
            Value::Range(r) => KStr::new(&if r.step == 1 {
                format!("{}..{}", r.first, r.last)
            } else if r.step > 0 {
                format!("{}..{} step {}", r.first, r.last, r.step)
            } else {
                format!("{} downTo {} step {}", r.first, r.last, -(r.step as i64))
            }),
            Value::Host(h) => {
                if let Some(e) = host_as::<EntryVal>(v) {
                    let (k, x) = (e.key.clone(), e.value.clone());
                    let (k, x) = (self.to_kstring(&k)?, self.to_kstring(&x)?);
                    return Ok(concat_all(&[k, KStr::new("="), x]));
                }
                if let Some(e) = host_as::<IndexedVal>(v) {
                    let (i, x) = (e.index, e.value.clone());
                    let x = self.to_kstring(&x)?;
                    return Ok(concat_all(&[KStr::new(&format!("IndexedValue(index={i}, value=")), x, KStr::new(")")]));
                }
                match h.to_kstring() {
                    Some(s) => s,
                    None => return Err(self.stop(Stop::unsupported(format!("toString of {}", self.class_name(h.class()))))),
                }
            }
        })
    }

    fn join_kstr(&mut self, open: &str, items: &[Value], close: &str) -> Res<KStr> {
        let mut parts = vec![KStr::new(open)];
        for (i, x) in items.iter().enumerate() {
            if i > 0 {
                parts.push(KStr::new(", "));
            }
            parts.push(self.to_kstring(x)?);
        }
        parts.push(KStr::new(close));
        Ok(concat_all(&parts))
    }

    fn compare_inner(&mut self, a: &Value, b: &Value) -> Res<Ordering> {
        use Value::*;
        Ok(match (a, b) {
            (Int(x), Int(y)) => x.cmp(y),
            (Int(_) | Long(_), Int(_) | Long(_)) => as_long(a).cmp(&as_long(b)),
            (Double(_), Int(_) | Long(_) | Double(_)) | (Int(_) | Long(_), Double(_)) => java_double_compare(as_double(a), as_double(b)),
            (Char(x), Char(y)) => x.cmp(y),
            (Str(x), Str(y)) => x.cmp(y),
            (Bool(x), Bool(y)) => x.cmp(y),
            (Obj(o), _) => {
                if let Some(f) = self.find_method(o.class, "compareTo", &vec![(None, b.clone())]) {
                    return match self.invoke_fun(f, [Some(a.clone()), None], None, vec![Some(b.clone())])? {
                        Int(r) => Ok(r.cmp(&0)),
                        _ => Err(self.stop(Stop::unsupported("compareTo returned a non-Int"))),
                    };
                }
                match (o.ordinal, b) {
                    (Some(x), Obj(q)) if q.ordinal.is_some() && self.enum_class(o.class) == self.enum_class(q.class) => x.cmp(&q.ordinal.unwrap_or(0)),
                    _ => return Err(self.stop(Stop::exception("ClassCastException", "compareTo of a value that is not Comparable"))),
                }
            }
            _ => {
                let t = self.table;
                let cls = self.class_of(a);
                if let Some(row) = t.member(cls, "compareTo", 1, self.gen, &|x, y| self.is_subclass(x, y)) {
                    return match self.call_row(row, Some(a.clone()), vec![(None, b.clone())], &[])? {
                        Int(r) => Ok(r.cmp(&0)),
                        _ => Err(self.stop(Stop::unsupported("compareTo returned a non-Int"))),
                    };
                }
                return Err(self.stop(Stop::exception("ClassCastException", format!("{} is not Comparable with {}", self.class_name(cls), self.class_name(self.class_of(b))))));
            }
        })
    }
}

fn as_long(v: &Value) -> i64 {
    match v {
        Value::Int(i) => *i as i64,
        Value::Long(l) => *l,
        _ => 0,
    }
}

fn as_double(v: &Value) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Long(l) => *l as f64,
        Value::Double(d) => *d,
        _ => 0.0,
    }
}

/// `Double.doubleToLongBits` (one NaN): what `Double.equals` compares.
fn java_double_bits(d: f64) -> u64 {
    if d.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        d.to_bits()
    }
}

/// `Double.compare`: `-0.0 < 0.0`, NaN above everything and equal to itself.
fn java_double_compare(a: f64, b: f64) -> Ordering {
    match a.partial_cmp(&b) {
        Some(Ordering::Equal) | None => {
            let (x, y) = (java_double_bits(a) as i64, java_double_bits(b) as i64);
            x.cmp(&y)
        }
        Some(o) => o,
    }
}

/// `String.compareTo`: the first differing UTF-16 units' difference, else the lengths'.
fn java_string_compare(a: &KStr, b: &KStr) -> i32 {
    let (x, y) = (a.units(), b.units());
    for (u, v) in x.iter().zip(y.iter()) {
        if u != v {
            return *u as i32 - *v as i32;
        }
    }
    x.len() as i32 - y.len() as i32
}

/// The parameter a positional argument (the `k`th of `count`) binds to. Before any named
/// argument, its own position. After one, Kotlin allows only a named argument in its own
/// position before it (`f(a = 1, 2)`: still its position) or a trailing lambda, which binds to
/// the last parameter (`joinToString(separator = "") { ... }`: `transform`, not `separator`).
fn positional_slot(k: usize, count: usize, named: bool, v: &Value, params: usize) -> usize {
    if named && k + 1 == count && matches!(v, Value::Fun(_)) && params > 0 {
        params - 1
    } else {
        k
    }
}

fn kstr_contains(s: &KStr, t: &KStr) -> bool {
    if let (Some(a), Some(b)) = (s.as_str(), t.as_str()) {
        return a.contains(b);
    }
    let (a, b) = (s.units(), t.units());
    b.is_empty() || a.windows(b.len()).any(|w| w == &b[..])
}

fn concat_all(parts: &[KStr]) -> KStr {
    if parts.iter().all(|p| p.as_str().is_some()) {
        let mut s = String::new();
        for p in parts {
            s.push_str(p.as_str().unwrap_or(""));
        }
        return KStr::new(&s);
    }
    let mut u = Vec::new();
    for p in parts {
        u.extend_from_slice(&p.units());
    }
    KStr::from_units(&u)
}

/// The slots of the frame `depth` levels up that function `fun` (a lambda or local function)
/// reads or writes, its nested lambdas included.
fn free_slots(p: &Program, fun: FunId, depth: u16, out: &mut Vec<u16>, guard: u32) {
    if guard > 64 {
        return;
    }
    let Some(f) = p.funs.get(fun as usize) else { return };
    let mut stack: Vec<(ExprId, u16)> = Vec::new();
    if let Body::Expr(b) = f.body {
        stack.push((b, depth));
    }
    for prm in f.params.iter() {
        if let Some(d) = prm.default {
            stack.push((d, depth));
        }
    }
    while let Some((e, d)) = stack.pop() {
        let Some(node) = p.exprs.get(e as usize) else { continue };
        let mut lv = |l: &LValue, stack: &mut Vec<(ExprId, u16)>| match l {
            LValue::Local(v) if v.depth == d => out.push(v.slot),
            LValue::Prop { recv: Recv::Expr(x), .. } => stack.push((*x, d)),
            LValue::Index { recv, index } => {
                stack.push((*recv, d));
                stack.extend(index.iter().map(|i| (*i, d)));
            }
            _ => {}
        };
        match &node.expr {
            Expr::Local(v) | Expr::DelegatedLocal(v) => {
                if v.depth == d {
                    out.push(v.slot);
                }
            }
            Expr::Lambda(g) | Expr::LocalFun { fun: g, .. } | Expr::CallableRef(RefTarget::Fun(g)) => {
                free_slots(p, *g, d + 1, out, guard + 1);
            }
            Expr::Assign { target, value } => {
                lv(target, &mut stack);
                stack.push((*value, d));
            }
            Expr::AugAssign { target, value, .. } => {
                lv(target, &mut stack);
                stack.push((*value, d));
            }
            Expr::IncDec { target, .. } => lv(target, &mut stack),
            _ => {}
        }
        for c in children(&node.expr) {
            stack.push((c, d));
        }
    }
}

fn recv_children(r: &Recv, out: &mut Vec<ExprId>) {
    if let Recv::Expr(x) = r {
        out.push(*x);
    }
}

/// The direct subexpressions of an expression (lambda bodies excluded: they are functions).
pub fn children(e: &Expr) -> Vec<ExprId> {
    let mut out = Vec::new();
    match e {
        Expr::Lit(_) | Expr::Local(_) | Expr::DelegatedLocal(_) | Expr::LocalFun { .. } | Expr::This(_) | Expr::Field { .. } | Expr::Global(_) | Expr::Object(_) | Expr::EnumEntry { .. } | Expr::Constant(_) | Expr::Lambda(_) | Expr::Break(_) | Expr::Continue(_) => {}
        Expr::Template(parts) => out.extend(parts.iter().filter_map(|p| if let TemplatePart::Expr(x) = p { Some(*x) } else { None })),
        Expr::Let { init, .. } => out.extend(init.iter().copied()),
        Expr::Destructure { init, .. } => out.push(*init),
        Expr::Assign { value, .. } | Expr::AugAssign { value, .. } => out.push(*value),
        Expr::IncDec { .. } => {}
        Expr::Get { recv, .. } => recv_children(recv, &mut out),
        Expr::Call { recv, args, .. } => {
            recv_children(recv, &mut out);
            out.extend(args.iter().map(|a| a.value));
        }
        Expr::CallableRef(t) => {
            if let RefTarget::Bound { recv, .. } = t {
                out.push(*recv);
            }
        }
        Expr::Block(items) => out.extend(items.iter().copied()),
        Expr::If { cond, then, els } => {
            out.push(*cond);
            out.push(*then);
            out.extend(els.iter().copied());
        }
        Expr::When(w) => {
            out.extend(w.subject.iter().copied());
            for b in w.branches.iter() {
                for c in b.conds.iter() {
                    match c {
                        WhenCond::Value(x) => out.push(*x),
                        WhenCond::In { range, .. } => out.push(*range),
                        WhenCond::Is { .. } => {}
                    }
                }
                out.extend(b.guard.iter().copied());
                out.push(b.body);
            }
            out.extend(w.els.iter().copied());
        }
        Expr::For { iter, body, .. } => {
            out.push(*iter);
            out.push(*body);
        }
        Expr::While { cond, body, .. } => {
            out.push(*cond);
            out.push(*body);
        }
        Expr::Return { value, .. } => out.extend(value.iter().copied()),
        Expr::Throw(x) | Expr::NotNull(x) => out.push(*x),
        Expr::Binary { l, r, .. } | Expr::Logic { l, r, .. } | Expr::Elvis { l, r } => {
            out.push(*l);
            out.push(*r);
        }
        Expr::Unary { e, .. } | Expr::Is { e, .. } | Expr::As { e, .. } => out.push(*e),
        Expr::Index { recv, index } => {
            out.push(*recv);
            out.extend(index.iter().copied());
        }
    }
    out
}

/// The builtin hierarchy is the stdlib rows' (`stdlib::is_builtin_subclass`): `List` /
/// `MutableList` by `ListVal::read_only` (likewise `Set`, `Map`), `Map` and `Sequence` not
/// `Iterable`.
fn builtin_sub(a: BuiltinClass, b: BuiltinClass) -> bool {
    super::stdlib::is_builtin_subclass(a, b)
}

/// Direct supertypes of the host classes, per generation.
fn host_supers_of(h: HostClass, gen: ApiGen) -> &'static [HostClass] {
    use HostClass::*;
    match (h, gen) {
        (Rule, ApiGen::V1) => &[BaseRule, Visitor],
        (Rule, ApiGen::V2) => &[Visitor],
        (BaseRule, _) => &[Visitor],
        (CodeSmell, _) => &[Finding],
        (CorrectableCodeSmell | ThresholdedCodeSmell, _) => &[CodeSmell],
        (KaConstructorSymbol, _) => &[KaFunctionSymbol],
        (KaVariableSymbol, _) => &[KaSymbol],
        _ => &[],
    }
}

fn host_sub(a: HostClass, b: HostClass, gen: ApiGen) -> bool {
    a == b || host_supers_of(a, gen).iter().any(|&s| host_sub(s, b, gen))
}

impl Host for Interp<'_> {
    fn gen(&self) -> ApiGen {
        self.gen
    }

    fn return_type(&mut self, node: PsiId) -> Option<KaTy> {
        let k = self.file.and_then(|cx| cx.view.k_node(node));
        let types = self.types.as_deref_mut()?;
        Some(match k {
            Some(k) => types.return_type(k),
            None => KaTy::Unknown("an element with no node in greenlight's tree".into()),
        })
    }

    fn package_of(&mut self, fq: &str) -> Option<String> {
        self.types.as_deref_mut()?.package_of(fq)
    }

    fn parameter_symbol(&mut self, node: PsiId) -> Option<KaSym> {
        let k = self.file.and_then(|cx| cx.view.k_node(node));
        let types = self.types.as_deref_mut()?;
        Some(match k {
            Some(k) => types.parameter_symbol(k),
            None => KaSym::Unknown("an element with no node in greenlight's tree".into()),
        })
    }

    fn reference_symbol(&mut self, node: PsiId) -> Option<KaSym> {
        let k = self.file.and_then(|cx| cx.view.k_node(node));
        let types = self.types.as_deref_mut()?;
        Some(match k {
            Some(k) => types.reference_symbol(k),
            None => KaSym::Unknown("an element with no node in greenlight's tree".into()),
        })
    }

    fn function_call(&mut self, node: PsiId) -> Option<Result<KaFnCall<PsiId>, String>> {
        let k = self.file.and_then(|cx| cx.view.k_node(node));
        let types = self.types.as_deref_mut()?;
        let Some(k) = k else { return Some(Err("an element with no node in greenlight's tree".into())) };
        let c = match types.function_call(k) {
            KaCall::Function(c) => c,
            KaCall::Unknown(why) => return Some(Err(why)),
        };
        let view = self.file?.view;
        let mut mapping = Vec::with_capacity(c.mapping.len());
        for (e, p) in c.mapping {
            match view.of_k_node(e) {
                Some(id) => mapping.push((id, p)),
                None => return Some(Err("an argument with no element in the PSI".into())),
            }
        }
        Some(Ok(KaFnCall { call: c.call, params: c.params, callable_id: c.callable_id, mapping }))
    }

    fn session_enter(&mut self) -> u32 {
        self.next_session += 1;
        self.sessions.push(self.next_session);
        self.next_session
    }

    fn session_exit(&mut self, id: u32) {
        if let Some(i) = self.sessions.iter().rposition(|&s| s == id) {
            self.sessions.truncate(i);
        }
    }

    fn session_current(&self) -> Option<u32> {
        self.sessions.last().copied()
    }

    fn session_live(&self, id: u32) -> bool {
        self.sessions.contains(&id)
    }

    fn file(&self) -> Option<FileCx<'_>> {
        self.file
    }

    fn budgets(&self) -> Budgets {
        self.budgets
    }

    fn invoke(&mut self, f: &Value, args: &[Value]) -> Res<Value> {
        self.invoke_value(f, None, args)
    }

    fn fun_params(&self, f: &Value) -> Option<usize> {
        match f {
            Value::Fun(fv) => match &**fv {
                FunVal::Closure(c) => self.program.funs.get(c.fun as usize).map(|f| f.params.len()),
                FunVal::Native { params, .. } => Some(*params),
                _ => None,
            },
            _ => None,
        }
    }

    fn invoke_with_receiver(&mut self, f: &Value, recv: Value, args: &[Value]) -> Res<Value> {
        self.invoke_value(f, Some(recv), args)
    }

    fn call_member(&mut self, recv: &Value, name: &str, args: &[Value]) -> Res<Value> {
        if recv.is_null() {
            return Err(self.stop(Stop::exception("NullPointerException", format!(".{name}() on null"))));
        }
        self.member_call(recv.clone(), name, positional(args), &[])
    }

    fn get_member(&mut self, recv: &Value, name: &str) -> Res<Value> {
        if recv.is_null() {
            return Err(self.stop(Stop::exception("NullPointerException", format!(".{name} on null"))));
        }
        self.get_member_val(recv.clone(), name)
    }

    fn equals(&mut self, a: &Value, b: &Value) -> Res<bool> {
        self.nested()?;
        let r = self.equals_inner(a, b);
        self.nest -= 1;
        r
    }

    fn hash(&mut self, v: &Value) -> Res<u64> {
        Ok(self.java_hash(v)?.0 as u32 as u64)
    }

    fn to_kstring(&mut self, v: &Value) -> Res<KStr> {
        self.nested()?;
        let r = self.to_kstring_inner(v);
        self.nest -= 1;
        r
    }

    fn compare(&mut self, a: &Value, b: &Value) -> Res<Ordering> {
        self.nested()?;
        let r = self.compare_inner(a, b);
        self.nest -= 1;
        r
    }

    fn class_of(&self, v: &Value) -> ClassRef {
        use BuiltinClass as B;
        let b = |c: B| ClassRef::Builtin(c);
        match v {
            Value::Unit => b(B::Unit),
            Value::Null => b(B::Nothing),
            Value::Bool(_) => b(B::Boolean),
            Value::Int(_) => b(B::Int),
            Value::Long(_) => b(B::Long),
            Value::Double(_) => b(B::Double),
            Value::Char(_) => b(B::Char),
            Value::Str(_) => b(B::String),
            Value::Psi(n) => match self.file {
                Some(f) => ClassRef::Psi(f.view.class(*n)),
                None => b(B::Any),
            },
            Value::ElementType(_) => ClassRef::Host(HostClass::ElementType),
            Value::Class(_) => b(B::KClass),
            Value::Obj(o) => ClassRef::Project(o.class),
            Value::List(l) => b(if l.borrow().read_only { B::List } else { B::MutableList }),
            Value::Set(s) => b(if s.borrow().read_only { B::Set } else { B::MutableSet }),
            Value::Map(m) => b(if m.borrow().read_only { B::Map } else { B::MutableMap }),
            Value::Pair(_) => b(B::Pair),
            Value::Triple(_) => b(B::Triple),
            Value::Range(_) => b(B::IntRange),
            Value::Seq(_) => b(B::Sequence),
            Value::Fun(_) => b(B::Function),
            Value::Host(h) => h.class(),
        }
    }

    fn is_instance(&self, v: &Value, ty: &Ty) -> bool {
        if v.is_null() {
            return ty.nullable;
        }
        self.is_subclass(self.class_of(v), ty.class)
    }

    fn is_subclass(&self, a: ClassRef, b: ClassRef) -> bool {
        if a == b || b == ClassRef::Builtin(BuiltinClass::Any) {
            return true;
        }
        match (a, b) {
            (ClassRef::Builtin(x), ClassRef::Builtin(y)) => builtin_sub(x, y),
            (ClassRef::Psi(x), ClassRef::Psi(y)) => super::psi::classes::is_subclass(self.gen, x, y),
            (ClassRef::Host(x), ClassRef::Host(y)) => host_sub(x, y, self.gen),
            (ClassRef::Project(c), _) => {
                let p = self.program;
                if c as usize >= p.classes.len() {
                    return false;
                }
                let lineage = self.lineage(c);
                if lineage.iter().any(|&k| ClassRef::Project(k) == b) {
                    return true;
                }
                if let ClassRef::Builtin(y) = b {
                    if self.enum_class(c).is_some() && builtin_sub(BuiltinClass::Enum, y) {
                        return true;
                    }
                }
                if let ClassRef::Host(y) = b {
                    return self.host_supers(c).iter().any(|&h| host_sub(h, y, self.gen));
                }
                false
            }
            _ => false,
        }
    }

    fn class_name(&self, c: ClassRef) -> String {
        match c {
            ClassRef::Project(k) => self.program.classes.get(k as usize).map(|cl| self.program.sym(cl.name).to_string()).unwrap_or_default(),
            ClassRef::Psi(k) => k.name().to_string(),
            ClassRef::Builtin(b) => match b {
                BuiltinClass::MapEntry => "Entry".to_string(),
                BuiltinClass::Function => "Function".to_string(),
                b => format!("{b:?}"),
            },
            ClassRef::Host(h) => format!("{h:?}"),
        }
    }

    fn tick(&mut self, n: u64) -> Res<()> {
        self.steps += n;
        if self.steps > self.budgets.steps {
            return Err(self.stop(Stop::new(StopKind::Budget(Budget::Steps), "")));
        }
        Ok(())
    }

    fn stop(&self, mut s: Stop) -> Unwind {
        if s.at.is_none() && self.pos != Pos::default() {
            s.at = Some(self.program.loc(self.pos));
        }
        Unwind::Stop(Box::new(s))
    }

    fn accept(&mut self, node: PsiId, visitor: &Value) -> Res<()> {
        let Some(file) = self.file else { return Ok(()) };
        let gen = self.gen;
        let table = match visitor {
            Value::Obj(o) => Some(self.visit_table(o.class)),
            _ => None,
        };
        let mut host = RuleVisitor { interp: self, visitor: visitor.clone(), table };
        visit::accept(file.view, gen, node, &mut host)
    }

    fn lazy_done(&mut self, lazy: &LazyVal, value: &Value) {
        if !self.roots.is_empty() {
            let s = Snapshot::of_value(self.program, value);
            self.lazy_done.insert(shared::lazy_addr(lazy), s);
        }
    }

    fn default_visit(&mut self, method: VisitMethod, node: PsiId, visitor: &Value) -> Res<()> {
        let Some(file) = self.file else { return Ok(()) };
        let gen = self.gen;
        let table = match visitor {
            Value::Obj(o) => Some(self.visit_table(o.class)),
            _ => None,
        };
        let mut host = RuleVisitor { interp: self, visitor: visitor.clone(), table };
        visit::default_visit(file.view, gen, method, node, &mut host)
    }
}

/// The walker's view of a rule instance: its overrides of visitor methods (the instance's
/// class's, inherited from project base classes included).
pub struct RuleVisitor<'i, 'a> {
    pub interp: &'i mut Interp<'a>,
    pub visitor: Value,
    table: Option<(Rc<[Option<FunId>]>, Rc<[bool]>)>,
}

impl VisitorHost for RuleVisitor<'_, '_> {
    #[inline]
    fn call_override(&mut self, m: VisitMethod, node: PsiId) -> Res<bool> {
        let Some((ov, _)) = &self.table else { return Ok(false) };
        let Some(f) = ov.get(m.0 as usize).copied().flatten() else { return Ok(false) };
        let visitor = self.visitor.clone();
        self.interp.withheld_visit(f, &visitor, node)?;
        Ok(true)
    }

    #[inline]
    fn chain_may_override(&self, m: VisitMethod) -> bool {
        self.table.as_ref().is_some_and(|(_, ch)| ch.get(m.0 as usize).copied().unwrap_or(false))
    }

    #[inline]
    fn tick(&mut self) -> Res<()> {
        self.interp.tick(1)
    }
}

#[cfg(test)]
#[path = "eval_tests.rs"]
mod tests;

/// Prototype: `ORACLE`: lines `File.kt:line:col<TAB>S|L`, the static type of each `x.orEmpty()`.
fn oracle() -> Option<&'static HashMap<String, String>> {
    static O: std::sync::OnceLock<Option<HashMap<String, String>>> = std::sync::OnceLock::new();
    O.get_or_init(|| {
        let t = std::fs::read_to_string(std::env::var_os("ORACLE")?).ok()?;
        Some(t.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect())
    })
    .as_ref()
}
