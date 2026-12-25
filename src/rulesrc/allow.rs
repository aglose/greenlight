//! The allow-list: the one builtin table, and the evaluator's host interface its rows call.
//!
//! **Frozen interface (E0).** Owner of the types and of [`Table`]: P-eval. Rows are registered
//! by their packages from their own files, so no two packages edit one list:
//!
//! | Rows | Registered by | File |
//! |---|---|---|
//! | Kotlin stdlib and the JDK members rules use | P-stdlib | `stdlib/mod.rs` → `stdlib::register` |
//! | PSI members, psiUtil, `KtTokens`, `PsiTreeUtil`, `KtPsiUtil` | P-psi | `psi/members.rs`, `psi/tokens.rs` |
//! | detekt's API, both generations | P-detekt | `detekt/mod.rs` → `detekt::register` |
//! | Language constructs (not calls) | P-lower | `admit.rs` → `admit::LANGUAGE` |
//!
//! One table serves three readers, so they cannot disagree (it replaces v0.2.4's four
//! per-kind tables, `LangRow` aside):
//!
//! - **admission** (`admit.rs`) admits a call only if a `Verified` row of that name and arity
//!   exists for the receiver's possible classes; the first one without is the refusal;
//! - the **evaluator** (`eval.rs`) calls the row's function ([`Table::member`] on the run-time
//!   class);
//! - **`greenlight rules --source-subset`** prints the rows.
//!
//! A row that turns out wrong is removed (or set back to `Unverified`), never patched around: the
//! rules that needed it go back to being refused (a miss) instead of running inexactly.

use super::ir::{ClassRef, Pos, Ty};
use super::psi::{FileCx, PsiId, VisitMethod};
use super::spec::{ApiGen, Budgets, RefusalKind, Stop};
use super::value::{KStr, Res, Unwind, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

/// A row of the table: its index.
pub type RowId = u32;

/// Kotlin and JDK classes the stdlib models. Nobody matches this exhaustively without a `_`
/// arm, so P-stdlib may add a variant (announced in `docs/RULESRC.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BuiltinClass {
    Any,
    Unit,
    Nothing,
    Boolean,
    Int,
    Long,
    Double,
    Char,
    Number,
    Comparable,
    CharSequence,
    String,
    Iterable,
    Collection,
    List,
    MutableList,
    Set,
    MutableSet,
    Map,
    MutableMap,
    MapEntry,
    Pair,
    Triple,
    IntRange,
    CharRange,
    IndexedValue,
    Sequence,
    Array,
    Function,
    Lazy,
    Regex,
    RegexOption,
    MatchResult,
    StringBuilder,
    Comparator,
    Enum,
    KClass,
    Throwable,
    /// `groupingBy { }` (P-stdlib; only `eachCount()` is modelled).
    Grouping,
}

