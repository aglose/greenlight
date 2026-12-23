//! Admission. **Frozen interface (E0); owner: P-lower.** A rule is admitted whole or refused
//! whole, decided over the call graph reachable from its entry points, by name and arity (not
//! over every same-named member). Frozen: `LANGUAGE`, `Entry`, `entry_points`, `admit_rule`,
//! `admit_provider`.
//!
//! Entry points of a rule class: its constructor (superclass constructor arguments, property
//! initialisers, `init` blocks, delegates), every override of a visitor method, `visit`,
//! `preVisit`, `postVisit`, `visitCondition`, and the identity members (`ruleName`, `ruleId`,
//! `issue`, `defaultRuleIdAliases`, `description`). Of a provider: `ruleSetId`, `instance`.
//! Edges: `Callee::Fun` (one), `Callee::Ext` (each candidate), `Callee::Method(name)` (every
//! project method of that name and arity on a class the receiver could be, every row of that
//! name and arity), `Expr::Get` likewise for properties, `Callee::Ctor`, globals, objects, enum
//! entries, lambdas, callable references, and the host base's overridable members (a project
//! override of `visitX` reached through the walker).
//!
//! A rule is refused, with the first blocking construct in a deterministic order (entry points
//! in declaration order, then depth-first in source order), when its graph reaches a
//! `Body::Refused`, a row that is not `Verified` (`unknown-member`) or is `Refused(kind)`, a
//! visitor hook outside the delegation table (`unknown-hook`), a type-resolution marker on its
//! class or a base (`typed`), mutable state shared across files (`shared-state`), or its
//! provider is refused (`provider`).
//!
//! # The table, through `Rows`
//!
//! Lowering and admission see the builtin table through `Rows`: `TableRows` is the real
//! `allow::Table` (rows of every status; admission accepts `Verified` only). `AssumeRows` is the
//! language-only view of `tools/rulesrc/CORPUS-PARTITION.md`: every member, constructor, static
//! and default-imported function exists and is `Verified`, except the names `known_refusal`
//! refuses on purpose. It measures what the language subset alone would admit once P-stdlib,
//! P-psi and P-detekt have written and proven their rows; nothing runs with it.
//!
//! # `LANGUAGE`
//!
//! One row per construct lowering accepts: `Verified` (`Evidence::Conformance`) where a
//! conformance program runs it through the real lowering against the real Kotlin runtime's
//! output (`lang_conformance.rs`), `Unverified` otherwise.
//! Admission does not gate on these rows (a construct outside them is refused by lowering, at
//! its place); they are what `--source-subset` lists. Evaluation does: an expression whose
//! construct (`construct_of`) has a row that is not `Verified` is an `Unsupported` stop where it
//! runs, so a row set back to pending stops every rule that reaches it.

#![allow(dead_code)]

use super::allow::{BuiltinClass, Evidence, HostClass, LangRow, MemberKind, Owner, RowId, RowStatus, Table};
use super::ir::*;
use super::psi::{classes as psic, visit};
use super::spec::{Admission, ApiGen, Refusal, RefusalKind, SrcLoc};
use std::collections::HashSet;

macro_rules! lang {
    ($($v:ident $c:expr),* $(,)?) => {
        &[$(LangRow { construct: $c, status: lang!(@status $v), evidence: lang!(@evidence $v) }),*]
    };
    (@status verified) => { RowStatus::Verified };
    (@status pending) => { RowStatus::Unverified };
    (@evidence verified) => { Evidence::Conformance };
    (@evidence pending) => { Evidence::None };
}

/// The language subset lowering accepts, for `--source-subset`: one row per construct.
/// `verified` (`Verified`, evidence `Conformance`): a conformance program that uses it runs
/// through the real lowering and the evaluator and prints what the JVM printed
/// (`lang_conformance.rs`, `tests/rulesrc/conformance/lang`; `declarations.kt` for the
/// declaration forms, imports, receivers, class literals, raw strings and infix calls,
/// `stops.kt` for `throw`); `pending`: no such program yet (the evaluator stops on it).
pub static LANGUAGE: &[LangRow] = lang![
    verified "package / no package, imports with aliases, star imports",
    verified "class, abstract class, open class, sealed class",
    verified "interface with default methods",
    verified "object declaration, companion object",
    verified "enum class (entries without bodies), entry arguments",
    verified "data class",
    verified "nested class (a nested object read as `Outer.Obj` is refused)",
    verified "primary constructor, val / var parameters, default values",
    verified "property initializer, lateinit, init block",
    verified "custom getter / setter, backing field",
    verified "delegated property (by lazy; by config is the detekt row `config`)",
    verified "member function, override, super call",
    verified "top-level function, top-level property, const val",
    verified "extension function, extension property",
    verified "member extension (also imported from an object or companion)",
    verified "local val / var, local function (captured vars written)",
    verified "destructuring declaration (val (a, b) = …, lambda and for parameters)",
    verified "lambda, it, labeled lambda, return@label",
    verified "lambda with receiver (apply, run, with, buildString, buildList)",
    verified "callable reference (::f, ::Class, x::f, Type::member)",
    verified "class literal (X::class, X::class.java)",
    verified "if / else (statement and expression)",
    verified "when with subject, when (val x = …), is / !is / in / !in conditions",
    verified "when without subject, guards",
    verified "for over an iterable, labeled loops",
    verified "while, do-while",
    verified "break, continue, labeled and non-local (from inline lambdas)",
    verified "return, labeled return",
    verified "throw (no exception constructor has a row in the global table yet)",
    verified "string template, raw string, escapes",
    verified "Int, Long, Double, Char, Boolean, String, null literals",
    verified "arithmetic, comparison, equality, identity operators",
    verified "&&, ||, !",
    verified "ranges: .., until, downTo, step, in",
    verified "is, as, as?",
    verified "safe call ?., elvis ?:, !!",
    verified "assignment, compound assignment, ++ / --",
    verified "index access and assignment",
    verified "named and default arguments, trailing lambda",
    verified "infix call (to, project infix functions)",
];

/// A `LANGUAGE` construct the IR tells apart, for the evaluator's run-time check
/// (`construct_of`, `construct_verified`): evaluation never runs a construct whose row is not
/// `Verified`, whatever admission decided. Constructs the IR does not keep apart (imports, an
/// infix call, named arguments, a member function, an initialiser) are proven by the
/// conformance programs alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Construct {
    Class,
    Object,
    Enum,
    Data,
    Nested,
    Delegated,
    TopLevel,
    Extension,
    MemberExtension,
    Local,
    Destructuring,
    Lambda,
    LambdaWithReceiver,
    CallableRef,
    ClassLiteral,
    If,
    WhenSubject,
    WhenNoSubject,
    For,
    While,
    BreakContinue,
    Return,
    Throw,
    Template,
    Literal,
    Operators,
    Logic,
    Ranges,
    IsAs,
    SafeCall,
    Assignment,
    Index,
}

/// Each `Construct` and the start of its `LANGUAGE` row's text, in declaration order.
pub const CONSTRUCTS: &[(Construct, &str)] = &[
    (Construct::Class, "class, abstract class"),
    (Construct::Object, "object declaration"),
    (Construct::Enum, "enum class"),
    (Construct::Data, "data class"),
    (Construct::Nested, "nested class"),
    (Construct::Delegated, "delegated property"),
    (Construct::TopLevel, "top-level function"),
    (Construct::Extension, "extension function"),
    (Construct::MemberExtension, "member extension"),
    (Construct::Local, "local val / var"),
    (Construct::Destructuring, "destructuring declaration"),
    (Construct::Lambda, "lambda, it"),
    (Construct::LambdaWithReceiver, "lambda with receiver"),
    (Construct::CallableRef, "callable reference"),
    (Construct::ClassLiteral, "class literal"),
    (Construct::If, "if / else"),
    (Construct::WhenSubject, "when with subject"),
    (Construct::WhenNoSubject, "when without subject"),
    (Construct::For, "for over an iterable"),
    (Construct::While, "while, do-while"),
    (Construct::BreakContinue, "break, continue"),
    (Construct::Return, "return, labeled return"),
    (Construct::Throw, "throw"),
    (Construct::Template, "string template"),
    (Construct::Literal, "Int, Long, Double"),
    (Construct::Operators, "arithmetic, comparison"),
    (Construct::Logic, "&&, ||, !"),
    (Construct::Ranges, "ranges:"),
    (Construct::IsAs, "is, as, as?"),
    (Construct::SafeCall, "safe call ?."),
    (Construct::Assignment, "assignment, compound"),
    (Construct::Index, "index access"),
];

/// Whether a construct's `LANGUAGE` row is `Verified` (a construct with no row is not).
pub fn construct_verified(c: Construct) -> bool {
    static OK: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    let ok = OK.get_or_init(|| CONSTRUCTS.iter().map(|(_, start)| LANGUAGE.iter().find(|r| r.construct.starts_with(start)).is_some_and(|r| r.status == RowStatus::Verified)).collect());
    ok[c as usize]
}

/// The construct an expression is, where the IR tells it apart.
pub fn construct_of(p: &Program, e: &Expr) -> Option<Construct> {
    use Construct as C;
    let fun_construct = |f: FunId| {
        let fm = &p.funs[f as usize];
        match (fm.receiver.is_some(), fm.owner.is_some()) {
            (true, true) => Some(C::MemberExtension),
            (true, false) => Some(C::Extension),
            (false, false) if fm.kind == FunKind::TopLevel => Some(C::TopLevel),
            _ => None,
        }
    };
    Some(match e {
        Expr::Lit(_) => C::Literal,
        Expr::Template(_) => C::Template,
        Expr::Let { delegated: true, .. } | Expr::DelegatedLocal(_) => C::Delegated,
        Expr::Let { .. } | Expr::LocalFun { .. } => C::Local,
        Expr::Destructure { .. } => C::Destructuring,
        Expr::Assign { .. } | Expr::AugAssign { .. } | Expr::IncDec { .. } => C::Assignment,
        Expr::Global(_) => C::TopLevel,
        Expr::Object(_) => C::Object,
        Expr::EnumEntry { .. } => C::Enum,
        Expr::Call { callee: Callee::Fun(f), .. } => return fun_construct(*f),
        Expr::Call { callee: Callee::Ext(cands), .. } => return cands.first().and_then(|&f| fun_construct(f)).or(Some(C::Extension)),
        Expr::Call { callee: Callee::Ctor(c), .. } => {
            let cl = &p.classes[*c as usize];
            if cl.outer.is_some() {
                C::Nested
            } else if cl.data {
                C::Data
            } else {
                C::Class
            }
        }
        Expr::Lambda(f) if p.funs[*f as usize].receiver.is_some() => C::LambdaWithReceiver,
        Expr::Lambda(_) => C::Lambda,
        Expr::CallableRef(RefTarget::Class(_)) => C::ClassLiteral,
        Expr::CallableRef(_) => C::CallableRef,
        Expr::If { .. } => C::If,
        Expr::When(w) if w.subject.is_some() => C::WhenSubject,
        Expr::When(_) => C::WhenNoSubject,
        Expr::For { .. } => C::For,
        Expr::While { .. } => C::While,
        Expr::Break(_) | Expr::Continue(_) => C::BreakContinue,
        Expr::Return { .. } => C::Return,
        Expr::Throw(_) => C::Throw,
        Expr::Binary { op: BinOp::RangeTo | BinOp::RangeUntil | BinOp::In | BinOp::NotIn, .. } => C::Ranges,
        Expr::Binary { .. } | Expr::Unary { op: UnOp::Neg | UnOp::Plus, .. } => C::Operators,
        Expr::Logic { .. } | Expr::Unary { op: UnOp::Not, .. } => C::Logic,
        Expr::Is { .. } | Expr::As { .. } => C::IsAs,
        Expr::Elvis { .. } | Expr::NotNull(_) => C::SafeCall,
        Expr::Index { .. } => C::Index,
        _ => return None,
    })
}

/// A root of the call graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The constructor and initialisers of a class (and its project superclasses').
    Ctor(ClassId),
    Fun(FunId),
    Global(GlobalId),
}

// ---------------------------------------------------------------------------------------------
// The table as lowering and admission see it.
// ---------------------------------------------------------------------------------------------

/// A view of the builtin table: what rows exist (lowering) and their status (admission).
pub trait Rows {
    /// Whether some row is a member (a method with `call`, else a property) named `name` of
    /// `owner` or a supertype of it; of any class with `owner == None`.
    fn has_member(&self, owner: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>, gen: ApiGen) -> bool;
    /// A top-level function or property row called or read without a receiver. `visible(pkg)`:
    /// whether a package's names are imported into the file; `explicit`: the package of an
    /// explicit import of the name.
    fn top_level(&self, name: &str, argc: Option<usize>, gen: ApiGen, visible: &dyn Fn(&str) -> bool, explicit: Option<&str>) -> Option<RowId>;
    /// A constructor row of a library class.
    fn constructor(&self, class: ClassRef, argc: usize, gen: ApiGen) -> Option<RowId>;
    /// A static member of a library class (`Entity.from`, `KtTokens.EQ`): the row and whether it
    /// is a constant.
    fn static_member(&self, owner: ClassRef, name: &str, argc: Option<usize>, gen: ApiGen) -> Option<(RowId, bool)>;
    /// Admission: the member rows a call (`call`) or read of `name` on a receiver of class
    /// `recv` (`None`: unknown) could run.
    fn member_rows(&self, recv: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>, gen: ApiGen) -> Vec<RowId>;
    fn status(&self, id: RowId) -> RowStatus;
    /// `Owner.name`, for a refusal.
    fn describe(&self, id: RowId) -> String;
    /// An extension row a file must import (`dev.detekt.psi.isOverride`): its package and
    /// receiver class. `None` for members and rows needing no import. Kotlin sees such a row
    /// only in a file that imports it, at that import's scope level, so a project extension of
    /// the name competes with it there and nowhere else.
    fn ext_import(&self, _id: RowId) -> Option<(&'static str, ClassRef)> {
        None
    }
    /// The class a row is a plain member of (not a Kotlin extension), whose own members Kotlin
    /// takes before anything else of the name: `None` for an extension row, or where unknown.
    fn member_owner(&self, _id: RowId) -> Option<ClassRef> {
        None
    }
    /// A member extension of an analysis session (`Row::implicit`) named `name` that a receiver
    /// of class `recv` has (lowering, in `analyze { }`).
    fn session_member(&self, _recv: ClassRef, _name: &str, _call: bool, _argc: usize, _gen: ApiGen) -> Option<RowId> {
        None
    }
    /// Whether a row is of the Analysis API subset (`analyze` and the session's rows): admitted
    /// only in a rule that implements `RequiresAnalysisApi`.
    fn needs_analysis(&self, _id: RowId) -> bool {
        false
    }
    /// The class of what a row of the Analysis API subset gives, for lowering's static types
    /// (`resolveToCall()`'s call info); `None` where lowering does not record one.
    fn row_class(&self, _id: RowId) -> Option<ClassRef> {
        None
    }
    /// Whether this is the language-only view (`AssumeRows`): lowering then takes a lower-case
    /// name no project declaration has, on a receiver of a known library class, for a member.
    fn assumed(&self) -> bool {
        false
    }
}

