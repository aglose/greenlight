//! Run-time values.
//!
//! **Frozen interface (E0).** Owner: P-eval. P-stdlib, P-psi and P-detekt construct and read
//! values; a new kind of library object is a [`HostValue`] of the package's own (`Value::Host`),
//! never a new variant.
//!
//! Values live on one worker thread, for one rule instance on one file (`Rc`, `RefCell`: nothing
//! here is `Send`); the `Program` they refer to is shared. There is no static type inference (the
//! reduction of the chosen design): a value carries its class at run time (`Host::class_of`),
//! a PSI element its PSI class through the view, and that is what `is`, `as`, `when (x) { is T
//! -> }`, reified type arguments and member dispatch test. Admission refuses wherever Kotlin's
//! static dispatch could differ.
//!
//! Strings are UTF-16 by meaning ([`KStr`]): `length`, indices, `substring`, `Char` and PSI
//! offsets count UTF-16 units, as on the JVM.

use super::allow::{BuiltinClass, Host, RowId};
use super::ir::{ClassId, ClassRef, FunId, LoopId, Sym, Ty};
use super::psi::{ElementType, PsiId};
use super::spec::{Budget, Stop, StopKind};
use std::any::Any;
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

/// A Kotlin string: UTF-16 by meaning (`length`, `[i]`, `substring`, `indexOf` count UTF-16
/// units), stored as UTF-8 when it is valid UTF-8 (nearly always) and as UTF-16 when it holds a
/// lone surrogate. Cheap to clone.
#[derive(Clone)]
pub struct KStr(Rc<Repr>);

enum Repr {
    /// Valid UTF-8 and how many UTF-16 units it has.
    Utf8 { s: Box<str>, units: u32 },
    /// Holds a lone surrogate.
    Utf16(Box<[u16]>),
}

impl KStr {
    pub fn new(s: &str) -> KStr {
        let units = s.encode_utf16().count() as u32;
        KStr(Rc::new(Repr::Utf8 { s: s.into(), units }))
    }

    /// From UTF-16 units; stored as UTF-8 when they are valid UTF-16.
    pub fn from_units(u: &[u16]) -> KStr {
        match String::from_utf16(u) {
            Ok(s) => KStr::new(&s),
            Err(_) => KStr(Rc::new(Repr::Utf16(u.into()))),
        }
    }

    /// `length`.
    pub fn len(&self) -> u32 {
        match &*self.0 {
            Repr::Utf8 { units, .. } => *units,
            Repr::Utf16(u) => u.len() as u32,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The text, when it is valid UTF-8 (no lone surrogate).
    pub fn as_str(&self) -> Option<&str> {
        match &*self.0 {
            Repr::Utf8 { s, .. } => Some(s),
            Repr::Utf16(_) => None,
        }
    }

    /// Whether every unit is ASCII: then UTF-16 indices are byte indices.
    pub fn is_ascii(&self) -> bool {
        match &*self.0 {
            Repr::Utf8 { s, units } => s.len() as u32 == *units && s.is_ascii(),
            Repr::Utf16(_) => false,
        }
    }

    /// The UTF-16 units.
    pub fn units(&self) -> Cow<'_, [u16]> {
        match &*self.0 {
            Repr::Utf8 { s, .. } => Cow::Owned(s.encode_utf16().collect()),
            Repr::Utf16(u) => Cow::Borrowed(u),
        }
    }

    /// `this[i]`, a UTF-16 unit.
    pub fn unit_at(&self, i: u32) -> Option<u16> {
        match &*self.0 {
            Repr::Utf8 { s, .. } if self.is_ascii() => s.as_bytes().get(i as usize).map(|&b| b as u16),
            _ => self.units().get(i as usize).copied(),
        }
    }

    /// `substring(start, end)` in UTF-16 units; `None` when out of range (the caller stops with
    /// `StringIndexOutOfBoundsException`).
    pub fn substring(&self, start: u32, end: u32) -> Option<KStr> {
        if start > end || end > self.len() {
            return None;
        }
        if let (Some(s), true) = (self.as_str(), self.is_ascii()) {
            return Some(KStr::new(&s[start as usize..end as usize]));
        }
        Some(KStr::from_units(&self.units()[start as usize..end as usize]))
    }

    /// The text, a lone surrogate as U+FFFD (for messages; never for comparisons).
    pub fn to_string_lossy(&self) -> String {
        match &*self.0 {
            Repr::Utf8 { s, .. } => s.to_string(),
            Repr::Utf16(u) => String::from_utf16_lossy(u),
        }
    }

    /// `this + other`.
    pub fn concat(&self, other: &KStr) -> KStr {
        match (self.as_str(), other.as_str()) {
            (Some(a), Some(b)) => {
                let mut s = String::with_capacity(a.len() + b.len());
                s.push_str(a);
                s.push_str(b);
                KStr::new(&s)
            }
            _ => {
                let mut u = self.units().into_owned();
                u.extend_from_slice(&other.units());
                KStr::from_units(&u)
            }
        }
    }
}

impl PartialEq for KStr {
    fn eq(&self, other: &KStr) -> bool {
        match (self.as_str(), other.as_str()) {
            (Some(a), Some(b)) => a == b,
            _ => self.units() == other.units(),
        }
    }
}

impl Eq for KStr {}

impl PartialOrd for KStr {
    fn partial_cmp(&self, other: &KStr) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// `String.compareTo`: UTF-16 unit order (which differs from UTF-8 byte order only between
/// supplementary characters and U+E000..U+FFFF).
impl Ord for KStr {
    fn cmp(&self, other: &KStr) -> std::cmp::Ordering {
        if let (Some(a), Some(b)) = (self.as_str(), other.as_str()) {
            if a.is_ascii() && b.is_ascii() {
                return a.cmp(b);
            }
        }
        self.units().cmp(&other.units())
    }
}

impl std::hash::Hash for KStr {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.units().hash(h)
    }
}

impl std::fmt::Debug for KStr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.to_string_lossy())
    }
}