/// detekt API and compiler helper classes: the host side of the shim (P-detekt) and of the PSI
/// view (P-psi). One enum for both generations; what a row does may depend on `Host::gen`.
/// Nobody matches this exhaustively without a `_` arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HostClass {
    // detekt API (both generations unless noted)
    Rule,
    /// 1.x `BaseRule`.
    BaseRule,
    /// `DetektVisitor` / `KtTreeVisitorVoid` / `KtVisitorVoid` (the visitor bases a rule extends).
    Visitor,
    RuleSetProvider,
    RuleSet,
    /// 2.x.
    RuleSetId,
    /// 2.x.
    RuleName,
    Config,
    Entity,
    Location,
    SourceLocation,
    TextLocation,
    /// 2.x `Finding`; 1.x `Finding` interface.
    Finding,
    /// 1.x.
    CodeSmell,
    /// 1.x.
    CorrectableCodeSmell,
    /// 1.x.
    ThresholdedCodeSmell,
    /// 1.x.
    Metric,
    /// 1.x.
    Issue,
    /// 1.x `Severity` (2.x's is configuration only).
    Severity,
    /// 1.x.
    Debt,
    /// The `ReadOnlyProperty` `config(…)` returns.
    ConfigProperty,
    // compiler helpers (P-psi)
    FqName,
    Name,
    ImportPath,
    TextRange,
    /// `IElementType`, `KtToken`, `KtModifierKeywordToken`, `KtSingleValueToken`.
    ElementType,
    TokenSet,
    /// `ASTNode` (only `elementType`, `text`, `chars`, `psi`).
    AstNode,
    /// `com.intellij.openapi.vfs.VirtualFile` (`path`, `name`).
    VirtualFile,
    /// `org.jetbrains.kotlin.descriptors.annotations.AnnotationUseSiteTarget` (`renderName`).
    AnnotationUseSiteTarget,
    /// Holders of static members.
    KtTokens,
    KtNodeTypes,
    KtStubElementTypes,
    KtPsiUtil,
    PsiTreeUtil,
    OperatorNameConventions,
    // The Analysis API subset (`detekt/analysis.rs`, 2.x `RequiresAnalysisApi` rules only).
    /// `KaSession`: the receiver of `analyze(element) { … }`.
    KaSession,
    /// 2.x `dev.detekt.api.RequiresAnalysisApi`: the marker of a rule that runs only with types
    /// (`--analysis-mode full`), and may use the Analysis API subset.
    RequiresAnalysisApi,
    /// `KaType`: what `returnType` gives.
    KaType,
    /// `org.jetbrains.kotlin.name.ClassId`.
    ClassId,
    /// `org.jetbrains.kotlin.name.CallableId`: what `KaCallableSymbol.callableId` gives (nullable).
    CallableId,
    /// `KaSymbol`: what `KtReference.resolveToSymbol()` gives (nullable).
    KaSymbol,
    /// `KaVariableSymbol` (a `KaSymbol` and a `KaNamedSymbol`): what `KtParameter.symbol` gives.
    KaVariableSymbol,
    /// `org.jetbrains.kotlin.idea.references.KtReference` (and its `KtSimpleNameReference`): what
    /// `mainReference` gives.
    KtReference,
    /// `KaCallInfo`: what `KtElement.resolveToCall()` gives (nullable).
    KaCallInfo,
    /// `KaVariableAccessCall`: what `KaCallInfo.successfulVariableAccessCall()` gives (nullable).
    KaVariableAccessCall,
    /// `KaFunctionCall<*>`: what `KaCallInfo.singleFunctionCallOrNull()` gives (nullable).
    KaFunctionCall,
    /// `KaFunctionSymbol`: a function call's `symbol` (not a `KaNamedSymbol`: no `name`).
    KaFunctionSymbol,
    KaConstructorSymbol,
    /// `KaVariableSignature<KaValueParameterSymbol>`: a value of a function call's
    /// `argumentMapping`.
    KaVariableSignature,
}

/// Which generations a row exists in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gens {
    Both,
    Only(ApiGen),
}

impl Gens {
    pub fn has(self, g: ApiGen) -> bool {
        match self {
            Gens::Both => true,
            Gens::Only(o) => o == g,
        }
    }
}

/// Whose member a row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// A member of a class, or an extension on it (Kotlin stdlib and psiUtil extensions are rows
    /// of the class they extend, flagged `Row::extension`). Static members (`KtTokens.EQ`,
    /// `Entity.from`, `Config.empty`) are rows of their holder: `Class(ClassRef::Host(…))` with
    /// `MemberKind::Constant` / `Static`.
    Class(ClassRef),
    /// A top-level function or property of a package (`kotlin.collections.listOf`,
    /// `org.jetbrains.kotlin.psi.psiUtil.getStrictParentOfType` called without a receiver).
    TopLevel(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberKind {
    Method,
    Property,
    Constructor,
    /// A top-level function.
    Function,
    /// A static method (`Entity.from`, `PsiTreeUtil.getParentOfType`).
    Static,
    /// A static constant (`KtTokens.PRIVATE_KEYWORD`, `Config.empty`, `Debt.FIVE_MINS`).
    Constant,
}

/// How many arguments (a trailing lambda counts); `max == u8::MAX` for vararg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arity {
    pub min: u8,
    pub max: u8,
}

impl Arity {
    pub const fn exactly(n: u8) -> Arity {
        Arity { min: n, max: n }
    }

    pub const fn range(min: u8, max: u8) -> Arity {
        Arity { min, max }
    }

    pub fn takes(self, n: usize) -> bool {
        n >= self.min as usize && (self.max == u8::MAX || n <= self.max as usize)
    }
}