/// The real table.
pub struct TableRows<'a>(pub &'a Table);

fn kind_fits(k: MemberKind, call: bool) -> bool {
    match k {
        MemberKind::Method => call,
        MemberKind::Property => !call,
        _ => false,
    }
}

impl Rows for TableRows<'_> {
    fn has_member(&self, owner: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>, gen: ApiGen) -> bool {
        self.0.named(name).iter().any(|&id| {
            let r = self.0.row(id);
            let Owner::Class(o) = r.owner else { return false };
            // A subclass's member counts too: a smart cast (`when (this) { is KtX -> member }`)
            // reaches it, and the evaluator dispatches by name on the run-time class. So does an
            // overlapping class's (an interface's): lowering's static class can be wider than
            // Kotlin's.
            r.implicit.is_none() && r.gens.has(gen) && kind_fits(r.kind, call) && argc.map_or(true, |n| r.arity.takes(n)) && owner.map_or(true, |c| may_overlap(gen, c, o))
        })
    }

    fn top_level(&self, name: &str, argc: Option<usize>, gen: ApiGen, visible: &dyn Fn(&str) -> bool, _explicit: Option<&str>) -> Option<RowId> {
        self.0.named(name).iter().copied().find(|&id| {
            let r = self.0.row(id);
            let Owner::TopLevel(pkg) = r.owner else { return false };
            let shown = r.import.is_none() || visible(r.import.unwrap_or(pkg));
            r.gens.has(gen) && shown && argc.map_or(r.kind != MemberKind::Function, |n| r.kind == MemberKind::Function && r.arity.takes(n))
        })
    }

    fn constructor(&self, class: ClassRef, argc: usize, gen: ApiGen) -> Option<RowId> {
        self.0.rows().iter().position(|r| r.kind == MemberKind::Constructor && r.owner == Owner::Class(class) && r.gens.has(gen) && r.arity.takes(argc)).map(|i| i as RowId)
    }

    fn static_member(&self, owner: ClassRef, name: &str, argc: Option<usize>, gen: ApiGen) -> Option<(RowId, bool)> {
        self.0.named(name).iter().copied().find_map(|id| {
            let r = self.0.row(id);
            let ok = r.owner == Owner::Class(owner)
                && r.gens.has(gen)
                && match (r.kind, argc) {
                    (MemberKind::Constant, None) => true,
                    (MemberKind::Static, Some(n)) => r.arity.takes(n),
                    _ => false,
                };
            ok.then_some((id, r.kind == MemberKind::Constant))
        })
    }

    fn member_rows(&self, recv: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>, gen: ApiGen) -> Vec<RowId> {
        self.0
            .named(name)
            .iter()
            .copied()
            .filter(|&id| {
                let r = self.0.row(id);
                let Owner::Class(o) = r.owner else { return false };
                // Rows a run-time class of the receiver could reach: its supertypes' and the
                // overlapping classes' (a subtype's override, an interface's row).
                r.implicit.is_none() && r.gens.has(gen) && kind_fits(r.kind, call) && argc.map_or(true, |n| r.arity.takes(n)) && recv.map_or(true, |c| may_overlap(gen, c, o))
            })
            .collect()
    }

    fn status(&self, id: RowId) -> RowStatus {
        self.0.row(id).status.clone()
    }

    fn session_member(&self, recv: ClassRef, name: &str, call: bool, argc: usize, gen: ApiGen) -> Option<RowId> {
        let is_sub = |a: ClassRef, b: ClassRef| {
            a == b
                || match (a, b) {
                    (ClassRef::Psi(x), ClassRef::Psi(y)) => super::psi::classes::is_subclass(gen, x, y),
                    _ => false,
                }
        };
        self.0.implicit_member(HostClass::KaSession, recv, name, call, argc, gen, &is_sub)
    }

    fn member_owner(&self, id: RowId) -> Option<ClassRef> {
        let r = self.0.row(id);
        match r.owner {
            Owner::Class(c) if !r.extension && r.implicit.is_none() => Some(c),
            _ => None,
        }
    }

    fn ext_import(&self, id: RowId) -> Option<(&'static str, ClassRef)> {
        let r = self.0.row(id);
        match (r.extension, r.import, r.owner) {
            (true, Some(pkg), Owner::Class(c)) => Some((pkg, c)),
            _ => None,
        }
    }

    fn needs_analysis(&self, id: RowId) -> bool {
        let r = self.0.row(id);
        r.implicit.is_some() || r.owner == Owner::TopLevel(super::detekt::analysis::ANALYSIS_PKG) || r.import == Some(super::detekt::analysis::RESOLUTION_PKG)
    }

    fn row_class(&self, id: RowId) -> Option<ClassRef> {
        if !self.needs_analysis(id) {
            return None;
        }
        super::detekt::analysis::row_class(self.0.row(id).name)
    }

    fn describe(&self, id: RowId) -> String {
        let r = self.0.row(id);
        match r.owner {
            Owner::Class(c) => format!("{}.{}", class_name(c), r.name),
            Owner::TopLevel(_) => r.name.to_string(),
        }
    }
}

/// The row id `AssumeRows` answers with.
pub const ASSUMED: RowId = u32::MAX;

/// The language-only view (see the module docs).
pub struct AssumeRows;

impl Rows for AssumeRows {
    fn has_member(&self, owner: Option<ClassRef>, name: &str, call: bool, _argc: Option<usize>, _gen: ApiGen) -> bool {
        // Members are lower-case in practice: a capitalised name is a class or a factory.
        if known_refusal(name).is_some() || name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return false;
        }
        match owner {
            Some(ClassRef::Host(HostClass::Rule | HostClass::BaseRule)) => {
                let own = if call { RULE_METHODS.contains(&name) } else { RULE_PROPS.contains(&name) };
                own || ANY_MEMBERS.contains(&name)
            }
            Some(ClassRef::Host(HostClass::RuleSetProvider)) => (!call && name == "ruleSetId") || ANY_MEMBERS.contains(&name),
            Some(ClassRef::Host(HostClass::Visitor)) => ANY_MEMBERS.contains(&name),
            Some(ClassRef::Host(_)) => true,
            Some(ClassRef::Builtin(_)) => common(name, call) || STDLIB_EXTENSIONS.contains(&name),
            Some(_) => common(name, call) || ANY_EXTENSIONS.contains(&name),
            None => common(name, call),
        }
    }

    fn top_level(&self, name: &str, argc: Option<usize>, _gen: ApiGen, _visible: &dyn Fn(&str) -> bool, explicit: Option<&str>) -> Option<RowId> {
        if known_refusal(name).is_some() {
            return None;
        }
        let known = if argc.is_some() { KNOWN_TOP.contains(&name) } else { KNOWN_TOP_PROPS.contains(&name) };
        (known || explicit.is_some()).then_some(ASSUMED)
    }

    fn constructor(&self, class: ClassRef, _argc: usize, _gen: ApiGen) -> Option<RowId> {
        match class {
            ClassRef::Builtin(BuiltinClass::Any | BuiltinClass::Nothing | BuiltinClass::Unit) => None,
            _ => Some(ASSUMED),
        }
    }

    fn static_member(&self, _owner: ClassRef, name: &str, argc: Option<usize>, _gen: ApiGen) -> Option<(RowId, bool)> {
        if known_refusal(name).is_some() {
            return None;
        }
        Some((ASSUMED, argc.is_none()))
    }

    fn member_rows(&self, _recv: Option<ClassRef>, name: &str, _call: bool, _argc: Option<usize>, _gen: ApiGen) -> Vec<RowId> {
        if known_refusal(name).is_some() {
            Vec::new()
        } else {
            vec![ASSUMED]
        }
    }

    fn status(&self, _id: RowId) -> RowStatus {
        RowStatus::Verified
    }

    fn describe(&self, _id: RowId) -> String {
        "assumed".into()
    }

    fn assumed(&self) -> bool {
        true
    }
}

/// A common library member: a method with `call`, a property without.
fn common(name: &str, call: bool) -> bool {
    if call {
        COMMON_METHODS.contains(&name)
    } else {
        COMMON_MEMBERS.contains(&name) && !COMMON_METHODS.contains(&name)
    }
}

/// Whether a name is a top-level function of the default imports or the detekt API
/// (`AssumeRows`' list).
pub fn known_top(name: &str) -> bool {
    KNOWN_TOP.contains(&name)
}

/// The methods among `COMMON_MEMBERS`.
const COMMON_METHODS: &[&str] = &[
    "toString", "equals", "hashCode", "isEmpty", "isNotEmpty", "isBlank", "isNotBlank", "contains", "containsKey", "containsAll", "get", "getOrNull", "getOrElse", "getOrDefault", "set", "add", "addAll", "remove", "removeAll", "clear", "put", "putAll", "first", "last", "firstOrNull", "lastOrNull", "indexOf", "lastIndexOf", "subList", "iterator", "startsWith", "endsWith", "substring", "trim", "lowercase", "uppercase", "split", "lines", "replace", "matches", "append", "appendLine", "insert", "compareTo", "plus", "minus", "times", "div", "rem", "rangeTo", "not", "and", "or", "xor", "inc", "dec", "toInt", "toLong", "toDouble", "toChar", "component1", "component2", "component3", "accept", "acceptChildren", "hasModifier", "hasBody", "isAbstract", "isData", "isEnum", "isInterface", "isSealed", "isInner", "isPrivate", "isPublic", "isVar", "isLocal", "isTopLevel", "isMember", "getProperties", "getBody", "getChildren", "asString", "shortName", "getReferencedName", "getValueArgumentsInParentheses", "getQualifiedExpressionForSelector", "getStrictParentOfType", "getParentOfType", "findDescendantOfType", "collectDescendantsOfType", "anyDescendantOfType", "containingClass", "containingClassOrObject", "getCallNameExpression",
];

/// Rule base members (`Rule`, 1.x `BaseRule`), for `AssumeRows`.
const RULE_METHODS: &[&str] = &["report", "valueOrDefault", "valueOrNull", "valueOrDefaultCommaSeparated", "withAutoCorrect", "subConfig"];
const RULE_PROPS: &[&str] = &["issue", "ruleId", "ruleName", "config", "ruleSetConfig", "autoCorrect", "active", "aliases", "defaultRuleIdAliases", "description", "url", "findings"];

/// Members (and extensions) of `Any` every receiver has.
const ANY_MEMBERS: &[&str] = &["javaClass", "toString", "hashCode", "equals"];

/// Stdlib extensions every value has (scope functions).
const ANY_EXTENSIONS: &[&str] = &["let", "also", "apply", "run", "takeIf", "takeUnless", "to"];

/// Stdlib extensions of collections, strings and characters a lambda's receiver of such a class
/// has (`fun String.f() = all { … }`).
const STDLIB_EXTENSIONS: &[&str] = &[
    "let", "also", "apply", "run", "takeIf", "takeUnless", "to", "all", "any", "none", "count", "map", "mapNotNull", "mapIndexed", "filter", "filterNot", "filterNotNull", "filterIsInstance", "filterIndexed", "forEach", "forEachIndexed", "flatMap", "flatten", "find", "findLast", "first", "firstOrNull", "last", "lastOrNull", "single", "singleOrNull", "joinToString", "sorted", "sortedBy", "sortedByDescending", "sortedWith", "groupBy", "associate", "associateBy", "associateWith", "toList", "toSet", "toMutableList", "toMutableSet", "toMap", "reversed", "sum", "sumOf", "maxOf", "minOf", "maxByOrNull", "minByOrNull", "take", "takeWhile", "drop", "dropWhile", "zip", "withIndex", "indices", "lastIndex", "distinct", "distinctBy", "partition", "chunked", "windowed", "asSequence", "fold", "reduce", "plus", "minus", "ifEmpty", "orEmpty", "isNullOrEmpty", "isNullOrBlank", "trim", "trimStart", "trimEnd", "trimIndent", "trimMargin", "removePrefix", "removeSuffix", "removeSurrounding", "substringBefore", "substringAfter", "substringBeforeLast", "substringAfterLast", "split", "lines", "toRegex", "padStart", "padEnd", "repeat", "capitalize", "decapitalize", "replaceFirstChar", "lowercase", "uppercase", "isUpperCase", "isLowerCase", "isLetter", "isDigit", "isLetterOrDigit", "isWhitespace", "digitToInt", "toIntOrNull", "toLongOrNull", "toDoubleOrNull", "contains", "startsWith", "endsWith", "indexOf", "getOrNull", "getOrElse", "elementAt", "onEach", "append", "appendLine",
];

/// Top-level functions of the default imports and the detekt API, for `AssumeRows` (a name not
/// here and not explicitly imported has no row).
const KNOWN_TOP: &[&str] = &[
    "listOf", "listOfNotNull", "mutableListOf", "arrayListOf", "emptyList", "setOf", "setOfNotNull", "mutableSetOf", "linkedSetOf", "emptySet", "mapOf", "mutableMapOf", "linkedMapOf", "emptyMap", "arrayOf", "emptyArray", "sequenceOf", "emptySequence", "generateSequence", "require", "requireNotNull", "check", "checkNotNull", "error", "lazy", "repeat", "maxOf", "minOf", "buildString", "buildList", "buildSet", "buildMap", "run", "with", "TODO", "compareBy", "compareByDescending", "compareValues", "compareValuesBy", "naturalOrder", "reverseOrder", "Pair", "Triple", "Regex", "StringBuilder", "config", "configWithFallback", "valuesWithReason", "valuesWithReasonOf", "Issue", "Debt", "Entity", "Finding", "CodeSmell", "RuleSet", "RuleSetId", "RuleName", "Location", "TextLocation", "SourceLocation", "Severity", "ArrayList", "HashMap", "LinkedHashMap", "LinkedHashSet", "IllegalStateException", "IllegalArgumentException", "assert",
];
const KNOWN_TOP_PROPS: &[&str] = &[];