/// `java.lang.String.hashCode`: what hash-ordered collections iterate by.
pub fn java_string_hash(s: &KStr) -> i32 {
    s.units().iter().fold(0i32, |h, &u| h.wrapping_mul(31).wrapping_add(u as i32))
}

/// A run-time value.
#[derive(Clone)]
pub enum Value {
    Unit,
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Double(f64),
    /// A UTF-16 unit.
    Char(u16),
    Str(KStr),
    /// A PSI element of the file being checked (node of `PsiView`). `==` is identity.
    Psi(PsiId),
    /// An `IElementType` (`KtTokens.*`, `KtNodeTypes.*`, an element's `node.elementType`).
    ElementType(ElementType),
    /// A class as a value: `KtClass::class.java` (`PsiTreeUtil.getParentOfType(e, C)`), the
    /// result of `X::class` (only `simpleName` / `java` are admitted on it).
    Class(ClassRef),
    /// An instance of a module class (objects, companions, enum entries and data classes too).
    Obj(Rc<Obj>),
    List(Rc<RefCell<ListVal>>),
    Set(Rc<RefCell<SetVal>>),
    Map(Rc<RefCell<MapVal>>),
    Pair(Rc<(Value, Value)>),
    Triple(Rc<(Value, Value, Value)>),
    /// `a..b`, `a until b`, `downTo`/`step` (Int only).
    Range(IntRange),
    Seq(Rc<SeqVal>),
    Fun(Rc<FunVal>),
    /// A library object a package defines (detekt's `Entity`, `FqName`, `Regex`, ...).
    Host(Rc<dyn HostValue>),
}

/// Shallow: primitives and strings print their value, everything else its kind (no cycles).
impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Unit => f.write_str("Unit"),
            Value::Null => f.write_str("null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(i) => write!(f, "{i}"),
            Value::Long(l) => write!(f, "{l}L"),
            Value::Double(d) => write!(f, "{d:?}"),
            Value::Char(c) => write!(f, "Char({c})"),
            Value::Str(s) => write!(f, "{:?}", s.to_string_lossy()),
            Value::Psi(id) => write!(f, "Psi({id})"),
            Value::ElementType(t) => write!(f, "ElementType({})", t.0),
            Value::Class(c) => write!(f, "Class({c:?})"),
            Value::Obj(_) => f.write_str("Obj"),
            Value::List(l) => write!(f, "List(len {})", l.borrow().items.len()),
            Value::Set(s) => write!(f, "Set(len {})", s.borrow().items.len()),
            Value::Map(m) => write!(f, "Map(len {})", m.borrow().keys.len()),
            Value::Pair(_) => f.write_str("Pair"),
            Value::Triple(_) => f.write_str("Triple"),
            Value::Range(_) => f.write_str("Range"),
            Value::Seq(_) => f.write_str("Seq"),
            Value::Fun(_) => f.write_str("Fun"),
            Value::Host(_) => f.write_str("Host"),
        }
    }
}