/// What proves a row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Evidence {
    /// The real compiler's value on every element of the member corpus
    /// (`tests/rulesrc/members/*.members`, `tools/rulesrc/members-dump.sh`).
    MemberDump,
    /// A probe rule run by real detekt (`tools/rulesrc/probe`, `PROBE-FINDINGS.md`).
    Probe,
    /// Outputs written once by the real Kotlin runtime (`tests/rulesrc/conformance/`).
    Conformance,
    /// Not proven yet (only with `RowStatus::Unverified` or `Refused`).
    None,
}

/// Whether a row may be admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowStatus {
    /// Proven against its oracle: admitted.
    Verified,
    /// Written but not yet proven: listed by `--source-subset` as pending, refused when reached
    /// (`unknown-member`).
    Unverified,
    /// Known and refused on purpose (`nextSibling` is `CommentNavigation`): a precise refusal.
    Refused(RefusalKind),
}

/// Which package's table a row belongs to (`--source-subset` groups by it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Stdlib,
    Psi,
    Detekt,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Stdlib => "stdlib",
            Source::Psi => "psi",
            Source::Detekt => "detekt-api",
        }
    }
}

/// A call into a row, its arguments normalised by the evaluator: named arguments placed by
/// `Row::params`, arguments left to their default `None`, a trailing lambda last.
pub struct Args<'a> {
    pub recv: Option<Value>,
    pub args: &'a [Option<Value>],
    /// Reified type arguments (`getStrictParentOfType<KtClass>()`, `filterIsInstance<T>()`).
    pub type_args: &'a [Ty],
    /// The call's place, for stops.
    pub at: Pos,
    /// The row's `data`.
    pub data: u32,
}

impl Args<'_> {
    /// Argument `i`, or `None` when it was left to its default.
    pub fn get(&self, i: usize) -> Option<&Value> {
        self.args.get(i).and_then(|a| a.as_ref())
    }

    /// Argument `i`; `Value::Unit` when it was left to its default.
    pub fn arg(&self, i: usize) -> Value {
        self.get(i).cloned().unwrap_or(Value::Unit)
    }

    /// The receiver; `Value::Null` for none.
    pub fn this(&self) -> Value {
        self.recv.clone().unwrap_or(Value::Null)
    }
}

/// A row's function.
pub type BuiltinFn = fn(&mut dyn Host, Args<'_>) -> Result<Value, Unwind>;

/// One allow-list row.
#[derive(Clone)]
pub struct Row {
    pub source: Source,
    pub owner: Owner,
    pub name: &'static str,
    pub kind: MemberKind,
    pub arity: Arity,
    /// Parameter names, for named arguments (`contains(x, ignoreCase = true)`).
    pub params: &'static [&'static str],
    /// A Kotlin extension function (dispatched statically by Kotlin: admission compares it with
    /// members and project extensions of the same name: `static-dispatch`).
    pub extension: bool,
    /// The package the name must be imported from when called unqualified
    /// (`org.jetbrains.kotlin.psi.psiUtil`); `None` for members and default imports.
    pub import: Option<&'static str>,
    pub gens: Gens,
    pub status: RowStatus,
    pub evidence: Evidence,
    /// Whether the function calls back into the evaluator with a lambda that may hold a
    /// non-local `return` / `break` / `continue` (Kotlin's `inline` stdlib functions:
    /// `forEach`, `let`, `any`): such a row passes every `Unwind` through unchanged.
    pub inline: bool,
    pub f: BuiltinFn,
    /// A datum for `f` (`Args::data`): one function serves a table of rows (each `KtTokens`
    /// constant, each zero-argument PSI member) by index.
    pub data: u32,
    /// One line for `--source-subset` (semantics, pitfalls).
    pub doc: &'static str,
    /// A member extension of this class (`KaSession`'s `KtDeclarationWithReturnType.returnType`,
    /// `KaType.isBooleanType`): callable only where such a receiver is in scope. Lowering binds
    /// it statically there (`Callee::Builtin`); every other lookup (`Table::member`,
    /// `admit::TableRows`) does not see it. `None` for every other row.
    pub implicit: Option<HostClass>,
}

/// The table.
#[derive(Default)]
pub struct Table {
    rows: Vec<Row>,
    by_name: HashMap<&'static str, Vec<RowId>>,
}

impl Table {
    pub fn new() -> Table {
        Table::default()
    }

    pub fn add(&mut self, row: Row) -> RowId {
        let id = self.rows.len() as RowId;
        self.by_name.entry(row.name).or_default().push(id);
        self.rows.push(row);
        id
    }