/// Member names common enough on library classes that a bare one in a lambda with an unknown
/// receiver, or a project extension of the same name, may be shadowed by a member (`AssumeRows`).
const COMMON_MEMBERS: &[&str] = &[
    // Any, collections, strings, ranges.
    "javaClass", "toString", "equals", "hashCode", "size", "length", "isEmpty", "isNotEmpty", "isBlank", "isNotBlank", "contains", "containsKey", "containsAll", "get", "getOrNull", "getOrElse", "getOrDefault", "set", "add", "addAll", "remove", "removeAll", "clear", "put", "putAll", "keys", "values", "entries", "key", "value", "first", "last", "firstOrNull", "lastOrNull", "indexOf", "lastIndexOf", "subList", "iterator", "startsWith", "endsWith", "substring", "trim", "lowercase", "uppercase", "split", "lines", "replace", "matches", "append", "appendLine", "insert", "compareTo", "plus", "minus", "times", "div", "rem", "rangeTo", "not", "and", "or", "xor", "inc", "dec", "toInt", "toLong", "toDouble", "toChar", "code", "start", "endInclusive", "step", "first", "second", "third", "component1", "component2", "component3", "name", "ordinal",
    // PSI members.
    "text", "parent", "children", "node", "textRange", "textOffset", "startOffset", "endOffset", "containingFile", "containingKtFile", "firstChild", "lastChild", "accept", "acceptChildren", "nameIdentifier", "nameAsName", "fqName", "typeReference", "valueParameters", "valueArguments", "lambdaArguments", "calleeExpression", "receiverExpression", "selectorExpression", "body", "bodyExpression", "bodyBlockExpression", "initializer", "modifierList", "annotationEntries", "typeArguments", "importDirectives", "importPath", "packageFqName", "declarations", "elementType", "psi", "operationToken", "operationReference", "left", "right", "condition", "then", "isVar", "isLocal", "isTopLevel", "isMember", "hasModifier", "hasBody", "isAbstract", "isData", "isEnum", "isInterface", "isSealed", "isInner", "isPrivate", "isPublic", "getProperties", "getBody", "getChildren", "references", "statements", "entries", "expression", "baseExpression", "returnedExpression", "referencedName", "shortName", "asString", "identifier", "virtualFilePath", "virtualFile",
];

/// Names refused on purpose when no row covers them (a row's `Refused(kind)` says the same):
/// type resolution, comment navigation, PSI mutation, regex captures, I/O, concurrency,
/// coroutines, hash order, `try`.
pub fn known_refusal(name: &str) -> Option<RefusalKind> {
    use RefusalKind as R;
    Some(match name {
        "bindingContext" | "compilerResources" | "BindingContext" | "analyze2" | "getType" | "getResolvedCall" | "resolveToCall" | "resolveToDescriptor" | "resolveToDescriptorIfAny" | "typeConstraints" | "kotlinType" | "expressionType" | "descriptor" | "languageVersionSettings" | "dataFlowValueFactory" | "resolveMainReference" | "mainReference" => R::Typed,
        "nextSibling" | "prevSibling" | "nextLeaf" | "prevLeaf" | "siblings" | "docComment" | "PsiComment" | "PsiWhiteSpace" | "KDoc" | "KDocTag" | "KDocSection" | "allChildren" | "getNextSiblingIgnoringWhitespaceAndComments" | "getPrevSiblingIgnoringWhitespaceAndComments" | "getNextSiblingIgnoringWhitespace" | "getPrevSiblingIgnoringWhitespace" | "treeNext" | "treePrev" | "nextCodeSibling" | "prevCodeSibling" | "nextCodeLeaf" | "prevCodeLeaf" | "comments" | "visitComment" | "visitWhiteSpace" | "visitKDoc" | "isWhiteSpace" => R::CommentNavigation,
        "KtPsiFactory" | "modifiedText" | "addAfter" | "addBefore" | "replace" | "delete" | "add" | "addModifier" | "removeModifier" | "setName" | "rawReplace" | "replaceWithText" | "withAutoCorrect" | "createExpression" => return psi_mutation(name),
        "groupValues" | "groups" | "destructured" | "group" | "toPattern" | "matcher" | "Pattern" | "Matcher" => R::RegexCaptures,
        "File" | "Files" | "Paths" | "Path" | "System" | "readText" | "readLines" | "writeText" | "println" | "print" | "getenv" | "getProperty" | "Runtime" | "ProcessBuilder" | "URL" | "URI" | "Logger" | "LoggerFactory" | "currentTimeMillis" | "nanoTime" | "Random" | "random" | "shuffled" | "UUID" | "LocalDate" | "LocalDateTime" | "Instant" | "Clock" => R::IoEnv,
        "ConcurrentHashMap" | "AtomicInteger" | "AtomicLong" | "AtomicBoolean" | "AtomicReference" | "Thread" | "synchronized" | "IdentityHashMap" | "ThreadLocal" | "Executors" | "CountDownLatch" | "ReentrantLock" | "WeakHashMap" => R::Concurrency,
        "sequence" | "runBlocking" | "launch" | "async" | "flow" | "coroutineScope" | "withContext" | "yield" => R::Coroutines,
        "hashMapOf" | "hashSetOf" | "HashMap" | "HashSet" | "toHashSet" => R::HashOrder,
        "runCatching" => R::TryCatch,
        "memberProperties" | "declaredMemberProperties" | "createInstance" | "declaredFields" | "getDeclaredField" | "getDeclaredMethod" | "isAccessible" => R::Reflection,
        _ => return None,
    })
}

fn psi_mutation(name: &str) -> Option<RefusalKind> {
    // `replace`, `add` and `delete` are also ordinary String / collection members: only the
    // PSI-only names are refused without a row.
    match name {
        "replace" | "add" | "delete" => None,
        _ => Some(RefusalKind::PsiMutation),
    }
}

/// Whether a member no row and no project declaration has is a PSI mutation the evaluator stops
/// on when it is reached (`Unsupported`: no row answers it), so admission lets the rule run: the
/// mutation only refuses the rule's findings if it runs. A rule that rewrites behind
/// `if (autoCorrect)` (false: `detekt/rows.rs`) never reaches it and runs exactly. `replace`,
/// `delete` and `add` are also collection and string members: a stop only on a PSI receiver.
pub fn mutation_stop(name: &str, recv: Option<ClassRef>) -> bool {
    match name {
        "modifiedText" | "addAfter" | "addBefore" | "addModifier" | "removeModifier" | "setName" | "rawReplace" | "replaceWithText" => true,
        "replace" | "delete" | "add" => matches!(recv, Some(ClassRef::Psi(_))),
        _ => false,
    }
}

/// A class's name for a refusal.
pub fn class_name(c: ClassRef) -> String {
    match c {
        ClassRef::Project(id) => format!("#{id}"),
        ClassRef::Psi(p) => p.name().to_string(),
        ClassRef::Builtin(b) => format!("{b:?}"),
        ClassRef::Host(h) => format!("{h:?}"),
    }
}

/// Whether library class `a` is `b` or a subtype of it (PSI, builtin and host hierarchies;
/// project classes are compared by the caller, which has the program).
pub fn is_sub(gen: ApiGen, a: ClassRef, b: ClassRef) -> bool {
    use BuiltinClass as B;
    if a == b || b == ClassRef::Builtin(B::Any) {
        return true;
    }
    match (a, b) {
        (ClassRef::Psi(x), ClassRef::Psi(y)) => psic::is_subclass(gen, x, y),
        (ClassRef::Builtin(x), ClassRef::Builtin(y)) => super::stdlib::is_builtin_subclass(x, y),
        (ClassRef::Host(x), ClassRef::Host(y)) => host_supers(gen, x).contains(&y),
        _ => false,
    }
}

/// Whether one value could be an instance of both library classes: one is a subtype of the
/// other, or some class is a subtype of both (interfaces: `PsiNamedElement` and `KtExpression`
/// meet in `KtNamedFunction`). The run-time class of a receiver of static class `a` is a subtype
/// of `a`; a row of owner `b` can answer it only if the two overlap.
pub fn may_overlap(gen: ApiGen, a: ClassRef, b: ClassRef) -> bool {
    if is_sub(gen, a, b) || is_sub(gen, b, a) {
        return true;
    }
    match (a, b) {
        (ClassRef::Psi(x), ClassRef::Psi(y)) => (0..super::psi::gen::CLASSES.len()).any(|i| {
            let c = super::psi::PsiClass(i as u16);
            psic::is_subclass(gen, c, x) && psic::is_subclass(gen, c, y)
        }),
        (ClassRef::Builtin(_), ClassRef::Builtin(_)) => BUILTINS.iter().any(|&c| is_sub(gen, ClassRef::Builtin(c), a) && is_sub(gen, ClassRef::Builtin(c), b)),
        (ClassRef::Host(_), ClassRef::Host(_)) => HOSTS.iter().any(|&c| is_sub(gen, ClassRef::Host(c), a) && is_sub(gen, ClassRef::Host(c), b)),
        _ => false,
    }
}

/// Every builtin class (`all_builtins_listed` fails to compile when one is added).
const BUILTINS: &[BuiltinClass] = {
    use BuiltinClass::*;
    &[Any, Unit, Nothing, Boolean, Int, Long, Double, Char, Number, Comparable, CharSequence, String, Iterable, Collection, List, MutableList, Set, MutableSet, Map, MutableMap, MapEntry, Pair, Triple, IntRange, CharRange, IndexedValue, Sequence, Array, Function, Lazy, Regex, RegexOption, MatchResult, StringBuilder, Comparator, Enum, KClass, Throwable, Grouping]
};

fn all_builtins_listed(b: BuiltinClass) {
    use BuiltinClass::*;
    match b {
        Any | Unit | Nothing | Boolean | Int | Long | Double | Char | Number | Comparable | CharSequence | String | Iterable | Collection | List | MutableList | Set | MutableSet | Map | MutableMap | MapEntry | Pair | Triple | IntRange | CharRange | IndexedValue | Sequence | Array | Function | Lazy | Regex | RegexOption | MatchResult | StringBuilder | Comparator | Enum | KClass | Throwable | Grouping => {}
    }
}

/// The host classes with a supertype among them (`host_supers`): the rest overlap only themselves.
const HOSTS: &[HostClass] = &[HostClass::Rule, HostClass::BaseRule, HostClass::Visitor, HostClass::CodeSmell, HostClass::CorrectableCodeSmell, HostClass::ThresholdedCodeSmell, HostClass::Finding, HostClass::KaSymbol, HostClass::KaVariableSymbol];

/// Builtin classes whose run-time values are of a subclass of the class (`eval`'s `class_of` and
/// the host values' classes), so a receiver statically of the class narrows the rows it reaches.
/// Not: `Any`, `Unit`, `Nothing`, `Comparable` and `Enum` (project values too), `Array` and
/// `CharRange` (lists and `IntRange` at run time), `Comparator`, `Function`, `KClass`, `Lazy`,
/// `Throwable`, `Grouping`.
fn builtin_narrows(b: BuiltinClass) -> bool {
    use BuiltinClass::*;
    matches!(b, Boolean | Int | Long | Double | Char | Number | CharSequence | String | Iterable | Collection | List | MutableList | Set | MutableSet | Map | MutableMap | MapEntry | Pair | Triple | IntRange | IndexedValue | Sequence | Regex | RegexOption | MatchResult | StringBuilder)
}

fn host_supers(gen: ApiGen, c: HostClass) -> &'static [HostClass] {
    use HostClass as H;
    match (gen, c) {
        (ApiGen::V1, H::Rule) => &[H::BaseRule, H::Visitor],
        (_, H::Rule) | (_, H::BaseRule) => &[H::Visitor],
        (ApiGen::V1, H::CorrectableCodeSmell | H::ThresholdedCodeSmell) => &[H::CodeSmell, H::Finding],
        (ApiGen::V1, H::CodeSmell) => &[H::Finding],
        (_, H::KaConstructorSymbol) => &[H::KaFunctionSymbol],
        (_, H::KaVariableSymbol) => &[H::KaSymbol],
        _ => &[],
    }
}

// ---------------------------------------------------------------------------------------------
// Entry points.
// ---------------------------------------------------------------------------------------------

const IDENTITY: &[&str] = &["ruleName", "ruleId", "issue", "defaultRuleIdAliases", "description", "aliases", "url"];

fn file_hook(name: &str, gen: ApiGen) -> Option<FileHook> {
    match name {
        "preVisit" => Some(FileHook::PreVisit),
        "visit" => Some(FileHook::Visit),
        "postVisit" => Some(FileHook::PostVisit),
        "visitCondition" if gen == ApiGen::V1 => Some(FileHook::VisitCondition),
        _ => None,
    }
}

/// A class and its project supertypes, nearest first.
fn lineage(p: &Program, class: ClassId) -> Vec<ClassId> {
    let mut out = vec![class];
    let mut i = 0;
    while i < out.len() && out.len() < 64 {
        let c = &p.classes[out[i] as usize];
        let sups = c.superclass.iter().chain(c.interfaces.iter());
        for s in sups {
            if let SuperRef::Project(s) = s {
                if !out.contains(s) {
                    out.push(*s);
                }
            }
        }
        i += 1;
    }
    out
}

/// The most derived member functions of a class (own first, then inherited ones not
/// overridden), in declaration order.
fn effective_methods(p: &Program, class: ClassId) -> Vec<FunId> {
    let mut seen: Vec<(Sym, usize)> = Vec::new();
    let mut out = Vec::new();
    for c in lineage(p, class) {
        for &m in p.classes[c as usize].methods.iter() {
            let f = &p.funs[m as usize];
            if f.receiver.is_some() {
                continue;
            }
            let key = (f.name, f.params.len());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            if !matches!(f.body, Body::Abstract) || f.mods.abstract_ {
                out.push(m);
            }
        }
    }
    out
}

/// The most derived property getters of a class named `name`.
fn effective_getter(p: &Program, class: ClassId, name: &str) -> Option<FunId> {
    for c in lineage(p, class) {
        if let Some(pr) = p.classes[c as usize].props.iter().find(|pr| p.sym(pr.name) == name) {
            return pr.getter;
        }
    }
    None
}

/// Whether a class is a rule (extends `Rule`, itself or through project bases).
pub fn is_rule_class(p: &Program, c: ClassId) -> bool {
    lineage(p, c).iter().any(|&k| matches!(p.classes[k as usize].superclass, Some(SuperRef::Host(HostClass::Rule | HostClass::BaseRule))))
}

/// The entry points of a rule or provider class.
pub fn entry_points(p: &Program, class: ClassId, gen: ApiGen) -> Vec<Entry> {
    let mut out = vec![Entry::Ctor(class)];
    if class as usize >= p.classes.len() {
        return out;
    }
    let provider = lineage(p, class).iter().any(|&c| p.classes[c as usize].interfaces.contains(&SuperRef::Host(HostClass::RuleSetProvider)));
    let names: &[&str] = if provider { &["ruleSetId"] } else { IDENTITY };
    for n in names {
        if let Some(g) = effective_getter(p, class, n) {
            out.push(Entry::Fun(g));
        }
    }
    for m in effective_methods(p, class) {
        let f = &p.funs[m as usize];
        let name = p.sym(f.name);
        let entry = if provider { name == "instance" || name == "ruleSetId" } else { f.mods.override_ && (file_hook(name, gen).is_some() || name.starts_with("visit") || IDENTITY.contains(&name)) };
        if entry {
            out.push(Entry::Fun(m));
        }
    }
    out
}

fn loc_of(p: &Program, pos: Pos) -> SrcLoc {
    p.loc(pos)
}

fn class_loc(p: &Program, class: ClassId) -> SrcLoc {
    p.classes.get(class as usize).map(|c| p.loc(c.pos)).unwrap_or(SrcLoc { file: String::new(), line: 0, col: 0 })
}

// ---------------------------------------------------------------------------------------------
// Admission.
// ---------------------------------------------------------------------------------------------