/// A module class instance.
pub struct Obj {
    pub class: ClassId,
    /// Backing fields, by `Class::fields` index (the class's own and its project superclasses').
    pub fields: RefCell<Vec<Value>>,
    /// The host part of an instance whose superclass is a host class (a detekt `Rule`'s config,
    /// description and findings), created by that host class's constructor row.
    pub base: RefCell<Option<Rc<dyn HostValue>>>,
    /// An enum entry's ordinal.
    pub ordinal: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct ListVal {
    pub items: Vec<Value>,
    /// `listOf`, `emptyList`, `toList` results: Kotlin's read-only view (writes are refused by
    /// admission; a write reaching one at run time is `UnsupportedOperationException`).
    pub read_only: bool,
}

/// An insertion-ordered set (`LinkedHashSet`: `setOf`, `mutableSetOf`, `toSet`).
#[derive(Clone, Debug, Default)]
pub struct SetVal {
    pub items: Vec<Value>,
    /// Hashes (`Ctx::hash`) of `items`, same order, for lookups.
    pub hashes: Vec<u64>,
    pub read_only: bool,
}

/// An insertion-ordered map (`LinkedHashMap`: `mapOf`, `mutableMapOf`, `associate`, `groupBy`).
#[derive(Clone, Debug, Default)]
pub struct MapVal {
    pub keys: Vec<Value>,
    pub values: Vec<Value>,
    pub hashes: Vec<u64>,
    pub read_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntRange {
    pub first: i32,
    pub last: i32,
    pub step: i32,
}

/// A lazy sequence: a source and the operations over it, pulled one element at a time (so that
/// `generateSequence(x) { it.parent }.takeWhile { ... }` ends, and exceptions happen where
/// Kotlin's would).
pub struct SeqVal {
    pub source: SeqSource,
    pub ops: Vec<SeqOp>,
}

pub enum SeqSource {
    /// `asSequence()` over a snapshot of a collection's elements.
    Of(Vec<Value>),
    /// `generateSequence(seed) { next }`; `seed: Value::Unit` is `generateSequence { next() }`
    /// (no seed).
    Generate { seed: Value, next: Value },
    /// PSI `parents` / `parentsWithSelf`.
    Parents { from: PsiId, with_self: bool },
    /// `lineSequence()`, `splitToSequence()` and others a package computes eagerly.
    Values(Vec<Value>),
}

pub enum SeqOp {
    Map(Value),
    MapNotNull(Value),
    Filter(Value),
    FilterNot(Value),
    FilterIsInstance(Ty),
    FlatMap(Value),
    TakeWhile(Value),
    DropWhile(Value),
    Take(u32),
    Drop(u32),
    WithIndex,
    Distinct,
}

/// A function value.
pub enum FunVal {
    /// A lambda, anonymous function, local function or `::f`, with its environment.
    Closure(Closure),
    /// A builtin (`String::isBlank`, `::listOf`), with its bound receiver if any.
    Builtin { id: RowId, bound: Option<Value> },
    /// A member by name on a bound receiver (`this::check`) or on its first argument
    /// (`KtElement::getText`).
    Member { name: Sym, bound: Option<Value> },
    /// `::RuleA`.
    Ctor(ClassId),
    /// (prototype) A Rust closure (`rt::lambda`).
    Native { params: usize, f: NativeLambda },
}

pub type NativeLambda = Rc<dyn Fn(&mut super::eval::Interp<'_>, Option<Value>, &[Value]) -> Res<Value>>;

pub struct Closure {
    pub fun: FunId,
    pub env: Env,
}

/// A frame: a function call's slots, its receivers, and the frame it is nested in (for lambdas
/// and local functions, which see and may write the enclosing function's locals).
pub type Env = Rc<Frame>;

pub struct Frame {
    pub slots: RefCell<Vec<Value>>,
    /// `RecvSlot::Dispatch`, `RecvSlot::Extension`.
    pub this: [Option<Value>; 2],
    pub parent: Option<Env>,
    /// Identifies the frame for non-local `return`, `break` and `continue`.
    pub id: u32,
    pub fun: Option<FunId>,
}

/// A library object of a package's own: detekt API values (P-detekt), compiler helper values
/// (`FqName`, `Name`, `ImportPath`, `TextRange`: P-psi), regular expressions and string builders
/// (P-stdlib).
pub trait HostValue: Any {
    /// Its class, for `is`, `as` and member lookup in the builtin table.
    fn class(&self) -> ClassRef;
    fn as_any(&self) -> &dyn Any;
    /// `equals`: `None` for identity (the default), `Some` for value types (`FqName`, `Name`,
    /// `RuleSetId`, `RuleName`, `TextRange`, ...).
    fn host_eq(&self, _other: &dyn HostValue) -> Option<bool> {
        None
    }
    /// `hashCode`, consistent with `host_eq`; `None` for identity.
    fn host_hash(&self) -> Option<u64> {
        None
    }
    /// `toString()`, when it is defined exactly; `None` stops the rule (`Unsupported`).
    fn to_kstring(&self) -> Option<KStr> {
        None
    }
    /// Its state, for the check that state shared across files stays as it was initialised
    /// (`shared.rs`): every value it holds (`StateSink::value`), what else of it can change
    /// (`data`), and `mutable` if it can change at all. The default is a value that holds no
    /// value and never changes (`FqName`, `Regex`, `Entity`, ...).
    fn shared_state(&self, _s: &mut dyn StateSink) {}
}

/// What [`HostValue::shared_state`] tells (`shared::Walker`).
pub trait StateSink {
    fn value(&mut self, v: &Value);
    fn data(&mut self, d: u64);
    /// It can change, and what changed can be read back.
    fn mutable(&mut self);
    /// It can change, but nothing a rule's code reads depends on the change (`Snapshot::carries`).
    fn mutable_unread(&mut self);
}

/// How evaluation leaves an expression other than with a value.
pub enum Unwind {
    /// A runtime stop: the rule's findings for the whole run are dropped.
    Stop(Box<Stop>),
    /// `return` to the frame with this id (non-local out of lambdas included).
    Return { frame: u32, value: Value },
    Break { frame: u32, id: LoopId },
    Continue { frame: u32, id: LoopId },
}

impl From<Stop> for Unwind {
    fn from(s: Stop) -> Unwind {
        Unwind::Stop(Box::new(s))
    }
}

/// What evaluation and builtins return. Builtins that call back into the evaluator
/// (`forEach { ... return }`) pass every `Unwind` through unchanged.
pub type Res<T> = Result<T, Unwind>;

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(KStr::new(s))
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// A new read-only list.
    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(RefCell::new(ListVal { items, read_only: true })))
    }