    pub fn row(&self, id: RowId) -> &Row {
        &self.rows[id as usize]
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Every row of a name, in registration order.
    pub fn named(&self, name: &str) -> &[RowId] {
        self.by_name.get(name).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// The row a member call resolves to on a receiver of run-time class `class`: of the rows of
    /// that name and arity in `gen` whose owner `class` is a subtype of (`is_sub(class, owner)`),
    /// the one with the most specific owner. `None` when there is none.
    pub fn member(&self, class: ClassRef, name: &str, args: usize, gen: ApiGen, is_sub: &dyn Fn(ClassRef, ClassRef) -> bool) -> Option<RowId> {
        let mut best: Option<(RowId, ClassRef)> = None;
        for &id in self.named(name) {
            let r = self.row(id);
            let Owner::Class(owner) = r.owner else { continue };
            if r.implicit.is_some() || !r.gens.has(gen) || !r.arity.takes(args) || !is_sub(class, owner) {
                continue;
            }
            match best {
                Some((_, b)) if !(is_sub(owner, b) && owner != b) => {}
                _ => best = Some((id, owner)),
            }
        }
        best.map(|(id, _)| id)
    }

    /// A top-level row by name and arity (`listOf`, `Regex`, `getStrictParentOfType`), with the
    /// package it lives in (`kotlin.collections`, `org.jetbrains.kotlin.psi.psiUtil`).
    pub fn top_level(&self, name: &str, args: usize, gen: ApiGen) -> Option<RowId> {
        self.named(name).iter().copied().find(|&id| {
            let r = self.row(id);
            matches!(r.owner, Owner::TopLevel(_)) && r.implicit.is_none() && r.gens.has(gen) && r.arity.takes(args)
        })
    }

    /// A member extension of an implicit receiver of class `implicit` (`Row::implicit`) named
    /// `name`, of that arity, whose owner `recv` may be (`is_sub(recv, owner)`), for lowering's
    /// static binding in an analysis session.
    pub fn implicit_member(&self, implicit: HostClass, recv: ClassRef, name: &str, call: bool, args: usize, gen: ApiGen, is_sub: &dyn Fn(ClassRef, ClassRef) -> bool) -> Option<RowId> {
        self.named(name).iter().copied().find(|&id| {
            let r = self.row(id);
            let Owner::Class(owner) = r.owner else { return false };
            let kind_ok = if call { r.kind == MemberKind::Method } else { r.kind == MemberKind::Property };
            r.implicit == Some(implicit) && kind_ok && r.gens.has(gen) && r.arity.takes(args) && is_sub(recv, owner)
        })
    }

    /// How many rows each source has, for `--source-subset`.
    pub fn count(&self, source: Source) -> usize {
        self.rows.iter().filter(|r| r.source == source).count()
    }

    /// The table every run uses: each package's rows, registered once.
    pub fn global() -> &'static Table {
        static TABLE: OnceLock<Table> = OnceLock::new();
        TABLE.get_or_init(|| {
            let mut t = Table::new();
            super::stdlib::register(&mut t);
            super::psi::members::register(&mut t);
            super::psi::tokens::register(&mut t);
            super::detekt::register(&mut t);
            super::detekt::analysis::register(&mut t);
            t
        })
    }
}

/// What a row may ask of the evaluator. Implemented by `eval::Interp`; rows never see the
/// evaluator's own types, so P-stdlib, P-psi and P-detekt build against this trait alone.
///
/// Every method that can run rule code returns `Res`: a row passes an `Unwind` it gets back
/// through unchanged (a non-local `return` out of `forEach { }` travels through `forEach`'s row).
pub trait Host {
    fn gen(&self) -> ApiGen;
    /// The file being checked: `None` while a provider or constructor is evaluated outside any
    /// file (the inventory).
    fn file(&self) -> Option<FileCx<'_>>;
    fn budgets(&self) -> Budgets;
    /// Call a function value (a lambda, a reference, a builtin row value).
    fn invoke(&mut self, f: &Value, args: &[Value]) -> Res<Value>;
    /// Call a function value with a receiver (`apply`, `run`, `with`, `buildString`).
    fn invoke_with_receiver(&mut self, f: &Value, recv: Value, args: &[Value]) -> Res<Value>;
    /// The number of parameters a project function value (a lambda, a local function, `::f`)
    /// declares; `None` for any other value. `map.forEach { k, v -> }` is Java's
    /// `Map.forEach(BiConsumer)`, `map.forEach { e -> }` Kotlin's (one `Map.Entry`).
    fn fun_params(&self, _f: &Value) -> Option<usize> {
        None
    }
    /// Call a member by name on a value, dispatching as `Callee::Method` does (a project
    /// object's `toString`, `compareTo`, an override of a host base's open member).
    fn call_member(&mut self, recv: &Value, name: &str, args: &[Value]) -> Res<Value>;
    /// Read a property by name on a value, as `Expr::Get` does.
    fn get_member(&mut self, recv: &Value, name: &str) -> Res<Value>;
    /// `==` (`equals`: data classes, host values, strings by value; PSI by identity).
    fn equals(&mut self, a: &Value, b: &Value) -> Res<bool>;
    /// `hashCode`, for sets and maps (consistent with `equals`).
    fn hash(&mut self, v: &Value) -> Res<u64>;
    /// `toString()` as Kotlin prints it (templates, `joinToString`). A stop where it is not exact
    /// (a PSI element's debug name, until verified).
    fn to_kstring(&mut self, v: &Value) -> Res<KStr>;
    /// `compareTo` (`sorted`, `maxOf`).
    fn compare(&mut self, a: &Value, b: &Value) -> Res<std::cmp::Ordering>;
    /// The run-time class of a value.
    fn class_of(&self, v: &Value) -> ClassRef;
    /// `v is ty` (null is an instance only of a nullable type).
    fn is_instance(&self, v: &Value, ty: &Ty) -> bool;
    /// Whether `a` is `b` or a subtype of it.
    fn is_subclass(&self, a: ClassRef, b: ClassRef) -> bool;
    /// A class's simple name (`javaClass.simpleName`, `this::class.simpleName`).
    fn class_name(&self, c: ClassRef) -> String;
    /// Spend evaluation steps (a row that loops spends one per element).
    fn tick(&mut self, n: u64) -> Res<()>;
    /// A stop at the current position.
    fn stop(&self, s: Stop) -> Unwind;
    /// `element.accept(visitor)`: the detekt walk from `node` with `visitor` (a rule instance).
    fn accept(&mut self, node: PsiId, visitor: &Value) -> Res<()>;
    /// The default body of `visitX` (what `super.visitX(node)` runs): its delegation chain, down
    /// to `visitElement`'s `acceptChildren`.
    fn default_visit(&mut self, method: VisitMethod, node: PsiId, visitor: &Value) -> Res<()>;
    /// A `lazy { }` finished initialising with `value` (the evaluator remembers it for the
    /// shared-state check, `shared.rs`).
    fn lazy_done(&mut self, _lazy: &super::value::LazyVal, _value: &Value) {}
    /// `returnType` of the declaration `node` of the file, as `types::Types` answers it; `None`
    /// when the evaluator has no resolver (a wiring bug: the row stops `Unsupported`).
    fn return_type(&mut self, _node: PsiId) -> Option<super::types::KaTy> {
        None
    }
    /// The package of a class the resolver knows (`types::Types::package_of`).
    fn package_of(&mut self, _fq: &str) -> Option<String> {
        None
    }
    /// `symbol` of the parameter `node` of the file (`types::Types::parameter_symbol`); `None`
    /// when the evaluator has no resolver.
    fn parameter_symbol(&mut self, _node: PsiId) -> Option<super::types::KaSym> {
        None
    }
    /// `mainReference.resolveToSymbol()` of the name expression `node` of the file
    /// (`types::Types::reference_symbol`); `None` when the evaluator has no resolver.
    fn reference_symbol(&mut self, _node: PsiId) -> Option<super::types::KaSym> {
        None
    }
    /// The function call `resolveToCall()` of the element `node` of the file stands for
    /// (`types::Types::function_call`), its argument expressions as elements: `Err` (why) where
    /// greenlight is not certain of it; `None` when the evaluator has no resolver.
    fn function_call(&mut self, _node: PsiId) -> Option<Result<super::types::KaFnCall<PsiId>, String>> {
        None
    }
    /// An analysis session starts (`analyze`): its id.
    fn session_enter(&mut self) -> u32 {
        0
    }
    /// The session `id` ends, however its block ends.
    fn session_exit(&mut self, _id: u32) {}
    /// The innermost open session.
    fn session_current(&self) -> Option<u32> {
        None
    }
    /// Whether the session `id` is open.
    fn session_live(&self, _id: u32) -> bool {
        false
    }
}

/// A construct of the language subset (not a call): what lowering accepts, for
/// `--source-subset`. The table is `admit::LANGUAGE` (P-lower).
pub struct LangRow {
    /// As `--source-subset` prints it: `if / else`, `when with subject`, `string template`.
    pub construct: &'static str,
    pub status: RowStatus,
    pub evidence: Evidence,
}

/// One table's name and size, for `--source-subset`.
pub struct TableSummary {
    pub name: &'static str,
    /// Rows admission accepts (`Verified`).
    pub rows: usize,
    /// Rows written but not proven (`Unverified`), and rows refused on purpose.
    pub pending: usize,
    pub refused: usize,
}

/// The tables, in the order `--source-subset` prints them.
pub fn tables() -> Vec<TableSummary> {
    let t = Table::global();
    let lang = super::admit::LANGUAGE;
    let count = |s: &RowStatus| match s {
        RowStatus::Verified => (1, 0, 0),
        RowStatus::Unverified => (0, 1, 0),
        RowStatus::Refused(_) => (0, 0, 1),
    };
    let sum = |name: &'static str, it: &mut dyn Iterator<Item = &RowStatus>| {
        let (rows, pending, refused) = it.map(count).fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
        TableSummary { name, rows, pending, refused }
    };
    let of = |s: Source| sum(s.name(), &mut t.rows().iter().filter(move |r| r.source == s).map(|r| &r.status));
    vec![sum("language", &mut lang.iter().map(|r| &r.status)), of(Source::Psi), of(Source::Stdlib), of(Source::Detekt)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rulesrc::ir::ClassRef;

    fn nothing(_: &mut dyn Host, _: Args<'_>) -> Result<Value, Unwind> {
        Ok(Value::Unit)
    }

    fn row(owner: ClassRef, name: &'static str, arity: Arity) -> Row {
        Row { source: Source::Stdlib, owner: Owner::Class(owner), name, kind: MemberKind::Method, arity, params: &[], extension: false, import: None, gens: Gens::Both, status: RowStatus::Verified, evidence: Evidence::Conformance, inline: false, f: nothing, data: 0, doc: "", implicit: None }
    }

    #[test]
    fn member_lookup_takes_the_most_specific_owner() {
        let cs = ClassRef::Builtin(BuiltinClass::CharSequence);
        let s = ClassRef::Builtin(BuiltinClass::String);
        let mut t = Table::new();
        let general = t.add(row(cs, "contains", Arity::range(1, 2)));
        let specific = t.add(row(s, "contains", Arity::exactly(1)));
        let is_sub = |a: ClassRef, b: ClassRef| a == b || (a == s && b == cs);
        assert_eq!(t.member(s, "contains", 1, ApiGen::V2, &is_sub), Some(specific));
        assert_eq!(t.member(s, "contains", 2, ApiGen::V2, &is_sub), Some(general));
        assert_eq!(t.member(cs, "contains", 1, ApiGen::V2, &is_sub), Some(general));
        assert_eq!(t.member(ClassRef::Builtin(BuiltinClass::Int), "contains", 1, ApiGen::V2, &is_sub), None);
        assert_eq!(t.named("contains").len(), 2);
        assert_eq!(t.count(Source::Stdlib), 2);
        assert!(Arity { min: 0, max: u8::MAX }.takes(40));
        assert!(Gens::Only(ApiGen::V1).has(ApiGen::V1) && !Gens::Only(ApiGen::V1).has(ApiGen::V2));
    }

    #[test]
    fn the_global_table_builds_and_its_rows_carry_their_evidence() {
        let t = Table::global();
        // (E0 admitted nothing; each package's rows arrive as they are proven: a `Verified` row has
        // its evidence, a row without evidence is not `Verified`.)
        assert!(t.rows().iter().all(|r| (r.status == RowStatus::Verified) == (r.evidence != Evidence::None) || matches!(r.status, RowStatus::Refused(_))), "a Verified row needs evidence");
        let s = tables();
        assert_eq!(s.iter().map(|s| s.name).collect::<Vec<_>>(), ["language", "psi", "stdlib", "detekt-api"]);
        assert_eq!(s[1].pending + s[1].refused + s[1].rows, t.count(Source::Psi));
        assert!(s[1].rows > 0 && s[2].rows > 0);
    }
}