/// Admit or refuse a rule class; an admitted rule comes with what P-detekt runs (made with its
/// primary constructor).
pub fn admit_rule(p: &Program, table: &Table, class: ClassId, gen: ApiGen) -> (Admission, Option<RuleEntry>) {
    admit_rule_with(p, &TableRows(table), class, gen, Factory::Ctor(class))
}

/// Admit or refuse a provider class.
pub fn admit_provider(p: &Program, table: &Table, class: ClassId, gen: ApiGen) -> Admission {
    admit_provider_with(p, &TableRows(table), class, gen)
}

/// `admit_rule` against a view of the table, with the factory the provider makes the rule with.
pub fn admit_rule_with(p: &Program, rows: &dyn Rows, class: ClassId, gen: ApiGen, factory: Factory) -> (Admission, Option<RuleEntry>) {
    if class as usize >= p.classes.len() {
        return (Admission::Refused(Refusal::new(RefusalKind::SyntaxError, "", SrcLoc { file: String::new(), line: 0, col: 0 })), None);
    }
    let mut w = Walk::new(p, rows, gen);
    w.root = Some(class);
    w.typed = is_typed(p, class);
    let mut visits: Vec<(visit::VisitMethod, FunId)> = Vec::new();
    let mut hooks: Vec<(FileHook, FunId)> = Vec::new();
    // Hooks first: an override outside the delegation table is refused whatever it does.
    for m in effective_methods(p, class) {
        let f = &p.funs[m as usize];
        let name = p.sym(f.name);
        if !f.mods.override_ {
            continue;
        }
        if let Some(h) = file_hook(name, gen) {
            hooks.push((h, m));
            continue;
        }
        if !name.starts_with("visit") {
            continue;
        }
        if matches!(name, "visitComment" | "visitWhiteSpace" | "visitKDoc" | "visitKDocTag" | "visitKDocSection") {
            return (Admission::Refused(Refusal::new(RefusalKind::CommentNavigation, format!("override fun {name}"), loc_of(p, f.pos))), None);
        }
        match visit::by_name(gen, name) {
            Some(vm) => visits.push((vm, m)),
            None => return (Admission::Refused(Refusal::new(RefusalKind::UnknownHook(name.to_string()), format!("override fun {name}"), loc_of(p, f.pos))), None),
        }
    }
    if let Factory::Fun(f) = factory {
        if let Err(r) = w.node(GNode::Fun(f), "factory") {
            return (Admission::Refused(r), None);
        }
    }
    for e in entry_points(p, class, gen) {
        if let Err(r) = w.entry(e) {
            return (Admission::Refused(r), None);
        }
    }
    let entry = RuleEntry { class, factory, visits: visits.into_boxed_slice(), hooks: hooks.into_boxed_slice(), throws: w.throws };
    (Admission::Admitted, Some(entry))
}

/// Whether a rule class implements 2.x `RequiresAnalysisApi`, itself or through a project
/// supertype: it runs only with types (the second pass), and may use the Analysis API subset.
pub fn is_typed(p: &Program, class: ClassId) -> bool {
    let mut todo = vec![class];
    let mut seen = HashSet::new();
    while let Some(c) = todo.pop() {
        if !seen.insert(c) {
            continue;
        }
        let Some(k) = p.classes.get(c as usize) else { continue };
        for s in k.superclass.iter().chain(k.interfaces.iter()) {
            match s {
                SuperRef::Host(HostClass::RequiresAnalysisApi) => return true,
                SuperRef::Project(b) => todo.push(*b),
                SuperRef::Host(_) => {}
            }
        }
    }
    false
}

/// `admit_provider` against a view of the table.
pub fn admit_provider_with(p: &Program, rows: &dyn Rows, class: ClassId, gen: ApiGen) -> Admission {
    if class as usize >= p.classes.len() {
        return Admission::Refused(Refusal::new(RefusalKind::SyntaxError, "", SrcLoc { file: String::new(), line: 0, col: 0 }));
    }
    let mut w = Walk::new(p, rows, gen);
    w.provider = true;
    w.root = Some(class);
    for e in entry_points(p, class, gen) {
        if let Err(r) = w.entry(e) {
            return Admission::Refused(r);
        }
    }
    Admission::Admitted
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum GNode {
    Fun(FunId),
    Ctor(ClassId),
    Global(GlobalId),
}

/// A frame's receivers while walking (as lowering numbered them).
#[derive(Clone, Copy)]
struct Fr {
    dispatch: Option<ClassId>,
    ext: Option<ClassRef>,
}

struct Walk<'a> {
    p: &'a Program,
    rows: &'a dyn Rows,
    gen: ApiGen,
    done: HashSet<GNode>,
    path: Vec<String>,
    /// For each class, the classes that are it or extend it (project).
    subs: Vec<Vec<ClassId>>,
    /// Walking a provider: rule constructors are boundaries.
    provider: bool,
    /// The rule or provider class admitted.
    root: Option<ClassId>,
    /// Host classes some project class extends or implements: a value of one of these static
    /// classes may be a project instance, so its static class does not narrow.
    host_supers: Vec<HostClass>,
    /// The rule implements `RequiresAnalysisApi`: the Analysis API subset is admitted.
    typed: bool,
    /// The first construct reached that throws by design (`RuleEntry::throws`).
    throws: Option<String>,
}

type R = Result<(), Refusal>;

/// Prototype: what the walk reached.
#[derive(Default, Debug, Clone)]
pub struct Trace { pub exprs: Vec<ExprId>, pub rows: Vec<(ExprId, RowId)>, pub nodes: Vec<(char, u32)>, pub proj: Vec<(ExprId, usize)> }
thread_local! { pub static TRACE: std::cell::RefCell<Option<Trace>> = const { std::cell::RefCell::new(None) }; }
fn tr(f: impl FnOnce(&mut Trace)) { TRACE.with(|t| if let Some(t) = t.borrow_mut().as_mut() { f(t) }) }
pub fn trace_rule(p: &Program, rows: &dyn Rows, class: ClassId, gen: ApiGen, factory: Factory) -> (Admission, Option<RuleEntry>, Trace) {
    TRACE.with(|t| *t.borrow_mut() = Some(Trace::default()));
    let (a, e) = admit_rule_with(p, rows, class, gen, factory);
    let t = TRACE.with(|t| t.borrow_mut().take()).unwrap();
    (a, e, t)
}

/// The top-level stdlib functions that throw by design (`Walk::note_throw`).
const THROWING: &[&str] = &["error", "check", "require", "checkNotNull", "requireNotNull", "TODO"];

/// Implicit calls a constructed object may receive from the evaluator or a library function.
const IMPLICIT: &[&str] = &["toString", "equals", "hashCode", "compareTo"];