    /// A new mutable list.
    pub fn mutable_list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(RefCell::new(ListVal { items, read_only: false })))
    }

    /// Identity (`===`) for reference values, value equality for primitives and strings.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Unit, Value::Unit) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Long(a), Value::Long(b)) => a == b,
            (Value::Double(a), Value::Double(b)) => a.to_bits() == b.to_bits(),
            (Value::Char(a), Value::Char(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Psi(a), Value::Psi(b)) => a == b,
            (Value::ElementType(a), Value::ElementType(b)) => a == b,
            (Value::Class(a), Value::Class(b)) => a == b,
            (Value::Obj(a), Value::Obj(b)) => Rc::ptr_eq(a, b),
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
            (Value::Set(a), Value::Set(b)) => Rc::ptr_eq(a, b),
            (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b),
            (Value::Pair(a), Value::Pair(b)) => Rc::ptr_eq(a, b),
            (Value::Triple(a), Value::Triple(b)) => Rc::ptr_eq(a, b),
            (Value::Range(a), Value::Range(b)) => a == b,
            (Value::Seq(a), Value::Seq(b)) => Rc::ptr_eq(a, b),
            (Value::Fun(a), Value::Fun(b)) => Rc::ptr_eq(a, b),
            (Value::Host(a), Value::Host(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// P-eval additions (additive to the E0 interface): the library objects the evaluator itself
// produces or reads, and the collection, sequence and formatting helpers every package shares so
// that no two packages model one Kotlin behaviour twice.
// ---------------------------------------------------------------------------------------------

/// A `Map.Entry`: what iterating a map yields (`for (e in map)`, `for ((k, v) in map)`,
/// `map.entries`, `map.forEach { e -> }`). `key` / `value` / `component1` / `component2` are
/// answered by the evaluator natively (destructuring) and by P-stdlib's rows (`e.key`).
/// `equals` / `hashCode` / `toString` are Java's (`AbstractMap.SimpleEntry`: `k=v`).
pub struct EntryVal {
    pub key: Value,
    pub value: Value,
}

impl HostValue for EntryVal {
    fn class(&self) -> ClassRef {
        ClassRef::Builtin(BuiltinClass::MapEntry)
    }

    fn shared_state(&self, s: &mut dyn StateSink) {
        s.value(&self.key);
        s.value(&self.value);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    // The evaluator answers these natively for any key and value; a host without it (the
    // stdlib's conformance harness) gets them for primitive keys and values.
    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        let o = other.as_any().downcast_ref::<EntryVal>()?;
        Some(super::stdlib::prim_eq(&self.key, &o.key)? && super::stdlib::prim_eq(&self.value, &o.value)?)
    }

    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::new(&format!("{}={}", super::stdlib::prim_string(&self.key)?, super::stdlib::prim_string(&self.value)?)))
    }
}

/// An `IndexedValue` (`withIndex()`): a data class `(index, value)`.
pub struct IndexedVal {
    pub index: i32,
    pub value: Value,
}

impl HostValue for IndexedVal {
    fn class(&self) -> ClassRef {
        ClassRef::Builtin(BuiltinClass::IndexedValue)
    }

    fn shared_state(&self, s: &mut dyn StateSink) {
        s.value(&self.value);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        let o = other.as_any().downcast_ref::<IndexedVal>()?;
        Some(self.index == o.index && super::stdlib::prim_eq(&self.value, &o.value)?)
    }

    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::new(&format!("IndexedValue(index={}, value={})", self.index, super::stdlib::prim_string(&self.value)?)))
    }
}

/// `lazy { … }` (`SynchronizedLazyImpl`): the initializer runs once, on the first `value` /
/// `getValue`. P-stdlib's `lazy` row makes one with [`LazyVal::new`]; the evaluator reads a
/// delegated property or local through [`LazyVal::get`].
pub struct LazyVal {
    pub state: RefCell<LazyState>,
}

pub enum LazyState {
    /// Not yet initialised: the initializer (a function value).
    Init(Value),
    /// The initializer is running (a re-entrant read is a stop: the JVM would recurse).
    Running,
    Done(Value),
}

impl LazyVal {
    pub fn new(init: Value) -> Value {
        Value::Host(Rc::new(LazyVal { state: RefCell::new(LazyState::Init(init)) }))
    }