impl<'a> Walk<'a> {
    fn new(p: &'a Program, rows: &'a dyn Rows, gen: ApiGen) -> Walk<'a> {
        let n = p.classes.len();
        let mut subs = vec![Vec::new(); n];
        for c in 0..n as ClassId {
            for s in lineage(p, c) {
                subs[s as usize].push(c);
            }
        }
        let mut host_supers = Vec::new();
        for c in p.classes.iter() {
            for s in c.superclass.iter().chain(c.interfaces.iter()) {
                if let SuperRef::Host(h) = s {
                    if !host_supers.contains(h) {
                        host_supers.push(*h);
                    }
                }
            }
        }
        Walk { p, rows, gen, done: HashSet::new(), path: Vec::new(), subs, provider: false, root: None, host_supers, typed: false, throws: None }
    }

    /// The static class lowering proved for a receiver expression, where it narrows what the
    /// receiver's run-time class can be (`Program::static_class`): the rows a call on it reaches
    /// are those of classes overlapping it, and no project member runs unless it is a project
    /// class.
    fn static_class(&self, x: ExprId) -> Option<ClassRef> {
        let c = *self.p.static_class.get(&x)?;
        let narrows = match c {
            ClassRef::Project(_) | ClassRef::Psi(_) => true,
            ClassRef::Builtin(b) => builtin_narrows(b),
            ClassRef::Host(h) => !self.host_supers.contains(&h),
        };
        narrows.then_some(c)
    }

    fn label(&self, n: GNode) -> String {
        match n {
            GNode::Fun(f) => {
                let fm = &self.p.funs[f as usize];
                match fm.kind {
                    FunKind::Getter => format!("get {}", self.p.sym(fm.name)),
                    FunKind::Setter => format!("set {}", self.p.sym(fm.name)),
                    _ => self.p.sym(fm.name).to_string(),
                }
            }
            GNode::Ctor(c) => format!("{}()", self.p.sym(self.p.classes[c as usize].name)),
            GNode::Global(g) => self.p.sym(self.p.globals[g as usize].name).to_string(),
        }
    }

    fn entry(&mut self, e: Entry) -> R {
        let n = match e {
            Entry::Ctor(c) => GNode::Ctor(c),
            Entry::Fun(f) => GNode::Fun(f),
            Entry::Global(g) => GNode::Global(g),
        };
        let label = self.label(n);
        self.node(n, &label)
    }

    /// A refusal found here, with the path to it.
    fn stamp(&self, mut r: Refusal) -> Refusal {
        if r.via.is_empty() && self.path.len() > 1 {
            r.via = self.path.clone();
        }
        r
    }

    fn refused(&self, id: RefusalId) -> Refusal {
        self.stamp(self.p.refusals[id as usize].clone())
    }

    fn node(&mut self, n: GNode, label: &str) -> R {
        if !self.done.insert(n) {
            return Ok(());
        }
        tr(|t| t.nodes.push(match n { GNode::Fun(f) => ('f', f), GNode::Ctor(c) => ('c', c), GNode::Global(g) => ('g', g) }));
        self.path.push(label.to_string());
        let r = self.node_inner(n);
        self.path.pop();
        r
    }

    fn node_inner(&mut self, n: GNode) -> R {
        let p = self.p;
        match n {
            GNode::Fun(f) => {
                let fm = &p.funs[f as usize];
                let dispatch = fm.owner.filter(|_| fm.kind != FunKind::Local);
                let mut frames = vec![Fr { dispatch, ext: fm.receiver.map(|t| t.class) }];
                self.fun_body(f, &mut frames)
            }
            GNode::Ctor(c) => {
                let cl = &p.classes[c as usize];
                if let Some(id) = cl.init_refused {
                    return Err(self.refused(id));
                }
                let mut frames = vec![Fr { dispatch: Some(c), ext: None }];
                for prm in cl.ctor_params.iter() {
                    if let Some(d) = prm.default {
                        self.expr(d, &mut frames)?;
                    }
                }
                for a in cl.super_args.iter() {
                    self.expr(a.value, &mut frames)?;
                }
                for e in cl.entries.iter() {
                    for a in e.args.iter() {
                        self.expr(a.value, &mut frames)?;
                    }
                }
                for s in cl.init.iter() {
                    let e = match s {
                        InitStep::Field { init, .. } => *init,
                        InitStep::Delegate { delegate, .. } => *delegate,
                        InitStep::Block(b) => *b,
                        InitStep::Native(_) => continue,
                    };
                    self.expr(e, &mut frames)?;
                }
                match cl.superclass {
                    Some(SuperRef::Project(s)) => {
                        let label = self.label(GNode::Ctor(s));
                        self.node(GNode::Ctor(s), &label)?;
                    }
                    Some(SuperRef::Host(h)) => {
                        // The host base's constructor (`Rule(config, "…")`) is a row.
                        let at = p.loc(cl.pos);
                        match self.rows.constructor(ClassRef::Host(h), cl.super_args.len(), self.gen) {
                            Some(id) => match self.rows.status(id) {
                                RowStatus::Verified => {}
                                RowStatus::Unverified => return Err(self.stamp(Refusal::new(RefusalKind::UnknownMember(format!("{h:?}()")), format!("{h:?}(…)"), at))),
                                RowStatus::Refused(k) => return Err(self.stamp(Refusal::new(k, format!("{h:?}(…)"), at))),
                            },
                            None => return Err(self.stamp(Refusal::new(RefusalKind::UnknownMember(format!("{h:?}()")), format!("{h:?}(…)"), at))),
                        }
                    }
                    None => {}
                }
                // Members the evaluator or a library may call on the object.
                for k in lineage(p, c) {
                    let kc = &p.classes[k as usize];
                    for &m in kc.methods.iter() {
                        let fm = &p.funs[m as usize];
                        let name = p.sym(fm.name);
                        // A visitor's overrides run when it is walked (the rule's own are entry
                        // points already).
                        let visitor = fm.mods.override_ && name.starts_with("visit") && Some(c) != self.root;
                        if (IMPLICIT.contains(&name) || visitor) && fm.receiver.is_none() {
                            self.node(GNode::Fun(m), name)?;
                        }
                    }
                    for pr in kc.props.iter() {
                        if pr.delegated {
                            continue;
                        }
                        // Getters of overridden host properties (`issue`, `ruleId`) run when
                        // the host reads them.
                        if pr.mods.override_ {
                            if let Some(g) = pr.getter {
                                let label = self.label(GNode::Fun(g));
                                self.node(GNode::Fun(g), &label)?;
                            }
                        }
                    }
                }
                Ok(())
            }
            GNode::Global(g) => {
                let gl = &p.globals[g as usize];
                match gl.init {
                    Body::Refused(id) => return Err(self.refused(id)),
                    Body::Native(_) => {}
                    Body::Expr(e) => self.expr(e, &mut vec![Fr { dispatch: None, ext: None }])?,
                    Body::Abstract => {}
                }
                if let Some(f) = gl.getter {
                    let label = self.label(GNode::Fun(f));
                    self.node(GNode::Fun(f), &label)?;
                }
                Ok(())
            }
        }
    }

    fn fun_body(&mut self, f: FunId, frames: &mut Vec<Fr>) -> R {
        let fm = &self.p.funs[f as usize];
        match fm.body {
            Body::Refused(id) => Err(self.refused(id)),
            Body::Native(_) => Ok(()),
            Body::Abstract => Ok(()),
            Body::Expr(b) => {
                for prm in fm.params.iter() {
                    if let Some(d) = prm.default {
                        self.expr(d, frames)?;
                    }
                }
                self.expr(b, frames)
            }
        }
    }

    fn here(&self, e: ExprId) -> SrcLoc {
        self.p.loc(self.p.pos(e))
    }

    fn row(&self, id: RowId, e: ExprId) -> R {
        tr(|t| t.rows.push((e, id)));
        if !self.typed && self.rows.needs_analysis(id) {
            let d = self.rows.describe(id);
            return Err(self.stamp(Refusal::new(RefusalKind::Typed, format!("{d} in a rule that does not implement RequiresAnalysisApi"), self.here(e))));
        }
        match self.rows.status(id) {
            RowStatus::Verified => Ok(()),
            RowStatus::Unverified => {
                let d = self.rows.describe(id);
                Err(self.stamp(Refusal::new(RefusalKind::UnknownMember(d.clone()), d, self.here(e))))
            }
            RowStatus::Refused(k) => Err(self.stamp(Refusal::new(k, self.rows.describe(id), self.here(e)))),
        }
    }

    /// The class `this` names.
    fn this_class(&self, t: ThisRef, frames: &[Fr]) -> Option<ClassRef> {
        let fr = frames.len().checked_sub(1 + t.depth as usize).and_then(|i| frames.get(i))?;
        match t.slot {
            RecvSlot::Dispatch => fr.dispatch.map(ClassRef::Project),
            RecvSlot::Extension => fr.ext.filter(|c| *c != ClassRef::Builtin(BuiltinClass::Any)),
        }
    }

    fn recv_class(&self, r: &Recv, frames: &[Fr]) -> Option<ClassRef> {
        match r {
            Recv::This(t) => self.this_class(*t, frames),
            Recv::Object(o) => Some(ClassRef::Project(*o)),
            Recv::Static(h) => Some(ClassRef::Host(*h)),
            Recv::Expr(x) => self.static_class(*x),
            _ => None,
        }
    }

    fn takes(&self, f: FunId, argc: Option<usize>) -> bool {
        let Some(n) = argc else { return true };
        let fm = &self.p.funs[f as usize];
        if n > fm.params.len() {
            return false;
        }
        let required = fm.params.iter().rposition(|p| p.default.is_none()).map_or(0, |i| i + 1);
        n >= required
    }

    /// Project members a dynamic call / read of `name` on a receiver of class `recv` could run.
    fn project_members(&self, recv: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>) -> (Vec<GNode>, bool) {
        self.members_of(recv, name, call, argc, true)
    }

    /// `project_members`; without `virtual_`, only the members `recv` and its supertypes declare
    /// (`super.f()` is not dispatched: no subclass's override runs).
    fn members_of(&self, recv: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>, virtual_: bool) -> (Vec<GNode>, bool) {
        let p = self.p;
        let classes: Vec<ClassId> = match recv {
            Some(ClassRef::Project(c)) if !virtual_ => lineage(p, c),
            Some(ClassRef::Project(c)) => {
                let mut v = lineage(p, c);
                for &s in &self.subs[c as usize] {
                    if !v.contains(&s) {
                        v.push(s);
                    }
                }
                v
            }
            Some(_) => return (Vec::new(), false),
            None => (0..p.classes.len() as ClassId).collect(),
        };
        let mut out = Vec::new();
        let mut found = false;
        for c in classes {
            let cl = &p.classes[c as usize];
            if call {
                for &m in cl.methods.iter() {
                    let fm = &p.funs[m as usize];
                    if fm.receiver.is_none() && p.sym(fm.name) == name && self.takes(m, argc) {
                        found = true;
                        out.push(GNode::Fun(m));
                    }
                }
            }
            for pr in cl.props.iter() {
                if p.sym(pr.name) == name {
                    found = true;
                    if let Some(g) = pr.getter {
                        out.push(GNode::Fun(g));
                    }
                }
            }
            // What a data class has without declaring it (the evaluator's).
            if cl.data && call && (name == "copy" || name.strip_prefix("component").is_some_and(|n| n.parse::<u32>().is_ok())) {
                found = true;
            }
        }
        (out, found)
    }

    /// A dynamic member call or read.
    fn member(&mut self, e: ExprId, recv: &Recv, name: &str, call: bool, argc: Option<usize>, frames: &[Fr]) -> R {
        let rc = self.recv_class(recv, frames);
        if let Recv::Super { this, .. } = recv {
            // `super.f()`: the project superclass's, else the host base's default.
            let Some(ClassRef::Project(c)) = self.this_class(*this, frames) else { return Ok(()) };
            // Not dispatched: what a supertype declares (each supertype's, a superset of the one
            // Kotlin picks), never a subclass's override (another rule of a shared base).
            let sups: Vec<ClassId> = lineage(self.p, c).into_iter().skip(1).collect();
            let mut any = false;
            for s in sups {
                let (nodes, found) = self.members_of(Some(ClassRef::Project(s)), name, call, argc, false);
                any |= found;
                for n in nodes {
                    let l = self.label(n);
                    self.node(n, &l)?;
                }
            }
            if any {
                return Ok(());
            }
            if visit::by_name(self.gen, name).is_some() || file_hook(name, self.gen).is_some() {
                return Ok(());
            }
            return self.rows_of(e, None, name, call, argc);
        }
        let (nodes, found) = self.project_members(rc, name, call, argc);
        tr(|t| t.proj.push((e, nodes.len())));
        for n in nodes {
            let l = self.label(n);
            self.node(n, &l)?;
        }
        match rc {
            Some(ClassRef::Project(c)) if found => {
                let _ = c;
                Ok(())
            }
            Some(ClassRef::Project(c)) => {
                // A host base's member.
                let hosts: Vec<ClassRef> = lineage(self.p, c).iter().flat_map(|&k| self.host_bases(k)).collect();
                if hosts.is_empty() {
                    return self.rows_of(e, None, name, call, argc).or_else(|r| if found { Ok(()) } else { Err(r) });
                }
                let mut any = false;
                for h in hosts {
                    let rows = self.rows.member_rows(Some(h), name, call, argc, self.gen);
                    for id in &rows {
                        self.row(*id, e)?;
                    }
                    any |= !rows.is_empty();
                }
                if any || (call && visit::by_name(self.gen, name).is_some()) {
                    Ok(())
                } else {
                    self.missing_or_stop(e, name, rc)
                }
            }
            Some(other) => self.rows_of(e, Some(other), name, call, argc),
            None => {
                let rows = self.rows.member_rows(None, name, call, argc, self.gen);
                for id in &rows {
                    self.row(*id, e)?;
                }
                if rows.is_empty() && !found {
                    return self.missing_or_stop(e, name, None);
                }
                Ok(())
            }
        }
    }

    /// A member nothing answers: refused, unless it is a PSI mutation the evaluator stops on
    /// (`mutation_stop`).
    fn missing_or_stop(&self, e: ExprId, name: &str, recv: Option<ClassRef>) -> R {
        if mutation_stop(name, recv) {
            return Ok(());
        }
        Err(self.missing(e, name))
    }

    fn host_bases(&self, c: ClassId) -> Vec<ClassRef> {
        let cl = &self.p.classes[c as usize];
        cl.superclass.iter().chain(cl.interfaces.iter()).filter_map(|s| match s {
            SuperRef::Host(h) => Some(ClassRef::Host(*h)),
            SuperRef::Project(_) => None,
        }).collect()
    }

    fn rows_of(&mut self, e: ExprId, recv: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>) -> R {
        let rows = self.rows.member_rows(recv, name, call, argc, self.gen);
        if rows.is_empty() {
            return self.missing_or_stop(e, name, recv);
        }
        for id in rows {
            self.row(id, e)?;
        }
        Ok(())
    }

    fn missing(&self, e: ExprId, name: &str) -> Refusal {
        let kind = known_refusal(name).unwrap_or_else(|| RefusalKind::UnknownMember(name.to_string()));
        self.stamp(Refusal::new(kind, name, self.here(e)))
    }

    fn visit_fun(&mut self, f: FunId) -> R {
        let l = self.label(GNode::Fun(f));
        self.node(GNode::Fun(f), &l)
    }

    fn visit_ctor(&mut self, c: ClassId) -> R {
        if self.provider && is_rule_class(self.p, c) {
            // A provider names its rules; constructing one is the rule's own admission.
            return Ok(());
        }
        let l = self.label(GNode::Ctor(c));
        self.node(GNode::Ctor(c), &l)
    }

    /// Operator conventions on project classes (`a + b` calls a project `plus`).
    fn operator(&mut self, name: &str) -> R {
        let p = self.p;
        for c in 0..p.classes.len() {
            for &m in p.classes[c].methods.iter() {
                let fm = &p.funs[m as usize];
                if fm.receiver.is_none() && p.sym(fm.name) == name {
                    self.visit_fun(m)?;
                }
            }
        }
        Ok(())
    }

    /// Notes the first construct that throws by design (`RuleEntry::throws`).
    fn note_throw(&mut self, e: ExprId) {
        if self.throws.is_some() {
            return;
        }
        let p = self.p;
        let what = match p.expr(e) {
            Expr::Throw(_) => "`throw`".to_string(),
            Expr::NotNull(_) => "`!!`".to_string(),
            Expr::Index { .. } => "an index".to_string(),
            Expr::Call { callee: Callee::Builtin(id), .. } | Expr::CallableRef(RefTarget::Builtin(id)) => {
                let d = self.rows.describe(*id);
                if !THROWING.contains(&d.as_str()) {
                    return;
                }
                format!("`{d}`")
            }
            _ => return,
        };
        self.throws = Some(format!("{what} at {}", self.here(e)));
    }

    fn expr(&mut self, e: ExprId, frames: &mut Vec<Fr>) -> R {
        let p = self.p;
        tr(|t| t.exprs.push(e));
        self.note_throw(e);
        match p.expr(e) {
            Expr::Lambda(f) => {
                let fm = &p.funs[*f as usize];
                frames.push(Fr { dispatch: None, ext: fm.receiver.map(|t| t.class) });
                let r = self.fun_body(*f, frames);
                frames.pop();
                return r;
            }
            Expr::LocalFun { fun, .. } => {
                frames.push(Fr { dispatch: None, ext: None });
                let r = self.fun_body(*fun, frames);
                frames.pop();
                return r;
            }
            Expr::Call { callee, recv, args, .. } => {
                let argc = Some(args.len());
                match callee {
                    Callee::Fun(f) => self.visit_fun(*f)?,
                    Callee::Ext(fs) => {
                        for f in fs.iter() {
                            self.visit_fun(*f)?;
                        }
                    }
                    Callee::Method(name) => {
                        let name = p.sym(*name).to_string();
                        self.member(e, recv, &name, true, argc, frames)?;
                    }
                    Callee::Builtin(id) => self.row(*id, e)?,
                    Callee::Ctor(c) => self.visit_ctor(*c)?,
                    Callee::Invoke => {}
                }
                if let Recv::Object(o) = recv {
                    self.visit_ctor(*o)?;
                }
            }
            Expr::Get { recv, name, .. } => {
                let name = p.sym(*name).to_string();
                self.member(e, recv, &name, false, None, frames)?;
                if let Recv::Object(o) = recv {
                    self.visit_ctor(*o)?;
                }
            }
            Expr::Global(g) => {
                let l = self.label(GNode::Global(*g));
                self.node(GNode::Global(*g), &l)?;
            }
            Expr::Object(o) => self.visit_ctor(*o)?,
            Expr::EnumEntry { class, .. } => self.visit_ctor(*class)?,
            Expr::Constant(id) => self.row(*id, e)?,
            Expr::CallableRef(t) => match t {
                RefTarget::Fun(f) => self.visit_fun(*f)?,
                RefTarget::Ctor(c) => self.visit_ctor(*c)?,
                RefTarget::Builtin(id) => self.row(*id, e)?,
                RefTarget::Bound { name, recv } => {
                    let name = p.sym(*name).to_string();
                    let sc = self.static_class(*recv);
                    let (nodes, found) = self.project_members(sc, &name, true, None);
                    for n in nodes {
                        let l = self.label(n);
                        self.node(n, &l)?;
                    }
                    let lib = sc.filter(|c| !matches!(c, ClassRef::Project(_)));
                    let mut rows = self.rows.member_rows(lib, &name, true, None, self.gen);
                    rows.extend(self.rows.member_rows(lib, &name, false, None, self.gen));
                    for id in &rows {
                        self.row(*id, e)?;
                    }
                    if !found && rows.is_empty() {
                        return Err(self.missing(e, &name));
                    }
                }
                RefTarget::Unbound { class, name } => {
                    let name = p.sym(*name).to_string();
                    let (nodes, found) = self.project_members(Some(*class), &name, true, None);
                    for n in nodes {
                        let l = self.label(n);
                        self.node(n, &l)?;
                    }
                    if !found {
                        let mut rows = self.rows.member_rows(Some(*class), &name, true, None, self.gen);
                        rows.extend(self.rows.member_rows(Some(*class), &name, false, None, self.gen));
                        if rows.is_empty() {
                            return Err(self.missing(e, &name));
                        }
                        for id in &rows {
                            self.row(*id, e)?;
                        }
                    }
                }
                RefTarget::Class(_) => {}
            },
            Expr::Binary { op, .. } => {
                let name = match op {
                    BinOp::Add => "plus",
                    BinOp::Sub => "minus",
                    BinOp::Mul => "times",
                    BinOp::Div => "div",
                    BinOp::Rem => "rem",
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => "compareTo",
                    BinOp::Eq | BinOp::Ne => "equals",
                    BinOp::In | BinOp::NotIn => "contains",
                    BinOp::RangeTo => "rangeTo",
                    _ => "",
                };
                if !name.is_empty() {
                    self.operator(name)?;
                }
            }
            Expr::Index { .. } => self.operator("get")?,
            Expr::Assign { target: LValue::Index { .. }, .. } | Expr::AugAssign { target: LValue::Index { .. }, .. } => {
                self.operator("get")?;
                self.operator("set")?;
            }
            Expr::Assign { target: LValue::Prop { recv, name }, .. } | Expr::AugAssign { target: LValue::Prop { recv, name }, .. } | Expr::IncDec { target: LValue::Prop { recv, name }, .. } => {
                self.setter(e, recv, *name, frames)?;
            }
            Expr::Assign { target: LValue::Global(g), .. } | Expr::AugAssign { target: LValue::Global(g), .. } => {
                let l = self.label(GNode::Global(*g));
                self.node(GNode::Global(*g), &l)?;
            }
            _ => {}
        }
        let mut kids = Vec::new();
        expr_children(p, e, &mut kids);
        for k in kids {
            self.expr(k, frames)?;
        }
        Ok(())
    }

    /// `x.p = v`: a project setter, or a row (a library property written).
    fn setter(&mut self, e: ExprId, recv: &Recv, name: Sym, frames: &[Fr]) -> R {
        let p = self.p;
        let n = p.sym(name).to_string();
        let rc = self.recv_class(recv, frames);
        let classes: Vec<ClassId> = match rc {
            Some(ClassRef::Project(c)) => lineage(p, c).into_iter().chain(self.subs[c as usize].iter().copied()).collect(),
            Some(_) => Vec::new(),
            None => (0..p.classes.len() as ClassId).collect(),
        };
        let mut found = false;
        for c in classes {
            for pr in p.classes[c as usize].props.iter() {
                if p.sym(pr.name) == n {
                    found = true;
                    if let Some(s) = pr.setter {
                        self.visit_fun(s)?;
                    }
                }
            }
        }
        // No row writes a library property: the evaluator stops on any write to one, so a write
        // that is a PSI mutation (`root.modifiedText = …`) is a run-time stop.
        if found || mutation_stop(&n, rc) {
            return Ok(());
        }
        Err(self.stamp(Refusal::new(RefusalKind::UnknownMember(format!("{n}=")), format!("{n} = …"), self.here(e))))
    }
}

/// The sub-expressions of an expression, in source order (lambda and local function bodies are
/// separate functions and not included).
pub fn expr_children(p: &Program, e: ExprId, out: &mut Vec<ExprId>) {
    fn recv(r: &Recv, out: &mut Vec<ExprId>) {
        if let Recv::Expr(x) = r {
            out.push(*x);
        }
    }
    fn lvalue(l: &LValue, out: &mut Vec<ExprId>) {
        match l {
            LValue::Prop { recv: r, .. } => recv(r, out),
            LValue::Index { recv: r, index } => {
                out.push(*r);
                out.extend(index.iter().copied());
            }
            _ => {}
        }
    }
    match p.expr(e) {
        Expr::Lit(_) | Expr::Local(_) | Expr::DelegatedLocal(_) | Expr::LocalFun { .. } | Expr::This(_) | Expr::Field { .. } | Expr::Global(_) | Expr::Object(_) | Expr::EnumEntry { .. } | Expr::Constant(_) | Expr::Lambda(_) | Expr::Break(_) | Expr::Continue(_) => {}
        Expr::Template(parts) => {
            for part in parts.iter() {
                if let TemplatePart::Expr(x) = part {
                    out.push(*x);
                }
            }
        }
        Expr::Let { init, .. } => out.extend(init.iter().copied()),
        Expr::Destructure { init, .. } => out.push(*init),
        Expr::Assign { target, value } | Expr::AugAssign { target, value, .. } => {
            lvalue(target, out);
            out.push(*value);
        }
        Expr::IncDec { target, .. } => lvalue(target, out),
        Expr::Get { recv: r, .. } => recv(r, out),
        Expr::Call { recv: r, args, .. } => {
            recv(r, out);
            out.extend(args.iter().map(|a| a.value));
        }
        Expr::CallableRef(t) => {
            if let RefTarget::Bound { recv: r, .. } = t {
                out.push(*r);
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
        Expr::While { cond, body, do_while, .. } => {
            if *do_while {
                out.push(*body);
                out.push(*cond);
            } else {
                out.push(*cond);
                out.push(*body);
            }
        }
        Expr::Return { value, .. } => out.extend(value.iter().copied()),
        Expr::Throw(x) | Expr::NotNull(x) => out.push(*x),
        Expr::Binary { l, r, .. } | Expr::Logic { l, r, .. } | Expr::Elvis { l, r } => {
            out.push(*l);
            out.push(*r);
        }
        Expr::Unary { e: x, .. } | Expr::Is { e: x, .. } | Expr::As { e: x, .. } => out.push(*x),
        Expr::Index { recv: r, index } => {
            out.push(*r);
            out.extend(index.iter().copied());
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::rulesrc::allow::{Args, Arity, Gens, Host, Row, Source};
    use crate::rulesrc::index::ModuleIndex;
    use crate::rulesrc::lower::{lower_with, Lowered};
    use crate::rulesrc::psi::PsiClass;
    use crate::rulesrc::value::{Unwind, Value};

    fn nothing(_: &mut dyn Host, _: Args<'_>) -> Result<Value, Unwind> {
        Ok(Value::Unit)
    }

    fn row(owner: ClassRef, name: &'static str, kind: MemberKind, n: u8, status: RowStatus) -> Row {
        let evidence = if status == RowStatus::Verified { Evidence::Conformance } else { Evidence::None };
        Row { source: Source::Detekt, owner: Owner::Class(owner), name, kind, arity: Arity::exactly(n), params: &[], extension: false, import: None, gens: Gens::Both, status, evidence, inline: false, f: nothing, data: 0, doc: "", implicit: None }
    }

    const RULE: &str = "package a\n\nimport dev.detekt.api.*\nimport org.jetbrains.kotlin.psi.KtNamedFunction\n\nclass R(config: Config) : Rule(config, \"d\") {\n    override fun visitNamedFunction(function: KtNamedFunction) {\n        if (isLong(function)) report(Finding(Entity.from(function), \"m\"))\n    }\n\n    private fun isLong(f: KtNamedFunction): Boolean = f.text.length > 3\n}\n";

    /// The rows `RULE` reaches; `text` with the status given, `report` left out with `None`.
    fn table(text: RowStatus, report: bool) -> Table {
        let mut t = Table::new();
        let host = |h| ClassRef::Host(h);
        t.add(row(host(HostClass::Rule), "Rule", MemberKind::Constructor, 2, RowStatus::Verified));
        t.add(row(host(HostClass::Finding), "Finding", MemberKind::Constructor, 2, RowStatus::Verified));
        t.add(row(host(HostClass::Entity), "from", MemberKind::Static, 1, RowStatus::Verified));
        t.add(row(ClassRef::Psi(PsiClass::PSI_ELEMENT), "text", MemberKind::Property, 0, text));
        t.add(row(ClassRef::Builtin(BuiltinClass::CharSequence), "length", MemberKind::Property, 0, RowStatus::Verified));
        if report {
            t.add(row(host(HostClass::Rule), "report", MemberKind::Method, 1, RowStatus::Verified));
        }
        t
    }

    fn lowered(src: &str, rows: &dyn Rows) -> Lowered {
        let mut problems = Vec::new();
        let idx = ModuleIndex::from_sources(vec![("m/R.kt".to_string(), src.as_bytes().to_vec())], &mut problems);
        lower_with(Some(ApiGen::V2), &idx, rows)
    }

    fn admit(t: &Table) -> (Admission, Option<RuleEntry>) {
        let rows = TableRows(t);
        let l = lowered(RULE, &rows);
        let class = l.program.class_by_fq("a.R").expect("class R");
        admit_rule_with(&l.program, &rows, class, ApiGen::V2, Factory::Ctor(class))
    }

    #[test]
    fn a_rule_is_admitted_when_every_row_it_reaches_is_verified() {
        let (a, e) = admit(&table(RowStatus::Verified, true));
        assert_eq!(a, Admission::Admitted);
        let e = e.unwrap();
        assert_eq!(e.factory, Factory::Ctor(e.class));
        assert_eq!(e.visits.len(), 1);
        assert_eq!(e.visits[0].0, visit::by_name(ApiGen::V2, "visitNamedFunction").unwrap());
        assert!(e.hooks.is_empty());
    }

    #[test]
    fn an_unverified_row_refuses_the_rule_at_its_use_with_the_path_to_it() {
        let (a, e) = admit(&table(RowStatus::Unverified, true));
        let Admission::Refused(r) = a else { panic!("admitted") };
        assert!(e.is_none());
        assert_eq!(r.kind, RefusalKind::UnknownMember("PsiElement.text".into()));
        assert_eq!((r.loc.file.as_str(), r.loc.line, r.loc.col), ("m/R.kt", 11, 57));
        assert_eq!(r.via, ["visitNamedFunction", "isLong"]);
    }

    #[test]
    fn a_refused_row_gives_its_kind() {
        let (a, _) = admit(&table(RowStatus::Refused(RefusalKind::CommentNavigation), true));
        let Admission::Refused(r) = a else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::CommentNavigation);
    }

    #[test]
    fn a_name_no_row_and_no_declaration_has_is_refused_where_it_is_written() {
        let (a, _) = admit(&table(RowStatus::Verified, false));
        let Admission::Refused(r) = a else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::UnknownMember("report".into()));
        assert_eq!((r.loc.line, r.loc.col), (8, 31));
    }

    #[test]
    fn the_language_only_view_admits_what_the_subset_lowers() {
        let l = lowered(RULE, &AssumeRows);
        let class = l.program.class_by_fq("a.R").unwrap();
        let (a, _) = admit_rule_with(&l.program, &AssumeRows, class, ApiGen::V2, Factory::Ctor(class));
        assert_eq!(a, Admission::Admitted);
    }

    #[test]
    fn entry_points_are_the_constructor_hooks_and_identity() {
        let src = "package a\nimport dev.detekt.api.*\nimport org.jetbrains.kotlin.psi.*\nabstract class Base(config: Config) : Rule(config, \"d\") {\n    override fun visitClass(klass: KtClass) {}\n    override fun preVisit(root: KtFile) {}\n}\nclass R(config: Config) : Base(config) {\n    override fun visitClass(klass: KtClass) {}\n    fun helper() {}\n}\n";
        let l = lowered(src, &AssumeRows);
        let p = &l.program;
        let r = p.class_by_fq("a.R").unwrap();
        let names: Vec<String> = entry_points(p, r, ApiGen::V2)
            .into_iter()
            .map(|e| match e {
                Entry::Ctor(c) => format!("{}()", p.sym(p.classes[c as usize].name)),
                Entry::Fun(f) => format!("{}.{}", p.sym(p.classes[p.funs[f as usize].owner.unwrap() as usize].name), p.sym(p.funs[f as usize].name)),
                Entry::Global(_) => "global".into(),
            })
            .collect();
        assert_eq!(names, ["R()", "R.visitClass", "Base.preVisit"]);
        let (a, e) = admit_rule_with(p, &AssumeRows, r, ApiGen::V2, Factory::Ctor(r));
        assert_eq!(a, Admission::Admitted);
        let e = e.unwrap();
        assert_eq!(e.hooks.len(), 1);
        assert_eq!(e.hooks[0].0, FileHook::PreVisit);
        assert_eq!(p.sym(p.funs[e.visits[0].1 as usize].name), "visitClass");
        assert_eq!(p.funs[e.visits[0].1 as usize].owner, Some(r));
    }

    /// `table(Verified, true)` with an unverified `text` on `KtClass` (a class a `KtNamedFunction`
    /// never is) and `Rule.autoCorrect`.
    fn typed_table() -> Table {
        let mut t = table(RowStatus::Verified, true);
        t.add(row(ClassRef::Psi(psic::by_name("KtClass").unwrap()), "text", MemberKind::Property, 0, RowStatus::Unverified));
        t.add(row(ClassRef::Host(HostClass::Rule), "autoCorrect", MemberKind::Property, 0, RowStatus::Verified));
        t
    }

    fn admit_src(src: &str, t: &Table, fq: &str) -> Admission {
        let rows = TableRows(t);
        let l = lowered(src, &rows);
        let class = l.program.class_by_fq(fq).expect("class");
        admit_rule_with(&l.program, &rows, class, ApiGen::V2, Factory::Ctor(class)).0
    }

    fn rule(body: &str) -> String {
        format!("package a\n\nimport dev.detekt.api.*\nimport org.jetbrains.kotlin.psi.*\nimport com.intellij.psi.PsiElement\n\nclass R(config: Config) : Rule(config, \"d\") {{\n    override fun visitNamedFunction(function: KtNamedFunction) {{\n{body}\n    }}\n}}\n")
    }

    #[test]
    fn a_receiver_of_known_class_reaches_only_its_and_overlapping_classes_rows() {
        let t = typed_table();
        // `function` is a `KtNamedFunction`: `KtClass.text` is out of reach.
        assert_eq!(admit_src(&rule("        val n = function.text.length"), &t, "a.R"), Admission::Admitted);
        // A local's type is its initialiser's.
        assert_eq!(admit_src(&rule("        val f = function\n        val n = f.text.length"), &t, "a.R"), Admission::Admitted);
        // `Any` says nothing: every `text` row is reachable.
        let Admission::Refused(r) = admit_src(&rule("        val n = (function as Any).text"), &t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::UnknownMember("KtClass.text".into()));
        // A `PsiElement` could be a `KtClass`.
        let Admission::Refused(_) = admit_src(&rule("        val e: PsiElement = function\n        val n = e.text"), &t, "a.R") else { panic!("admitted") };
    }

    #[test]
    fn a_smart_cast_narrows_a_stable_local() {
        let t = typed_table();
        let ok = ["        val e: PsiElement = function\n        if (e is KtNamedFunction) e.text", "        val e: PsiElement = function\n        if (e !is KtNamedFunction) return\n        e.text", "        val e: PsiElement = function\n        when (e) {\n            is KtNamedFunction -> e.text\n            else -> {}\n        }", "        val e: PsiElement = function\n        val b = e is KtNamedFunction && e.text.length > 1"];
        for body in ok {
            assert_eq!(admit_src(&rule(body), &t, "a.R"), Admission::Admitted, "{body}");
        }
        // A `var` could change between the check and the use.
        let Admission::Refused(_) = admit_src(&rule("        var e: PsiElement = function\n        if (e is KtNamedFunction) e.text"), &t, "a.R") else { panic!("admitted") };
        // Past the `if`, the cast no longer holds.
        let Admission::Refused(_) = admit_src(&rule("        val e: PsiElement = function\n        if (e is KtNamedFunction) e.text\n        e.text"), &t, "a.R") else { panic!("admitted") };
    }

    /// `rule(body)` with more declarations after the class.
    fn rule_with(body: &str, decls: &str) -> String {
        format!("{}\n{decls}\n", rule(body))
    }

    #[test]
    fn extension_overloads_on_related_receivers_run_where_the_receiver_class_is_proven() {
        let t = typed_table();
        let decls = "fun KtModifierListOwner.named(): Boolean = true\n\nfun KtTypeReference.named(): Boolean = false\n";
        // `function` is a `KtNamedFunction`: never a `KtTypeReference`; Kotlin and the evaluator
        // both take the `KtModifierListOwner` one.
        assert_eq!(admit_src(&rule_with("        val b = function.named()", decls), &t, "a.R"), Admission::Admitted);
        // A `PsiElement` could be either: Kotlin picks by the static type, the evaluator would not.
        let Admission::Refused(r) = admit_src(&rule_with("        val e: PsiElement = function\n        val b = e.named()", decls), &t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::StaticDispatch);
        // A `KtModifierListOwner` could be a `KtTypeReference`, which Kotlin would not pick.
        let Admission::Refused(r) = admit_src(&rule_with("        val e: KtModifierListOwner = function\n        val b = e.named()", decls), &t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::StaticDispatch);
    }

    #[test]
    fn analyze_is_the_analysis_api_unless_the_module_declares_its_own() {
        let t = typed_table();
        let own = "class Analyzer {\n    fun analyze(f: KtNamedFunction): Boolean = true\n}\n";
        assert_eq!(admit_src(&rule_with("        val b = Analyzer().analyze(function)", own), &t, "a.R"), Admission::Admitted);
        // No `analyze` of the module's own: the Analysis API's.
        let Admission::Refused(r) = admit_src(&rule("        analyze(function) { }"), &t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::Typed);
        // The Analysis API's imported beside the module's own: refused (conservative; the member would win).
        let src = rule_with("        val b = Analyzer().analyze(function)", own).replace("import dev.detekt.api.*\n", "import dev.detekt.api.*\nimport org.jetbrains.kotlin.analysis.api.analyze\n");
        let Admission::Refused(r) = admit_src(&src, &t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::Typed);
    }

    /// A rule of `body` in `visitNamedFunction`, implementing `RequiresAnalysisApi` when `typed`.
    fn analysis_rule(body: &str, typed: bool) -> String {
        let (imports, supers) = if typed { ("import dev.detekt.api.RequiresAnalysisApi\n", ", RequiresAnalysisApi") } else { ("", "") };
        format!("package a\n\nimport dev.detekt.api.*\n{imports}import org.jetbrains.kotlin.analysis.api.analyze\nimport org.jetbrains.kotlin.name.ClassId\nimport org.jetbrains.kotlin.name.FqName\nimport org.jetbrains.kotlin.name.Name\nimport org.jetbrains.kotlin.psi.*\n\nclass R(config: Config) : Rule(config, \"d\"){supers} {{\n    override fun visitNamedFunction(function: KtNamedFunction) {{\n{body}\n    }}\n}}\n")
    }

    #[test]
    fn the_analysis_api_subset_is_admitted_in_a_typed_rule_and_nothing_else_of_it() {
        let t = Table::global();
        let ok = [
            "        val b = analyze(function) { function.returnType.isBooleanType }\n        if (b) report(Finding(Entity.atName(function), \"m\"))",
            "        val id = ClassId(FqName(\"kotlin\"), Name.identifier(\"Boolean\"))\n        val b = analyze(function) { val t = function.returnType\n            t.isClassType(id) || t.isMarkedNullable || t.isStringType || t.isIntType || t.isUnitType }\n        if (b) report(Finding(Entity.atName(function), \"m\"))",
            "        val b = analyze(function) { function.returnType.isClassType(ClassId.topLevel(FqName(\"kotlin.Boolean\"))) || function.returnType.isClassType(ClassId.fromString(\"kotlin/Int\")) }\n        if (b) report(Finding(Entity.atName(function), \"m\"))",
        ];
        for body in ok {
            assert_eq!(admit_src(&analysis_rule(body, true), t, "a.R"), Admission::Admitted, "{body}");
        }
        // Any other session member is refused, named.
        let Admission::Refused(r) = admit_src(&analysis_rule("        val b = analyze(function) { function.returnType.isPrimitive }", true), t, "a.R") else { panic!("admitted") };
        assert_eq!((r.kind, r.construct.as_str()), (RefusalKind::Typed, "KaSession.isPrimitive"));
        let Admission::Refused(r) = admit_src(&analysis_rule("        val b = analyze(function) { function.symbol }", true), t, "a.R") else { panic!("admitted") };
        assert_eq!((r.kind, r.construct.as_str()), (RefusalKind::Typed, "KaSession.symbol"));
        // A type outside a session.
        let Admission::Refused(r) = admit_src(&analysis_rule("        var k: org.jetbrains.kotlin.analysis.api.types.KaType? = null\n        analyze(function) { k = function.returnType }\n        val b = k!!.isBooleanType", true), t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::Typed);
        // `analyze` in a rule detekt gives no analysis session.
        let Admission::Refused(r) = admit_src(&analysis_rule("        val b = analyze(function) { function.returnType.isBooleanType }", false), t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::Typed);
        assert!(r.construct.ends_with("in a rule that does not implement RequiresAnalysisApi"), "{}", r.construct);
    }

    /// Issue 167: `returnType` on a `KtDeclaration` (the deprecated overload, which casts to
    /// `KtDeclarationWithReturnType`) in a `KaSession` helper, block and expression body.
    #[test]
    fn return_type_on_a_declaration_in_a_session_helper_is_admitted() {
        let t = Table::global();
        let with_helper = |helper: &str| analysis_rule("        if (analyze(function) { numeric(function) }) report(Finding(Entity.atName(function), \"m\"))", true).replace("import org.jetbrains.kotlin.analysis.api.analyze\n", "import org.jetbrains.kotlin.analysis.api.KaSession\nimport org.jetbrains.kotlin.analysis.api.analyze\n") + helper;
        for helper in ["\nprivate fun KaSession.numeric(p: KtDeclaration): Boolean {\n    val t = p.returnType\n    return t.isIntType\n}\n", "\nprivate fun KaSession.numeric(p: KtDeclaration): Boolean = p.returnType.isIntType\n"] {
            assert_eq!(admit_src(&with_helper(helper), t, "a.R"), Admission::Admitted, "{helper}");
        }
        // A receiver that is not a `KtDeclaration`: no overload takes it.
        let Admission::Refused(r) = admit_src(&with_helper("\nprivate fun KaSession.numeric(p: KtExpression): Boolean = p.returnType.isIntType\n"), t, "a.R") else { panic!("admitted") };
        assert_eq!((r.kind, r.construct.as_str()), (RefusalKind::Typed, "KaSession.returnType"));
        // Outside a session (Kotlin would not compile it): refused, the member unknown there.
        let Admission::Refused(r) = admit_src(&analysis_rule("        if (numeric(function)) report(Finding(Entity.atName(function), \"m\"))", true).replace("class R(", "fun numeric(p: KtDeclaration): Boolean = p.returnType.isIntType\n\nclass R("), t, "a.R") else { panic!("admitted") };
        assert!(matches!(r.kind, RefusalKind::UnknownMember(_) | RefusalKind::Typed), "{r:?}");
        // A receiver statically a `KtDeclarationWithReturnType` binds to that overload's row, a
        // wider `KtDeclaration` to the casting one.
        let rows = TableRows(t);
        let owner = |c: &str| rows.session_member(ClassRef::Psi(psic::by_name(c).unwrap()), "returnType", false, 0, ApiGen::V2).map(|id| t.row(id).owner);
        let class = |c: &str| Some(Owner::Class(ClassRef::Psi(psic::by_name(c).unwrap())));
        assert_eq!(owner("KtProperty"), class("KtDeclarationWithReturnType"));
        assert_eq!(owner("KtDeclarationWithReturnType"), class("KtDeclarationWithReturnType"));
        assert_eq!(owner("KtDeclaration"), class("KtDeclaration"));
        assert_eq!(owner("KtClass"), class("KtDeclaration"));
        assert_eq!(owner("KtExpression"), None);
    }

    /// Issue 172: `KtParameter.symbol`, its `name`, and `resolveToSymbol()` of a name expression's
    /// `mainReference`, compared with a parameter's symbol.
    #[test]
    fn a_parameter_symbol_and_a_resolved_reference_are_admitted_and_nothing_else_of_them() {
        let t = Table::global();
        let issue = "package a\n\nimport dev.detekt.api.Config\nimport dev.detekt.api.Entity\nimport dev.detekt.api.Finding\nimport dev.detekt.api.RequiresAnalysisApi\nimport dev.detekt.api.Rule\nimport org.jetbrains.kotlin.analysis.api.analyze\nimport org.jetbrains.kotlin.psi.KtParameter\n\nclass R(config: Config) : Rule(config, \"Parameter check\"), RequiresAnalysisApi {\n    override fun visitParameter(parameter: KtParameter) {\n        super.visitParameter(parameter)\n        val flagged = analyze(parameter) { parameter.symbol.name.asString() == \"input\" }\n        if (flagged) report(Finding(Entity.atName(parameter), \"Avoid input\"))\n    }\n}\n";
        assert_eq!(admit_src(issue, t, "a.R"), Admission::Admitted);
        let refs = |body: &str| analysis_rule(body, true).replace("import org.jetbrains.kotlin.analysis.api.analyze\n", "import org.jetbrains.kotlin.analysis.api.analyze\nimport org.jetbrains.kotlin.idea.references.mainReference\n");
        let compare = "        val e = function.bodyExpression as? KtNameReferenceExpression ?: return\n        val hit = analyze(e) {\n            val target = e.mainReference.resolveToSymbol() ?: return@analyze false\n            function.valueParameters.any { it.symbol == target }\n        }\n        if (hit) report(Finding(Entity.from(e), \"m\"))";
        assert_eq!(admit_src(&refs(compare), t, "a.R"), Admission::Admitted);
        // `symbol` of any other receiver is another overload of `KaSymbolProvider`: refused,
        // named; so is one statically wider than a `KtParameter`.
        let Admission::Refused(r) = admit_src(&analysis_rule("        val b = analyze(function) { function.symbol }", true), t, "a.R") else { panic!("admitted") };
        assert_eq!((r.kind, r.construct.as_str()), (RefusalKind::Typed, "KaSession.symbol"));
        let Admission::Refused(r) = admit_src(&analysis_rule("        val d: KtDeclaration = function.valueParameters.first()\n        val b = analyze(d) { d.symbol }", true), t, "a.R") else { panic!("admitted") };
        assert_eq!((r.kind, r.construct.as_str()), (RefusalKind::Typed, "KaSession.symbol"));
        // Other session members, on a symbol or a reference: refused, named.
        let Admission::Refused(r) = admit_src(&analysis_rule("        val p = function.valueParameters.first()\n        val b = analyze(p) { p.symbol.returnType }", true), t, "a.R") else { panic!("admitted") };
        assert_eq!((r.kind, r.construct.as_str()), (RefusalKind::Typed, "KaSession.returnType"));
        let Admission::Refused(r) = admit_src(&refs("        val e = function.bodyExpression as? KtNameReferenceExpression ?: return\n        val b = analyze(e) { e.mainReference.resolveToSymbols() }"), t, "a.R") else { panic!("admitted") };
        assert_eq!((r.kind, r.construct.as_str()), (RefusalKind::Typed, "KaSession.resolveToSymbols(…)"));
        // `resolveToSymbol()` outside a session (Kotlin would not compile it): no row there.
        let Admission::Refused(r) = admit_src(&refs("        val e = function.bodyExpression as? KtNameReferenceExpression ?: return\n        val b = e.mainReference.resolveToSymbol()"), t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::UnknownMember("resolveToSymbol".into()));
        // Members of a symbol or a reference no row has.
        let Admission::Refused(r) = admit_src(&analysis_rule("        val p = function.valueParameters.first()\n        val b = analyze(p) { p.symbol.psi }", true), t, "a.R") else { panic!("admitted") };
        assert!(matches!(r.kind, RefusalKind::UnknownMember(_)), "{r:?}");
        // The rows: `symbol` only for a `KtParameter`, `resolveToSymbol` only for a reference.
        let rows = TableRows(t);
        let psi = |c: &str| ClassRef::Psi(psic::by_name(c).unwrap());
        assert!(rows.session_member(psi("KtParameter"), "symbol", false, 0, ApiGen::V2).is_some());
        for c in ["KtDeclaration", "KtNamedFunction", "KtProperty", "KtCallableDeclaration"] {
            assert_eq!(rows.session_member(psi(c), "symbol", false, 0, ApiGen::V2), None, "{c}");
        }
        assert!(rows.session_member(ClassRef::Host(HostClass::KtReference), "resolveToSymbol", true, 0, ApiGen::V2).is_some());
        assert_eq!(rows.session_member(ClassRef::Host(HostClass::KtReference), "resolveToSymbol", true, 0, ApiGen::V1), None);
    }

    /// Issue 183: `resolveToCall()` of an element, `successfulVariableAccessCall()` and the call's
    /// `symbol` (imported from `org.jetbrains.kotlin.analysis.api.resolution`), compared or named.
    #[test]
    fn a_variable_access_call_is_admitted_where_imported_and_nothing_else_of_a_call_info() {
        let t = Table::global();
        let issue = include_str!("../../tests/fixtures/rulesrc/variable-access-call/rules/src/main/kotlin/vc/Rules.kt");
        assert_eq!(admit_src(issue, t, "vc.ParameterCheck"), Admission::Admitted);
        let resolution = "import org.jetbrains.kotlin.analysis.api.analyze\nimport org.jetbrains.kotlin.analysis.api.resolution.successfulVariableAccessCall\nimport org.jetbrains.kotlin.analysis.api.resolution.symbol\nimport org.jetbrains.kotlin.idea.references.mainReference\n";
        let imported = |body: &str| analysis_rule(body, true).replace("import org.jetbrains.kotlin.analysis.api.analyze\n", resolution);
        let e = "        val e = function.bodyExpression as? KtNameReferenceExpression ?: return\n";
        let ok = [
            // A local, its `symbol` compared with a parameter's.
            "        val hit = analyze(e) {\n            val read = e.resolveToCall()?.successfulVariableAccessCall() ?: return@analyze false\n            function.valueParameters.any { it.symbol == read.symbol }\n        }\n        if (hit) report(Finding(Entity.from(e), \"m\"))",
            // Against the reference's symbol.
            "        val same = analyze(e) { e.resolveToCall()?.successfulVariableAccessCall()?.symbol == e.mainReference.resolveToSymbol() }\n        if (same) report(Finding(Entity.from(e), \"m\"))",
            // `resolveToCall()` of any element (greenlight answers a name expression's only).
            "        val none = analyze(function) { function.resolveToCall() == null }\n        if (none) report(Finding(Entity.atName(function), \"m\"))",
        ];
        for body in ok {
            assert_eq!(admit_src(&imported(&format!("{e}{body}")), t, "a.R"), Admission::Admitted, "{body}");
        }
        let refused = |src: &str| match admit_src(src, t, "a.R") {
            Admission::Refused(r) => (r.kind, r.construct),
            a => panic!("{a:?}: {src}"),
        };
        let chain = format!("{e}        val b = analyze(e) {{ e.resolveToCall()?.successfulVariableAccessCall()?.symbol?.name?.asString() == \"input\" }}");
        // Not imported: Kotlin does not see them (the rule would not compile); refused, named.
        let without = |import: &str| imported(&chain).replace(import, "");
        assert_eq!(refused(&without("import org.jetbrains.kotlin.analysis.api.resolution.successfulVariableAccessCall\n")), (RefusalKind::Typed, "KaCallInfo.successfulVariableAccessCall(…)".into()));
        assert_eq!(refused(&without("import org.jetbrains.kotlin.analysis.api.resolution.symbol\n")), (RefusalKind::Typed, "KaVariableAccessCall.symbol".into()));
        // The rest of a call info (`successfulFunctionCallOrNull()`, which no probe tells apart
        // from `singleFunctionCallOrNull()` where greenlight resolves), even imported: refused, named.
        let successful = imported(&format!("{e}        val b = analyze(e) {{ e.resolveToCall()?.successfulFunctionCallOrNull() }}")).replace("import org.jetbrains.kotlin.idea", "import org.jetbrains.kotlin.analysis.api.resolution.successfulFunctionCallOrNull\nimport org.jetbrains.kotlin.idea");
        assert_eq!(refused(&successful), (RefusalKind::Typed, "KaCallInfo.successfulFunctionCallOrNull(…)".into()));
        assert_eq!(refused(&imported(&format!("{e}        val b = analyze(e) {{ e.resolveToCall()?.successfulVariableAccessCall()?.partiallyAppliedSymbol }}"))), (RefusalKind::Typed, "KaVariableAccessCall.partiallyAppliedSymbol".into()));
        // `resolveToCall()` of a receiver that is no `KtElement`, or outside a session.
        assert_eq!(refused(&imported("        val b = analyze(function) { function.children.first().resolveToCall() }")), (RefusalKind::Typed, "KaSession.resolveToCall(…)".into()));
        let (kind, _) = refused(&imported(&format!("{e}        val b = e.resolveToCall()")));
        assert_eq!(kind, RefusalKind::Typed);
        // The row: of a `KtElement` (and so every PSI element of Kotlin's), 2.x only.
        let rows = TableRows(t);
        let psi = |c: &str| ClassRef::Psi(psic::by_name(c).unwrap());
        for c in ["KtNameReferenceExpression", "KtSimpleNameExpression", "KtElement", "KtCallExpression"] {
            assert!(rows.session_member(psi(c), "resolveToCall", true, 0, ApiGen::V2).is_some(), "{c}");
        }
        assert_eq!(rows.session_member(psi("KtNameReferenceExpression"), "resolveToCall", true, 0, ApiGen::V1), None);
    }

    /// Issue 183, the related use case: the enclosing call's `singleFunctionCallOrNull()` (imported
    /// from `org.jetbrains.kotlin.analysis.api.resolution`), its `argumentMapping` /
    /// `valueArgumentMapping`, a signature's `name` and `symbol`, the call's `symbol` (imported) and
    /// its `valueParameters`; nothing else of a function call.
    #[test]
    fn a_function_call_is_admitted_where_imported_and_nothing_else_of_it() {
        let t = Table::global();
        let issue = include_str!("../../tests/fixtures/rulesrc/forwarding-call/rules/src/main/kotlin/fc/Rules.kt");
        assert_eq!(admit_src(issue, t, "fc.ForwardCheck"), Admission::Admitted);
        let resolution = "import org.jetbrains.kotlin.analysis.api.analyze\nimport org.jetbrains.kotlin.analysis.api.resolution.singleFunctionCallOrNull\nimport org.jetbrains.kotlin.analysis.api.resolution.symbol\n";
        let imported = |body: &str| analysis_rule(body, true).replace("import org.jetbrains.kotlin.analysis.api.analyze\n", resolution);
        let c = "        val c = function.bodyExpression as? KtCallExpression ?: return\n";
        let ok = [
            // The mapping's names, in order.
            "        val names = analyze(c) { c.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.values?.joinToString { it.name.asString() } }\n        if (names != null) report(Finding(Entity.from(c), names))",
            // Looked up by an argument's expression, `valueArgumentMapping` too.
            "        val e = c.valueArguments.firstOrNull()?.getArgumentExpression() ?: return\n        val n = analyze(c) { c.resolveToCall()?.singleFunctionCallOrNull()?.valueArgumentMapping?.get(e)?.name?.asString() }\n        if (n != null) report(Finding(Entity.from(e), n))",
            // A mapped parameter's symbol against the callee's and the file's parameters.
            "        val hit = analyze(c) {\n            val call = c.resolveToCall()?.singleFunctionCallOrNull() ?: return@analyze false\n            call.argumentMapping.values.any { s -> call.symbol.valueParameters.any { it == s.symbol } || function.valueParameters.any { it.symbol == s.symbol } }\n        }\n        if (hit) report(Finding(Entity.from(c), \"m\"))",
        ];
        for body in ok {
            assert_eq!(admit_src(&imported(&format!("{c}{body}")), t, "a.R"), Admission::Admitted, "{body}");
        }
        let refused = |src: &str| match admit_src(src, t, "a.R") {
            Admission::Refused(r) => (r.kind, r.construct),
            a => panic!("{a:?}: {src}"),
        };
        // Not imported: Kotlin does not see them (the rule would not compile); refused, named.
        let chain = format!("{c}        val b = analyze(c) {{ c.resolveToCall()?.singleFunctionCallOrNull()?.symbol?.valueParameters?.size }}");
        let without = |import: &str| imported(&chain).replace(import, "");
        assert_eq!(refused(&without("import org.jetbrains.kotlin.analysis.api.resolution.singleFunctionCallOrNull\n")), (RefusalKind::Typed, "KaCallInfo.singleFunctionCallOrNull(…)".into()));
        assert_eq!(refused(&without("import org.jetbrains.kotlin.analysis.api.resolution.symbol\n")), (RefusalKind::Typed, "KaFunctionCall.symbol".into()));
        // The rest of a function call, its symbol and a signature, imported or not: refused, named.
        let call = |tail: &str| imported(&format!("{c}        val b = analyze(c) {{ c.resolveToCall()?.singleFunctionCallOrNull()?.{tail} }}"));
        assert_eq!(refused(&call("combinedArgumentMapping")), (RefusalKind::Typed, "KaFunctionCall.combinedArgumentMapping".into()));
        assert_eq!(refused(&call("partiallyAppliedSymbol")), (RefusalKind::Typed, "KaFunctionCall.partiallyAppliedSymbol".into()));
        assert_eq!(refused(&call("typeArgumentsMapping")), (RefusalKind::Typed, "KaFunctionCall.typeArgumentsMapping".into()));
        // `KaFunctionSymbol` is no `KaNamedSymbol`: no `name`.
        assert_eq!(refused(&call("symbol?.name")), (RefusalKind::Typed, "KaFunctionSymbol.name".into()));
        assert_eq!(refused(&call("symbol?.returnType")), (RefusalKind::Typed, "KaFunctionSymbol.returnType".into()));
        assert_eq!(refused(&call("argumentMapping?.values?.firstOrNull()?.returnType")), (RefusalKind::Typed, "KaVariableSignature.returnType".into()));
    }

    #[test]
    fn a_member_extension_of_an_implicit_receiver_of_unknown_class_is_static_dispatch() {
        let t = Table::global();
        let decls = "object Ext {\n    fun KtNamedFunction.twice(): Int = 2\n}\n";
        let Admission::Refused(r) = admit_src(&rule_with("        with(Ext) { function.twice() }", decls), t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::StaticDispatch);
    }

    /// What `isOverride` binds to in `a.R` (file `m/R.kt`) beside `others`: `"project"` (a
    /// project extension), `"row"` (detekt's `dev.detekt.psi.isOverride`, called by name), or the
    /// refusal.
    fn is_override_binding(rule: &str, others: &[(&str, &str)]) -> Result<&'static str, RefusalKind> {
        let t = Table::global();
        let rows = TableRows(t);
        let mut problems = Vec::new();
        let mut files = vec![("m/R.kt".to_string(), rule.as_bytes().to_vec())];
        files.extend(others.iter().map(|(p, s)| (p.to_string(), s.as_bytes().to_vec())));
        let idx = ModuleIndex::from_sources(files, &mut problems);
        let l = lower_with(Some(ApiGen::V2), &idx, &rows);
        let class = l.program.class_by_fq("a.R").expect("class");
        if let (Admission::Refused(r), _) = admit_rule_with(&l.program, &rows, class, ApiGen::V2, Factory::Ctor(class)) {
            return Err(r.kind);
        }
        let p = &l.program;
        let mut found = Vec::new();
        for node in &p.exprs {
            match &node.expr {
                Expr::Call { callee: Callee::Ext(funs), .. } if funs.iter().any(|&f| p.sym(p.funs[f as usize].name) == "isOverride") => found.push("project"),
                Expr::Call { callee: Callee::Method(s), .. } if p.sym(*s) == "isOverride" => found.push("row"),
                _ => {}
            }
        }
        assert_eq!(found.len(), 1, "{found:?}");
        Ok(found[0])
    }

    /// detekt 2.x's `dev.detekt.psi.isOverride()` is a top-level extension Kotlin sees only where
    /// a file imports it: a project's own `isOverride()` binds everywhere else (apk-analyzer's
    /// `MutableFlowExposure`), and where both are seen, the better scope level wins (explicit
    /// import > the file's package > star import); the same level is refused.
    #[test]
    fn an_imported_extension_row_competes_with_a_project_extension_only_where_imported() {
        let helper = |pkg: &str| format!("package {pkg}\n\nimport org.jetbrains.kotlin.lexer.KtTokens\nimport org.jetbrains.kotlin.psi.KtModifierListOwner\n\ninternal fun KtModifierListOwner.isOverride(): Boolean = hasModifier(KtTokens.OVERRIDE_KEYWORD)\n");
        let rule_of = |imports: &str, body: &str| format!("package a\n\nimport dev.detekt.api.*\nimport org.jetbrains.kotlin.psi.*\n{imports}\nclass R(config: Config) : Rule(config, \"d\") {{\n    override fun visitNamedFunction(function: KtNamedFunction) {{\n        if ({body}) report(Finding(Entity.from(function), \"m\"))\n    }}\n}}\n");
        let same_pkg = helper("a");
        let other_pkg = helper("b");
        let same = [("m/Psi.kt", same_pkg.as_str())];
        let other = [("m/b/Psi.kt", other_pkg.as_str())];
        let call = "function.isOverride()";
        // The project's own, in the rule's package, without the import: the project's binds.
        assert_eq!(is_override_binding(&rule_of("", call), &same), Ok("project"));
        // The same with an implicit receiver (an extension's).
        let implicit = |imports: &str| rule_of(imports, "function.overrides()").replace("\nclass R(", "\nprivate fun KtNamedFunction.overrides(): Boolean = isOverride()\n\nclass R(");
        assert_eq!(is_override_binding(&implicit(""), &same), Ok("project"));
        // An explicit import beats the file's package: detekt's binds.
        assert_eq!(is_override_binding(&rule_of("import dev.detekt.psi.isOverride\n", call), &same), Ok("row"));
        // The file's package beats a star import.
        assert_eq!(is_override_binding(&rule_of("import dev.detekt.psi.*\n", call), &same), Ok("project"));
        // Only detekt's: it binds.
        assert_eq!(is_override_binding(&rule_of("import dev.detekt.psi.isOverride\n", call), &[]), Ok("row"));
        // Another package's, star-imported, against detekt's imported explicitly: detekt's.
        assert_eq!(is_override_binding(&rule_of("import b.*\nimport dev.detekt.psi.isOverride\n", call), &other), Ok("row"));
        // ... and explicitly against a star import: the project's.
        assert_eq!(is_override_binding(&rule_of("import b.isOverride\nimport dev.detekt.psi.*\n", call), &other), Ok("project"));
        // Both explicit, or both star: the same level, refused.
        assert_eq!(is_override_binding(&rule_of("import b.isOverride\nimport dev.detekt.psi.isOverride\n", call), &other), Err(RefusalKind::StaticDispatch));
        assert_eq!(is_override_binding(&rule_of("import b.*\nimport dev.detekt.psi.*\n", call), &other), Err(RefusalKind::StaticDispatch));
        // A member extension of the rule (airbnb viaduct's) beats any import.
        let member = rule_of("import dev.detekt.psi.isOverride\n", call).replace("    override fun visitNamedFunction", "    private fun KtDeclaration.isOverride() = hasModifier(org.jetbrains.kotlin.lexer.KtTokens.OVERRIDE_KEYWORD)\n\n    override fun visitNamedFunction");
        assert_eq!(is_override_binding(&member, &[]), Ok("project"));
        // An implicit receiver beside an imported row: not modelled, refused.
        assert_eq!(is_override_binding(&implicit("import dev.detekt.psi.isOverride\n"), &same), Err(RefusalKind::StaticDispatch));
        // In a member extension, beside the rule's own receiver (apk-analyzer's `ViewModelContract`):
        // the row is not a member of the rule.
        let vm = "package a\n\nimport dev.detekt.api.*\nimport org.jetbrains.kotlin.psi.*\n\nclass R(config: Config) : Rule(config, \"d\") {\n    override fun visitNamedFunction(function: KtNamedFunction) {\n        if (function.isExemptMember()) report(Finding(Entity.from(function), \"m\"))\n    }\n\n    private fun KtDeclaration.isExemptMember(): Boolean = this is KtAnonymousInitializer || isOverride()\n}\n";
        assert_eq!(is_override_binding(vm, &same), Ok("project"));
        // Without the project's, the imported row binds there too.
        assert_eq!(is_override_binding(&implicit("import dev.detekt.psi.isOverride\n"), &[]), Ok("row"));
    }

    #[test]
    fn a_psi_mutation_behind_auto_correct_is_a_run_time_stop() {
        let t = typed_table();
        assert_eq!(admit_src(&rule("        if (autoCorrect) function.delete()"), &t, "a.R"), Admission::Admitted);
        assert_eq!(admit_src(&rule("        if (autoCorrect) function.addModifier(function)"), &t, "a.R"), Admission::Admitted);
        // `delete` on a receiver that need not be PSI is just an unknown member.
        let Admission::Refused(r) = admit_src(&rule("        if (autoCorrect) (function as Any).delete()"), &t, "a.R") else { panic!("admitted") };
        assert_eq!(r.kind, RefusalKind::UnknownMember("delete".into()));
    }

    #[test]
    fn a_super_call_runs_the_superclass_member_not_a_sibling_override() {
        let t = typed_table();
        let src = "package a\n\nimport dev.detekt.api.*\nimport org.jetbrains.kotlin.psi.*\n\nabstract class Base(config: Config) : Rule(config, \"d\") {\n    override fun visitNamedFunction(function: KtNamedFunction) {\n        val n = function.text\n    }\n}\n\nclass R(config: Config) : Base(config) {\n    override fun visitNamedFunction(function: KtNamedFunction) {\n        super.visitNamedFunction(function)\n    }\n}\n\nclass Other(config: Config) : Base(config) {\n    override fun visitNamedFunction(function: KtNamedFunction) {\n        val n = (function as Any).text\n    }\n}\n";
        assert_eq!(admit_src(src, &t, "a.R"), Admission::Admitted);
        let Admission::Refused(_) = admit_src(src, &t, "a.Other") else { panic!("admitted") };
    }

    #[test]
    fn library_hierarchies() {
        let s = ClassRef::Builtin(BuiltinClass::String);
        assert!(is_sub(ApiGen::V2, s, ClassRef::Builtin(BuiltinClass::CharSequence)));
        assert!(is_sub(ApiGen::V2, s, ClassRef::Builtin(BuiltinClass::Any)));
        assert!(!is_sub(ApiGen::V2, ClassRef::Builtin(BuiltinClass::CharSequence), s));
        assert!(is_sub(ApiGen::V1, ClassRef::Host(HostClass::Rule), ClassRef::Host(HostClass::BaseRule)));
        assert!(!is_sub(ApiGen::V2, ClassRef::Host(HostClass::Rule), ClassRef::Host(HostClass::BaseRule)));
        let f = ClassRef::Psi(psic::by_name("KtNamedFunction").unwrap());
        assert!(is_sub(ApiGen::V2, f, ClassRef::Psi(PsiClass::PSI_ELEMENT)));
        assert_eq!(known_refusal("nextSibling"), Some(RefusalKind::CommentNavigation));
        assert_eq!(known_refusal("replace"), None);
        assert!(LANGUAGE.iter().all(|r| (r.status == RowStatus::Verified) == (r.evidence == Evidence::Conformance)));
    }

    #[test]
    fn every_construct_the_evaluator_checks_has_its_language_row() {
        for (i, (c, start)) in CONSTRUCTS.iter().enumerate() {
            assert_eq!(*c as usize, i, "{c:?} out of order");
            assert_eq!(LANGUAGE.iter().filter(|r| r.construct.starts_with(start)).count(), 1, "{c:?}: no single row starting {start:?}");
        }
    }
}