    /// The value, initialising it on first use.
    pub fn get(&self, host: &mut dyn Host) -> Res<Value> {
        let state = std::mem::replace(&mut *self.state.borrow_mut(), LazyState::Running);
        let init = match state {
            LazyState::Done(v) => {
                *self.state.borrow_mut() = LazyState::Done(v.clone());
                return Ok(v);
            }
            LazyState::Running => return Err(host.stop(Stop::unsupported("lazy value read while it initialises"))),
            LazyState::Init(f) => f,
        };
        match host.invoke(&init, &[]) {
            Ok(v) => {
                *self.state.borrow_mut() = LazyState::Done(v.clone());
                host.lazy_done(self, &v);
                Ok(v)
            }
            Err(u) => {
                *self.state.borrow_mut() = LazyState::Init(init);
                Err(u)
            }
        }
    }

    /// `isInitialized()`.
    pub fn is_initialized(&self) -> bool {
        matches!(&*self.state.borrow(), LazyState::Done(_))
    }

    /// The initializer while it is pending (the evaluator's closure bookkeeping looks at it).
    pub fn pending(&self) -> Option<Value> {
        match &*self.state.borrow() {
            LazyState::Init(f) => Some(f.clone()),
            _ => None,
        }
    }
}

impl HostValue for LazyVal {
    fn class(&self) -> ClassRef {
        ClassRef::Builtin(BuiltinClass::Lazy)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// An exception object (`IllegalStateException("…")`, `IllegalArgumentException(…)`): P-stdlib's
/// constructor rows make one; `throw` turns it into `StopKind::Exception(name)` with the message
/// as the stop's detail. Nothing catches it (`try` is refused).
pub struct ThrowableVal {
    /// The simple class name, as `StopKind::Exception` names it (`IllegalStateException`).
    pub name: &'static str,
    pub message: Option<KStr>,
}

impl HostValue for ThrowableVal {
    fn class(&self) -> ClassRef {
        ClassRef::Builtin(BuiltinClass::Throwable)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The value of a host value of type `T`, if it is one.
pub fn host_as<T: 'static>(v: &Value) -> Option<&T> {
    match v {
        Value::Host(h) => h.as_any().downcast_ref::<T>(),
        _ => None,
    }
}

/// The `Budget::Size` stop when a collection or string would grow past the budget.
pub fn check_size(host: &dyn Host, n: usize) -> Res<()> {
    if n > host.budgets().size as usize {
        return Err(host.stop(Stop::new(StopKind::Budget(Budget::Size), format!("{n} elements"))));
    }
    Ok(())
}

impl SetVal {
    /// The index of `v` (`Host::hash`, then `Host::equals(v, element)`, as `HashMap.getNode`).
    /// The set is not borrowed while `equals` runs (a project `equals` may read it).
    pub fn index_of(cell: &RefCell<SetVal>, host: &mut dyn Host, v: &Value) -> Res<Option<usize>> {
        let h = host.hash(v)?;
        let cands: Vec<(usize, Value)> = {
            let s = cell.borrow();
            s.hashes.iter().enumerate().filter(|(_, &x)| x == h).map(|(i, _)| (i, s.items[i].clone())).collect()
        };
        for (i, c) in cands {
            if host.equals(v, &c)? {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    /// `add`: `true` when it was not there (appended: insertion order).
    pub fn add(cell: &RefCell<SetVal>, host: &mut dyn Host, v: Value) -> Res<bool> {
        if SetVal::index_of(cell, host, &v)?.is_some() {
            return Ok(false);
        }
        let h = host.hash(&v)?;
        check_size(host, cell.borrow().items.len() + 1)?;
        let mut s = cell.borrow_mut();
        s.items.push(v);
        s.hashes.push(h);
        Ok(true)
    }

    /// `remove`: `true` when it was there (the others keep their order).
    pub fn remove(cell: &RefCell<SetVal>, host: &mut dyn Host, v: &Value) -> Res<bool> {
        let Some(i) = SetVal::index_of(cell, host, v)? else { return Ok(false) };
        let mut s = cell.borrow_mut();
        s.items.remove(i);
        s.hashes.remove(i);
        Ok(true)
    }

    /// A new set of `items` in first-occurrence order (`setOf`, `toSet`, `mutableSetOf`).
    pub fn of(host: &mut dyn Host, items: Vec<Value>, read_only: bool) -> Res<Value> {
        let cell = Rc::new(RefCell::new(SetVal { items: Vec::new(), hashes: Vec::new(), read_only }));
        for v in items {
            SetVal::add(&cell, host, v)?;
        }
        Ok(Value::Set(cell))
    }
}

impl MapVal {
    /// The index of key `k`.
    pub fn index_of(cell: &RefCell<MapVal>, host: &mut dyn Host, k: &Value) -> Res<Option<usize>> {
        let h = host.hash(k)?;
        let cands: Vec<(usize, Value)> = {
            let m = cell.borrow();
            m.hashes.iter().enumerate().filter(|(_, &x)| x == h).map(|(i, _)| (i, m.keys[i].clone())).collect()
        };
        for (i, c) in cands {
            if host.equals(k, &c)? {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    /// `get(k)`: `None` when absent.
    pub fn get(cell: &RefCell<MapVal>, host: &mut dyn Host, k: &Value) -> Res<Option<Value>> {
        Ok(MapVal::index_of(cell, host, k)?.map(|i| cell.borrow().values[i].clone()))
    }

    /// `put(k, v)`: the previous value. A new key goes last; an existing one keeps its place
    /// (`LinkedHashMap`).
    pub fn put(cell: &RefCell<MapVal>, host: &mut dyn Host, k: Value, v: Value) -> Res<Option<Value>> {
        if let Some(i) = MapVal::index_of(cell, host, &k)? {
            return Ok(Some(std::mem::replace(&mut cell.borrow_mut().values[i], v)));
        }
        let h = host.hash(&k)?;
        check_size(host, cell.borrow().keys.len() + 1)?;
        let mut m = cell.borrow_mut();
        m.keys.push(k);
        m.values.push(v);
        m.hashes.push(h);
        Ok(None)
    }

    /// `remove(k)`: the removed value.
    pub fn remove(cell: &RefCell<MapVal>, host: &mut dyn Host, k: &Value) -> Res<Option<Value>> {
        let Some(i) = MapVal::index_of(cell, host, k)? else { return Ok(None) };
        let mut m = cell.borrow_mut();
        m.keys.remove(i);
        m.hashes.remove(i);
        Ok(Some(m.values.remove(i)))
    }

    /// A new map of `pairs`, a later duplicate key replacing the value in the first key's place
    /// (`mapOf`, `associate`, `toMap`).
    pub fn of(host: &mut dyn Host, pairs: Vec<(Value, Value)>, read_only: bool) -> Res<Value> {
        let cell = Rc::new(RefCell::new(MapVal { keys: Vec::new(), values: Vec::new(), hashes: Vec::new(), read_only }));
        for (k, v) in pairs {
            MapVal::put(&cell, host, k, v)?;
        }
        Ok(Value::Map(cell))
    }
}

impl IntRange {
    /// `IntRange.EMPTY` (`1..0`).
    pub const EMPTY: IntRange = IntRange { first: 1, last: 0, step: 1 };

    pub fn is_empty(&self) -> bool {
        if self.step > 0 {
            self.first > self.last
        } else {
            self.first < self.last
        }
    }

    /// Whether `v` is one of the progression's elements (`v in range`: bounds for a step of
    /// one, `Iterable.contains` otherwise).
    pub fn contains(&self, v: i32) -> bool {
        let (f, l, s, v) = (self.first as i64, self.last as i64, self.step as i64, v as i64);
        if s > 0 {
            f <= v && v <= l && (s == 1 || (v - f) % s == 0)
        } else {
            l <= v && v <= f && (v - f) % s == 0
        }
    }

    /// The elements, lazily (`i64` arithmetic: no overflow at `Int.MAX_VALUE`).
    pub fn iter(&self) -> impl Iterator<Item = i32> {
        let (f, l, s) = (self.first as i64, self.last as i64, self.step as i64);
        let mut i = f;
        std::iter::from_fn(move || {
            if s == 0 || (s > 0 && i > l) || (s < 0 && i < l) {
                return None;
            }
            let v = i;
            i += s;
            Some(v as i32)
        })
    }
}

/// A pull iterator over a lazy sequence (`for (x in seq)`, and every terminal operation of
/// P-stdlib's): one element at a time through the operations, calling their lambdas exactly when
/// Kotlin's sequence iterators would.
///
/// `SeqSource::Generate { seed: Value::Unit, next }` is `generateSequence(next)` (no seed: every
/// element is `next()`); with a seed it is `generateSequence(seed, next)` (`next(previous)`).
pub struct SeqIter {
    seq: Rc<SeqVal>,
    src: SrcState,
    ops: Vec<OpState>,
}

enum SrcState {
    Index(usize),
    Gen { prev: Option<Value>, done: bool },
    Parents { cur: Option<PsiId>, skip_self: bool },
}

enum OpState {
    None,
    Count(u32),
    Done(bool),
    Inner(Option<Inner>),
    Seen(Rc<RefCell<SetVal>>),
}

enum Inner {
    Vals(Vec<Value>, usize),
    Seq(Box<SeqIter>),
}

impl SeqIter {
    pub fn new(seq: &Rc<SeqVal>) -> SeqIter {
        let src = match &seq.source {
            SeqSource::Of(_) | SeqSource::Values(_) => SrcState::Index(0),
            SeqSource::Generate { .. } => SrcState::Gen { prev: None, done: false },
            SeqSource::Parents { from, with_self } => SrcState::Parents { cur: Some(*from), skip_self: !*with_self },
        };
        let ops = seq
            .ops
            .iter()
            .map(|op| match op {
                SeqOp::Take(_) | SeqOp::Drop(_) | SeqOp::WithIndex => OpState::Count(0),
                SeqOp::TakeWhile(_) | SeqOp::DropWhile(_) => OpState::Done(false),
                SeqOp::FlatMap(_) => OpState::Inner(None),
                SeqOp::Distinct => OpState::Seen(Rc::new(RefCell::new(SetVal::default()))),
                _ => OpState::None,
            })
            .collect();
        SeqIter { seq: seq.clone(), src, ops }
    }

    /// The next element, `None` at the end.
    pub fn next(&mut self, host: &mut dyn Host) -> Res<Option<Value>> {
        let n = self.seq.ops.len();
        self.pull(n, host)
    }

    /// Every remaining element.
    pub fn collect(&mut self, host: &mut dyn Host) -> Res<Vec<Value>> {
        let mut out = Vec::new();
        while let Some(v) = self.next(host)? {
            check_size(host, out.len() + 1)?;
            out.push(v);
        }
        Ok(out)
    }

    fn source(&mut self, host: &mut dyn Host) -> Res<Option<Value>> {
        host.tick(1)?;
        let seq = self.seq.clone();
        match (&seq.source, &mut self.src) {
            (SeqSource::Of(v) | SeqSource::Values(v), SrcState::Index(i)) => {
                let r = v.get(*i).cloned();
                *i += 1;
                Ok(r)
            }
            (SeqSource::Generate { seed, next }, SrcState::Gen { prev, done }) => {
                if *done {
                    return Ok(None);
                }
                let v = match (prev.take(), seed) {
                    (None, Value::Unit) => host.invoke(next, &[])?,
                    (None, s) => s.clone(),
                    (Some(_), Value::Unit) => host.invoke(next, &[])?,
                    (Some(p), _) => host.invoke(next, &[p])?,
                };
                if v.is_null() {
                    *done = true;
                    return Ok(None);
                }
                *prev = Some(v.clone());
                Ok(Some(v))
            }
            (SeqSource::Parents { .. }, SrcState::Parents { cur, skip_self }) => {
                let Some(f) = host.file() else { return Err(host.stop(Stop::unsupported("PSI parents outside a file"))) };
                if *skip_self {
                    *skip_self = false;
                    *cur = cur.and_then(|n| f.view.parent(n));
                }
                let Some(n) = *cur else { return Ok(None) };
                *cur = f.view.parent(n);
                Ok(Some(Value::Psi(n)))
            }
            _ => Err(host.stop(Stop::unsupported("sequence state"))),
        }
    }

    fn pull(&mut self, level: usize, host: &mut dyn Host) -> Res<Option<Value>> {
        if level == 0 {
            return self.source(host);
        }
        let seq = self.seq.clone();
        let op = &seq.ops[level - 1];
        loop {
            match op {
                SeqOp::Map(f) => {
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    return Ok(Some(host.invoke(f, &[v])?));
                }
                SeqOp::MapNotNull(f) => {
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    let r = host.invoke(f, &[v])?;
                    if !r.is_null() {
                        return Ok(Some(r));
                    }
                }
                SeqOp::Filter(f) | SeqOp::FilterNot(f) => {
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    let keep = matches!(op, SeqOp::Filter(_));
                    match host.invoke(f, &[v.clone()])? {
                        Value::Bool(b) if b == keep => return Ok(Some(v)),
                        Value::Bool(_) => {}
                        _ => return Err(host.stop(Stop::unsupported("a predicate returned a non-Boolean"))),
                    }
                }
                SeqOp::FilterIsInstance(ty) => {
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    if host.is_instance(&v, ty) {
                        return Ok(Some(v));
                    }
                }
                SeqOp::FlatMap(f) => {
                    if let OpState::Inner(Some(inner)) = &mut self.ops[level - 1] {
                        let next = match inner {
                            Inner::Vals(v, i) => {
                                *i += 1;
                                v.get(*i - 1).cloned()
                            }
                            Inner::Seq(s) => s.next(host)?,
                        };
                        if next.is_some() {
                            return Ok(next);
                        }
                        self.ops[level - 1] = OpState::Inner(None);
                    }
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    let r = host.invoke(f, &[v])?;
                    let inner = match &r {
                        Value::Seq(s) => Inner::Seq(Box::new(SeqIter::new(s))),
                        Value::List(l) => Inner::Vals(l.borrow().items.clone(), 0),
                        Value::Set(s) => Inner::Vals(s.borrow().items.clone(), 0),
                        _ => return Err(host.stop(Stop::unsupported("flatMap over a value that is not a collection or sequence"))),
                    };
                    self.ops[level - 1] = OpState::Inner(Some(inner));
                }
                SeqOp::TakeWhile(f) => {
                    if let OpState::Done(true) = self.ops[level - 1] {
                        return Ok(None);
                    }
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    match host.invoke(f, &[v.clone()])? {
                        Value::Bool(true) => return Ok(Some(v)),
                        Value::Bool(false) => {
                            self.ops[level - 1] = OpState::Done(true);
                            return Ok(None);
                        }
                        _ => return Err(host.stop(Stop::unsupported("a predicate returned a non-Boolean"))),
                    }
                }
                SeqOp::DropWhile(f) => {
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    if let OpState::Done(true) = self.ops[level - 1] {
                        return Ok(Some(v));
                    }
                    match host.invoke(f, &[v.clone()])? {
                        Value::Bool(true) => {}
                        Value::Bool(false) => {
                            self.ops[level - 1] = OpState::Done(true);
                            return Ok(Some(v));
                        }
                        _ => return Err(host.stop(Stop::unsupported("a predicate returned a non-Boolean"))),
                    }
                }
                SeqOp::Take(n) => {
                    let OpState::Count(c) = &mut self.ops[level - 1] else { unreachable!() };
                    if *c >= *n {
                        return Ok(None);
                    }
                    *c += 1;
                    return self.pull(level - 1, host);
                }
                SeqOp::Drop(n) => {
                    while matches!(self.ops[level - 1], OpState::Count(c) if c < *n) {
                        if let OpState::Count(c) = &mut self.ops[level - 1] {
                            *c += 1;
                        }
                        if self.pull(level - 1, host)?.is_none() {
                            return Ok(None);
                        }
                    }
                    return self.pull(level - 1, host);
                }
                SeqOp::WithIndex => {
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    let OpState::Count(c) = &mut self.ops[level - 1] else { unreachable!() };
                    let index = *c as i32;
                    *c += 1;
                    return Ok(Some(Value::Host(Rc::new(IndexedVal { index, value: v }))));
                }
                SeqOp::Distinct => {
                    let Some(v) = self.pull(level - 1, host)? else { return Ok(None) };
                    let OpState::Seen(seen) = &self.ops[level - 1] else { unreachable!() };
                    let seen = seen.clone();
                    if SetVal::add(&seen, host, v.clone())? {
                        return Ok(Some(v));
                    }
                }
            }
        }
    }
}

/// `java.lang.Double.toString` (JDK 19+: the shortest decimal that rounds to the value, like
/// Rust's `{}`), laid out as Java does: plain for `1e-3 <= |d| < 1e7` with at least one digit
/// after the point, else `d.dddE±n`.
pub fn java_double_to_string(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // `{:e}`: shortest round-trip digits, `d[.ddd]e[-]x`.
    let mut e = format!("{:e}", d.abs());
    if !e.contains('.') {
        // One digit: Java picks the decimal of one *or two* digits closest to the value
        // (`Double.MIN_VALUE` is `4.9E-324`, not `5.0E-324`).
        let two = format!("{:.1e}", d.abs());
        if two.parse::<f64>() == Ok(d.abs()) {
            e = two;
        }
    }
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let mut digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let sign = if d < 0.0 { "-" } else { "" };
    let abs = d.abs();
    if (1e-3..1e7).contains(&abs) {
        let point = exp + 1; // digits before the point
        let s = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if point as usize >= digits.len() {
            format!("{}{}.0", digits, "0".repeat(point as usize - digits.len()))
        } else {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        };
        format!("{sign}{s}")
    } else {
        let frac = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{sign}{}.{}E{}", &digits[..1], frac, exp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_count_utf16_units() {
        let s = KStr::new("a\u{e9}\u{1F600}b");
        assert_eq!(s.len(), 5);
        assert!(!s.is_ascii());
        assert_eq!(s.unit_at(0), Some(b'a' as u16));
        assert_eq!(s.unit_at(1), Some(0xE9));
        assert_eq!(s.unit_at(2), Some(0xD83D));
        assert_eq!(s.unit_at(9), None);
        assert_eq!(s.substring(1, 2).unwrap().as_str(), Some("\u{e9}"));
        // Half of a surrogate pair is a lone surrogate: kept as UTF-16.
        let half = s.substring(2, 3).unwrap();
        assert_eq!(half.len(), 1);
        assert_eq!(half.as_str(), None);
        assert_eq!(half.concat(&s.substring(3, 4).unwrap()).as_str(), Some("\u{1F600}"));
        assert_eq!(s.substring(3, 2), None);
        assert_eq!(s.substring(0, 6), None);
    }

    #[test]
    fn ascii_strings_take_the_fast_path_and_agree() {
        let s = KStr::new("hello");
        assert!(s.is_ascii());
        assert_eq!(s.substring(1, 3).unwrap().as_str(), Some("el"));
        assert_eq!(s, KStr::from_units(&"hello".encode_utf16().collect::<Vec<_>>()));
        assert_eq!(s.concat(&KStr::new("!")).as_str(), Some("hello!"));
    }

    #[test]
    fn string_order_is_utf16_order() {
        // U+FF5E sorts after U+1F600 in UTF-8 bytes but before it in UTF-16 units.
        let a = KStr::new("\u{FF5E}");
        let b = KStr::new("\u{1F600}");
        assert!(a.as_str().unwrap() < b.as_str().unwrap());
        assert!(a > b);
        assert!(KStr::new("abc") < KStr::new("abd"));
    }

    #[test]
    fn java_hash_of_strings() {
        assert_eq!(java_string_hash(&KStr::new("")), 0);
        assert_eq!(java_string_hash(&KStr::new("a")), 97);
        assert_eq!(java_string_hash(&KStr::new("hello")), 99162322);
    }

    #[test]
    fn identity_and_value_sameness() {
        let l = Value::list(vec![Value::Int(1)]);
        assert!(l.same(&l.clone()));
        assert!(!l.same(&Value::list(vec![Value::Int(1)])));
        assert!(Value::str("x").same(&Value::str("x")));
        assert!(Value::Psi(3).same(&Value::Psi(3)));
        assert!(!Value::Int(1).same(&Value::Long(1)));
    }
}
