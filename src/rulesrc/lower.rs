//! Lowering: the Kotlin source of a rule module to `ir::Program`. **Frozen interface (E0);
//! owner: P-lower.** Frozen: `Lowered`, `lower`. The rest is P-lower's.
//!
//! Input is the module's `index::ModuleIndex` (greenlight's own parse, K tree, read once by
//! discovery), not the PSI view: rule modules are ordinary Kotlin, and the K tree with
//! `rules::psi` helpers is what every greenlight rule reads. Lowering builds the module's symbol
//! table (packages, imports with aliases, member imports from objects and companions, classes,
//! objects, top-level functions and properties, extensions), resolves names in Kotlin's order
//! (local, member incl. inherited and member extensions, explicit imports, same package, star
//! imports, default imports), and emits IR. It refuses (a `Body::Refused` naming the construct
//! and its position) rather than guess:
//!
//! - a construct outside the language subset (`try`, `typealias`, `operator fun`, `vararg`,
//!   `suspend`, an `object :` visitor passed to `accept`...): `admit::LANGUAGE` lists what is in;
//! - a name it cannot resolve to a project declaration, an `allow::Table` row or a PSI / host
//!   class (`unknown-member:Owner.name`, `unknown-class:Fq`);
//! - a call where Kotlin's static choice could differ from the evaluator's dynamic one
//!   (`static-dispatch`): same-name, same-arity project extensions on related receiver types; a
//!   project extension and a member (project or row) of the same name and arity on related types;
//!   a bare name in a lambda with receiver that both the receiver's possible classes and an outer
//!   scope declare.
//!
//! A file of the module with a syntax error lowers nothing: every declaration it has is absent,
//! and a rule that names one is refused (`syntax-error`).
//!
//! # How names meet the builtin table
//!
//! Lowering asks the table (through `admit::Rows`, the same view admission uses) only whether a
//! row of a name exists, whatever its status: `listOf(…)` lowers to `Callee::Builtin(row)` while
//! the row is still `Unverified`, and admission refuses the rules that reach it until the row is
//! `Verified`. A name no row and no declaration has is refused here, at its place. The table is
//! built once per process from every package's `register`, so a row added by P-stdlib, P-psi or
//! P-detekt changes what lowers and what is admitted with no change here.
//!
//! # Conventions the evaluator relies on (P-eval)
//!
//! - A lambda without a parameter list has one parameter, the implicit `it` (slot 0), except
//!   where it is passed to a function that calls it with no argument: a lambda with receiver
//!   (`apply`, `run`, `with`, `buildString`, a project `X.() -> T` parameter), `run { }`,
//!   `lazy { }`, `require(…) { }` (`NO_IT`), a project `() -> T` parameter. A caller that passes
//!   more arguments than a lambda has parameters passes the extra ones to no slot.
//! - Parameters are placed by `Param::slot`; a destructured lambda parameter `(a, b)` has its own
//!   slot (the pair) and its entries' slots in `Param::destructure`.
//! - A local function lives in its slot (`Expr::LocalFun`); it is called with `Callee::Invoke` on
//!   `Expr::Local` of that slot.
//! - A member extension (`Fun::owner` and `Fun::receiver` both set) called with `Callee::Fun` /
//!   `Callee::Ext`: the call's `recv` is the extension receiver; the dispatch receiver is the
//!   owner's object when the owner is an `object` / companion, else the nearest receiver of the
//!   closure chain that is an instance of the owner.
//! - Frames that belong to no function (a constructor, a property or global initialiser, an enum
//!   entry's arguments) number their loops under `LoopRef::owner == NO_FUN`.
//! - `Callee::Builtin` of a constructor row with `Recv::None`; of a static member with
//!   `Recv::Static(host)` for host classes and `Recv::None` for builtin classes.
//! - A project property holding a function, called (`onMatch(x)`), is `Callee::Invoke` on the
//!   `Expr::Get` of the property. `Recv::Implicit` is never emitted (a bare name that could be a
//!   member of a receiver of unknown class and also resolves outward is `static-dispatch`).
//! - A member is called statically (`Callee::Fun`) when it is private, final, or has a body no
//!   project subclass overrides; otherwise `Callee::Method`.
//! - A member read or call is positioned at the member's name (`x.text`: at `text`).

#![allow(dead_code)]

use super::admit::{self, Rows, TableRows};
use super::allow::{BuiltinClass, HostClass, RowId, Table};
use super::detekt::analysis;
use super::index::ModuleIndex;
use super::ir::*;
use super::psi::{classes as psic, visit, PsiClass};
use super::spec::{ApiGen, Refusal, RefusalKind, SrcLoc};
use crate::kotlin::{KtFile, Soft, K, T};
use std::collections::HashMap;
use std::sync::Arc;

#[path = "lower_types.rs"]
mod lower_types;

/// The owner of a loop in a frame that belongs to no function (see the module docs).
pub const NO_FUN: FunId = u32::MAX;

/// The lowered module.
#[derive(Debug, Default)]
pub struct Lowered {
    pub program: Program,
    /// For each class of the index (`ModuleIndex::classes`, by index), its class in the program
    /// (`None` where lowering has none: a class of a file with syntax errors).
    pub class_ids: Vec<Option<ClassId>>,
    /// (P-lower, additive) The providers of the module and how each makes its rules.
    pub providers: Vec<ProviderLow>,
    /// (P-lower, additive) For each index class, whether its file has syntax errors.
    pub class_in_bad_file: Vec<bool>,
}

/// A provider class and the factory of each rule class it registers (`Err`: the factory could
/// not be lowered, the refusal of that rule).
#[derive(Debug, Clone)]
pub struct ProviderLow {
    pub class: ClassId,
    pub factories: Vec<(ClassId, Result<Factory, Refusal>)>,
}

impl Lowered {
    /// The program class of an index class.
    pub fn class_of(&self, index_class: u32) -> Option<ClassId> {
        self.class_ids.get(index_class as usize).copied().flatten()
    }

    /// How a provider makes a rule class: `None` when the provider's code does not name it (the
    /// default, `Factory::Ctor`, then applies).
    pub fn factory(&self, provider: ClassId, rule: ClassId) -> Option<&Result<Factory, Refusal>> {
        let p = self.providers.iter().find(|p| p.class == provider)?;
        p.factories.iter().find(|(c, _)| *c == rule).map(|(_, f)| f)
    }
}

/// Lower a module against the global builtin table.
pub fn lower(gen: Option<ApiGen>, idx: &ModuleIndex) -> Lowered {
    lower_with(gen, idx, &TableRows(Table::global()))
}

/// Lower a module against a view of the builtin table (a test's fake table, or
/// `admit::AssumeRows` for the language-only partition).
pub fn lower_with(gen: Option<ApiGen>, idx: &ModuleIndex, rows: &dyn Rows) -> Lowered {
    lower_in(gen, idx, rows, &[])
}

/// [`lower_with`] for a module loaded beside others: `foreign` are the packages the other modules
/// of the same load declare. Their code is not lowered here, so a name imported from one is
/// `unknown-class` / `unknown-member` (never taken for a library name by `AssumeRows`).
pub fn lower_in(gen: Option<ApiGen>, idx: &ModuleIndex, rows: &dyn Rows, foreign: &[String]) -> Lowered {
    let mut lw = Lw::new(gen, idx, rows);
    lw.foreign = foreign.iter().filter(|p| !idx.files.iter().any(|f| &f.package == *p)).cloned().collect();
    lw.run();
    let class_in_bad_file = idx.classes.iter().map(|c| lw.bad[c.file as usize]).collect();
    Lowered { program: lw.p, class_ids: lw.cid, providers: lw.providers, class_in_bad_file }
}

// ---------------------------------------------------------------------------------------------
// Static types: only what lowering needs to pick a receiver (no inference).
// ---------------------------------------------------------------------------------------------

/// What lowering knows of an expression's class: a declared type, a constructor call, `this`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum STy {
    Unknown,
    Class(ClassRef),
}

/// A type name, resolved.
#[derive(Clone, Debug, PartialEq)]
enum TyRes {
    Class(ClassRef),
    /// A type parameter of the enclosing function or class.
    Param,
    /// A type of the compiler's semantic model (`BindingContext`, `KaSession`, …) or a
    /// type-resolution marker.
    Typed(String),
    /// A class of the detekt API that marks autocorrect (`AutoCorrectable`).
    Mutation(String),
    /// An annotation or marker with no run-time meaning for a rule.
    Inert,
    Unknown(String),
}

/// Kotlin's scope levels for an extension called on an explicit receiver, best first: a member
/// extension of an enclosing class or object, an explicit import, the file's package (its other
/// files included), a star import. An extension row that must be imported competes with a
/// project extension of the same name only where the file imports it, at that level.
const SCOPE_CLASS: u8 = 0;
const SCOPE_EXPLICIT: u8 = 1;
const SCOPE_PACKAGE: u8 = 2;
const SCOPE_STAR: u8 = 3;

const API_V1: &str = "io.gitlab.arturbosch.detekt.api";
const API_V2: &str = "dev.detekt.api";

fn unshade(fq: &str) -> String {
    match fq.strip_prefix("org.jetbrains.kotlin.com.intellij.") {
        Some(r) => format!("com.intellij.{r}"),
        None => fq.to_string(),
    }
}

/// A detekt API class by simple name (the package was checked by the caller).
fn api_class(name: &str) -> Option<HostClass> {
    Some(match name {
        "Rule" => HostClass::Rule,
        "BaseRule" => HostClass::BaseRule,
        "DetektVisitor" => HostClass::Visitor,
        "RuleSetProvider" => HostClass::RuleSetProvider,
        "RuleSet" => HostClass::RuleSet,
        "RuleSetId" => HostClass::RuleSetId,
        "RuleName" => HostClass::RuleName,
        "Config" => HostClass::Config,
        "Entity" => HostClass::Entity,
        "Location" => HostClass::Location,
        "SourceLocation" => HostClass::SourceLocation,
        "TextLocation" => HostClass::TextLocation,
        "Finding" => HostClass::Finding,
        "CodeSmell" => HostClass::CodeSmell,
        "CorrectableCodeSmell" => HostClass::CorrectableCodeSmell,
        "ThresholdedCodeSmell" => HostClass::ThresholdedCodeSmell,
        "Metric" => HostClass::Metric,
        "Issue" => HostClass::Issue,
        "Severity" => HostClass::Severity,
        "Debt" => HostClass::Debt,
        _ => return None,
    })
}

/// A compiler helper class by fully qualified name (unshaded).
fn helper_class(fq: &str) -> Option<HostClass> {
    Some(match fq {
        "org.jetbrains.kotlin.psi.KtTreeVisitorVoid" | "org.jetbrains.kotlin.psi.KtVisitorVoid" | "org.jetbrains.kotlin.psi.KtVisitor" | "com.intellij.psi.PsiElementVisitor" | "com.intellij.psi.PsiRecursiveElementVisitor" => HostClass::Visitor,
        "org.jetbrains.kotlin.name.FqName" => HostClass::FqName,
        "org.jetbrains.kotlin.name.Name" => HostClass::Name,
        "org.jetbrains.kotlin.resolve.ImportPath" => HostClass::ImportPath,
        "com.intellij.openapi.util.TextRange" => HostClass::TextRange,
        "com.intellij.psi.tree.IElementType" | "org.jetbrains.kotlin.lexer.KtToken" | "org.jetbrains.kotlin.lexer.KtModifierKeywordToken" | "org.jetbrains.kotlin.lexer.KtSingleValueToken" | "org.jetbrains.kotlin.lexer.KtKeywordToken" => HostClass::ElementType,
        "com.intellij.psi.tree.TokenSet" => HostClass::TokenSet,
        "com.intellij.lang.ASTNode" => HostClass::AstNode,
        "com.intellij.openapi.vfs.VirtualFile" => HostClass::VirtualFile,
        "org.jetbrains.kotlin.descriptors.annotations.AnnotationUseSiteTarget" => HostClass::AnnotationUseSiteTarget,
        "org.jetbrains.kotlin.lexer.KtTokens" => HostClass::KtTokens,
        "org.jetbrains.kotlin.KtNodeTypes" => HostClass::KtNodeTypes,
        "org.jetbrains.kotlin.psi.stubs.elements.KtStubElementTypes" => HostClass::KtStubElementTypes,
        "org.jetbrains.kotlin.psi.KtPsiUtil" => HostClass::KtPsiUtil,
        "com.intellij.psi.util.PsiTreeUtil" => HostClass::PsiTreeUtil,
        "org.jetbrains.kotlin.util.OperatorNameConventions" => HostClass::OperatorNameConventions,
        // The Analysis API subset (`detekt/analysis.rs`): any member of these but its rows is
        // refused `typed`.
        "org.jetbrains.kotlin.analysis.api.KaSession" => HostClass::KaSession,
        "org.jetbrains.kotlin.analysis.api.types.KaType" => HostClass::KaType,
        "org.jetbrains.kotlin.name.ClassId" => HostClass::ClassId,
        "org.jetbrains.kotlin.name.CallableId" => HostClass::CallableId,
        "org.jetbrains.kotlin.analysis.api.resolution.KaCallInfo" => HostClass::KaCallInfo,
        "org.jetbrains.kotlin.analysis.api.resolution.KaVariableAccessCall" => HostClass::KaVariableAccessCall,
        "org.jetbrains.kotlin.analysis.api.resolution.KaFunctionCall" => HostClass::KaFunctionCall,
        "org.jetbrains.kotlin.analysis.api.symbols.KaConstructorSymbol" => HostClass::KaConstructorSymbol,
        "org.jetbrains.kotlin.analysis.api.symbols.KaFunctionSymbol" => HostClass::KaFunctionSymbol,
        "org.jetbrains.kotlin.analysis.api.signatures.KaVariableSignature" => HostClass::KaVariableSignature,
        "org.jetbrains.kotlin.analysis.api.symbols.KaSymbol" => HostClass::KaSymbol,
        "org.jetbrains.kotlin.analysis.api.symbols.KaVariableSymbol" => HostClass::KaVariableSymbol,
        "org.jetbrains.kotlin.idea.references.KtReference" | "org.jetbrains.kotlin.idea.references.KtSimpleNameReference" => HostClass::KtReference,
        _ => return None,
    })
}

/// The Kotlin and JDK classes the stdlib models, by the simple name a default import gives them.
fn builtin_by_name(name: &str) -> Option<BuiltinClass> {
    use BuiltinClass as B;
    Some(match name {
        "Any" => B::Any,
        "Unit" => B::Unit,
        "Nothing" => B::Nothing,
        "Boolean" => B::Boolean,
        "Int" => B::Int,
        "Long" => B::Long,
        "Double" => B::Double,
        "Char" => B::Char,
        "Number" => B::Number,
        "Comparable" => B::Comparable,
        "CharSequence" => B::CharSequence,
        "String" => B::String,
        "Iterable" | "MutableIterable" => B::Iterable,
        "Collection" | "MutableCollection" => B::Collection,
        "List" => B::List,
        "MutableList" | "ArrayList" => B::MutableList,
        "Set" => B::Set,
        "MutableSet" | "LinkedHashSet" => B::MutableSet,
        "Map" => B::Map,
        "MutableMap" | "LinkedHashMap" => B::MutableMap,
        "Pair" => B::Pair,
        "Triple" => B::Triple,
        "IntRange" => B::IntRange,
        "CharRange" => B::CharRange,
        "IndexedValue" => B::IndexedValue,
        "Sequence" => B::Sequence,
        "Array" => B::Array,
        "Lazy" => B::Lazy,
        "Regex" => B::Regex,
        "RegexOption" => B::RegexOption,
        "MatchResult" => B::MatchResult,
        "StringBuilder" => B::StringBuilder,
        "Comparator" => B::Comparator,
        "Enum" => B::Enum,
        "Throwable" | "Exception" | "RuntimeException" | "IllegalStateException" | "IllegalArgumentException" => B::Throwable,
        _ => return None,
    })
}

/// A builtin class by fully qualified name.
fn builtin_by_fq(fq: &str) -> Option<BuiltinClass> {
    let (pkg, name) = fq.rsplit_once('.')?;
    match (pkg, name) {
        ("kotlin.collections", "Map.Entry") | ("kotlin.collections.Map", "Entry") => Some(BuiltinClass::MapEntry),
        ("kotlin.reflect", "KClass") => Some(BuiltinClass::KClass),
        ("kotlin" | "kotlin.collections" | "kotlin.text" | "kotlin.ranges" | "kotlin.sequences" | "kotlin.comparisons" | "java.lang" | "java.util", _) => builtin_by_name(name),
        _ => None,
    }
}

/// Packages whose classes are the compiler's semantic model (type resolution).
fn typed_package(fq: &str) -> bool {
    const TYPED: [&str; 6] = ["org.jetbrains.kotlin.analysis.api", "org.jetbrains.kotlin.descriptors", "org.jetbrains.kotlin.types", "org.jetbrains.kotlin.resolve.BindingContext", "org.jetbrains.kotlin.resolve.calls", "org.jetbrains.kotlin.resolve.descriptorUtil"];
    TYPED.iter().any(|p| fq == *p || fq.strip_prefix(p).is_some_and(|r| r.starts_with('.')))
}

fn marker_simple(name: &str) -> Option<TyRes> {
    match name {
        "RequiresTypeResolution" | "RequiresAnalysisApi" | "RequiresFullAnalysis" => Some(TyRes::Typed(name.to_string())),
        "AutoCorrectable" => Some(TyRes::Mutation(name.to_string())),
        "Configuration" | "ActiveByDefault" | "Alias" | "AutoService" | "Suppress" | "JvmStatic" | "JvmField" | "JvmOverloads" | "Deprecated" | "Synchronized" | "Volatile" => Some(TyRes::Inert),
        _ => None,
    }
}

/// A type known by fully qualified name (`a.b.C`, unshaded).
fn external_fq(fq: &str) -> Option<TyRes> {
    let fq = unshade(fq);
    if let Some(c) = psic::by_fq(&fq) {
        return Some(TyRes::Class(ClassRef::Psi(c)));
    }
    if let Some(h) = helper_class(&fq) {
        return Some(TyRes::Class(ClassRef::Host(h)));
    }
    for api in [API_V1, API_V2] {
        if let Some(name) = fq.strip_prefix(api).and_then(|r| r.strip_prefix('.')) {
            // 2.x's marker of a rule that runs only with types: such a rule may use the Analysis
            // API subset (`RuleEntry`'s class implements it: `admit::is_typed`).
            if api == API_V2 && name == "RequiresAnalysisApi" {
                return Some(TyRes::Class(ClassRef::Host(HostClass::RequiresAnalysisApi)));
            }
            if let Some(m) = marker_simple(name) {
                return Some(m);
            }
            if let Some(h) = api_class(name) {
                return Some(TyRes::Class(ClassRef::Host(h)));
            }
            return Some(TyRes::Unknown(fq.clone()));
        }
    }
    if let Some(b) = builtin_by_fq(&fq) {
        return Some(TyRes::Class(ClassRef::Builtin(b)));
    }
    // The Analysis API's `analyze` is a function, not a type (`detekt/analysis.rs`).
    if fq == "org.jetbrains.kotlin.analysis.api.analyze" {
        return None;
    }
    if typed_package(&fq) {
        return Some(TyRes::Typed(fq.clone()));
    }
    let simple = fq.rsplit('.').next().unwrap_or(&fq);
    if let Some(m) = marker_simple(simple) {
        if !matches!(m, TyRes::Inert) || fq.starts_with("kotlin.") || fq.starts_with("com.google.auto.service") || fq.starts_with("dev.detekt") || fq.starts_with("io.gitlab") {
            return Some(m);
        }
    }
    None
}

/// A builtin class whose element class lowering tracks (`List<KtParameter>`).
fn collection_like(b: BuiltinClass) -> bool {
    use BuiltinClass as B;
    matches!(b, B::Iterable | B::Collection | B::List | B::MutableList | B::Set | B::MutableSet | B::Array | B::Sequence)
}

/// The type of a stdlib member read (`argc: None`) or call on a builtin receiver, where the
/// stdlib's declaration proves it: the receiver's element (`first()`), a list of it (`filter`),
/// a `String` from a `String` (`trim()`), a `Boolean` or `Int` result. `ta`: the call's first
/// type argument (`filterIsInstance<KtX>()`, checked at run time).
fn builtin_ret(b: BuiltinClass, elem: Option<ClassRef>, name: &str, argc: Option<usize>, ta: Option<ClassRef>) -> ETy {
    use BuiltinClass as B;
    let bool_ = ETy::of(ClassRef::Builtin(B::Boolean));
    let int_ = ETy::of(ClassRef::Builtin(B::Int));
    let string = ETy::of(ClassRef::Builtin(B::String));
    let list = |e: Option<ClassRef>| ETy::coll(ClassRef::Builtin(B::List), e);
    match b {
        B::String => match (name, argc) {
            ("length", None) => int_,
            ("isEmpty" | "isNotEmpty" | "isBlank" | "isNotBlank" | "isNullOrEmpty" | "isNullOrBlank", Some(0)) => bool_,
            ("startsWith" | "endsWith" | "contains" | "equals" | "matches", Some(1 | 2)) => bool_,
            ("trim" | "trimStart" | "trimEnd" | "lowercase" | "uppercase" | "trimIndent" | "orEmpty" | "toString" | "reversed" | "capitalize" | "decapitalize", Some(0)) => string,
            ("substring" | "substringBefore" | "substringAfter" | "substringBeforeLast" | "substringAfterLast" | "removePrefix" | "removeSuffix" | "removeSurrounding" | "replace" | "replaceFirst" | "take" | "drop" | "takeLast" | "dropLast" | "padStart" | "padEnd" | "repeat" | "trimMargin" | "plus", Some(1 | 2 | 3)) => string,
            ("lines", Some(0)) => list(Some(ClassRef::Builtin(B::String))),
            _ => ETy::default(),
        },
        B::List | B::MutableList | B::Collection | B::Iterable | B::Set | B::MutableSet | B::Array => {
            let e = || elem.map_or_else(ETy::default, ETy::of);
            match (name, argc) {
                ("size", None) => int_,
                ("isEmpty" | "isNotEmpty" | "isNullOrEmpty", Some(0)) => bool_,
                ("any" | "all" | "none", Some(0 | 1)) => bool_,
                ("contains", Some(1)) => bool_,
                ("count", Some(0 | 1)) => int_,
                ("first" | "last" | "firstOrNull" | "lastOrNull" | "single" | "singleOrNull", Some(0 | 1)) => e(),
                ("find" | "findLast" | "elementAt" | "elementAtOrNull" | "getOrNull" | "get", Some(1)) => e(),
                ("filter" | "filterNot" | "sortedBy" | "sortedByDescending" | "distinctBy" | "takeWhile" | "dropWhile" | "take" | "drop" | "takeLast" | "dropLast", Some(1)) => list(elem),
                ("filterNotNull" | "distinct" | "reversed" | "toList" | "orEmpty" | "asReversed", Some(0)) if !matches!(b, B::Set | B::MutableSet) || name != "orEmpty" => list(elem),
                ("filterIsInstance", Some(0)) => match ta {
                    Some(t) => list(Some(t)),
                    None => list(None),
                },
                ("firstIsInstanceOrNull" | "firstIsInstance" | "lastIsInstanceOrNull", Some(0)) => ta.map_or_else(ETy::default, ETy::of),
                ("toSet", Some(0)) => ETy::coll(ClassRef::Builtin(B::Set), elem),
                ("toMutableList", Some(0)) => ETy::coll(ClassRef::Builtin(B::MutableList), elem),
                ("asSequence", Some(0)) => ETy::coll(ClassRef::Builtin(B::Sequence), elem),
                ("joinToString", _) => string,
                _ => ETy::default(),
            }
        }
        // A map whose values' class is known (`elem`: only `argumentMapping` gives one).
        B::Map | B::MutableMap => match (name, argc) {
            ("get" | "getValue", Some(1)) => elem.map_or_else(ETy::default, ETy::of),
            ("values", None) => ETy::coll(ClassRef::Builtin(B::Collection), elem),
            ("size", None) => int_,
            ("isEmpty" | "isNotEmpty", Some(0)) | ("containsKey", Some(1)) => bool_,
            _ => ETy::default(),
        },
        B::Sequence => {
            let e = || elem.map_or_else(ETy::default, ETy::of);
            let seq = |e: Option<ClassRef>| ETy::coll(ClassRef::Builtin(B::Sequence), e);
            match (name, argc) {
                ("any" | "all" | "none", Some(0 | 1)) => bool_,
                ("count", Some(0 | 1)) => int_,
                ("first" | "last" | "firstOrNull" | "lastOrNull" | "single" | "singleOrNull", Some(0 | 1)) => e(),
                ("find", Some(1)) => e(),
                ("filter" | "filterNot" | "takeWhile" | "dropWhile" | "take" | "drop", Some(1)) => seq(elem),
                ("filterNotNull" | "distinct", Some(0)) => seq(elem),
                ("filterIsInstance", Some(0)) => seq(ta),
                ("toList", Some(0)) => list(elem),
                ("toSet", Some(0)) => ETy::coll(ClassRef::Builtin(B::Set), elem),
                ("joinToString", _) => string,
                _ => ETy::default(),
            }
        }
        _ => ETy::default(),
    }
}

/// The names a stdlib function takes a lambda with a receiver under (`this` inside is the
/// receiver): the receiver lambda is the last argument.
fn receiver_lambda_fn(name: &str, has_recv: bool) -> Option<STy> {
    match name {
        "apply" | "run" if has_recv => Some(STy::Unknown),
        "with" if !has_recv => Some(STy::Unknown),
        "buildString" if !has_recv => Some(STy::Class(ClassRef::Builtin(BuiltinClass::StringBuilder))),
        "buildList" if !has_recv => Some(STy::Class(ClassRef::Builtin(BuiltinClass::MutableList))),
        "buildSet" if !has_recv => Some(STy::Class(ClassRef::Builtin(BuiltinClass::MutableSet))),
        "buildMap" if !has_recv => Some(STy::Class(ClassRef::Builtin(BuiltinClass::MutableMap))),
        "analyze" if !has_recv => Some(STy::Class(ClassRef::Host(HostClass::KaSession))),
        _ => None,
    }
}

/// Library functions that call their lambda argument with no argument (a lambda without a
/// parameter list passed to one has no implicit `it`).
const NO_IT: &[&str] = &["run", "apply", "with", "buildString", "buildList", "buildSet", "buildMap", "lazy", "require", "requireNotNull", "check", "checkNotNull", "getOrPut", "ifEmpty", "ifBlank", "synchronized", "assert", "runCatching", "sequence", "iterator", "repeatUntil", "measureTimeMillis", "lazyOf", "Lazy", "analyze"];

/// Methods that change a collection (a call on shared state with one of these is `shared-state`).
const MUTATORS: &[&str] = &["add", "addAll", "remove", "removeAll", "removeIf", "retainAll", "clear", "put", "putAll", "set", "getOrPut", "removeAt", "removeFirst", "removeLast", "addFirst", "addLast", "plusAssign", "minusAssign", "sort", "sortBy", "sortWith", "reverse", "shuffle", "replaceAll", "compute", "computeIfAbsent", "merge", "append", "appendLine", "insert", "setLength", "setCharAt", "deleteCharAt"];

/// `operator fun`s whose conventions the evaluator does not call into project code for.
const UNSUPPORTED_OPERATORS: &[&str] = &["invoke", "iterator", "next", "hasNext", "getValue", "setValue", "provideDelegate", "plusAssign", "minusAssign", "timesAssign", "divAssign", "remAssign", "inc", "dec"];

// ---------------------------------------------------------------------------------------------
// The lowerer: declarations.
// ---------------------------------------------------------------------------------------------

/// What lowering keeps of a class beyond the IR.
#[derive(Default, Clone)]
struct CMeta {
    index: Option<u32>,
    file: u32,
    node: u32,
    /// The detekt / compiler base class (`Rule`, `KtTreeVisitorVoid`) or interface
    /// (`RuleSetProvider`) the class extends, itself or through project bases.
    host_bases: Vec<HostClass>,
    /// Direct project supertypes.
    supers: Vec<ClassId>,
    /// Member functions declared in the class (extensions included): name and id.
    funs: Vec<(String, FunId)>,
    /// Properties declared in the class (constructor `val`s included): name, mutable, index in
    /// `Class::props`.
    props: Vec<(String, bool, usize)>,
    /// Nested classes by name.
    nested: Vec<(String, ClassId)>,
    /// Type parameters.
    tparams: Vec<String>,
    /// Why the class cannot be constructed (a type-resolution marker, an unknown supertype).
    blocker: Option<Refusal>,
    /// Whether some project class extends it.
    extended: bool,
}

/// A top-level function or extension property getter.
#[derive(Clone)]
struct TopFun {
    name: String,
    file: u32,
    fun: FunId,
    private: bool,
    /// Declared on an extension receiver (function or property).
    ext: bool,
    prop: bool,
}

#[derive(Clone)]
struct TopProp {
    name: String,
    file: u32,
    /// The `Property` node.
    node: u32,
    global: GlobalId,
    private: bool,
    mutable: bool,
}

/// A body to lower once every declaration is known.
#[derive(Clone, Copy)]
enum Job {
    /// A function declared at `node` (member, top-level, accessor).
    Fun { fun: FunId, file: u32, node: u32, class: Option<ClassId> },
    /// A class's constructor, initialisers and super call.
    Class(ClassId),
    /// A top-level property's initialiser.
    Global { global: GlobalId, file: u32, node: u32 },
}

struct Lw<'a> {
    idx: &'a ModuleIndex,
    gen: ApiGen,
    rows: &'a dyn Rows,
    p: Program,
    syms: HashMap<String, Sym>,
    bad: Vec<bool>,
    cid: Vec<Option<ClassId>>,
    cm: Vec<CMeta>,
    by_fq: HashMap<String, ClassId>,
    tops: Vec<TopFun>,
    top_props: Vec<TopProp>,
    jobs: Vec<Job>,
    providers: Vec<ProviderLow>,
    /// Names declared in files with syntax errors: a reference to one is `syntax-error`.
    bad_names: Vec<String>,
    /// For each expression, its file and node (provider factories are re-lowered from them).
    nodes: Vec<(u32, u32)>,
    /// Declared functions' file and node.
    fun_nodes: HashMap<FunId, (u32, u32)>,
    /// Declared functions' parameters: whether each has a default.
    fun_defaults: HashMap<FunId, Vec<bool>>,
    /// Packages only other modules of the load declare.
    foreign: Vec<String>,
    /// What lowering knows of each expression's type (its class goes to
    /// `Program::static_class`).
    ety: HashMap<ExprId, ETy>,
    /// Class properties' declarations (constructor `val`s included), for their declared types.
    prop_nodes: HashMap<(ClassId, String), (u32, u32)>,
    /// The parameter types of the next lambda lowered (an element-typed collection's `forEach`).
    lambda_params: Option<Vec<ETy>>,
    /// The module casts to a generic type (`as List<KtX>`) somewhere: element classes are then
    /// not trusted.
    unchecked_casts: bool,
    /// The module writes an extension function type (`X.(…) -> R`) somewhere. Where it does not,
    /// no value of its code is one, so a declaration of a type lowering cannot tell does not
    /// shadow an extension call (`recv_fn_decl`).
    ext_fn_types: bool,
    /// Delegated class properties' file and node (`prop_nodes` holds the others).
    deleg_prop_nodes: HashMap<(ClassId, String), (u32, u32)>,
}

type R<T> = Result<T, Refusal>;

impl<'a> Lw<'a> {
    fn new(gen: Option<ApiGen>, idx: &'a ModuleIndex, rows: &'a dyn Rows) -> Lw<'a> {
        let p = Program { gen, files: idx.files.iter().map(|f| Arc::from(f.rel.as_str())).collect(), ..Program::default() };
        let bad = idx.files.iter().map(|f| f.ws.syntax_errors > 0 || f.ws.tree.len() == 0).collect();
        Lw { idx, gen: gen.unwrap_or(ApiGen::V2), rows, p, syms: HashMap::new(), bad, cid: vec![None; idx.classes.len()], cm: Vec::new(), by_fq: HashMap::new(), tops: Vec::new(), top_props: Vec::new(), jobs: Vec::new(), providers: Vec::new(), bad_names: Vec::new(), nodes: Vec::new(), fun_nodes: HashMap::new(), fun_defaults: HashMap::new(), foreign: Vec::new(), ety: HashMap::new(), prop_nodes: HashMap::new(), lambda_params: None, unchecked_casts: false, ext_fn_types: false, deleg_prop_nodes: HashMap::new() }
    }

    fn sym(&mut self, s: &str) -> Sym {
        if let Some(&id) = self.syms.get(s) {
            return id;
        }
        let id = self.p.syms.len() as Sym;
        self.p.syms.push(Arc::from(s));
        self.syms.insert(s.to_string(), id);
        id
    }

    fn kt(&self, fi: u32) -> KtFile<'a> {
        self.idx.file(fi).kt()
    }

    fn pos(&self, fi: u32, node: u32) -> Pos {
        let f = self.kt(fi);
        let (line, col) = f.lexed.line_col(f.src, f.span(node).0);
        Pos { file: fi as FileId, line, col }
    }

    fn loc(&self, fi: u32, node: u32) -> SrcLoc {
        self.p.loc(self.pos(fi, node))
    }

    fn refusal(&self, kind: RefusalKind, construct: impl Into<String>, fi: u32, node: u32) -> Refusal {
        Refusal::new(kind, construct, self.loc(fi, node))
    }

    fn push_refusal(&mut self, r: Refusal) -> RefusalId {
        self.p.refusals.push(r);
        (self.p.refusals.len() - 1) as RefusalId
    }

    fn run(&mut self) {
        self.unchecked_casts = self.scan_unchecked_casts();
        // An anonymous function with a receiver (`fun X.(): R = …`) makes such a value too.
        self.ext_fn_types = (0..self.idx.files.len() as u32).any(|fi| {
            let tree = self.kt(fi).tree;
            (0..tree.len()).any(|n| match tree.k(n) {
                K::FunctionTypeReceiver => true,
                K::Fun => tree.child(n, K::Name).is_none() && tree.children(n).take_while(|&c| tree.k(c) != K::ValueParameterList).any(|c| tree.k(c) == K::TypeReference),
                _ => false,
            })
        });
        self.declare_classes();
        self.resolve_supers();
        self.declare_members();
        self.declare_tops();
        let jobs = std::mem::take(&mut self.jobs);
        for j in jobs {
            match j {
                Job::Fun { fun, file, node, class } => self.lower_fun_body(fun, file, node, class),
                Job::Class(c) => self.lower_class_init(c),
                Job::Global { global, file, node } => self.lower_global(global, file, node),
            }
        }
        self.lower_providers();
    }

    /// Whether any file casts to a type with type arguments (`x as List<KtX>`, `as? Map<…>`).
    fn scan_unchecked_casts(&self) -> bool {
        (0..self.idx.files.len() as u32).any(|fi| {
            let f = self.kt(fi);
            let tree = f.tree;
            (0..tree.len()).any(|n| tree.k(n) == K::BinaryWithType && tree.child(n, K::TypeReference).is_some_and(|t| tree.descendants(t).any(|d| tree.k(d) == K::TypeArgumentList)))
        })
    }

    // --- Classes --------------------------------------------------------------------------------

    fn declare_classes(&mut self) {
        let idx = self.idx;
        for (fi, file) in idx.files.iter().enumerate() {
            if self.bad[fi] {
                let f = file.kt();
                for n in 0..f.tree.len() {
                    if matches!(f.tree.k(n), K::Class | K::ObjectDeclaration | K::Fun | K::Property) {
                        if let Some(name) = f.name(n) {
                            self.bad_names.push(String::from_utf8_lossy(name).into_owned());
                        }
                    }
                }
            }
        }
        for ci in 0..idx.classes.len() as u32 {
            let c = idx.class(ci);
            if self.bad[c.file as usize] {
                continue;
            }
            let f = self.kt(c.file);
            let kind = if c.companion {
                ClassKind::Companion
            } else if c.object {
                ClassKind::Object
            } else if c.interface {
                ClassKind::Interface
            } else if f.has_modifier(c.node, Soft::Enum) {
                ClassKind::Enum
            } else {
                ClassKind::Class
            };
            let fq = idx.fq_name(ci);
            let annotations: Vec<Sym> = f.annotations(c.node).map(|a| String::from_utf8_lossy(f.annotation_name(a)).into_owned()).collect::<Vec<_>>().into_iter().map(|a| self.sym(&a)).collect();
            let mods = self.mods(c.file, c.node);
            let id = self.p.classes.len() as ClassId;
            let name = self.sym(&c.name);
            let fq_sym = self.sym(&fq);
            let tparams = self.type_params(c.file, c.node);
            self.p.classes.push(Class {
                name,
                fq: fq_sym,
                kind,
                data: f.has_modifier(c.node, Soft::Data),
                sealed: f.has_modifier(c.node, Soft::Sealed),
                mods,
                outer: None,
                inner: f.has_modifier(c.node, Soft::Inner),
                superclass: None,
                interfaces: Box::new([]),
                super_args: Box::new([]),
                ctor_params: Box::new([]),
                ctor_frame: 0,
                fields: Box::new([]),
                init: Box::new([]),
                init_refused: None,
                methods: Box::new([]),
                props: Box::new([]),
                companion: None,
                entries: Box::new([]),
                annotations: annotations.into_boxed_slice(),
                pos: self.pos(c.file, f.name_node(c.node).unwrap_or(c.node)),
            });
            self.cm.push(CMeta { index: Some(ci), file: c.file, node: c.node, tparams, ..CMeta::default() });
            self.cid[ci as usize] = Some(id);
            self.by_fq.insert(fq, id);
        }
        for ci in 0..idx.classes.len() as u32 {
            let Some(id) = self.cid[ci as usize] else { continue };
            let c = idx.class(ci);
            if let Some(o) = c.outer.and_then(|o| self.cid[o as usize]) {
                self.p.classes[id as usize].outer = Some(o);
                self.cm[o as usize].nested.push((c.name.clone(), id));
                if c.companion {
                    self.p.classes[o as usize].companion = Some(id);
                }
            }
        }
    }

    fn mods(&self, fi: u32, node: u32) -> Mods {
        let f = self.kt(fi);
        Mods {
            open: f.has_modifier(node, Soft::Open),
            abstract_: f.has_modifier(node, Soft::Abstract),
            override_: f.has_modifier(node, Soft::Override),
            private: f.has_modifier(node, Soft::Private),
            protected: f.has_modifier(node, Soft::Protected),
            internal: f.has_modifier(node, Soft::Internal),
            inline: f.has_modifier(node, Soft::Inline),
        }
    }

    fn type_params(&self, fi: u32, node: u32) -> Vec<String> {
        let f = self.kt(fi);
        let Some(list) = f.tree.child(node, K::TypeParameterList) else { return Vec::new() };
        f.tree.children(list).filter(|&t| f.tree.k(t) == K::TypeParameter).filter_map(|t| f.name(t).map(|n| String::from_utf8_lossy(n).into_owned())).collect()
    }

    /// Supertypes: project classes, host bases, markers.
    fn resolve_supers(&mut self) {
        for id in 0..self.cm.len() as ClassId {
            let (file, node) = (self.cm[id as usize].file, self.cm[id as usize].node);
            let f = self.kt(file);
            let tree = f.tree;
            let Some(list) = tree.child(node, K::SuperTypeList) else { continue };
            let mut superclass = None;
            let mut interfaces = Vec::new();
            for entry in tree.children(list) {
                let Some(tref) = tree.child(entry, K::TypeReference) else { continue };
                let call = tree.k(entry) == K::SuperTypeCallEntry;
                if tree.k(entry) == K::DelegatedSuperTypeEntry {
                    self.block_class(id, self.refusal(RefusalKind::Syntax("delegation by".into()), f.text_str(entry), file, entry));
                    continue;
                }
                let (res, written) = self.type_ref(file, tref, Some(id), &[]);
                match res {
                    TyRes::Class(ClassRef::Project(b)) => {
                        self.cm[id as usize].supers.push(b);
                        self.cm[b as usize].extended = true;
                        let is_iface = self.p.classes[b as usize].kind == ClassKind::Interface;
                        if is_iface {
                            interfaces.push(SuperRef::Project(b));
                        } else {
                            superclass = Some(SuperRef::Project(b));
                        }
                    }
                    TyRes::Class(ClassRef::Host(h)) => {
                        if h == HostClass::RuleSetProvider || !call {
                            interfaces.push(SuperRef::Host(h));
                        } else {
                            superclass = Some(SuperRef::Host(h));
                        }
                        self.cm[id as usize].host_bases.push(h);
                    }
                    TyRes::Class(ClassRef::Builtin(BuiltinClass::Comparable | BuiltinClass::Comparator)) => {
                        self.block_class(id, self.refusal(RefusalKind::Syntax("Comparable / Comparator implementation".into()), written, file, entry));
                    }
                    TyRes::Typed(t) => self.block_class(id, self.refusal(RefusalKind::Typed, t, file, entry)),
                    TyRes::Mutation(t) => self.block_class(id, self.refusal(RefusalKind::PsiMutation, t, file, entry)),
                    TyRes::Inert => {}
                    TyRes::Class(_) | TyRes::Param | TyRes::Unknown(_) => {
                        let kind = self.unknown_class_kind(&written);
                        self.block_class(id, self.refusal(kind, written, file, entry));
                    }
                }
            }
            let c = &mut self.p.classes[id as usize];
            c.superclass = superclass;
            c.interfaces = interfaces.into_boxed_slice();
        }
        // Type-resolution annotations on the class itself.
        for id in 0..self.cm.len() as ClassId {
            let anns: Vec<String> = self.p.classes[id as usize].annotations.iter().map(|&s| self.p.sym(s).to_string()).collect();
            for a in anns {
                if matches!(marker_simple(&a), Some(TyRes::Typed(_))) {
                    let (file, node) = (self.cm[id as usize].file, self.cm[id as usize].node);
                    self.block_class(id, self.refusal(RefusalKind::Typed, format!("@{a}"), file, node));
                }
            }
        }
        // Host bases through project supers.
        for id in 0..self.cm.len() as ClassId {
            let mut bases = Vec::new();
            for s in self.all_supers(id) {
                for &h in &self.cm[s as usize].host_bases {
                    if !bases.contains(&h) {
                        bases.push(h);
                    }
                }
            }
            for h in bases {
                if !self.cm[id as usize].host_bases.contains(&h) {
                    self.cm[id as usize].host_bases.push(h);
                }
            }
        }
    }

    fn unknown_class_kind(&self, written: &str) -> RefusalKind {
        let simple = written.rsplit('.').next().unwrap_or(written);
        if self.bad_names.iter().any(|n| n == simple) {
            return RefusalKind::SyntaxError;
        }
        if let Some(k) = admit::known_refusal(simple) {
            return k;
        }
        RefusalKind::UnknownClass(written.to_string())
    }

    fn block_class(&mut self, id: ClassId, r: Refusal) {
        if self.cm[id as usize].blocker.is_none() {
            self.cm[id as usize].blocker = Some(r);
        }
    }

    /// Every project supertype of a class, transitively, nearest first.
    fn all_supers(&self, id: ClassId) -> Vec<ClassId> {
        let mut out: Vec<ClassId> = Vec::new();
        let mut at = 0;
        let mut cur = id;
        loop {
            for &s in &self.cm[cur as usize].supers {
                if s != id && !out.contains(&s) {
                    out.push(s);
                }
            }
            if at >= out.len() || out.len() > 64 {
                return out;
            }
            cur = out[at];
            at += 1;
        }
    }

    /// Classes in an order where every project superclass comes before its subclasses.
    fn class_order(&self) -> Vec<ClassId> {
        let n = self.cm.len();
        let mut done = vec![false; n];
        let mut out = Vec::new();
        fn visit(lw: &Lw, c: ClassId, done: &mut Vec<bool>, out: &mut Vec<ClassId>, depth: u32) {
            if done[c as usize] || depth > 64 {
                return;
            }
            done[c as usize] = true;
            if let Some(SuperRef::Project(s)) = lw.p.classes[c as usize].superclass {
                visit(lw, s, done, out, depth + 1);
            }
            out.push(c);
        }
        for c in 0..n as ClassId {
            visit(self, c, &mut done, &mut out, 0);
        }
        out
    }

    fn declare_members(&mut self) {
        for id in self.class_order() {
            self.declare_class_members(id);
        }
    }

    fn declare_class_members(&mut self, id: ClassId) {
        let (file, node) = (self.cm[id as usize].file, self.cm[id as usize].node);
        let f = self.kt(file);
        let tree = f.tree;
        // Fields: the project superclass's first.
        let mut fields: Vec<Field> = match self.p.classes[id as usize].superclass {
            Some(SuperRef::Project(s)) => self.p.classes[s as usize].fields.to_vec(),
            _ => Vec::new(),
        };
        let mut props: Vec<Prop> = Vec::new();
        let mut methods: Vec<FunId> = Vec::new();
        // Constructor `val` / `var` parameters.
        if let Some(list) = tree.child(node, K::PrimaryConstructor).and_then(|p| tree.child(p, K::ValueParameterList)) {
            for prm in tree.children(list).filter(|&p| tree.k(p) == K::ValueParameter) {
                let is_val = f.own_token(prm, T::Val).is_some();
                let is_var = f.own_token(prm, T::Var).is_some();
                if !(is_val || is_var) {
                    continue;
                }
                let Some(name) = f.name(prm).map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
                let fi = fields.len() as u16;
                let sym = self.sym(&name);
                fields.push(Field { name: sym, mutable: is_var, lateinit: false });
                let mods = self.mods(file, prm);
                props.push(Prop { name: sym, field: Some(fi), getter: None, setter: None, delegated: false, mods });
                self.prop_nodes.insert((id, name.clone()), (file, prm));
                self.cm[id as usize].props.push((name, is_var, props.len() - 1));
            }
        }
        if let Some(body) = tree.child(node, K::ClassBody) {
            for m in tree.children(body) {
                match tree.k(m) {
                    K::Fun => {
                        let Some(name) = f.name(m).map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
                        let fun = self.declare_fun(file, m, &name, FunKind::Member, Some(id));
                        methods.push(fun);
                        self.cm[id as usize].funs.push((name, fun));
                        self.jobs.push(Job::Fun { fun, file, node: m, class: Some(id) });
                    }
                    K::Property => {
                        let Some(name) = f.name(m).map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
                        let is_var = f.own_token(m, T::Var).is_some();
                        let mods = self.mods(file, m);
                        let sym = self.sym(&name);
                        let ext = tree.children(m).take_while(|&c| tree.k(c) != K::Name).any(|c| tree.k(c) == K::TypeReference);
                        let delegated = tree.child(m, K::PropertyDelegate).is_some();
                        let has_init = tree.children(m).any(|c| is_init_kind(tree.k(c)));
                        let accessors: Vec<u32> = tree.children(m).filter(|&c| tree.k(c) == K::PropertyAccessor).collect();
                        let getter_node = accessors.iter().copied().find(|&a| f.first_tok(a).text(f.src) == b"get" && accessor_has_body(&f, a));
                        let setter_node = accessors.iter().copied().find(|&a| f.first_tok(a).text(f.src) == b"set" && accessor_has_body(&f, a));
                        let uses_field = accessors.iter().any(|&a| tree.descendants(a).any(|d| tree.k(d) == K::NameRef && f.text(d) == b"field"));
                        let abstract_ = mods.abstract_ || self.p.classes[id as usize].kind == ClassKind::Interface && !has_init && getter_node.is_none();
                        let field = if !ext && !abstract_ && (has_init || delegated || uses_field || getter_node.is_none()) && (getter_node.is_none() || uses_field || has_init || delegated) {
                            let fi = fields.len() as u16;
                            fields.push(Field { name: sym, mutable: is_var, lateinit: f.has_modifier(m, Soft::Lateinit) });
                            Some(fi)
                        } else {
                            None
                        };
                        let getter = getter_node.map(|g| {
                            let fun = self.declare_accessor(file, m, g, &name, FunKind::Getter, id, ext);
                            self.jobs.push(Job::Fun { fun, file, node: g, class: Some(id) });
                            fun
                        });
                        let setter = setter_node.map(|s| {
                            let fun = self.declare_accessor(file, m, s, &name, FunKind::Setter, id, ext);
                            self.jobs.push(Job::Fun { fun, file, node: s, class: Some(id) });
                            fun
                        });
                        if ext {
                            // A member extension property: its getter is a member extension
                            // function.
                            if let Some(g) = getter {
                                self.cm[id as usize].funs.push((name.clone(), g));
                            }
                            continue;
                        }
                        props.push(Prop { name: sym, field, getter, setter, delegated, mods });
                        if !delegated {
                            self.prop_nodes.insert((id, name.clone()), (file, m));
                        } else {
                            self.deleg_prop_nodes.insert((id, name.clone()), (file, m));
                        }
                        self.cm[id as usize].props.push((name, is_var, props.len() - 1));
                    }
                    K::EnumEntry => {}
                    _ => {}
                }
            }
        }
        let c = &mut self.p.classes[id as usize];
        c.fields = fields.into_boxed_slice();
        c.props = props.into_boxed_slice();
        c.methods = methods.into_boxed_slice();
        self.jobs.push(Job::Class(id));
    }

    /// A function's declaration (its body comes later): parameters, receiver, modifiers.
    fn declare_fun(&mut self, file: u32, node: u32, name: &str, kind: FunKind, owner: Option<ClassId>) -> FunId {
        let f = self.kt(file);
        let tree = f.tree;
        let mods = self.mods(file, node);
        let mut params = Vec::new();
        let mut defaults = Vec::new();
        if let Some(list) = tree.child(node, K::ValueParameterList) {
            for (i, prm) in tree.children(list).filter(|&p| tree.k(p) == K::ValueParameter).enumerate() {
                defaults.push(tree.children(prm).any(|c| is_init_kind(tree.k(c))));
                let pname = f.name(prm).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| "_".into());
                let ty = tree.child(prm, K::TypeReference).and_then(|t| match self.type_ref(file, t, owner, &[]).0 {
                    TyRes::Class(c) => Some(Ty { class: c, nullable: false }),
                    _ => None,
                });
                let sym = self.sym(&pname);
                params.push(Param { name: sym, slot: i as u16, default: None, ty, destructure: None });
            }
        }
        let receiver_tref = tree.children(node).take_while(|&c| tree.k(c) != K::Name).find(|&c| tree.k(c) == K::TypeReference);
        let tparams = self.type_params(file, node);
        let receiver = receiver_tref.map(|t| {
            let (res, _) = self.type_ref(file, t, owner, &tparams);
            let nullable = tree.child(t, K::NullableType).is_some();
            match res {
                TyRes::Class(c) => Ty { class: c, nullable },
                // `fun <T> T.f()`: any receiver.
                TyRes::Param => Ty { class: ClassRef::Builtin(BuiltinClass::Any), nullable: true },
                // Refused when the body is lowered.
                _ => Ty { class: ClassRef::Builtin(BuiltinClass::Nothing), nullable },
            }
        });
        let frame_size = params.len() as u16;
        let label = Some(self.sym(name));
        let fun = Fun { name: self.sym(name), kind, owner, receiver, params: params.into_boxed_slice(), frame_size, body: Body::Abstract, mods, label, pos: self.pos(file, f.name_node(node).unwrap_or(node)) };
        self.p.funs.push(fun);
        let id = (self.p.funs.len() - 1) as FunId;
        self.fun_nodes.insert(id, (file, node));
        self.fun_defaults.insert(id, defaults);
        id
    }

    fn declare_accessor(&mut self, file: u32, prop: u32, acc: u32, name: &str, kind: FunKind, owner: ClassId, ext: bool) -> FunId {
        let f = self.kt(file);
        let tree = f.tree;
        let mut params = Vec::new();
        if kind == FunKind::Setter {
            let pname = tree.child(acc, K::ValueParameterList).and_then(|l| tree.children(l).find(|&p| tree.k(p) == K::ValueParameter)).and_then(|p| f.name(p)).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| "value".into());
            params.push(Param { name: self.sym(&pname), slot: 0, default: None, ty: None, destructure: None });
        }
        let receiver = if ext {
            tree.children(prop).take_while(|&c| tree.k(c) != K::Name).find(|&c| tree.k(c) == K::TypeReference).map(|t| match self.type_ref(file, t, Some(owner), &[]).0 {
                TyRes::Class(c) => Ty { class: c, nullable: tree.child(t, K::NullableType).is_some() },
                _ => Ty { class: ClassRef::Builtin(BuiltinClass::Nothing), nullable: false },
            })
        } else {
            None
        };
        let mods = self.mods(file, prop);
        let fun = Fun { name: self.sym(name), kind, owner: Some(owner), receiver, frame_size: params.len() as u16, params: params.into_boxed_slice(), body: Body::Abstract, mods, label: None, pos: self.pos(file, acc) };
        self.p.funs.push(fun);
        (self.p.funs.len() - 1) as FunId
    }

    fn declare_tops(&mut self) {
        let idx = self.idx;
        for fi in 0..idx.files.len() as u32 {
            if self.bad[fi as usize] {
                continue;
            }
            let f = self.kt(fi);
            let tree = f.tree;
            for n in tree.children(0) {
                match tree.k(n) {
                    K::Fun => {
                        let Some(name) = f.name(n).map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
                        let fun = self.declare_fun(fi, n, &name, FunKind::TopLevel, None);
                        let ext = self.p.funs[fun as usize].receiver.is_some();
                        self.tops.push(TopFun { name, file: fi, fun, private: f.has_modifier(n, Soft::Private), ext, prop: false });
                        self.jobs.push(Job::Fun { fun, file: fi, node: n, class: None });
                    }
                    K::Property => {
                        let Some(name) = f.name(n).map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
                        let ext = tree.children(n).take_while(|&c| tree.k(c) != K::Name).any(|c| tree.k(c) == K::TypeReference);
                        let private = f.has_modifier(n, Soft::Private);
                        let getter_node = tree.children(n).find(|&c| tree.k(c) == K::PropertyAccessor && f.first_tok(c).text(f.src) == b"get" && accessor_has_body(&f, c));
                        if ext {
                            let Some(g) = getter_node else { continue };
                            let fun = self.declare_top_accessor(fi, n, g, &name);
                            self.tops.push(TopFun { name, file: fi, fun, private, ext: true, prop: true });
                            self.jobs.push(Job::Fun { fun, file: fi, node: g, class: None });
                            continue;
                        }
                        let getter = getter_node.map(|g| {
                            let fun = self.declare_top_accessor(fi, n, g, &name);
                            self.jobs.push(Job::Fun { fun, file: fi, node: g, class: None });
                            fun
                        });
                        let pkg = &idx.file(fi).package;
                        let fq = if pkg.is_empty() { name.clone() } else { format!("{pkg}.{name}") };
                        let g = Global {
                            name: self.sym(&name),
                            fq: self.sym(&fq),
                            const_: f.has_modifier(n, Soft::Const),
                            mutable: f.own_token(n, T::Var).is_some(),
                            init: Body::Abstract,
                            delegate: tree.child(n, K::PropertyDelegate).is_some(),
                            getter,
                            frame_size: 0,
                            pos: self.pos(fi, f.name_node(n).unwrap_or(n)),
                        };
                        let mutable = g.mutable;
                        self.p.globals.push(g);
                        let global = (self.p.globals.len() - 1) as GlobalId;
                        self.top_props.push(TopProp { name, file: fi, node: n, global, private, mutable });
                        self.jobs.push(Job::Global { global, file: fi, node: n });
                    }
                    _ => {}
                }
            }
        }
    }

    fn declare_top_accessor(&mut self, file: u32, prop: u32, acc: u32, name: &str) -> FunId {
        let f = self.kt(file);
        let tree = f.tree;
        let receiver = tree.children(prop).take_while(|&c| tree.k(c) != K::Name).find(|&c| tree.k(c) == K::TypeReference).map(|t| match self.type_ref(file, t, None, &[]).0 {
            TyRes::Class(c) => Ty { class: c, nullable: tree.child(t, K::NullableType).is_some() },
            _ => Ty { class: ClassRef::Builtin(BuiltinClass::Nothing), nullable: false },
        });
        let mods = self.mods(file, prop);
        let fun = Fun { name: self.sym(name), kind: FunKind::Getter, owner: None, receiver, params: Box::new([]), frame_size: 0, body: Body::Abstract, mods, label: None, pos: self.pos(file, acc) };
        self.p.funs.push(fun);
        (self.p.funs.len() - 1) as FunId
    }

    // --- Type names -----------------------------------------------------------------------------

    /// A type reference: the class it names (generic arguments erased) and the text as written.
    fn type_ref(&self, fi: u32, tref: u32, ctx: Option<ClassId>, tparams: &[String]) -> (TyRes, String) {
        let f = self.kt(fi);
        let tree = f.tree;
        let mut t = tref;
        loop {
            let inner = tree.children(t).find(|&c| matches!(tree.k(c), K::UserType | K::NullableType | K::FunctionType | K::DynamicType | K::TypeReference | K::IntersectionType));
            let Some(c) = inner else { return (TyRes::Unknown(f.text_str(tref).to_string()), f.text_str(tref).to_string()) };
            match tree.k(c) {
                K::UserType => {
                    let segs = user_type_segments(&f, c);
                    let written = segs.join(".");
                    let res = self.type_name(fi, &segs, ctx, tparams);
                    return (res, written);
                }
                K::FunctionType => return (TyRes::Class(ClassRef::Builtin(BuiltinClass::Function)), f.text_str(c).to_string()),
                K::NullableType | K::TypeReference => t = c,
                _ => return (TyRes::Unknown(f.text_str(c).to_string()), f.text_str(c).to_string()),
            }
        }
    }

    /// A type name as written in file `fi` (inside class `ctx`), segments of `a.b.C`.
    fn type_name(&self, fi: u32, segs: &[String], ctx: Option<ClassId>, tparams: &[String]) -> TyRes {
        let Some(first) = segs.first() else { return TyRes::Unknown(String::new()) };
        let written = segs.join(".");
        if segs.len() == 1 {
            if tparams.iter().any(|t| t == first) {
                return TyRes::Param;
            }
            let mut c = ctx;
            while let Some(x) = c {
                if self.cm[x as usize].tparams.iter().any(|t| t == first) {
                    return TyRes::Param;
                }
                c = self.p.classes[x as usize].outer;
            }
        }
        // Nested classes visible from the context class (its own, its outers', its supers').
        if let Some(cls) = ctx {
            if let Some(n) = self.nested_in_scope(cls, first) {
                return self.nested_path(n, &segs[1..], &written);
            }
        }
        let file = self.idx.file(fi);
        // Explicit imports.
        if let Some(imp) = file.imports.iter().find(|i| !i.star && i.local_name() == first) {
            let mut fq = imp.path.clone();
            for s in &segs[1..] {
                fq.push('.');
                fq.push_str(s);
            }
            return self.fq_type(&fq).unwrap_or(TyRes::Unknown(fq));
        }
        // The file's package.
        let pkg = &file.package;
        let in_pkg = if pkg.is_empty() { written.clone() } else { format!("{pkg}.{written}") };
        if let Some(&c) = self.by_fq.get(&in_pkg) {
            return TyRes::Class(ClassRef::Project(c));
        }
        if segs.len() > 1 {
            if let Some(&c) = self.by_fq.get(&format!("{pkg}.{first}")).or_else(|| self.by_fq.get(first.as_str())) {
                return self.nested_path(c, &segs[1..], &written);
            }
        }
        // Star imports.
        for imp in file.imports.iter().filter(|i| i.star) {
            let fq = format!("{}.{written}", imp.path);
            if let Some(r) = self.fq_type(&fq) {
                if !matches!(r, TyRes::Unknown(_)) {
                    return r;
                }
            }
        }
        // Default imports.
        if segs.len() == 1 {
            if let Some(b) = builtin_by_name(first) {
                return TyRes::Class(ClassRef::Builtin(b));
            }
            if let Some(m) = marker_simple(first) {
                if matches!(m, TyRes::Inert) {
                    return m;
                }
            }
        }
        if segs.len() == 2 && first == "Map" && segs[1] == "Entry" {
            return TyRes::Class(ClassRef::Builtin(BuiltinClass::MapEntry));
        }
        // Fully qualified.
        if segs.len() > 1 {
            if let Some(r) = self.fq_type(&written) {
                return r;
            }
        }
        // Without an import: a detekt API class the module's files use (a file in the same
        // package as a base that imports it).
        TyRes::Unknown(written)
    }

    /// A type by fully qualified name: the module's, then the known external ones.
    fn fq_type(&self, fq: &str) -> Option<TyRes> {
        if let Some(&c) = self.by_fq.get(fq) {
            return Some(TyRes::Class(ClassRef::Project(c)));
        }
        // `a.b.Outer.Inner` of the module.
        let mut prefix = fq;
        let mut rest: Vec<&str> = Vec::new();
        while let Some((p, last)) = prefix.rsplit_once('.') {
            rest.insert(0, last);
            prefix = p;
            if let Some(&c) = self.by_fq.get(prefix) {
                let segs: Vec<String> = rest.iter().map(|s| s.to_string()).collect();
                return Some(self.nested_path(c, &segs, fq));
            }
        }
        external_fq(fq)
    }

    fn nested_path(&self, mut c: ClassId, rest: &[String], written: &str) -> TyRes {
        for s in rest {
            match self.cm[c as usize].nested.iter().find(|(n, _)| n == s) {
                Some(&(_, n)) => c = n,
                None => return TyRes::Unknown(written.to_string()),
            }
        }
        TyRes::Class(ClassRef::Project(c))
    }

    /// A nested class of that name visible from inside class `cls`.
    fn nested_in_scope(&self, cls: ClassId, name: &str) -> Option<ClassId> {
        let mut c = Some(cls);
        while let Some(x) = c {
            if self.p.sym(self.p.classes[x as usize].name) == name && self.p.classes[x as usize].outer.is_some() {
                return Some(x);
            }
            if let Some(&(_, n)) = self.cm[x as usize].nested.iter().find(|(n, _)| n == name) {
                return Some(n);
            }
            for s in self.all_supers(x) {
                if let Some(&(_, n)) = self.cm[s as usize].nested.iter().find(|(n, _)| n == name) {
                    return Some(n);
                }
            }
            c = self.p.classes[x as usize].outer;
        }
        None
    }

    // --- Member lookup ----------------------------------------------------------------------------

    /// The member functions named `name` a project class has (its own, then its supers'), most
    /// derived first; `ext` selects member extensions instead of plain members.
    fn class_funs(&self, c: ClassId, name: &str, ext: bool) -> Vec<FunId> {
        let mut out = Vec::new();
        for k in std::iter::once(c).chain(self.all_supers(c)) {
            for (n, f) in &self.cm[k as usize].funs {
                if n == name && self.p.funs[*f as usize].receiver.is_some() == ext {
                    out.push(*f);
                }
            }
        }
        out
    }

    fn class_prop(&self, c: ClassId, name: &str) -> Option<(ClassId, bool)> {
        for k in std::iter::once(c).chain(self.all_supers(c)) {
            if let Some((_, m, _)) = self.cm[k as usize].props.iter().find(|(n, _, _)| n == name) {
                return Some((k, *m));
            }
        }
        None
    }

    /// Whether a function takes `n` arguments (with defaults, a trailing lambda counted).
    fn takes(&self, fun: FunId, n: usize, named: &[String]) -> bool {
        let f = &self.p.funs[fun as usize];
        let np = f.params.len();
        if n > np {
            return false;
        }
        // Parameters without an argument need a default (known once lowered: count them as
        // optional when the declaration has one).
        let required = self.required_params(fun);
        let _ = named;
        n >= required.min(np)
    }

    fn required_params(&self, fun: FunId) -> usize {
        // Declared defaults are read from the source: a parameter is optional if it has an `=`.
        let f = &self.p.funs[fun as usize];
        let mut req = 0;
        for (i, _) in f.params.iter().enumerate() {
            if !self.param_has_default(fun, i) {
                req = i + 1;
            }
        }
        req
    }

    fn param_has_default(&self, fun: FunId, i: usize) -> bool {
        self.fun_defaults.get(&fun).is_some_and(|d| d.get(i).copied().unwrap_or(false))
    }
}

/// Whether an accessor has a body (`get() = …`, `get() { … }`), not just a modifier (`private set`).
fn accessor_has_body(f: &KtFile, acc: u32) -> bool {
    f.tree.children(acc).any(|c| is_expr_kind(f.tree.k(c)))
}

/// Node kinds that are expressions (or statements).
fn is_expr_kind(k: K) -> bool {
    (k as u8) >= (K::Block as u8) && !matches!(k, K::Condition | K::Then | K::Else | K::WhenEntry | K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern | K::WhenGuard | K::LoopRange | K::Body | K::Catch | K::Finally | K::ValueArgumentList | K::ValueArgument | K::ValueArgumentName | K::LambdaArgument | K::Indices | K::LiteralStringEntry | K::EscapeStringEntry | K::ShortTemplateEntry | K::LongTemplateEntry | K::OperationRef | K::LabelQualifier | K::FunctionLiteral | K::Script | K::ScriptInitializer | K::CompanionBlock | K::ContractEffectList | K::ContractEffect)
}

/// An initializer or default value: an expression, or an anonymous function (`fun(x: Int) =
/// …`, which the parser makes a `Fun` node; lowering refuses it, `syntax:anonymous function`, rather than
/// lose it).
fn is_init_kind(k: K) -> bool {
    is_expr_kind(k) || k == K::Fun
}

/// The segments of a user type, `a.b.C<T>` -> `[a, b, C]`.
fn user_type_segments(f: &KtFile, ut: u32) -> Vec<String> {
    let tree = f.tree;
    let mut segs = Vec::new();
    if let Some(q) = tree.child(ut, K::UserType) {
        segs = user_type_segments(f, q);
    }
    if let Some(n) = tree.child(ut, K::NameRef) {
        segs.push(f.text_str(n).trim_matches('`').to_string());
    }
    segs
}

// ---------------------------------------------------------------------------------------------
// Bodies.
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct LocalV {
    name: String,
    slot: u16,
    mutable: bool,
    delegated: bool,
    /// A local function (its closure is in the slot).
    fun: bool,
    ty: STy,
    /// The element class of a typed collection (`List<KtParameter>`), for `for` and lambda
    /// parameters.
    elem: Option<ClassRef>,
    /// A smart cast's narrowing of an outer entry of the same slot (removed when its scope ends).
    cast: bool,
    /// Whether it may hold an extension function (`X.(…) -> R`), which `x.name(…)` calls before a
    /// library extension of the name (`recv_fn_decl`).
    recv_fn: bool,
}

/// What lowering knows of an expression's type (`static_class`): its class and, for a typed
/// collection, its element class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ETy {
    class: Option<ClassRef>,
    elem: Option<ClassRef>,
}

impl ETy {
    fn of(c: ClassRef) -> ETy {
        ETy { class: Some(c), elem: None }
    }

    fn coll(c: ClassRef, e: Option<ClassRef>) -> ETy {
        ETy { class: Some(c), elem: e }
    }

    fn sty(self) -> STy {
        self.class.map_or(STy::Unknown, STy::Class)
    }

    fn known(self) -> bool {
        self.class.is_some() || self.elem.is_some()
    }
}

#[derive(Clone)]
struct RecvV {
    slot: RecvSlot,
    ty: STy,
    /// `this@label` names it by.
    labels: Vec<String>,
}

/// A frame being lowered: a function, a lambda, or a constructor / initialiser.
struct Frame {
    fun: FunId,
    lambda: bool,
    locals: Vec<LocalV>,
    next_slot: u16,
    recv: Vec<RecvV>,
    loops: Vec<(Option<String>, LoopId)>,
    next_loop: u16,
    /// `return@label` names it by.
    labels: Vec<String>,
    class: Option<ClassId>,
    tparams: Vec<String>,
    /// In a property accessor: the backing field.
    field: Option<u16>,
}

impl Frame {
    fn new(fun: FunId, lambda: bool, class: Option<ClassId>) -> Frame {
        Frame { fun, lambda, locals: Vec::new(), next_slot: 0, recv: Vec::new(), loops: Vec::new(), next_loop: 0, labels: Vec::new(), class, tparams: Vec::new(), field: None }
    }
}

/// The lowering context of one body: its file and frames (innermost last).
struct Cx {
    file: u32,
    frames: Vec<Frame>,
}

impl Cx {
    fn top(&mut self) -> &mut Frame {
        self.frames.last_mut().expect("a frame")
    }

    fn declare(&mut self, name: &str, mutable: bool, ty: STy) -> u16 {
        let elem = None;
        self.declare_t(name, mutable, ETy { class: match ty { STy::Class(c) => Some(c), STy::Unknown => None }, elem })
    }

    /// `declare` with an element class.
    fn declare_t(&mut self, name: &str, mutable: bool, t: ETy) -> u16 {
        let f = self.top();
        let slot = f.next_slot;
        f.next_slot += 1;
        f.locals.push(LocalV { name: name.to_string(), slot, mutable, delegated: false, fun: false, ty: t.sty(), elem: t.elem, cast: false, recv_fn: false });
        slot
    }

    fn class(&self) -> Option<ClassId> {
        self.frames.iter().rev().find_map(|f| f.class)
    }

    /// Marks the local declared last as one that may hold an extension function.
    fn set_recv_fn(&mut self, v: bool) {
        if let Some(l) = self.top().locals.last_mut() {
            l.recv_fn = v;
        }
    }

    fn tparams(&self) -> Vec<String> {
        self.frames.iter().flat_map(|f| f.tparams.iter().cloned()).collect()
    }
}

/// What a call resolves to.
enum Target {
    Invoke(ExprId),
    /// A property holding a function value, called (`onFound(x)`): read, then invoked.
    PropInvoke { recv: Recv, name: String },
    Fun { fun: FunId, recv: Recv },
    Method { recv: Recv, name: String },
    Ext { funs: Vec<FunId>, recv: Recv },
    Ctor(ClassId),
    Builtin { row: RowId, recv: Recv },
}

/// A call's arguments as written.
struct CallArgs {
    /// (name, expression, spread, the argument node)
    args: Vec<(Option<String>, u32, bool, u32)>,
    /// Trailing lambdas: (the lambda node, its label if written `l@{ }`).
    lambdas: Vec<(u32, Option<String>)>,
    type_args: Vec<u32>,
}

fn call_args(f: &KtFile, call: u32) -> CallArgs {
    let tree = f.tree;
    let mut out = CallArgs { args: Vec::new(), lambdas: Vec::new(), type_args: Vec::new() };
    for c in tree.children(call) {
        match tree.k(c) {
            K::ValueArgumentList => {
                for a in tree.children(c).filter(|&a| tree.k(a) == K::ValueArgument) {
                    let name = tree.child(a, K::ValueArgumentName).map(|n| f.text_str(n).trim_matches('`').to_string());
                    let Some(e) = tree.children(a).filter(|&x| tree.k(x) != K::ValueArgumentName).last() else { continue };
                    let spread = f.own_token(a, T::Mul).is_some();
                    out.args.push((name, e, spread, a));
                }
            }
            K::LambdaArgument => {
                if let Some(l) = tree.first_child(c) {
                    out.lambdas.push(unlabel(f, l));
                }
            }
            K::TypeArgumentList => {
                for t in tree.children(c).filter(|&t| tree.k(t) == K::TypeProjection) {
                    out.type_args.push(t);
                }
            }
            _ => {}
        }
    }
    out
}

/// `l@{ … }` -> (the lambda, `l`); anything else as is.
fn unlabel(f: &KtFile, n: u32) -> (u32, Option<String>) {
    let tree = f.tree;
    match tree.k(n) {
        K::Labeled => {
            let label = tree.child(n, K::LabelQualifier).map(|l| f.text_str(l).trim_end_matches('@').trim_start_matches('@').to_string());
            let inner = tree.children(n).find(|&c| tree.k(c) != K::LabelQualifier).unwrap_or(n);
            (unlabel(f, inner).0, label)
        }
        K::Annotated => {
            let inner = tree.children(n).filter(|&c| tree.k(c) != K::AnnotationEntry && tree.k(c) != K::Annotation).last().unwrap_or(n);
            unlabel(f, inner)
        }
        K::Parenthesized => match tree.first_child(n) {
            Some(c) => unlabel(f, c),
            None => (n, None),
        },
        _ => (n, None),
    }
}

fn label_of(f: &KtFile, n: u32) -> Option<String> {
    f.tree.child(n, K::LabelQualifier).map(|l| f.text_str(l).trim_start_matches('@').trim_end_matches('@').to_string())
}

impl Lw<'_> {
    fn emit(&mut self, cx: &Cx, n: u32, e: Expr) -> ExprId {
        let pos = self.pos(cx.file, n);
        self.p.exprs.push(Node { expr: e, pos });
        self.nodes.push((cx.file, n));
        (self.p.exprs.len() - 1) as ExprId
    }

    fn refuse<T>(&self, cx: &Cx, n: u32, kind: RefusalKind, construct: impl Into<String>) -> R<T> {
        Err(self.refusal(kind, construct, cx.file, n))
    }

    fn syntax<T>(&self, cx: &Cx, n: u32, what: &str) -> R<T> {
        let f = self.kt(cx.file);
        self.refuse(cx, n, RefusalKind::Syntax(what.to_string()), short(f.text_str(n)))
    }

    fn unit(&mut self, cx: &Cx, n: u32) -> ExprId {
        self.emit(cx, n, Expr::Lit(Lit::Unit))
    }

    // --- Function, class and global bodies ----------------------------------------------------

    fn lower_fun_body(&mut self, fun: FunId, file: u32, node: u32, class: Option<ClassId>) {
        let body = self.fun_body(fun, file, node, class);
        let b = match body {
            Ok(b) => b,
            Err(r) => Body::Refused(self.push_refusal(r)),
        };
        self.p.funs[fun as usize].body = b;
    }

    fn fun_body(&mut self, fun: FunId, file: u32, node: u32, class: Option<ClassId>) -> R<Body> {
        let f = self.kt(file);
        let tree = f.tree;
        let kind = self.p.funs[fun as usize].kind;
        let decl = if matches!(kind, FunKind::Getter | FunKind::Setter) { tree.parent_of(node).unwrap_or(node) } else { node };
        let name = self.p.sym(self.p.funs[fun as usize].name).to_string();
        if f.has_modifier(decl, Soft::Suspend) {
            return Err(self.refusal(RefusalKind::Coroutines, format!("suspend fun {name}"), file, decl));
        }
        if f.has_modifier(decl, Soft::Operator) && UNSUPPORTED_OPERATORS.contains(&name.as_str()) {
            return Err(self.refusal(RefusalKind::Syntax(format!("operator fun {name}")), format!("operator fun {name}"), file, decl));
        }
        if f.has_modifier(decl, Soft::Annotation) || f.has_annotation(decl, &[b"RequiresTypeResolution"]) {
            return Err(self.refusal(RefusalKind::Typed, "@RequiresTypeResolution", file, decl));
        }
        if let Some(c) = class {
            let mut k = Some(c);
            while let Some(x) = k {
                if self.p.classes[x as usize].inner {
                    return Err(self.refusal(RefusalKind::Syntax("inner class".into()), format!("inner class {}", self.p.sym(self.p.classes[x as usize].name)), file, self.cm[x as usize].node));
                }
                k = self.p.classes[x as usize].outer;
            }
        }
        let mut cx = Cx { file, frames: vec![Frame::new(fun, false, class)] };
        cx.top().labels.push(name.clone());
        cx.top().tparams = self.type_params(file, decl);
        // Receivers: the extension receiver is closer than the dispatch receiver.
        if let Some(rt) = self.p.funs[fun as usize].receiver {
            if rt.class == ClassRef::Builtin(BuiltinClass::Nothing) {
                let tref = tree.children(decl).take_while(|&c| tree.k(c) != K::Name).find(|&c| tree.k(c) == K::TypeReference).unwrap_or(decl);
                let (res, written) = self.type_ref(file, tref, class, &cx.tparams());
                return Err(self.type_refusal(&res, &written, file, tref));
            }
            let labels = vec![name.clone()];
            cx.top().recv.push(RecvV { slot: RecvSlot::Extension, ty: STy::Class(rt.class), labels });
        }
        if let Some(c) = class {
            let cname = self.p.sym(self.p.classes[c as usize].name).to_string();
            cx.top().recv.push(RecvV { slot: RecvSlot::Dispatch, ty: STy::Class(ClassRef::Project(c)), labels: vec![cname] });
        }
        // Parameters.
        let plist = tree.child(node, K::ValueParameterList);
        let prms: Vec<u32> = plist.map(|l| tree.children(l).filter(|&p| tree.k(p) == K::ValueParameter).collect()).unwrap_or_default();
        for &prm in &prms {
            if f.has_modifier(prm, Soft::Vararg) {
                return Err(self.refusal(RefusalKind::Syntax("vararg".into()), short(f.text_str(prm)), file, prm));
            }
            let pname = f.name(prm).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| "_".into());
            let ty = self.decl_ety_cx(&cx, prm);
            cx.declare_t(&pname, false, ty);
            let r = self.recv_fn_decl(file, prm, cx.class(), &cx.tparams(), ty.class);
            cx.set_recv_fn(r);
        }
        if kind == FunKind::Setter && prms.is_empty() {
            cx.declare("value", false, STy::Unknown);
        }
        if matches!(kind, FunKind::Getter | FunKind::Setter) {
            if let Some(c) = class {
                let pname = name.clone();
                let field = self.p.classes[c as usize].props.iter().find(|p| self.p.sym(p.name) == pname).and_then(|p| p.field);
                cx.top().field = field;
            }
        }
        for (i, &prm) in prms.iter().enumerate() {
            if let Some(d) = tree.children(prm).find(|&c| is_init_kind(tree.k(c))) {
                let e = self.expr(&mut cx, d)?;
                self.p.funs[fun as usize].params[i].default = Some(e);
            }
            if let Some(TyRes::Typed(t)) = tree.child(prm, K::TypeReference).map(|t| self.type_ref(file, t, class, &cx.tparams()).0) {
                return Err(self.refusal(RefusalKind::Typed, t, file, prm));
            }
        }
        // The body: a block or `= expression`.
        let after_params = tree.children(node).skip_while(|&c| Some(c) != plist && plist.is_some()).skip(plist.is_some() as usize);
        let body_node = after_params.filter(|&c| is_expr_kind(tree.k(c))).last().or_else(|| if plist.is_none() { tree.children(node).filter(|&c| is_expr_kind(tree.k(c))).last() } else { None });
        let Some(b) = body_node else {
            return Ok(Body::Abstract);
        };
        let e = if tree.k(b) == K::Block { self.block(&mut cx, b, true)? } else { self.expr(&mut cx, b)? };
        self.p.funs[fun as usize].frame_size = cx.frames[0].next_slot;
        Ok(Body::Expr(e))
    }

    fn type_refusal(&self, res: &TyRes, written: &str, file: u32, node: u32) -> Refusal {
        match res {
            TyRes::Typed(t) => self.refusal(RefusalKind::Typed, t.clone(), file, node),
            TyRes::Mutation(t) => self.refusal(RefusalKind::PsiMutation, t.clone(), file, node),
            TyRes::Param => self.refusal(RefusalKind::Syntax("type parameter".into()), written, file, node),
            _ => self.refusal(self.unknown_class_kind(written), written, file, node),
        }
    }

    /// The declared type of a parameter or property, with a collection's element class.
    fn decl_ety_cx(&self, cx: &Cx, decl: u32) -> ETy {
        self.decl_ety(cx.file, decl, cx.class(), &cx.tparams())
    }

    /// The declared type of a parameter or property, as a static type.
    fn decl_sty(&self, cx: &Cx, decl: u32) -> STy {
        let f = self.kt(cx.file);
        match f.tree.child(decl, K::TypeReference).map(|t| self.type_ref(cx.file, t, cx.class(), &cx.tparams()).0) {
            Some(TyRes::Class(c)) => STy::Class(c),
            _ => STy::Unknown,
        }
    }

    fn lower_class_init(&mut self, c: ClassId) {
        if let Some(r) = self.cm[c as usize].blocker.clone() {
            let id = self.push_refusal(r);
            self.p.classes[c as usize].init_refused = Some(id);
            return;
        }
        if let Err(r) = self.class_init(c) {
            let id = self.push_refusal(r);
            self.p.classes[c as usize].init_refused = Some(id);
        }
    }

    fn class_init(&mut self, c: ClassId) -> R<()> {
        let (file, node) = (self.cm[c as usize].file, self.cm[c as usize].node);
        let f = self.kt(file);
        let tree = f.tree;
        if self.p.classes[c as usize].inner {
            return Err(self.refusal(RefusalKind::Syntax("inner class".into()), format!("inner class {}", self.p.sym(self.p.classes[c as usize].name)), file, node));
        }
        let cname = self.p.sym(self.p.classes[c as usize].name).to_string();
        let mut cx = Cx { file, frames: vec![Frame::new(NO_FUN, false, Some(c))] };
        cx.top().tparams = self.cm[c as usize].tparams.clone();
        cx.top().recv.push(RecvV { slot: RecvSlot::Dispatch, ty: STy::Class(ClassRef::Project(c)), labels: vec![cname] });
        // Primary constructor parameters.
        let prms: Vec<u32> = tree.child(node, K::PrimaryConstructor).and_then(|p| tree.child(p, K::ValueParameterList)).map(|l| tree.children(l).filter(|&p| tree.k(p) == K::ValueParameter).collect()).unwrap_or_default();
        let mut params = Vec::new();
        let mut steps = Vec::new();
        for &prm in &prms {
            if f.has_modifier(prm, Soft::Vararg) {
                return Err(self.refusal(RefusalKind::Syntax("vararg".into()), short(f.text_str(prm)), file, prm));
            }
            let pname = f.name(prm).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| "_".into());
            let ty = self.decl_sty(&cx, prm);
            let slot = cx.declare(&pname, false, ty);
            let r = self.recv_fn_decl(file, prm, cx.class(), &cx.tparams(), match ty { STy::Class(c) => Some(c), STy::Unknown => None });
            cx.set_recv_fn(r);
            let sym = self.sym(&pname);
            let pty = match ty {
                STy::Class(cr) => Some(Ty { class: cr, nullable: false }),
                STy::Unknown => None,
            };
            params.push(Param { name: sym, slot, default: None, ty: pty, destructure: None });
        }
        for (i, &prm) in prms.iter().enumerate() {
            if let Some(d) = tree.children(prm).find(|&x| is_init_kind(tree.k(x))) {
                params[i].default = Some(self.expr(&mut cx, d)?);
            }
        }
        // Constructor `val`s are stored first.
        for (i, &prm) in prms.iter().enumerate() {
            if f.own_token(prm, T::Val).is_some() || f.own_token(prm, T::Var).is_some() {
                let pname = self.p.sym(params[i].name).to_string();
                if let Some(field) = self.own_field(c, &pname) {
                    let init = self.emit(&cx, prm, Expr::Local(VarRef { depth: 0, slot: params[i].slot }));
                    steps.push(InitStep::Field { field, init });
                }
            }
        }
        // The superclass constructor call.
        let mut super_args = Vec::new();
        if let Some(list) = tree.child(node, K::SuperTypeList) {
            for entry in tree.children(list).filter(|&e| tree.k(e) == K::SuperTypeCallEntry) {
                if let Some(args) = tree.child(entry, K::ValueArgumentList) {
                    for a in tree.children(args).filter(|&a| tree.k(a) == K::ValueArgument) {
                        let name = tree.child(a, K::ValueArgumentName).map(|n| f.text_str(n).trim_matches('`').to_string());
                        let Some(e) = tree.children(a).filter(|&x| tree.k(x) != K::ValueArgumentName).last() else { continue };
                        let value = self.expr(&mut cx, e)?;
                        let name = name.map(|n| self.sym(&n));
                        super_args.push(Arg { name, value, spread: false });
                    }
                }
            }
        }
        // Body: initialisers and `init` blocks in order.
        let mut entries = Vec::new();
        if let Some(body) = tree.child(node, K::ClassBody) {
            for m in tree.children(body) {
                match tree.k(m) {
                    K::Property => {
                        let Some(pname) = f.name(m).map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
                        let ext = tree.children(m).take_while(|&x| tree.k(x) != K::Name).any(|x| tree.k(x) == K::TypeReference);
                        if ext {
                            continue;
                        }
                        if let Some(TyRes::Typed(t)) = tree.child(m, K::TypeReference).map(|t| self.type_ref(file, t, Some(c), &cx.tparams()).0) {
                            return Err(self.refusal(RefusalKind::Typed, t, file, m));
                        }
                        if let Some(d) = tree.child(m, K::PropertyDelegate) {
                            let Some(de) = tree.children(d).find(|&x| is_expr_kind(tree.k(x))) else { continue };
                            let delegate = self.expr(&mut cx, de)?;
                            let Some(field) = self.own_field(c, &pname) else { return self.syntax(&cx, m, "delegated property") };
                            steps.push(InitStep::Delegate { field, delegate });
                        } else if let Some(init) = tree.children(m).find(|&x| is_init_kind(tree.k(x))) {
                            let e = self.expr(&mut cx, init)?;
                            let Some(field) = self.own_field(c, &pname) else { return self.syntax(&cx, m, "property initializer") };
                            steps.push(InitStep::Field { field, init: e });
                        }
                    }
                    K::ClassInitializer => {
                        if let Some(b) = tree.child(m, K::Block) {
                            let e = self.block(&mut cx, b, false)?;
                            steps.push(InitStep::Block(e));
                        }
                    }
                    K::SecondaryConstructor => return self.syntax(&cx, m, "secondary constructor"),
                    K::EnumEntry => {
                        if tree.child(m, K::ClassBody).is_some() {
                            return self.syntax(&cx, m, "enum entry with a body");
                        }
                        let Some(en) = f.name(m).map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
                        let mut args = Vec::new();
                        if let Some(list) = tree.child(m, K::ValueArgumentList) {
                            let mut ecx = Cx { file, frames: vec![Frame::new(NO_FUN, false, Some(c))] };
                            for a in tree.children(list).filter(|&a| tree.k(a) == K::ValueArgument) {
                                let name = tree.child(a, K::ValueArgumentName).map(|n| f.text_str(n).trim_matches('`').to_string());
                                let Some(e) = tree.children(a).filter(|&x| tree.k(x) != K::ValueArgumentName).last() else { continue };
                                let value = self.expr(&mut ecx, e)?;
                                let name = name.map(|n| self.sym(&n));
                                args.push(Arg { name, value, spread: false });
                            }
                            if ecx.frames[0].next_slot > 0 {
                                return self.syntax(&cx, m, "enum entry arguments with locals");
                            }
                        }
                        let name = self.sym(&en);
                        entries.push(EnumEntry { name, args: args.into_boxed_slice(), class: None });
                    }
                    K::ObjectDeclaration | K::Class | K::Fun | K::TypeAlias => {}
                    K::CompanionBlock => return self.syntax(&cx, m, "companion block"),
                    _ => {}
                }
            }
        }
        let cls = &mut self.p.classes[c as usize];
        cls.ctor_params = params.into_boxed_slice();
        cls.ctor_frame = cx.frames[0].next_slot;
        cls.super_args = super_args.into_boxed_slice();
        cls.init = steps.into_boxed_slice();
        cls.entries = entries.into_boxed_slice();
        Ok(())
    }

    /// The field index of a property the class itself declares.
    fn own_field(&self, c: ClassId, name: &str) -> Option<u16> {
        self.p.classes[c as usize].props.iter().find(|p| self.p.sym(p.name) == name).and_then(|p| p.field)
    }

    fn lower_global(&mut self, g: GlobalId, file: u32, node: u32) {
        let mut cx = Cx { file, frames: vec![Frame::new(NO_FUN, false, None)] };
        let f = self.kt(file);
        let tree = f.tree;
        let res: R<Option<ExprId>> = (|| {
            if let Some(TyRes::Typed(t)) = tree.child(node, K::TypeReference).map(|t| self.type_ref(file, t, None, &[]).0) {
                return Err(self.refusal(RefusalKind::Typed, t, file, node));
            }
            if let Some(d) = tree.child(node, K::PropertyDelegate) {
                let Some(de) = tree.children(d).find(|&x| is_expr_kind(tree.k(x))) else { return Ok(None) };
                return Ok(Some(self.expr(&mut cx, de)?));
            }
            match tree.children(node).find(|&x| is_init_kind(tree.k(x))) {
                Some(init) => Ok(Some(self.expr(&mut cx, init)?)),
                None => Ok(None),
            }
        })();
        let body = match res {
            Ok(Some(e)) => Body::Expr(e),
            Ok(None) => Body::Abstract,
            Err(r) => Body::Refused(self.push_refusal(r)),
        };
        let gl = &mut self.p.globals[g as usize];
        gl.init = body;
        gl.frame_size = cx.frames[0].next_slot;
    }

    // --- Blocks and statements ----------------------------------------------------------------

    /// A block: its statements in a scope; its value is its last expression's.
    fn block(&mut self, cx: &mut Cx, n: u32, _fun_body: bool) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let mark = cx.top().locals.len();
        let mut out = Vec::new();
        let mut marks = Vec::new();
        for s in tree.children(n) {
            let r = self.stmt(cx, s);
            let e = match r {
                Ok(e) => e,
                Err(x) => {
                    self.pop_casts(cx, marks);
                    return Err(x);
                }
            };
            out.push(e);
            // `if (x !is T) return`: the rest of the block runs only where `x` is a `T`.
            if let Some(c) = self.guard_casts(cx, s) {
                marks.extend(self.push_casts(cx, c));
            }
        }
        self.pop_casts(cx, marks);
        cx.top().locals.truncate(mark);
        Ok(self.emit(cx, n, Expr::Block(out.into_boxed_slice())))
    }

    fn stmt(&mut self, cx: &mut Cx, s: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        match tree.k(s) {
            K::Property => self.local_property(cx, s),
            K::DestructuringDeclaration => {
                let init = tree.children(s).find(|&c| is_init_kind(tree.k(c)));
                let Some(init) = init else { return self.syntax(cx, s, "destructuring without initializer") };
                let value = self.expr(cx, init)?;
                let mutable = f.own_token(s, T::Var).is_some();
                let binding = self.destructure(cx, s, mutable);
                Ok(self.emit(cx, s, Expr::Destructure { binding, init: value }))
            }
            K::Fun => self.local_fun(cx, s),
            K::Class | K::ObjectDeclaration => self.syntax(cx, s, "local class"),
            K::TypeAlias => self.syntax(cx, s, "typealias"),
            _ => self.expr(cx, s),
        }
    }

    /// `(a, _, c)` entries into fresh slots.
    fn destructure(&mut self, cx: &mut Cx, d: u32, mutable: bool) -> Binding {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let mut slots = Vec::new();
        for e in tree.children(d).filter(|&e| tree.k(e) == K::DestructuringEntry) {
            let name = f.name(e).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| "_".into());
            if name == "_" {
                slots.push(None);
            } else {
                let ty = self.decl_sty(cx, e);
                slots.push(Some(cx.declare(&name, mutable, ty)));
                let r = self.recv_fn_decl(cx.file, e, cx.class(), &cx.tparams(), match ty { STy::Class(c) => Some(c), STy::Unknown => None });
                cx.set_recv_fn(r);
            }
        }
        Binding::Destructure(slots.into_boxed_slice())
    }

    fn local_property(&mut self, cx: &mut Cx, s: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let Some(name) = f.name(s).map(|n| String::from_utf8_lossy(n).into_owned()) else { return self.syntax(cx, s, "property") };
        let mutable = f.own_token(s, T::Var).is_some();
        if tree.child(s, K::PropertyAccessor).is_some() {
            return self.syntax(cx, s, "local property accessor");
        }
        let mut ty = self.decl_sty(cx, s);
        if let Some(d) = tree.child(s, K::PropertyDelegate) {
            let Some(de) = tree.children(d).find(|&x| is_expr_kind(tree.k(x))) else { return self.syntax(cx, s, "delegate") };
            let init = self.expr(cx, de)?;
            let slot = cx.declare(&name, false, ty);
            if let Some(l) = cx.top().locals.last_mut() {
                l.delegated = true;
                l.recv_fn = true;
            }
            return Ok(self.emit(cx, s, Expr::Let { slot, init: Some(init), delegated: true }));
        }
        let mut ety = self.decl_ety_cx(cx, s);
        let init = match tree.children(s).find(|&x| is_init_kind(tree.k(x))) {
            Some(i) => {
                if ty == STy::Unknown {
                    ty = self.infer_sty(cx, i);
                }
                let e = self.expr(cx, i)?;
                if tree.child(s, K::TypeReference).is_none() {
                    // Kotlin infers a `val`'s type from its initialiser (a `var`'s could be wider
                    // than a smart cast of it: later assignments are not tracked).
                    ety = if mutable { ETy::default() } else { self.ety_of(e) };
                    if let (STy::Class(c), None) = (ty, ety.class) {
                        ety = ETy::of(c);
                    }
                }
                Some(e)
            }
            None => None,
        };
        let slot = cx.declare_t(&name, mutable, ety);
        let r = self.recv_fn_decl(cx.file, s, cx.class(), &cx.tparams(), ety.class.or(match ty { STy::Class(c) => Some(c), STy::Unknown => None }));
        cx.set_recv_fn(r);
        Ok(self.emit(cx, s, Expr::Let { slot, init, delegated: false }))
    }

    /// The static type of an initialiser where it is plain: a constructor call of a project class.
    fn infer_sty(&self, cx: &Cx, n: u32) -> STy {
        let f = self.kt(cx.file);
        let tree = f.tree;
        if tree.k(n) == K::Call {
            if let Some(callee) = tree.first_child(n).filter(|&c| tree.k(c) == K::NameRef) {
                let name = f.text_str(callee).trim_matches('`');
                if self.lookup_local(cx, name).is_none() {
                    if let TyRes::Class(ClassRef::Project(c)) = self.type_name(cx.file, &[name.to_string()], cx.class(), &cx.tparams()) {
                        return STy::Class(ClassRef::Project(c));
                    }
                }
            }
        }
        STy::Unknown
    }

    fn local_fun(&mut self, cx: &mut Cx, s: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let Some(name) = f.name(s).map(|n| String::from_utf8_lossy(n).into_owned()) else { return self.syntax(cx, s, "anonymous function") };
        if tree.children(s).take_while(|&c| tree.k(c) != K::Name).any(|c| tree.k(c) == K::TypeReference) {
            return self.syntax(cx, s, "local extension function");
        }
        let fun = self.declare_fun(cx.file, s, &name, FunKind::Local, None);
        let slot = cx.declare(&name, false, STy::Unknown);
        if let Some(l) = cx.top().locals.last_mut() {
            l.fun = true;
        }
        // The body, in its own frame over the enclosing ones.
        let mut frame = Frame::new(fun, false, cx.class());
        frame.labels.push(name.clone());
        frame.tparams = self.type_params(cx.file, s);
        cx.frames.push(frame);
        let r = self.local_fun_body(cx, fun, s);
        let size = cx.top().next_slot;
        cx.frames.pop();
        let body = r?;
        let fm = &mut self.p.funs[fun as usize];
        fm.body = body;
        fm.frame_size = size;
        Ok(self.emit(cx, s, Expr::LocalFun { slot, fun }))
    }

    fn local_fun_body(&mut self, cx: &mut Cx, fun: FunId, s: u32) -> R<Body> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let plist = tree.child(s, K::ValueParameterList);
        let prms: Vec<u32> = plist.map(|l| tree.children(l).filter(|&p| tree.k(p) == K::ValueParameter).collect()).unwrap_or_default();
        for &prm in &prms {
            if f.has_modifier(prm, Soft::Vararg) {
                return self.syntax(cx, prm, "vararg");
            }
            let pname = f.name(prm).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| "_".into());
            let ty = self.decl_sty(cx, prm);
            cx.declare(&pname, false, ty);
            let r = self.recv_fn_decl(cx.file, prm, cx.class(), &cx.tparams(), match ty { STy::Class(c) => Some(c), STy::Unknown => None });
            cx.set_recv_fn(r);
        }
        for (i, &prm) in prms.iter().enumerate() {
            if let Some(d) = tree.children(prm).find(|&c| is_init_kind(tree.k(c))) {
                let e = self.expr(cx, d)?;
                self.p.funs[fun as usize].params[i].default = Some(e);
            }
        }
        let body = tree.children(s).skip_while(|&c| Some(c) != plist).skip(1).filter(|&c| is_expr_kind(tree.k(c))).last();
        let Some(b) = body else { return self.syntax(cx, s, "local function without a body") };
        let e = if tree.k(b) == K::Block { self.block(cx, b, true)? } else { self.expr(cx, b)? };
        Ok(Body::Expr(e))
    }

    // --- Expressions --------------------------------------------------------------------------

    /// An expression, lowered, with what lowering knows of its type recorded (`ety`,
    /// `Program::static_class`).
    fn expr(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let e = self.expr_node(cx, n)?;
        if !self.ety.contains_key(&e) {
            let t = self.type_of(cx, n, e);
            self.set_ty(e, t);
        }
        Ok(e)
    }

    fn set_ty(&mut self, e: ExprId, t: ETy) {
        if !t.known() {
            return;
        }
        self.ety.insert(e, t);
        if let Some(c) = t.class {
            self.p.static_class.insert(e, c);
        }
    }

    fn expr_node(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        match tree.k(n) {
            K::IntConst => self.int_const(cx, n),
            K::FloatConst => {
                let t = f.text_str(n).replace('_', "");
                if t.ends_with(['f', 'F']) {
                    return self.syntax(cx, n, "Float");
                }
                match t.parse::<f64>() {
                    Ok(v) => Ok(self.emit(cx, n, Expr::Lit(Lit::Double(v)))),
                    Err(_) => self.syntax(cx, n, "number literal"),
                }
            }
            K::BoolConst => Ok(self.emit(cx, n, Expr::Lit(Lit::Bool(f.text(n) == b"true")))),
            K::Null => Ok(self.emit(cx, n, Expr::Lit(Lit::Null))),
            K::CharConst => {
                let t = f.text_str(n);
                let inner = t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).unwrap_or("");
                // `'\uD83D'`: a lone surrogate is a `Char` (a string cannot hold one, below).
                let unit = inner.strip_prefix("\\u").filter(|h| h.len() == 4).and_then(|h| u16::from_str_radix(h, 16).ok());
                let s = if inner.starts_with('\\') { unescape(inner) } else { Some(inner.to_string()) };
                let units: Vec<u16> = match unit {
                    Some(u) => vec![u],
                    None => s.unwrap_or_default().encode_utf16().collect(),
                };
                if units.len() != 1 {
                    return self.syntax(cx, n, "character literal");
                }
                Ok(self.emit(cx, n, Expr::Lit(Lit::Char(units[0]))))
            }
            K::StringTemplate => self.string(cx, n),
            K::NameRef => {
                let name = f.text_str(n).trim_matches('`').to_string();
                self.name_read(cx, n, &name)
            }
            K::This => {
                let (t, _) = self.this_ref(cx, n)?;
                Ok(self.emit(cx, n, Expr::This(t)))
            }
            K::Parenthesized => match tree.first_child(n) {
                Some(c) => self.expr(cx, c),
                None => self.syntax(cx, n, "empty parentheses"),
            },
            K::Annotated => {
                let inner = tree.children(n).filter(|&c| !matches!(tree.k(c), K::AnnotationEntry | K::Annotation)).last();
                match inner {
                    Some(c) => self.expr(cx, c),
                    None => self.syntax(cx, n, "annotated expression"),
                }
            }
            K::Labeled => {
                let label = label_of(&f, n);
                let Some(inner) = tree.children(n).find(|&c| tree.k(c) != K::LabelQualifier) else { return self.syntax(cx, n, "label") };
                match tree.k(inner) {
                    K::Lambda => self.lambda(cx, inner, label, None, true),
                    K::For => self.for_loop(cx, inner, label),
                    K::While | K::DoWhile => self.while_loop(cx, inner, label),
                    _ => self.expr(cx, inner),
                }
            }
            K::DotQualified => self.qualified(cx, n, false),
            K::SafeQualified => self.qualified(cx, n, true),
            K::Call => self.call(cx, n, None),
            K::Binary => self.binary(cx, n),
            K::BinaryWithType => {
                let e = tree.first_child(n).ok_or_else(|| self.refusal(RefusalKind::Syntax("cast".into()), "as", cx.file, n))?;
                let safe = f.op_kind(n) == T::AsSafe;
                let Some(tref) = tree.child(n, K::TypeReference) else { return self.syntax(cx, n, "cast") };
                let ty = self.ty(cx, tref)?;
                let e = self.expr(cx, e)?;
                Ok(self.emit(cx, n, Expr::As { e, ty, safe }))
            }
            K::IsExpr => {
                let e = tree.first_child(n).ok_or_else(|| self.refusal(RefusalKind::Syntax("is".into()), "is", cx.file, n))?;
                let negated = f.op_kind(n) == T::NotIs;
                let Some(tref) = tree.child(n, K::TypeReference) else { return self.syntax(cx, n, "is") };
                let ty = self.ty(cx, tref)?;
                let e = self.expr(cx, e)?;
                Ok(self.emit(cx, n, Expr::Is { e, ty, negated }))
            }
            K::Prefix => self.prefix(cx, n),
            K::Postfix => self.postfix(cx, n),
            K::ArrayAccess => {
                let Some(r) = tree.first_child(n) else { return self.syntax(cx, n, "index") };
                let recv = self.expr(cx, r)?;
                self.shared_mutation_check(cx, n, recv, "get")?;
                let index = self.indices(cx, n)?;
                // `argumentMapping[e]`: `Map.get`, which does not throw (an index may: admission
                // takes every `Expr::Index` for one, `RuleEntry::throws`).
                let rt = self.ety_of(recv);
                if rt.class == Some(ClassRef::Builtin(BuiltinClass::Map)) && rt.elem == Some(ClassRef::Host(HostClass::KaVariableSignature)) && index.len() == 1 {
                    if let Some(&row) = self.rows.member_rows(Some(ClassRef::Builtin(BuiltinClass::Map)), "get", true, Some(1), self.gen).first() {
                        let args = Box::new([Arg { name: None, value: index[0], spread: false }]);
                        let e = self.emit(cx, n, Expr::Call { callee: Callee::Builtin(row), recv: Recv::Expr(recv), safe: false, args, type_args: Box::new([]) });
                        self.set_ty(e, ETy::of(ClassRef::Host(HostClass::KaVariableSignature)));
                        return Ok(e);
                    }
                }
                Ok(self.emit(cx, n, Expr::Index { recv, index }))
            }
            K::If => {
                let cond = tree.child(n, K::Condition).and_then(|c| tree.first_child(c));
                let Some(cn) = cond else { return self.syntax(cx, n, "if") };
                let cond = self.expr(cx, cn)?;
                // A stable local the condition proves an instance of a class is one in the branch.
                let then = match tree.child(n, K::Then).and_then(|c| tree.first_child(c)) {
                    Some(t) => self.expr_cast(cx, t, cn, true)?,
                    None => self.unit(cx, n),
                };
                let els = match tree.child(n, K::Else).and_then(|c| tree.first_child(c)) {
                    Some(e) => Some(self.expr_cast(cx, e, cn, false)?),
                    None => None,
                };
                Ok(self.emit(cx, n, Expr::If { cond, then, els }))
            }
            K::When => self.when(cx, n),
            K::For => self.for_loop(cx, n, None),
            K::While | K::DoWhile => self.while_loop(cx, n, None),
            K::Block => self.block(cx, n, false),
            K::Return => self.ret(cx, n),
            K::Throw => {
                let Some(e) = tree.first_child(n) else { return self.syntax(cx, n, "throw") };
                let e = self.expr(cx, e)?;
                Ok(self.emit(cx, n, Expr::Throw(e)))
            }
            K::Break | K::Continue => {
                let label = label_of(&f, n);
                let lr = self.find_loop(cx, n, label.as_deref())?;
                let e = if tree.k(n) == K::Break { Expr::Break(lr) } else { Expr::Continue(lr) };
                Ok(self.emit(cx, n, e))
            }
            K::Lambda => self.lambda(cx, n, None, None, true),
            K::CallableRef => self.callable_ref(cx, n),
            K::ClassLiteral => {
                let Some(target) = tree.first_child(n) else { return self.syntax(cx, n, "class literal") };
                if tree.k(target) != K::NameRef && tree.k(target) != K::DotQualified {
                    return self.refuse(cx, n, RefusalKind::Reflection, short(f.text_str(n)));
                }
                let segs = name_chain(&f, target).unwrap_or_default();
                if segs.first().is_some_and(|s| self.is_value_name(cx, s)) {
                    // `value::class`: the run-time class as a `KClass`.
                    return self.refuse(cx, n, RefusalKind::Reflection, short(f.text_str(n)));
                }
                match self.type_name(cx.file, &segs, cx.class(), &cx.tparams()) {
                    TyRes::Class(c) => Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Class(c)))),
                    res => Err(self.type_refusal(&res, &segs.join("."), cx.file, target)),
                }
            }
            K::Try => self.refuse(cx, n, RefusalKind::TryCatch, "try { … }"),
            K::ObjectLiteral => {
                let visitor = tree.descendants(n).any(|d| tree.k(d) == K::SuperTypeCallEntry || tree.k(d) == K::SuperTypeEntry) && {
                    let decl = tree.child(n, K::ObjectDeclaration).unwrap_or(n);
                    let list = tree.child(decl, K::SuperTypeList);
                    list.is_some_and(|l| {
                        tree.children(l).any(|e| {
                            tree.child(e, K::TypeReference).is_some_and(|t| matches!(self.type_ref(cx.file, t, cx.class(), &[]).0, TyRes::Class(ClassRef::Host(HostClass::Visitor | HostClass::Rule))))
                        })
                    })
                };
                if visitor {
                    self.refuse(cx, n, RefusalKind::NestedVisitor, "object : visitor")
                } else {
                    self.syntax(cx, n, "object expression")
                }
            }
            K::CollectionLiteral => self.syntax(cx, n, "collection literal"),
            K::Property | K::DestructuringDeclaration | K::Fun | K::Class | K::ObjectDeclaration => self.stmt(cx, n),
            K::Super => self.syntax(cx, n, "super"),
            K::Error => self.refuse(cx, n, RefusalKind::SyntaxError, short(f.text_str(n))),
            k => self.syntax(cx, n, &format!("{k:?}")),
        }
    }

    /// The body of a branch (`then`, `else`, a `when` entry): a block keeps its scope.
    fn branch(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        self.expr(cx, n)
    }

    fn indices(&mut self, cx: &mut Cx, n: u32) -> R<Box<[ExprId]>> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let Some(ind) = tree.child(n, K::Indices) else { return self.syntax(cx, n, "index") };
        let mut out = Vec::new();
        for i in tree.children(ind) {
            out.push(self.expr(cx, i)?);
        }
        Ok(out.into_boxed_slice())
    }

    fn int_const(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let t = f.text_str(n).replace('_', "");
        let lower = t.to_ascii_lowercase();
        if lower.ends_with('u') || lower.ends_with("ul") {
            return self.syntax(cx, n, "unsigned literal");
        }
        let (body, long) = match lower.strip_suffix('l') {
            Some(b) => (b.to_string(), true),
            None => (lower.clone(), false),
        };
        let v = if let Some(h) = body.strip_prefix("0x") {
            i64::from_str_radix(h, 16).ok()
        } else if let Some(b) = body.strip_prefix("0b") {
            i64::from_str_radix(b, 2).ok()
        } else {
            body.parse::<i64>().ok()
        };
        let Some(v) = v else { return self.syntax(cx, n, "number literal") };
        let lit = if long || v > i32::MAX as i64 { Lit::Long(v) } else { Lit::Int(v as i32) };
        Ok(self.emit(cx, n, Expr::Lit(lit)))
    }

    fn string(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let raw = f.first_tok(n).kind == T::OpenQuote && f.first_tok(n).aux & 0x7f == 1;
        let mut parts: Vec<TemplatePart> = Vec::new();
        let mut buf = String::new();
        // A high surrogate escape waiting for its low half (`"\uD83D\uDE00"`).
        let mut high: Option<u16> = None;
        for e in tree.children(n) {
            let unit = (tree.k(e) == K::EscapeStringEntry && !raw).then(|| f.text_str(e).strip_prefix("\\u").filter(|h| h.len() == 4).and_then(|h| u16::from_str_radix(h, 16).ok())).flatten();
            if let Some(h) = high.take() {
                match unit.filter(|u| (0xDC00..0xE000).contains(u)) {
                    Some(lo) => {
                        buf.push_str(&String::from_utf16(&[h, lo]).unwrap_or_default());
                        continue;
                    }
                    None => return self.syntax(cx, e, "string escape"),
                }
            }
            if let Some(u) = unit.filter(|u| (0xD800..0xDC00).contains(u)) {
                high = Some(u);
                continue;
            }
            match tree.k(e) {
                K::LiteralStringEntry => buf.push_str(f.text_str(e)),
                K::EscapeStringEntry => {
                    let t = f.text_str(e);
                    if raw {
                        buf.push_str(t);
                    } else {
                        match unescape(t) {
                            Some(s) => buf.push_str(&s),
                            None => return self.syntax(cx, e, "string escape"),
                        }
                    }
                }
                K::ShortTemplateEntry | K::LongTemplateEntry => {
                    if !buf.is_empty() {
                        let s = self.sym(&std::mem::take(&mut buf));
                        parts.push(TemplatePart::Str(s));
                    }
                    let Some(x) = tree.first_child(e) else { return self.syntax(cx, e, "template") };
                    // A PSI element's `toString` is its debug name (`KtNamedFunction`), not text.
                    if let STy::Class(ClassRef::Psi(_)) = self.static_ty(cx, x) {
                        return self.refuse(cx, e, RefusalKind::PsiToString, short(f.text_str(e)));
                    }
                    let v = self.expr(cx, x)?;
                    parts.push(TemplatePart::Expr(v));
                }
                _ => return self.syntax(cx, e, "string"),
            }
        }
        if high.is_some() {
            return self.syntax(cx, n, "string escape");
        }
        if parts.is_empty() {
            let s = self.sym(&buf);
            return Ok(self.emit(cx, n, Expr::Lit(Lit::Str(s))));
        }
        if !buf.is_empty() {
            let s = self.sym(&buf);
            parts.push(TemplatePart::Str(s));
        }
        Ok(self.emit(cx, n, Expr::Template(parts.into_boxed_slice())))
    }

    /// A type for `is`, `as`, a reified type argument.
    fn ty(&mut self, cx: &Cx, tref: u32) -> R<Ty> {
        let f = self.kt(cx.file);
        let (res, written) = self.type_ref(cx.file, tref, cx.class(), &cx.tparams());
        let nullable = f.tree.descendants(tref).any(|d| f.tree.k(d) == K::NullableType);
        match res {
            TyRes::Class(c) => Ok(Ty { class: c, nullable }),
            res => Err(self.type_refusal(&res, &written, cx.file, tref)),
        }
    }

    // --- Names --------------------------------------------------------------------------------

    fn lookup_local(&self, cx: &Cx, name: &str) -> Option<(VarRef, LocalV)> {
        for (d, fr) in cx.frames.iter().rev().enumerate() {
            if let Some(l) = fr.locals.iter().rev().find(|l| l.name == name) {
                return Some((VarRef { depth: d as u16, slot: l.slot }, l.clone()));
            }
        }
        None
    }

    /// The implicit receivers, innermost first.
    fn receivers(&self, cx: &Cx) -> Vec<(ThisRef, RecvV)> {
        let mut out = Vec::new();
        for (d, fr) in cx.frames.iter().rev().enumerate() {
            for r in &fr.recv {
                out.push((ThisRef { depth: d as u16, slot: r.slot }, r.clone()));
            }
        }
        out
    }

    fn this_ref(&self, cx: &Cx, n: u32) -> R<(ThisRef, STy)> {
        let f = self.kt(cx.file);
        let label = label_of(&f, n);
        let recvs = self.receivers(cx);
        let found = match &label {
            None => recvs.first(),
            Some(l) => recvs.iter().find(|(_, r)| r.labels.iter().any(|x| x == l)),
        };
        match found {
            Some((t, r)) => Ok((*t, r.ty)),
            None => self.syntax(cx, n, "this"),
        }
    }

    /// The objects and companions whose members a bare name reaches from here (enclosing
    /// objects, companions of the enclosing classes and of their supers), nearest first.
    fn static_scopes(&self, cx: &Cx) -> Vec<ClassId> {
        let mut out = Vec::new();
        let mut c = cx.class();
        while let Some(x) = c {
            let push = |k: ClassId, out: &mut Vec<ClassId>| {
                if !out.contains(&k) {
                    out.push(k);
                }
            };
            if matches!(self.p.classes[x as usize].kind, ClassKind::Object | ClassKind::Companion) {
                push(x, &mut out);
            }
            for k in std::iter::once(x).chain(self.all_supers(x)) {
                if let Some(comp) = self.p.classes[k as usize].companion {
                    push(comp, &mut out);
                }
            }
            c = self.p.classes[x as usize].outer;
        }
        out
    }

    /// Members imported by name from an object or companion (`import a.Obj.f`): the object.
    fn member_import(&self, file: u32, name: &str) -> Option<(ClassId, String)> {
        let imp = self.idx.file(file).imports.iter().find(|i| !i.star && i.local_name() == name)?;
        let (owner, member) = imp.path.rsplit_once('.')?;
        let &c = self.by_fq.get(owner)?;
        let kind = self.p.classes[c as usize].kind;
        if matches!(kind, ClassKind::Object | ClassKind::Companion | ClassKind::Enum) {
            return Some((c, member.to_string()));
        }
        None
    }

    /// Whether a project top-level declaration of file `decl_file` is visible from `file` by name.
    fn top_visible(&self, file: u32, decl_file: u32, name: &str, private: bool) -> bool {
        if private {
            return file == decl_file;
        }
        let here = self.idx.file(file);
        let pkg = &self.idx.file(decl_file).package;
        if &here.package == pkg {
            return true;
        }
        let fq = if pkg.is_empty() { name.to_string() } else { format!("{pkg}.{name}") };
        here.imports.iter().any(|i| (!i.star && i.path == fq) || (i.star && &i.path == pkg))
    }

    /// The import alias a name stands for (`import a.b.f as g`: `g` -> `f`).
    fn real_name(&self, file: u32, name: &str) -> String {
        match self.idx.file(file).imports.iter().find(|i| !i.star && i.alias.as_deref() == Some(name)) {
            Some(i) => i.path.rsplit('.').next().unwrap_or(name).to_string(),
            None => name.to_string(),
        }
    }

    fn top_funs(&self, file: u32, name: &str, ext: Option<bool>, prop: bool) -> Vec<FunId> {
        let real = self.real_name(file, name);
        self.tops.iter().filter(|t| t.name == real && t.prop == prop && ext.map_or(true, |e| t.ext == e) && self.top_visible(file, t.file, &real, t.private)).map(|t| t.fun).collect()
    }

    fn top_global(&self, file: u32, name: &str) -> Option<&TopProp> {
        let real = self.real_name(file, name);
        let here = self.idx.file(file).package.clone();
        let mut found: Vec<&TopProp> = self.top_props.iter().filter(|t| t.name == real && self.top_visible(file, t.file, &real, t.private)).collect();
        // The same package wins over an import.
        found.sort_by_key(|t| (self.idx.file(t.file).package != here) as u8);
        found.into_iter().next()
    }

    /// Whether `pkg`'s top-level names are visible from `file` (default imports or an import).
    fn pkg_visible(&self, file: u32, pkg: &str, name: &str) -> bool {
        let here = self.idx.file(file);
        let fq = format!("{pkg}.{name}");
        here.imports.iter().any(|i| (!i.star && i.path == fq) || (i.star && i.path == pkg))
    }

    /// The package an explicit import of `name` names (`import a.b.f` -> `a.b`).
    fn explicit_pkg(&self, file: u32, name: &str) -> Option<String> {
        let imp = self.idx.file(file).imports.iter().find(|i| !i.star && i.local_name() == name)?;
        imp.path.rsplit_once('.').map(|(p, _)| p.to_string()).filter(|p| !self.foreign.contains(p))
    }

    /// The import path of `name` when it names a declaration of another module of the load.
    fn foreign_import(&self, file: u32, name: &str) -> Option<String> {
        let imp = self.idx.file(file).imports.iter().find(|i| !i.star && i.local_name() == name)?;
        let (pkg, _) = imp.path.rsplit_once('.')?;
        self.foreign.iter().any(|p| p == pkg).then(|| imp.path.clone())
    }

    /// Whether `cr` is an Analysis API host class that has a visible property row `name` in `cx`.
    fn ka_host_prop(&self, cx: &Cx, cr: ClassRef, name: &str) -> bool {
        if !matches!(
            cr,
            ClassRef::Host(
                HostClass::KaCallInfo
                    | HostClass::KaVariableAccessCall
                    | HostClass::KaFunctionCall
                    | HostClass::KaFunctionSymbol | HostClass::KaConstructorSymbol
                    | HostClass::KaVariableSignature
            )
        ) {
            return false;
        }
        let ids = self.rows.member_rows(Some(cr), name, false, None, self.gen);
        ids.iter().any(|&id| match self.rows.ext_import(id) {
            Some((pkg, _)) => self.import_level(cx.file, pkg, name).is_some(),
            None => true,
        })
    }

    /// Whether a name could be a value here (so `a.b` is not a type path).
    fn is_value_name(&self, cx: &Cx, name: &str) -> bool {
        if self.lookup_local(cx, name).is_some() {
            return true;
        }
        for (_, r) in self.receivers(cx) {
            match r.ty {
                STy::Class(ClassRef::Project(c)) => {
                    if self.class_prop(c, name).is_some() {
                        return true;
                    }
                }
                STy::Class(cr) if self.ka_host_prop(cx, cr, name) => return true,
                _ => {}
            }
        }
        if self.static_scopes(cx).iter().any(|&o| self.class_prop(o, name).is_some()) {
            return true;
        }
        self.top_global(cx.file, name).is_some() || self.member_import(cx.file, name).is_some()
    }

    /// `name` read as a value.
    fn name_read(&mut self, cx: &mut Cx, n: u32, name: &str) -> R<ExprId> {
        if let Some((v, l)) = self.lookup_local(cx, name) {
            if l.fun {
                return self.refuse(cx, n, RefusalKind::Syntax("local function as a value".into()), name);
            }
            let e = if l.delegated { Expr::DelegatedLocal(v) } else { Expr::Local(v) };
            return Ok(self.emit(cx, n, e));
        }
        if name == "field" {
            if let Some((d, fr)) = cx.frames.iter().rev().enumerate().find(|(_, fr)| fr.field.is_some()) {
                let field = fr.field.unwrap_or(0);
                return Ok(self.emit(cx, n, Expr::Field { this: ThisRef { depth: d as u16, slot: RecvSlot::Dispatch }, field }));
            }
        }
        if self.in_session(cx) && analysis::is_session_name(name) {
            return self.refuse(cx, n, RefusalKind::Typed, format!("KaSession.{name}"));
        }
        if let Some(k) = self.typed_name(cx.file, name) {
            return self.refuse(cx, n, k, name);
        }
        if name == "Unit" && self.type_name(cx.file, &[name.to_string()], cx.class(), &cx.tparams()) == TyRes::Class(ClassRef::Builtin(BuiltinClass::Unit)) {
            return Ok(self.emit(cx, n, Expr::Lit(Lit::Unit)));
        }
        // Members of the implicit receivers.
        let recvs = self.receivers(cx);
        let mut maybe: Option<ThisRef> = None;
        for (t, r) in &recvs {
            match r.ty {
                STy::Class(ClassRef::Project(c)) => {
                    if self.class_prop(c, name).is_some() {
                        if maybe.is_some() {
                            return self.refuse(cx, n, RefusalKind::StaticDispatch, name);
                        }
                        let s = self.sym(name);
                        return Ok(self.emit(cx, n, Expr::Get { recv: Recv::This(*t), name: s, safe: false }));
                    }
                    if self.p.classes[c as usize].kind == ClassKind::Enum {
                        if let Some(ord) = self.p.classes[c as usize].entries.iter().position(|e| self.p.sym(e.name) == name) {
                            return Ok(self.emit(cx, n, Expr::EnumEntry { class: c, ordinal: ord as u32 }));
                        }
                    }
                    if self.host_has(c, name, false, None) {
                        if maybe.is_some() {
                            return self.refuse(cx, n, RefusalKind::StaticDispatch, name);
                        }
                        let s = self.sym(name);
                        return Ok(self.emit(cx, n, Expr::Get { recv: Recv::This(*t), name: s, safe: false }));
                    }
                }
                STy::Class(cr) => {
                    let ka_host = matches!(
                        cr,
                        ClassRef::Host(
                            HostClass::KaCallInfo
                                | HostClass::KaVariableAccessCall
                                | HostClass::KaFunctionCall
                                | HostClass::KaFunctionSymbol | HostClass::KaConstructorSymbol
                                | HostClass::KaVariableSignature
                        )
                    );
                    let has = if ka_host { self.ka_host_prop(cx, cr, name) } else { self.lib_member(cr, name, false, None) };
                    if has {
                        if maybe.is_some() {
                            return self.refuse(cx, n, RefusalKind::StaticDispatch, name);
                        }
                        let s = self.sym(name);
                        return Ok(self.emit(cx, n, Expr::Get { recv: Recv::This(*t), name: s, safe: false }));
                    }
                }
                STy::Unknown => {
                    if maybe.is_none() && self.any_member(name, false, None) {
                        maybe = Some(*t);
                    }
                }
            }
        }
        let outer = self.name_outward(cx, n, name)?;
        match (maybe, outer) {
            (Some(_), Some(_)) => self.refuse(cx, n, RefusalKind::StaticDispatch, name),
            (Some(t), None) => {
                let s = self.sym(name);
                Ok(self.emit(cx, n, Expr::Get { recv: Recv::This(t), name: s, safe: false }))
            }
            (None, Some(e)) => Ok(e),
            (None, None) => Err(self.unknown(cx, n, name, None)),
        }
    }

    /// A name read past the receivers: objects, imports, top-level, classes, table.
    fn name_outward(&mut self, cx: &mut Cx, n: u32, name: &str) -> R<Option<ExprId>> {
        for o in self.static_scopes(cx) {
            if self.class_prop(o, name).is_some() {
                let s = self.sym(name);
                return Ok(Some(self.emit(cx, n, Expr::Get { recv: Recv::Object(o), name: s, safe: false })));
            }
            if self.p.classes[o as usize].kind == ClassKind::Enum {
                if let Some(ord) = self.p.classes[o as usize].entries.iter().position(|e| self.p.sym(e.name) == name) {
                    return Ok(Some(self.emit(cx, n, Expr::EnumEntry { class: o, ordinal: ord as u32 })));
                }
            }
        }
        // Enclosing enum classes' entries.
        let mut c = cx.class();
        while let Some(x) = c {
            if self.p.classes[x as usize].kind == ClassKind::Enum {
                if let Some(ord) = self.enum_entry_ordinal(x, name) {
                    return Ok(Some(self.emit(cx, n, Expr::EnumEntry { class: x, ordinal: ord })));
                }
            }
            c = self.p.classes[x as usize].outer;
        }
        if let Some((o, member)) = self.member_import(cx.file, name) {
            if self.p.classes[o as usize].kind == ClassKind::Enum {
                if let Some(ord) = self.enum_entry_ordinal(o, &member) {
                    return Ok(Some(self.emit(cx, n, Expr::EnumEntry { class: o, ordinal: ord })));
                }
            } else if self.class_prop(o, &member).is_some() {
                let s = self.sym(&member);
                return Ok(Some(self.emit(cx, n, Expr::Get { recv: Recv::Object(o), name: s, safe: false })));
            }
        }
        if let Some(g) = self.top_global(cx.file, name).map(|t| t.global) {
            return Ok(Some(self.emit(cx, n, Expr::Global(g))));
        }
        // A class as a value: an object, a companion through its class.
        match self.type_name(cx.file, &[name.to_string()], cx.class(), &cx.tparams()) {
            TyRes::Class(ClassRef::Project(c)) => {
                let k = self.p.classes[c as usize].kind;
                if matches!(k, ClassKind::Object | ClassKind::Companion) {
                    return Ok(Some(self.emit(cx, n, Expr::Object(c))));
                }
                if let Some(comp) = self.p.classes[c as usize].companion {
                    return Ok(Some(self.emit(cx, n, Expr::Object(comp))));
                }
            }
            TyRes::Typed(t) => return Err(self.refusal(RefusalKind::Typed, t, cx.file, n)),
            _ => {}
        }
        let file = cx.file;
        let explicit = self.explicit_pkg(file, name);
        let vis = |pkg: &str| self.pkg_visible(file, pkg, name);
        if let Some(row) = self.rows.top_level(name, None, self.gen, &vis, explicit.as_deref()) {
            return Ok(Some(self.emit(cx, n, Expr::Call { callee: Callee::Builtin(row), recv: Recv::None, safe: false, args: Box::new([]), type_args: Box::new([]) })));
        }
        Ok(None)
    }

    fn enum_entry_ordinal(&self, c: ClassId, name: &str) -> Option<u32> {
        // Entries are lowered with the class; before that, read them from the source.
        let (file, node) = (self.cm[c as usize].file, self.cm[c as usize].node);
        let f = self.kt(file);
        let body = f.tree.child(node, K::ClassBody)?;
        f.tree.children(body).filter(|&m| f.tree.k(m) == K::EnumEntry).position(|m| f.name(m) == Some(name.as_bytes())).map(|p| p as u32)
    }

    /// Names that are type resolution wherever they appear. `analyze` is the Analysis API's
    /// `analyze(element) { … }` unless the module declares an `analyze` of its own and the file
    /// imports no `analyze` from elsewhere (nor the Analysis API's package with a star): then
    /// the name resolves like any other (`analyzer.analyze(function)` on a project class), and
    /// one that reaches nothing of the project is still refused `typed` (`known_refusal`).
    fn typed_name(&self, file: u32, name: &str) -> Option<RefusalKind> {
        match name {
            "bindingContext" | "compilerResources" | "BindingContext" => Some(RefusalKind::Typed),
            "analyze" if self.analysis_api_analyze(file) => None,
            "analyze" if !self.project_declares(name) || self.imports_foreign(file, name, "org.jetbrains.kotlin.analysis") => Some(RefusalKind::Typed),
            _ => None,
        }
    }

    /// Whether `analyze` in a file is the Analysis API's, which `detekt/analysis.rs` supports in
    /// 2.x: imported explicitly or with its package's star, and the module declaring no
    /// `analyze` of its own.
    fn analysis_api_analyze(&self, file: u32) -> bool {
        let pkg = analysis::ANALYSIS_PKG;
        self.gen == ApiGen::V2 && !self.project_declares("analyze") && self.idx.file(file).imports.iter().any(|i| if i.star { i.path == pkg } else { i.path == format!("{pkg}.analyze") && i.local_name() == "analyze" })
    }

    /// Whether an analysis session is an implicit receiver here (in `analyze { }`, or a
    /// function or lambda with a `KaSession` receiver).
    fn in_session(&self, cx: &Cx) -> bool {
        self.receivers(cx).iter().any(|(_, r)| r.ty == STy::Class(ClassRef::Host(HostClass::KaSession)))
    }

    /// A member read (`call: false`) or call of `name` on a receiver of static class `sty`,
    /// where the Analysis API may bind it: a row of the session (`Callee::Builtin`, with the
    /// receiver as its receiver), a refusal (`typed`: any other member of the session, a member of
    /// a `KaType` or `KaSession`, or a session name on a receiver whose class is not known), or
    /// `None` to resolve it as any other member.
    fn session_member(&mut self, cx: &Cx, n: u32, sty: STy, name: &str, call: bool, argc: usize) -> R<Option<RowId>> {
        // A call info, a variable access, a function call, its symbol or a signature of its
        // mapping (`resolveToCall()`'s): its rows are members (`argumentMapping`,
        // `valueParameters`, a signature's `name` and `symbol`) or top-level extensions of the
        // resolution package (`successfulVariableAccessCall()`, `singleFunctionCallOrNull()`, a
        // call's `symbol`), which Kotlin sees only where the file imports them; any other member
        // is refused, named.
        if let STy::Class(c @ ClassRef::Host(HostClass::KaCallInfo | HostClass::KaVariableAccessCall | HostClass::KaFunctionCall | HostClass::KaFunctionSymbol | HostClass::KaConstructorSymbol | HostClass::KaVariableSignature)) = sty {
            let ids = self.rows.member_rows(Some(c), name, call, call.then_some(argc), self.gen);
            let seen = ids.iter().any(|&id| match self.rows.ext_import(id) {
                Some((pkg, _)) => self.import_level(cx.file, pkg, name).is_some(),
                None => true,
            });
            if seen {
                return Ok(None);
            }
            // A project extension on this Analysis API type (e.g. `private fun KaFunctionCall<*>.isAllowed()`):
            // let `member_call_target` / `qualified` resolve it as a project extension.
            let exts = self.exts_in_scope(cx, name, argc, !call);
            if exts.iter().any(|&f| self.p.funs[f as usize].receiver.is_some_and(|r| self.is_sub(c, r.class))) {
                return Ok(None);
            }
            let shown = format!("{}.{name}{}", admit::class_name(c), if call { "(…)" } else { "" });
            return self.refuse(cx, n, RefusalKind::Typed, shown);
        }
        let ka = matches!(sty, STy::Class(ClassRef::Host(HostClass::KaType | HostClass::KaSession)));
        let session = self.in_session(cx);
        if !ka && !(session && analysis::is_session_name(name)) {
            return Ok(None);
        }
        let shown = || if call { format!("KaSession.{name}(…)") } else { format!("KaSession.{name}") };
        if !session {
            return self.refuse(cx, n, RefusalKind::Typed, format!("{} outside an analysis session", shown()));
        }
        let STy::Class(c) = sty else { return self.refuse(cx, n, RefusalKind::Typed, shown()) };
        // A member of the receiver's own class wins over the session's extension.
        if !ka {
            let member = match c {
                ClassRef::Project(k) => (if call { !self.class_funs(k, name, false).is_empty() } else { self.class_prop(k, name).is_some() }) || self.host_has(k, name, call, if call { Some(argc) } else { None }),
                _ => self.rows.has_member(Some(c), name, call, if call { Some(argc) } else { None }, self.gen),
            };
            if member {
                return Ok(None);
            }
        }
        match self.rows.session_member(c, name, call, argc, self.gen) {
            Some(row) => Ok(Some(row)),
            None => self.refuse(cx, n, RefusalKind::Typed, shown()),
        }
    }

    /// Whether a file imports `name` from outside the module (an explicit import of a
    /// declaration the module does not have), or star-imports a package under `lib`.
    fn imports_foreign(&self, file: u32, name: &str, lib: &str) -> bool {
        let project = |path: &str| {
            let Some((pkg, simple)) = path.rsplit_once('.') else { return false };
            let in_pkg = |f: u32| self.idx.file(f).package == pkg;
            self.tops.iter().any(|t| t.name == simple && in_pkg(t.file)) || self.top_props.iter().any(|t| t.name == simple && in_pkg(t.file))
        };
        self.idx.file(file).imports.iter().any(|i| if i.star { i.path == lib || i.path.starts_with(&format!("{lib}.")) } else { i.local_name() == name && !project(&i.path) })
    }

    /// Whether a library class has a member of a name (a row; with `Rows::assumed`, any lower-case
    /// name no project declaration or default-imported function has).
    fn lib_member(&self, cr: ClassRef, name: &str, call: bool, argc: Option<usize>) -> bool {
        if self.rows.has_member(Some(cr), name, call, argc, self.gen) {
            return true;
        }
        self.rows.assumed()
            && matches!(cr, ClassRef::Psi(_) | ClassRef::Builtin(_))
            && name.starts_with(|c: char| c.is_ascii_lowercase())
            && admit::known_refusal(name).is_none()
            && !admit::known_top(name)
            && !self.project_declares(name)
    }

    /// Whether some library class has a member of a name (a receiver of unknown class).
    fn any_member(&self, name: &str, call: bool, argc: Option<usize>) -> bool {
        if self.rows.has_member(None, name, call, argc, self.gen) {
            return true;
        }
        self.rows.assumed() && name.starts_with(|c: char| c.is_ascii_lowercase()) && admit::known_refusal(name).is_none() && !admit::known_top(name) && !self.project_declares(name)
    }

    /// Whether the module declares a function or property of a name anywhere.
    fn project_declares(&self, name: &str) -> bool {
        self.tops.iter().any(|t| t.name == name) || self.top_props.iter().any(|t| t.name == name) || self.cm.iter().any(|m| m.funs.iter().any(|(n, _)| n == name) || m.props.iter().any(|(n, _, _)| n == name))
    }

    /// Whether a project class has a member of a name through a row: of its host bases, or of
    /// `Any` (`javaClass`, `toString`).
    fn host_has(&self, c: ClassId, name: &str, call: bool, argc: Option<usize>) -> bool {
        let any = ClassRef::Builtin(BuiltinClass::Any);
        // An extension row that must be imported (`dev.detekt.psi.isOverride`, on
        // `KtModifierListOwner`) is not a member: it applies only where the class is its receiver's.
        let applies = |h: ClassRef| {
            let ids = self.rows.member_rows(Some(h), name, call, argc, self.gen);
            ids.is_empty() || ids.into_iter().any(|id| self.rows.ext_import(id).map_or(true, |(_, rc)| self.is_sub(ClassRef::Project(c), rc)))
        };
        self.cm[c as usize].host_bases.iter().map(|&h| ClassRef::Host(h)).chain(std::iter::once(any)).any(|h| self.rows.has_member(Some(h), name, call, argc, self.gen) && applies(h))
    }

    /// The refusal of a library constructor no row has.
    fn unknown_ctor(&self, cx: &Cx, n: u32, name: &str) -> Refusal {
        if let Some(fq) = self.foreign_import(cx.file, name) {
            return self.refusal(RefusalKind::UnknownClass(fq), format!("{name}(…) (another module)"), cx.file, n);
        }
        if let Some(k) = admit::known_refusal(name) {
            return self.refusal(k, name, cx.file, n);
        }
        self.refusal(RefusalKind::UnknownMember(format!("{name}()")), format!("{name}(…)"), cx.file, n)
    }

    /// The refusal of a name nothing declares.
    fn unknown(&self, cx: &Cx, n: u32, name: &str, owner: Option<&str>) -> Refusal {
        if self.bad_names.iter().any(|b| b == name) {
            return self.refusal(RefusalKind::SyntaxError, name, cx.file, n);
        }
        if owner.is_none() {
            if let Some(fq) = self.foreign_import(cx.file, name) {
                let kind = if name.starts_with(|c: char| c.is_ascii_uppercase()) { RefusalKind::UnknownClass(fq) } else { RefusalKind::UnknownMember(fq) };
                return self.refusal(kind, format!("{name} (another module)"), cx.file, n);
            }
        }
        if let Some(k) = admit::known_refusal(name) {
            return self.refusal(k, name, cx.file, n);
        }
        let shown = match owner {
            Some(o) => format!("{o}.{name}"),
            None => name.to_string(),
        };
        self.refusal(RefusalKind::UnknownMember(shown.clone()), shown, cx.file, n)
    }

    // --- Calls --------------------------------------------------------------------------------

    /// `f(args)` (`recv`: the explicit receiver of `x.f(args)` / `x?.f(args)`, lowered).
    fn call(&mut self, cx: &mut Cx, n: u32, recv: Option<(Recv, bool, STy)>) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let ca = call_args(&f, n);
        if let Some(&(_, _, _, a)) = ca.args.iter().find(|a| a.2) {
            return self.syntax(cx, a, "spread argument");
        }
        let Some(callee) = tree.first_child(n) else { return self.syntax(cx, n, "call") };
        let argc = ca.args.len() + ca.lambdas.len();
        let named: Vec<String> = ca.args.iter().filter_map(|a| a.0.clone()).collect();
        let (target, name) = if tree.k(callee) == K::NameRef {
            let name = f.text_str(callee).trim_matches('`').to_string();
            let t = match &recv {
                None => self.bare_call_target(cx, callee, &name, argc, &named)?,
                Some((r, _, sty)) => self.member_call_target(cx, callee, r.clone(), *sty, &name, argc)?,
            };
            let t = match t {
                Target::PropInvoke { recv, name: prop } => {
                    let s = self.sym(&prop);
                    Target::Invoke(self.emit(cx, callee, Expr::Get { recv, name: s, safe: false }))
                }
                t => t,
            };
            (t, name)
        } else {
            if recv.is_some() {
                return self.syntax(cx, n, "call of a qualified expression");
            }
            let e = self.expr(cx, callee)?;
            (Target::Invoke(e), String::new())
        };
        if let Some(k) = self.typed_name(cx.file, &name) {
            return self.refuse(cx, callee, k, name);
        }
        // Lambdas with a receiver.
        let has_recv = recv.is_some();
        let lambda_recv: Option<STy> = match &target {
            Target::Fun { fun, .. } => self.fun_lambda_receiver(*fun),
            Target::Ext { funs, .. } => funs.first().and_then(|&f| self.fun_lambda_receiver(f)),
            Target::Ctor(_) | Target::Invoke(_) | Target::PropInvoke { .. } => None,
            Target::Method { .. } | Target::Builtin { .. } => receiver_lambda_fn(&name, has_recv),
        };
        // Whether a lambda without a parameter list gets the implicit `it`.
        let it_param = match &target {
            Target::Fun { fun, .. } => self.fun_lambda_arity(*fun).map_or(true, |n| n == 1),
            Target::Ext { funs, .. } => funs.first().and_then(|&f| self.fun_lambda_arity(f)).map_or(true, |n| n == 1),
            Target::Ctor(_) | Target::Invoke(_) | Target::PropInvoke { .. } => true,
            Target::Method { .. } | Target::Builtin { .. } => !NO_IT.contains(&name.as_str()),
        };
        // The last lambda's parameter types, where the receiver's type proves them.
        let lambda_tys = match (&target, &recv) {
            (Target::Method { .. } | Target::Builtin { .. }, Some((r, _, _))) if lambda_recv.is_none() => {
                let rt = self.recv_ety(cx, r);
                self.lambda_param_tys(rt, &name)
            }
            _ => None,
        };
        let mut args = Vec::new();
        for (i, (aname, e, _, _)) in ca.args.iter().enumerate() {
            let last = i + 1 == ca.args.len() && ca.lambdas.is_empty();
            let (inner, label) = unlabel(&f, *e);
            let value = if tree.k(inner) == K::Lambda {
                let r = if last { lambda_recv } else { None };
                self.lambda_params = if last { lambda_tys.clone() } else { None };
                self.lambda(cx, inner, label.or_else(|| Some(name.clone()).filter(|n| !n.is_empty())), r, it_param && r.is_none())?
            } else {
                self.expr(cx, *e)?
            };
            let aname = aname.as_ref().map(|s| self.sym(s));
            args.push(Arg { name: aname, value, spread: false });
        }
        for (i, (l, label)) in ca.lambdas.iter().enumerate() {
            let last = i + 1 == ca.lambdas.len();
            if tree.k(*l) != K::Lambda {
                return self.syntax(cx, *l, "trailing argument");
            }
            let r = if last { lambda_recv } else { None };
            self.lambda_params = if last { lambda_tys.clone() } else { None };
            let value = self.lambda(cx, *l, label.clone().or_else(|| Some(name.clone()).filter(|n| !n.is_empty())), r, it_param && r.is_none())?;
            args.push(Arg { name: None, value, spread: false });
        }
        let mut type_args = Vec::new();
        for t in &ca.type_args {
            let Some(tref) = tree.child(*t, K::TypeReference) else {
                // `<*>`
                continue;
            };
            match self.type_ref(cx.file, tref, cx.class(), &cx.tparams()) {
                (TyRes::Class(c), _) => type_args.push(Ty { class: c, nullable: tree.descendants(tref).any(|d| tree.k(d) == K::NullableType) }),
                (TyRes::Param, w) => {
                    // A project function's type parameter is erased; a builtin's reified one is not.
                    if matches!(target, Target::Builtin { .. } | Target::Method { .. }) {
                        return self.refuse(cx, *t, RefusalKind::Syntax("reified type parameter".into()), w);
                    }
                }
                (res, w) => {
                    if matches!(target, Target::Builtin { .. } | Target::Method { .. }) || matches!(res, TyRes::Typed(_)) {
                        return Err(self.type_refusal(&res, &w, cx.file, tref));
                    }
                }
            }
        }
        let safe = recv.as_ref().is_some_and(|r| r.1);
        let (callee, recv) = match target {
            Target::Invoke(e) => (Callee::Invoke, Recv::Expr(e)),
            Target::PropInvoke { recv, name } => {
                let s = self.sym(&name);
                let e = self.emit(cx, n, Expr::Get { recv, name: s, safe: false });
                (Callee::Invoke, Recv::Expr(e))
            }
            Target::Fun { fun, recv } => (Callee::Fun(fun), recv),
            Target::Method { recv, name } => {
                let s = self.sym(&name);
                (Callee::Method(s), recv)
            }
            Target::Ext { funs, recv } => (Callee::Ext(funs.into_boxed_slice()), recv),
            Target::Ctor(c) => (Callee::Ctor(c), Recv::None),
            Target::Builtin { row, recv } => (Callee::Builtin(row), recv),
        };
        Ok(self.emit(cx, n, Expr::Call { callee, recv, safe, args: args.into_boxed_slice(), type_args: type_args.into_boxed_slice() }))
    }

    /// The number of parameters of a project function's last parameter when it is a function type
    /// (`block: (X) -> Unit`: 1).
    fn fun_lambda_arity(&self, fun: FunId) -> Option<usize> {
        let (file, node) = *self.fun_nodes.get(&fun)?;
        let f = self.kt(file);
        let tree = f.tree;
        let list = tree.child(node, K::ValueParameterList)?;
        let last = tree.children(list).filter(|&p| tree.k(p) == K::ValueParameter).last()?;
        let tref = tree.child(last, K::TypeReference)?;
        let ft = tree.descendants(tref).find(|&d| tree.k(d) == K::FunctionType)?;
        if tree.child(ft, K::FunctionTypeReceiver).is_some() {
            return Some(0);
        }
        let params = tree.child(ft, K::ValueParameterList)?;
        Some(tree.children(params).filter(|&p| tree.k(p) == K::ValueParameter).count())
    }

    /// The receiver type of a project function's last parameter when it is a function type with a
    /// receiver (`block: X.() -> Unit`).
    fn fun_lambda_receiver(&self, fun: FunId) -> Option<STy> {
        let (file, node) = *self.fun_nodes.get(&fun)?;
        let f = self.kt(file);
        let tree = f.tree;
        let list = tree.child(node, K::ValueParameterList)?;
        let last = tree.children(list).filter(|&p| tree.k(p) == K::ValueParameter).last()?;
        let tref = tree.child(last, K::TypeReference)?;
        let ft = tree.descendants(tref).find(|&d| tree.k(d) == K::FunctionType)?;
        let recv = tree.child(ft, K::FunctionTypeReceiver)?;
        let rt = tree.child(recv, K::TypeReference)?;
        Some(match self.type_ref(file, rt, None, &[]).0 {
            TyRes::Class(c) => STy::Class(c),
            _ => STy::Unknown,
        })
    }

    /// The declared parameter types of a project function, as written.
    fn fun_signature(&self, fun: FunId) -> Option<Vec<String>> {
        let (file, node) = *self.fun_nodes.get(&fun)?;
        let f = self.kt(file);
        let tree = f.tree;
        let list = tree.child(node, K::ValueParameterList)?;
        Some(tree.children(list).filter(|&p| tree.k(p) == K::ValueParameter).map(|p| tree.child(p, K::TypeReference).map(|t| f.text_str(t).split_whitespace().collect::<String>()).unwrap_or_default()).collect())
    }

    /// Kotlin picks among same-name, same-arity functions by the declared types of the arguments,
    /// which the lowering does not see: whether the candidates of a call declare different
    /// parameter types (an override repeats its base's). Such a call is made by name, and the
    /// evaluator picks the candidate by the run-time classes of the arguments (`find_overload`).
    fn overloaded(&self, funs: &[FunId]) -> bool {
        let Some(&first) = funs.first() else { return false };
        let sig = self.fun_signature(first);
        funs.iter().skip(1).any(|&f| sig.is_none() || self.fun_signature(f) != sig)
    }

    fn bare_call_target(&mut self, cx: &mut Cx, n: u32, name: &str, argc: usize, named: &[String]) -> R<Target> {
        if let Some((v, l)) = self.lookup_local(cx, name) {
            // Kotlin calls a local only when it is invocable: a local of a class with no `invoke`
            // (a rule's `config: Config` parameter beside `dev.detekt.api.config(…)`) is skipped
            // and the name resolves outward.
            let invocable = match l.ty {
                _ if l.fun => true,
                STy::Class(ClassRef::Builtin(BuiltinClass::Function)) => true,
                STy::Class(ClassRef::Project(c)) => !self.class_funs(c, "invoke", false).is_empty(),
                STy::Class(cr) => self.lib_member(cr, "invoke", true, Some(argc)),
                STy::Unknown => true,
            };
            if invocable {
                let e = self.emit(cx, n, Expr::Local(v));
                return Ok(Target::Invoke(e));
            }
        }
        if self.in_session(cx) && analysis::is_session_name(name) {
            return self.refuse(cx, n, RefusalKind::Typed, format!("KaSession.{name}(…)"));
        }
        if let Some(k) = self.typed_name(cx.file, name) {
            return self.refuse(cx, n, k, name);
        }
        let recvs = self.receivers(cx);
        let mut maybe: Option<ThisRef> = None;
        let mut found: Option<Target> = None;
        for (t, r) in &recvs {
            let hit = match r.ty {
                STy::Class(ClassRef::Project(c)) => self.project_member_call(c, *t, name, argc, named),
                STy::Class(cr) => {
                    let mut hit = self.lib_member(cr, name, true, Some(argc));
                    // Only extension rows that must be imported (`dev.detekt.psi.isOverride`),
                    // beside a project extension of the name: one the file does not import is
                    // not seen; one it does competes by scope level, which is not modelled here.
                    if hit && self.rows.has_member(Some(cr), name, true, Some(argc), self.gen) {
                        let (member, gated) = self.lib_rows(cx.file, Some(cr), name, true, Some(argc));
                        if !member && !self.exts_in_scope(cx, name, argc, false).is_empty() {
                            if !gated.is_empty() {
                                return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
                            }
                            hit = false;
                        }
                    }
                    hit.then(|| Target::Method { recv: Recv::This(*t), name: name.to_string() })
                }
                STy::Unknown => {
                    if maybe.is_none() && self.any_member(name, true, Some(argc)) {
                        maybe = Some(*t);
                    }
                    None
                }
            };
            if let Some(h) = hit {
                if maybe.is_some() {
                    return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
                }
                found = Some(h);
                break;
            }
        }
        if let Some(t) = found {
            return Ok(t);
        }
        let outer = self.call_outward(cx, n, name, argc, &recvs)?;
        match (maybe, outer) {
            (Some(_), Some(_)) => self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)")),
            (Some(t), None) => Ok(Target::Method { recv: Recv::This(t), name: name.to_string() }),
            (None, Some(t)) => Ok(t),
            (None, None) => Err(self.unknown(cx, n, name, None)),
        }
    }

    /// A member of a project class called without a receiver: its functions (most derived
    /// declaration statically when nothing overrides it), a property holding a function, the host
    /// base's members.
    fn project_member_call(&self, c: ClassId, t: ThisRef, name: &str, argc: usize, named: &[String]) -> Option<Target> {
        let funs: Vec<FunId> = self.class_funs(c, name, false).into_iter().filter(|&f| self.takes(f, argc, named)).collect();
        if let Some(&first) = funs.first() {
            // The host base's member of the name (`report(Finding)` beside a rule's own
            // `report(KtExpression)`) is another candidate Kotlin chooses by the argument's type.
            if self.overloaded(&funs) || self.cm[c as usize].host_bases.iter().any(|&h| self.rows.has_member(Some(ClassRef::Host(h)), name, true, Some(argc), self.gen)) {
                return Some(Target::Method { recv: Recv::This(t), name: name.to_string() });
            }
            return Some(self.member_target(first, Recv::This(t), name));
        }
        if self.class_prop(c, name).is_some() {
            return Some(Target::PropInvoke { recv: Recv::This(t), name: name.to_string() });
        }
        let host = self.cm[c as usize].host_bases.clone();
        if self.host_has(c, name, true, Some(argc)) {
            return Some(Target::Method { recv: Recv::This(t), name: name.to_string() });
        }
        if host.iter().any(|h| matches!(h, HostClass::Rule | HostClass::BaseRule | HostClass::Visitor)) && visit::by_name(self.gen, name).is_some() {
            return Some(Target::Method { recv: Recv::This(t), name: name.to_string() });
        }
        None
    }

    /// A call of a project member: static when no subclass can override it (private, final, or
    /// no project override), virtual otherwise.
    fn member_target(&self, fun: FunId, recv: Recv, name: &str) -> Target {
        let fm = &self.p.funs[fun as usize];
        let owner = fm.owner;
        let interface = owner.is_some_and(|o| self.p.classes[o as usize].kind == ClassKind::Interface);
        let overridable = fm.mods.open || fm.mods.abstract_ || fm.mods.override_ || interface;
        // Some project subclass of the owner declares a member of that name.
        let overridden = owner.is_some_and(|o| (0..self.cm.len() as ClassId).any(|k| k != o && self.all_supers(k).contains(&o) && self.cm[k as usize].funs.iter().any(|(n, _)| n == name)));
        let has_body = self.fun_nodes.get(&fun).is_some_and(|&(file, node)| {
            let f = self.kt(file);
            f.tree.children(node).any(|c| is_expr_kind(f.tree.k(c)))
        });
        if fm.mods.private || !overridable || (!overridden && has_body) {
            return Target::Fun { fun, recv };
        }
        Target::Method { recv, name: name.to_string() }
    }

    /// A call past the receivers: objects and companions, imported object members, project
    /// top-level functions and extensions, constructors, top-level rows.
    fn call_outward(&mut self, cx: &mut Cx, n: u32, name: &str, argc: usize, recvs: &[(ThisRef, RecvV)]) -> R<Option<Target>> {
        for o in self.static_scopes(cx) {
            let funs: Vec<FunId> = self.class_funs(o, name, false).into_iter().filter(|&f| self.takes(f, argc, &[])).collect();
            if let Some(&fun) = funs.first() {
                if self.overloaded(&funs) {
                    return Ok(Some(Target::Method { recv: Recv::Object(o), name: name.to_string() }));
                }
                return Ok(Some(self.member_target(fun, Recv::Object(o), name)));
            }
        }
        if let Some((o, member)) = self.member_import(cx.file, name) {
            let funs: Vec<FunId> = self.class_funs(o, &member, false).into_iter().filter(|&f| self.takes(f, argc, &[])).collect();
            if let Some(&fun) = funs.first() {
                if self.overloaded(&funs) {
                    return Ok(Some(Target::Method { recv: Recv::Object(o), name: member.clone() }));
                }
                return Ok(Some(self.member_target(fun, Recv::Object(o), &member)));
            }
        }
        let tops: Vec<FunId> = self.top_funs(cx.file, name, Some(false), false).into_iter().filter(|&f| self.takes(f, argc, &[])).collect();
        if tops.len() > 1 {
            return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
        }
        if let Some(&fun) = tops.first() {
            return Ok(Some(Target::Fun { fun, recv: Recv::None }));
        }
        // Extensions on an implicit receiver.
        let mut exts: Vec<FunId> = self.top_funs(cx.file, name, Some(true), false).into_iter().filter(|&f| self.takes(f, argc, &[])).collect();
        for (_, r) in recvs {
            if let STy::Class(ClassRef::Project(c)) = r.ty {
                exts.extend(self.class_funs(c, name, true).into_iter().filter(|&f| self.takes(f, argc, &[])));
            }
        }
        for o in self.static_scopes(cx) {
            exts.extend(self.class_funs(o, name, true).into_iter().filter(|&f| self.takes(f, argc, &[])));
        }
        if let Some((o, member)) = self.member_import(cx.file, name) {
            exts.extend(self.class_funs(o, &member, true).into_iter().filter(|&f| self.takes(f, argc, &[])));
        }
        if !exts.is_empty() {
            return self.implicit_ext(cx, n, name, exts, recvs).map(Some);
        }
        // Constructors.
        match self.type_name(cx.file, &[name.to_string()], cx.class(), &cx.tparams()) {
            TyRes::Class(ClassRef::Project(c)) => return self.project_ctor(cx, n, c).map(Some),
            TyRes::Class(cr) => {
                return match self.rows.constructor(cr, argc, self.gen) {
                    Some(row) => Ok(Some(Target::Builtin { row, recv: Recv::None })),
                    None => Err(self.unknown_ctor(cx, n, name)),
                };
            }
            TyRes::Typed(t) => return Err(self.refusal(RefusalKind::Typed, t, cx.file, n)),
            TyRes::Mutation(t) => return Err(self.refusal(RefusalKind::PsiMutation, t, cx.file, n)),
            _ => {}
        }
        let file = cx.file;
        let explicit = self.explicit_pkg(file, name);
        let vis = |pkg: &str| self.pkg_visible(file, pkg, name);
        if let Some(row) = self.rows.top_level(name, Some(argc), self.gen, &vis, explicit.as_deref()) {
            return Ok(Some(Target::Builtin { row, recv: Recv::None }));
        }
        Ok(None)
    }

    fn project_ctor(&self, cx: &Cx, n: u32, c: ClassId) -> R<Target> {
        let cl = &self.p.classes[c as usize];
        match cl.kind {
            ClassKind::Class if !cl.mods.abstract_ && !cl.sealed => Ok(Target::Ctor(c)),
            _ => self.syntax(cx, n, "constructor of an abstract class, interface, object or enum"),
        }
    }

    /// A project extension called without a receiver: on the innermost implicit receiver its
    /// receiver type fits. A receiver of unknown class before one that fits is `static-dispatch`.
    fn implicit_ext(&mut self, cx: &mut Cx, n: u32, name: &str, exts: Vec<FunId>, recvs: &[(ThisRef, RecvV)]) -> R<Target> {
        let exts = self.order_exts(cx, n, name, exts, None)?;
        for (t, r) in recvs {
            let fits = exts.iter().map(|&f| self.p.funs[f as usize].receiver.map(|rt| rt.class)).any(|rt| match (r.ty, rt) {
                (_, None) => false,
                // `when (this) { is KtX -> extOfKtX() }`: a smart cast; the evaluator picks by the
                // run-time class.
                (STy::Class(c), Some(rt)) => self.is_sub(c, rt) || self.is_sub(rt, c),
                (STy::Unknown, Some(_)) => true,
            });
            if !fits {
                continue;
            }
            if r.ty == STy::Unknown && recvs.len() > 1 {
                return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
            }
            let e = self.emit(cx, n, Expr::This(*t));
            return Ok(Target::Ext { funs: exts, recv: Recv::Expr(e) });
        }
        self.syntax(cx, n, "extension call without a receiver")
    }

    /// Extension candidates, most specific receiver first; two on overlapping receiver types
    /// neither of which is more specific, or equal ones, are `static-dispatch`.
    ///
    /// With `recv`, the receiver's static class where lowering proves it (a PSI or project
    /// class: every value is null or an instance of a subclass), Kotlin's choice is made among
    /// the candidates whose receiver type is a supertype of it, and the evaluator's among those
    /// the run-time value is an instance of. A candidate on a class no subclass of `recv` can
    /// be is chosen by neither and is dropped. The rest must all be supertypes of `recv` (one on
    /// a subtype could be picked at run time where Kotlin would not), on non-null receivers and
    /// in a chain: Kotlin then picks the most specific, and the evaluator, trying the most
    /// specific first, picks it too (the value is an instance of every one).
    fn order_exts(&self, cx: &Cx, n: u32, name: &str, mut exts: Vec<FunId>, recv: Option<ClassRef>) -> R<Vec<FunId>> {
        exts.dedup();
        let rt = |f: FunId| self.p.funs[f as usize].receiver.map(|r| r.class).unwrap_or(ClassRef::Builtin(BuiltinClass::Any));
        if let Some(s @ (ClassRef::Psi(_) | ClassRef::Project(_))) = recv {
            if exts.len() > 1 {
                let unknown = |f: FunId| matches!(rt(f), ClassRef::Builtin(BuiltinClass::Nothing));
                if exts.iter().any(|&f| unknown(f)) {
                    return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
                }
                exts.retain(|&f| self.may_overlap(s, rt(f)));
                let nullable = |f: FunId| self.p.funs[f as usize].receiver.map_or(true, |r| r.nullable);
                let fits = exts.iter().all(|&f| self.is_sub(s, rt(f)) && (exts.len() == 1 || !nullable(f)));
                let chain = exts.iter().enumerate().all(|(i, &a)| exts[i + 1..].iter().all(|&b| rt(a) != rt(b) && (self.is_sub(rt(a), rt(b)) || self.is_sub(rt(b), rt(a)))));
                if exts.is_empty() || !fits || !chain {
                    return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
                }
                exts.sort_by(|&x, &y| if self.is_sub(rt(x), rt(y)) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater });
                return Ok(exts);
            }
        }
        for i in 0..exts.len() {
            for j in i + 1..exts.len() {
                let (a, b) = (rt(exts[i]), rt(exts[j]));
                if a == b || self.may_overlap(a, b) && !self.is_sub(a, b) && !self.is_sub(b, a) {
                    return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
                }
                if self.may_overlap(a, b) {
                    // Related: Kotlin picks by the static type, the evaluator by the run-time
                    // class. They agree only when the value's static type is the run-time one.
                    return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("{name}(…)"));
                }
            }
        }
        exts.sort_by(|&x, &y| {
            if self.is_sub(rt(x), rt(y)) {
                std::cmp::Ordering::Less
            } else if self.is_sub(rt(y), rt(x)) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        Ok(exts)
    }

    /// Whether an implicit receiver here is of unknown class and some project class declares a
    /// member extension (function or property) of `name`.
    fn member_ext_of_unknown_receiver(&self, cx: &Cx, name: &str) -> bool {
        self.receivers(cx).iter().any(|(_, r)| matches!(r.ty, STy::Unknown)) && self.cm.iter().any(|m| m.funs.iter().any(|(fname, f)| fname == name && self.p.funs[*f as usize].receiver.is_some()))
    }

    /// `x.f(args)`.
    fn member_call_target(&mut self, cx: &mut Cx, n: u32, recv: Recv, sty: STy, name: &str, argc: usize) -> R<Target> {
        // `x.let { … }` calls a local, a parameter or a project property named `let` (of an
        // extension function type), a project function of that name, or what an import names
        // `let`, before the standard library's: its own result, which the evaluator's `let` (and
        // `orEmpty()` on a null of it) does not know.
        if name == "let" && (self.lookup_local(cx, name).is_some() || self.project_declares(name) || self.idx.file(cx.file).imports.iter().any(|i| !i.star && i.local_name() == name && i.path != "kotlin.let")) {
            return self.refuse(cx, n, RefusalKind::StaticDispatch, format!(".{name}(…)"));
        }
        // So for any name: a local, a parameter or a property in scope of an extension function
        // type (`val map: List<String>.((String) -> String) -> Int`), or an import aliased to the
        // name, is called before a library or top-level extension; only a member of the
        // receiver's own class comes first.
        if self.shadows_ext(cx, name) && !self.receiver_member_wins(sty, name, argc) {
            return self.refuse(cx, n, RefusalKind::StaticDispatch, format!(".{name}(…)"));
        }
        // A project class's own member.
        if let STy::Class(ClassRef::Project(c)) = sty {
            let funs: Vec<FunId> = self.class_funs(c, name, false).into_iter().filter(|&f| self.takes(f, argc, &[])).collect();
            if let Some(&fun) = funs.first() {
                if self.overloaded(&funs) {
                    return Ok(Target::Method { recv, name: name.to_string() });
                }
                return Ok(self.member_target(fun, recv, name));
            }
            if self.class_prop(c, name).is_some() {
                return Ok(Target::PropInvoke { recv, name: name.to_string() });
            }
        }
        if let Some(row) = self.session_member(cx, n, sty, name, true, argc)? {
            return Ok(Target::Builtin { row, recv });
        }
        // A member extension of an implicit receiver of unknown class (`with(obj) { x.f() }`)
        // beats a top-level extension or a library member Kotlin would otherwise take: where a
        // project class declares one of the name, it could be that receiver's.
        if self.member_ext_of_unknown_receiver(cx, name) {
            return self.refuse(cx, n, RefusalKind::StaticDispatch, format!(".{name}(…)"));
        }
        let exts = self.exts_in_scope(cx, name, argc, false);
        if !exts.is_empty() {
            // A member of the same name could win where the receiver has one.
            let (member_rows, gated) = self.lib_rows(cx.file, match sty {
                STy::Class(c) => Some(c),
                STy::Unknown => None,
            }, name, true, Some(argc));
            let member_project = match sty {
                STy::Class(ClassRef::Project(c)) => !self.class_funs(c, name, false).is_empty(),
                STy::Class(_) => false,
                STy::Unknown => self.cm.iter().any(|m| m.funs.iter().any(|(fname, f)| fname == name && self.p.funs[*f as usize].receiver.is_none() && self.takes(*f, argc, &[]))),
            };
            if member_rows || member_project {
                return self.refuse(cx, n, RefusalKind::StaticDispatch, format!(".{name}(…)"));
            }
            // An imported extension row of the name (`dev.detekt.psi.isOverride`).
            if !gated.is_empty() {
                let level = self.ext_scope_level(cx, name, argc, false);
                if self.row_or_project_ext(cx, n, format!(".{name}(…)"), &gated, level, sty, &exts)? {
                    return Ok(Target::Method { recv, name: name.to_string() });
                }
            }
            let exts = self.order_exts(cx, n, name, exts, match sty { STy::Class(c) => Some(c), STy::Unknown => None })?;
            return Ok(Target::Ext { funs: exts, recv });
        }
        Ok(Target::Method { recv, name: name.to_string() })
    }

    /// Whether something in scope that Kotlin calls before an extension of `name` (and after the
    /// receiver's own members) could take `x.name(…)`: a local or parameter that may hold an
    /// extension function (an outer one too: an inner one of another type is no candidate and
    /// Kotlin looks further out), such a property of an implicit receiver, a companion or an
    /// enclosing object, or a top-level one; a top-level extension property of the name (whose
    /// value could be invoked); or an import aliased to the name.
    fn shadows_ext(&self, cx: &Cx, name: &str) -> bool {
        if cx.frames.iter().flat_map(|fr| &fr.locals).any(|l| l.name == name && l.recv_fn) {
            return true;
        }
        // A property, or a member extension property (whose value is invoked), of a class.
        let class_has = |c: ClassId| {
            self.class_prop(c, name).is_some_and(|(owner, _)| self.prop_recv_fn(owner, name)) || self.class_funs(c, name, true).into_iter().any(|f| self.p.funs[f as usize].kind == FunKind::Getter)
        };
        for (_, r) in self.receivers(cx) {
            match r.ty {
                STy::Class(ClassRef::Project(c)) if class_has(c) => return true,
                STy::Unknown if (0..self.cm.len() as ClassId).any(|c| self.cm[c as usize].props.iter().any(|(n, _, _)| n == name) && class_has(c) || self.cm[c as usize].funs.iter().any(|(n, f)| n == name && self.p.funs[*f as usize].kind == FunKind::Getter)) => return true,
                _ => {}
            }
        }
        if self.static_scopes(cx).into_iter().any(class_has) {
            return true;
        }
        if self.top_props.iter().any(|t| t.name == name && self.top_visible(cx.file, t.file, name, t.private) && self.recv_fn_decl(t.file, t.node, None, &[], None)) {
            return true;
        }
        if self.tops.iter().any(|t| t.name == name && t.prop && t.ext && self.top_visible(cx.file, t.file, name, t.private)) {
            return true;
        }
        // An import aliased to the name, of something the module does not declare (the module's
        // own extensions it names are `exts_in_scope`'s).
        self.idx.file(cx.file).imports.iter().any(|i| !i.star && i.alias.as_deref() == Some(name) && i.path.rsplit('.').next() != Some(name) && !self.names_project(&i.path))
    }

    /// Whether an import path names a function of the module (top-level, or a member of an
    /// object), which `exts_in_scope` resolves. A property is not one: its value may be invoked.
    fn names_project(&self, path: &str) -> bool {
        let Some((pkg, simple)) = path.rsplit_once('.') else { return false };
        let in_pkg = |f: u32| self.idx.file(f).package == pkg;
        if self.tops.iter().any(|t| t.name == simple && !t.prop && in_pkg(t.file)) {
            return true;
        }
        self.by_fq.get(pkg).is_some_and(|&c| self.cm[c as usize].funs.iter().any(|(n, f)| n == simple && self.p.funs[*f as usize].kind != FunKind::Getter) && !self.cm[c as usize].props.iter().any(|(n, _, _)| n == simple))
    }

    /// Whether a property `name` declared in project class `c` may hold an extension function.
    fn prop_recv_fn(&self, c: ClassId, name: &str) -> bool {
        let key = (c, name.to_string());
        match self.prop_nodes.get(&key).or_else(|| self.deleg_prop_nodes.get(&key)) {
            Some(&(file, node)) => self.recv_fn_decl(file, node, Some(c), &self.cm[c as usize].tparams, None),
            None => true,
        }
    }

    /// Whether the receiver's static class has a member `name` taking `argc` arguments, which
    /// Kotlin takes before anything else of the name.
    fn receiver_member_wins(&self, sty: STy, name: &str, argc: usize) -> bool {
        match sty {
            // A member property counts only where its value is invoked, which is not known here.
            STy::Class(ClassRef::Project(c)) => self.class_funs(c, name, false).into_iter().any(|f| self.takes(f, argc, &[])),
            STy::Class(c) => self.rows.member_rows(Some(c), name, true, Some(argc), self.gen).into_iter().any(|id| self.rows.member_owner(id).is_some_and(|o| self.is_sub(c, o))),
            STy::Unknown => false,
        }
    }

    /// Whether a declaration (a property, a parameter, a destructuring entry) may hold an
    /// extension function, which Kotlin calls as `x.name(…)`: it is declared of an extension
    /// function type (or of a type that is not known not to be one), or initialised with
    /// something that may be one. `known`: the class lowering inferred for it.
    fn recv_fn_decl(&self, file: u32, decl: u32, ctx: Option<ClassId>, tparams: &[String], known: Option<ClassRef>) -> bool {
        let f = self.kt(file);
        let tree = f.tree;
        if let Some(t) = tree.children(decl).filter(|&c| tree.k(c) == K::TypeReference).last() {
            return self.recv_fn_tref(file, t, ctx, tparams);
        }
        if tree.child(decl, K::PropertyDelegate).is_some() {
            return self.ext_fn_types;
        }
        if let Some(i) = tree.children(decl).find(|&x| is_init_kind(tree.k(x))) {
            if let Some(b) = self.recv_fn_init(file, i, ctx, tparams) {
                return b;
            }
        }
        known.map_or(self.ext_fn_types, |c| self.recv_fn_class(c))
    }

    /// Whether a type reference may be an extension function type.
    fn recv_fn_tref(&self, file: u32, tref: u32, ctx: Option<ClassId>, tparams: &[String]) -> bool {
        let f = self.kt(file);
        let tree = f.tree;
        let mut u = tref;
        loop {
            let Some(x) = tree.children(u).find(|&x| matches!(tree.k(x), K::NullableType | K::TypeReference | K::UserType | K::FunctionType | K::DynamicType | K::IntersectionType)) else { return self.ext_fn_types };
            match tree.k(x) {
                K::FunctionType => return tree.child(x, K::FunctionTypeReceiver).is_some(),
                K::UserType => break,
                // A nullable value is no candidate (`x.f()` needs `f?.invoke`): Kotlin takes the
                // next one (detekt: the library's `map` past a `(List<String>.(…) -> Int)?`).
                K::NullableType => return false,
                K::TypeReference => u = x,
                _ => return self.ext_fn_types,
            }
        }
        match self.type_ref(file, tref, ctx, tparams).0 {
            TyRes::Class(c) => self.recv_fn_class(c),
            // A type parameter, an alias, a name not resolved.
            _ => self.ext_fn_types,
        }
    }

    /// Whether a value of a class may be called as `x.name(…)`: a function (an alias of a
    /// function type, whose receiver is not kept, in a module that writes such a type), or a
    /// project class declaring an `invoke`.
    fn recv_fn_class(&self, c: ClassRef) -> bool {
        match c {
            ClassRef::Builtin(BuiltinClass::Function) => self.ext_fn_types,
            ClassRef::Project(k) => !self.class_funs(k, "invoke", true).is_empty() || !self.class_funs(k, "invoke", false).is_empty(),
            _ => false,
        }
    }

    /// What an initialiser shows of whether its value may be an extension function: `Some(false)`
    /// for a lambda (whose type has no receiver), a literal, a template, a comparison or
    /// arithmetic, a library constructor or collection factory; `None` where only its type tells.
    fn recv_fn_init(&self, file: u32, i: u32, ctx: Option<ClassId>, tparams: &[String]) -> Option<bool> {
        let f = self.kt(file);
        let tree = f.tree;
        match tree.k(i) {
            K::Lambda | K::StringTemplate | K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::Null | K::IsExpr | K::CollectionLiteral | K::ClassLiteral | K::CallableRef | K::Prefix => Some(false),
            K::Parenthesized => tree.children(i).find(|&x| is_expr_kind(tree.k(x))).and_then(|x| self.recv_fn_init(file, x, ctx, tparams)),
            // An anonymous function: of an extension function type where it declares a receiver.
            K::Fun => Some(tree.children(i).take_while(|&c| tree.k(c) != K::ValueParameterList).any(|c| tree.k(c) == K::TypeReference)),
            K::BinaryWithType => Some(tree.child(i, K::TypeReference).map_or(true, |t| self.recv_fn_tref(file, t, ctx, tparams))),
            K::Postfix => {
                let op = tree.child(i, K::OperationRef).map(|o| f.text_str(o).to_string()).unwrap_or_default();
                if op == "!!" {
                    tree.children(i).find(|&x| is_expr_kind(tree.k(x))).and_then(|x| self.recv_fn_init(file, x, ctx, tparams))
                } else {
                    Some(false)
                }
            }
            K::Binary => {
                let op = tree.child(i, K::OperationRef).map(|o| f.text_str(o).to_string()).unwrap_or_default();
                if op == "?:" {
                    let sides: Vec<Option<bool>> = tree.children(i).filter(|&x| is_expr_kind(tree.k(x))).map(|x| self.recv_fn_init(file, x, ctx, tparams)).collect();
                    if sides.iter().any(|&s| s == Some(true)) {
                        Some(true)
                    } else if sides.iter().all(|&s| s == Some(false)) {
                        Some(false)
                    } else {
                        None
                    }
                } else if matches!(op.as_str(), "+" | "-" | "*" | "/" | "%" | "==" | "!=" | "===" | "!==" | "<" | ">" | "<=" | ">=" | "&&" | "||" | "in" | "!in" | ".." | "..<") {
                    Some(false)
                } else {
                    None
                }
            }
            K::Call => {
                let callee = tree.first_child(i).filter(|&c| tree.k(c) == K::NameRef)?;
                let name = f.text_str(callee).trim_matches('`');
                // A constructor; a function or a value of a capitalised name says nothing.
                if name.starts_with(|c: char| c.is_ascii_uppercase()) && !self.tops.iter().any(|t| t.name == name) && !self.project_declares(name) {
                    if let TyRes::Class(c) = self.type_name(file, &[name.to_string()], ctx, tparams) {
                        return Some(self.recv_fn_class(c));
                    }
                }
                const FACTORIES: &[&str] = &["listOf", "listOfNotNull", "mutableListOf", "arrayListOf", "emptyList", "setOf", "setOfNotNull", "mutableSetOf", "hashSetOf", "linkedSetOf", "sortedSetOf", "emptySet", "mapOf", "mutableMapOf", "hashMapOf", "linkedMapOf", "sortedMapOf", "emptyMap", "arrayOf", "emptyArray", "intArrayOf", "sequenceOf", "emptySequence", "buildString", "buildList", "buildSet", "buildMap"];
                (FACTORIES.contains(&name) && !self.project_declares(name)).then_some(false)
            }
            _ => None,
        }
    }

    /// Project extensions (functions, or property getters with `prop`) of a name visible here.
    fn exts_in_scope(&self, cx: &Cx, name: &str, argc: usize, prop: bool) -> Vec<FunId> {
        let mut exts: Vec<FunId> = self.top_funs(cx.file, name, Some(true), prop).into_iter().filter(|&f| prop || self.takes(f, argc, &[])).collect();
        let keep = |lw: &Self, f: FunId| (lw.p.funs[f as usize].kind == FunKind::Getter) == prop && (prop || lw.takes(f, argc, &[]));
        for (_, r) in self.receivers(cx) {
            if let STy::Class(ClassRef::Project(c)) = r.ty {
                exts.extend(self.class_funs(c, name, true).into_iter().filter(|&f| keep(self, f)));
            }
        }
        for o in self.static_scopes(cx) {
            exts.extend(self.class_funs(o, name, true).into_iter().filter(|&f| keep(self, f)));
        }
        if let Some((o, member)) = self.member_import(cx.file, name) {
            exts.extend(self.class_funs(o, &member, true).into_iter().filter(|&f| keep(self, f)));
        }
        exts.dedup();
        exts
    }

    /// The best (lowest) Kotlin scope level among the project extensions `exts_in_scope` finds:
    /// see `SCOPE_CLASS` .. `SCOPE_STAR`.
    fn ext_scope_level(&self, cx: &Cx, name: &str, argc: usize, prop: bool) -> u8 {
        let keep = |f: FunId| (self.p.funs[f as usize].kind == FunKind::Getter) == prop && (prop || self.takes(f, argc, &[]));
        let class_scope = self.receivers(cx).iter().any(|(_, r)| matches!(r.ty, STy::Class(ClassRef::Project(c)) if self.class_funs(c, name, true).into_iter().any(keep)))
            || self.static_scopes(cx).into_iter().any(|o| self.class_funs(o, name, true).into_iter().any(keep));
        if class_scope {
            return SCOPE_CLASS;
        }
        let mut best = SCOPE_STAR;
        if let Some((o, member)) = self.member_import(cx.file, name) {
            if self.class_funs(o, &member, true).into_iter().any(keep) {
                best = SCOPE_EXPLICIT;
            }
        }
        let real = self.real_name(cx.file, name);
        let here = self.idx.file(cx.file);
        for t in self.tops.iter().filter(|t| t.name == real && t.prop == prop && t.ext && (prop || self.takes(t.fun, argc, &[])) && self.top_visible(cx.file, t.file, &real, t.private)) {
            let pkg = &self.idx.file(t.file).package;
            let fq = if pkg.is_empty() { real.clone() } else { format!("{pkg}.{real}") };
            let level = if here.imports.iter().any(|i| !i.star && i.path == fq && i.local_name() == name) {
                SCOPE_EXPLICIT
            } else if t.private || &here.package == pkg {
                SCOPE_PACKAGE
            } else {
                SCOPE_STAR
            };
            best = best.min(level);
        }
        best
    }

    /// The scope level at which `file` sees `pkg.name` (an extension row that must be
    /// imported): an explicit import, the file's own package, a star import; `None` when the
    /// file does not import it (Kotlin then does not see the row at all).
    fn import_level(&self, file: u32, pkg: &str, name: &str) -> Option<u8> {
        let here = self.idx.file(file);
        let fq = format!("{pkg}.{name}");
        let mut best = None::<u8>;
        let mut see = |l: u8| best = Some(best.map_or(l, |b| b.min(l)));
        if here.package == pkg {
            see(SCOPE_PACKAGE);
        }
        for i in &here.imports {
            if !i.star && i.path == fq && i.local_name() == name {
                see(SCOPE_EXPLICIT);
            } else if i.star && i.path == pkg {
                see(SCOPE_STAR);
            }
        }
        best
    }

    /// The library rows of `name` a receiver of static class `owner` (`None`: unknown) could
    /// reach here: whether one is a member (or an extension needing no import), and the
    /// extensions that must be imported (`dev.detekt.psi.isOverride`) which `file` does import,
    /// with their scope level and receiver class. One the file does not import is left out.
    fn lib_rows(&self, file: u32, owner: Option<ClassRef>, name: &str, call: bool, argc: Option<usize>) -> (bool, Vec<(u8, ClassRef)>) {
        if !self.rows.has_member(owner, name, call, argc, self.gen) {
            return (false, Vec::new());
        }
        let ids = self.rows.member_rows(owner, name, call, argc, self.gen);
        let mut member = ids.is_empty();
        let mut gated = Vec::new();
        for id in ids {
            match self.rows.ext_import(id) {
                None => member = true,
                Some((pkg, c)) => {
                    if let Some(l) = self.import_level(file, pkg, name) {
                        gated.push((l, c));
                    }
                }
            }
        }
        (member, gated)
    }

    /// A project extension (`exts`, best scope level `ext_level`) against imported extension
    /// rows of the same name (`gated`, non-empty) on a receiver of static class `sty`: Kotlin
    /// takes the applicable candidates of the best scope level (explicit imports, then the
    /// file's package, then star imports). `Ok(true)`: the row binds (called by name);
    /// `Ok(false)`: the project extensions do. Anything not proven is `static-dispatch`.
    #[allow(clippy::too_many_arguments)]
    fn row_or_project_ext(&self, cx: &Cx, n: u32, shown: String, gated: &[(u8, ClassRef)], ext_level: u8, sty: STy, exts: &[FunId]) -> R<bool> {
        let STy::Class(s) = sty else { return self.refuse(cx, n, RefusalKind::StaticDispatch, shown) };
        // Rows that cannot take this receiver are not candidates.
        let gated: Vec<(u8, ClassRef)> = gated.iter().copied().filter(|&(_, c)| self.may_overlap(s, c)).collect();
        let project_applies = || matches!(s, ClassRef::Psi(_) | ClassRef::Project(_)) && exts.iter().all(|&f| self.p.funs[f as usize].receiver.is_some_and(|r| self.is_sub(s, r.class)));
        let Some(row_level) = gated.iter().map(|g| g.0).min() else {
            return if project_applies() { Ok(false) } else { self.refuse(cx, n, RefusalKind::StaticDispatch, shown) };
        };
        let best: Vec<ClassRef> = gated.iter().filter(|g| g.0 == row_level).map(|g| g.1).collect();
        if row_level < ext_level && best.len() == 1 && self.is_sub(s, best[0]) {
            return Ok(true);
        }
        if ext_level < row_level && project_applies() {
            return Ok(false);
        }
        self.refuse(cx, n, RefusalKind::StaticDispatch, shown)
    }

    // --- Qualified expressions ------------------------------------------------------------------

    fn qualified(&mut self, cx: &mut Cx, n: u32, safe: bool) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let mut kids = tree.children(n);
        let (Some(r), Some(sel)) = (kids.next(), kids.next()) else { return self.syntax(cx, n, "qualified expression") };
        // `super.f()`.
        if tree.k(r) == K::Super {
            return self.super_call(cx, n, r, sel);
        }
        // A static receiver: an object, a companion through its class, a library class.
        if !safe {
            if let Some(segs) = name_chain(&f, r) {
                if !self.is_value_name(cx, &segs[0]) {
                    let res = self.type_name(cx.file, &segs, cx.class(), &cx.tparams());
                    match res {
                        TyRes::Class(c) => return self.static_select(cx, n, c, sel, &segs.join(".")),
                        TyRes::Typed(t) => return self.refuse(cx, r, RefusalKind::Typed, t),
                        TyRes::Mutation(t) => return self.refuse(cx, r, RefusalKind::PsiMutation, t),
                        _ => {}
                    }
                    if self.is_package_root(cx.file, &segs[0]) {
                        return self.package_select(cx, n, &segs, sel);
                    }
                    if segs.len() > 1 && self.lookup_local(cx, &segs[0]).is_none() {
                        // A package path to something unknown.
                        if let Some(k) = segs.iter().find_map(|s| admit::known_refusal(s)) {
                            return self.refuse(cx, r, k, segs.join("."));
                        }
                    }
                }
            }
        }
        let mut sty = self.static_ty(cx, r);
        let (recv, recv_e) = match tree.k(r) {
            K::This => {
                let (t, _) = self.this_ref(cx, r)?;
                (Recv::This(t), None)
            }
            _ => {
                let e = self.expr(cx, r)?;
                (Recv::Expr(e), Some(e))
            }
        };
        if let Some(c) = recv_e.and_then(|e| self.ety_of(e).class) {
            sty = STy::Class(c);
        }
        match tree.k(sel) {
            K::NameRef => {
                let name = f.text_str(sel).trim_matches('`').to_string();
                if let Some(k) = self.typed_name(cx.file, &name) {
                    return self.refuse(cx, sel, k, format!(".{name}"));
                }
                if let Some(row) = self.session_member(cx, sel, sty, &name, false, 0)? {
                    let e = self.emit(cx, sel, Expr::Call { callee: Callee::Builtin(row), recv, safe, args: Box::new([]), type_args: Box::new([]) });
                    let t = match name.as_str() {
                        "returnType" => ClassRef::Host(HostClass::KaType),
                        "symbol" => ClassRef::Host(HostClass::KaVariableSymbol),
                        _ => ClassRef::Builtin(BuiltinClass::Boolean),
                    };
                    self.set_ty(e, ETy::of(t));
                    return Ok(e);
                }
                if self.member_ext_of_unknown_receiver(cx, &name) {
                    return self.refuse(cx, sel, RefusalKind::StaticDispatch, format!(".{name}"));
                }
                // A project extension property, unless a member of the same name could win.
                let exts = self.exts_in_scope(cx, &name, 0, true);
                if !exts.is_empty() {
                    let (member_rows, gated) = self.lib_rows(cx.file, match sty {
                        STy::Class(c) => Some(c),
                        STy::Unknown => None,
                    }, &name, false, None);
                    let member = member_rows || self.cm.iter().any(|m| m.props.iter().any(|(p, _, _)| *p == name));
                    if member {
                        return self.refuse(cx, sel, RefusalKind::StaticDispatch, format!(".{name}"));
                    }
                    if !gated.is_empty() {
                        let level = self.ext_scope_level(cx, &name, 0, true);
                        if self.row_or_project_ext(cx, sel, format!(".{name}"), &gated, level, sty, &exts)? {
                            let s = self.sym(&name);
                            return Ok(self.emit(cx, sel, Expr::Get { recv, name: s, safe }));
                        }
                    }
                    let exts = self.order_exts(cx, sel, &name, exts, match sty { STy::Class(c) => Some(c), STy::Unknown => None })?;
                    return Ok(self.emit(cx, sel, Expr::Call { callee: Callee::Ext(exts.into_boxed_slice()), recv, safe, args: Box::new([]), type_args: Box::new([]) }));
                }
                let s = self.sym(&name);
                Ok(self.emit(cx, sel, Expr::Get { recv, name: s, safe }))
            }
            K::Call => {
                let callee_name = tree.first_child(sel).filter(|&c| tree.k(c) == K::NameRef).map(|c| f.text_str(c).trim_matches('`').to_string());
                if let (Some(e), Some(cn)) = (recv_e, &callee_name) {
                    self.shared_mutation_check(cx, sel, e, cn)?;
                }
                if callee_name.as_deref() == Some("toString") && matches!(sty, STy::Class(ClassRef::Psi(_))) {
                    return self.refuse(cx, n, RefusalKind::PsiToString, short(f.text_str(n)));
                }
                self.call(cx, sel, Some((recv, safe, sty)))
            }
            _ => self.syntax(cx, sel, "selector"),
        }
    }

    /// What lowering knows of an expression's class (a local's or parameter's declared type,
    /// `this`).
    fn static_ty(&self, cx: &Cx, n: u32) -> STy {
        let f = self.kt(cx.file);
        match f.tree.k(n) {
            K::NameRef => match self.lookup_local(cx, f.text_str(n).trim_matches('`')) {
                Some((_, l)) => l.ty,
                None => STy::Unknown,
            },
            K::This => self.this_ref(cx, n).map(|(_, t)| t).unwrap_or(STy::Unknown),
            K::Parenthesized => f.tree.first_child(n).map(|c| self.static_ty(cx, c)).unwrap_or(STy::Unknown),
            _ => STy::Unknown,
        }
    }

    // --- Static types ---------------------------------------------------------------------------
    //
    // Only what Kotlin's own typing proves, so a value at run time is null or an instance of a
    // subclass of the recorded class: declared types, PSI members' declared return types
    // (`lower_types.rs`), stdlib functions whose result is the receiver's element or the receiver
    // kind (`first`, `filter`, `trim`), `as`, `!!`, elvis, smart casts of stable locals. A
    // collection's element class is kept only where the module has no unchecked generic cast.

    fn ety_of(&self, e: ExprId) -> ETy {
        self.ety.get(&e).copied().unwrap_or_default()
    }

    fn recv_ety(&self, cx: &Cx, r: &Recv) -> ETy {
        match r {
            Recv::Expr(x) => self.ety_of(*x),
            Recv::This(t) => match self.receivers(cx).into_iter().find(|(tt, _)| tt == t) {
                Some((_, RecvV { ty: STy::Class(c), .. })) => ETy::of(c),
                _ => ETy::default(),
            },
            _ => ETy::default(),
        }
    }

    /// The type of expression `e` lowered from node `n`.
    fn type_of(&self, cx: &Cx, n: u32, e: ExprId) -> ETy {
        let f = self.kt(cx.file);
        match self.p.expr(e) {
            Expr::Local(v) => {
                if f.tree.k(n) != K::NameRef {
                    return ETy::default();
                }
                match self.lookup_local(cx, f.text_str(n).trim_matches('`')) {
                    Some((r, l)) if r == *v => ETy { class: match l.ty { STy::Class(c) => Some(c), STy::Unknown => None }, elem: l.elem },
                    _ => ETy::default(),
                }
            }
            Expr::This(t) => self.recv_ety(cx, &Recv::This(*t)),
            Expr::Lit(Lit::Str(_)) | Expr::Template(_) => ETy::of(ClassRef::Builtin(BuiltinClass::String)),
            Expr::As { ty, .. } => ETy::of(ty.class),
            Expr::NotNull(x) => self.ety_of(*x),
            Expr::Elvis { l, r } => {
                let lt = self.ety_of(*l);
                if self.ir_jumps(*r) {
                    lt
                } else {
                    self.join(lt, self.ety_of(*r))
                }
            }
            Expr::Get { recv, name, .. } => {
                let rt = self.recv_ety(cx, recv);
                self.member_ret(rt, self.p.sym(*name), None, &[])
            }
            Expr::Call { callee, recv, args, type_args, .. } => match callee {
                Callee::Method(s) => {
                    let rt = self.recv_ety(cx, recv);
                    self.member_ret(rt, self.p.sym(*s), Some(args.len()), type_args)
                }
                Callee::Fun(fun) => self.fun_ret(*fun),
                Callee::Ext(funs) => {
                    let rets: Vec<ETy> = funs.iter().map(|&g| self.fun_ret(g)).collect();
                    if rets.windows(2).all(|w| w[0] == w[1]) {
                        rets.first().copied().unwrap_or_default()
                    } else {
                        ETy::default()
                    }
                }
                Callee::Ctor(c) => ETy::of(ClassRef::Project(*c)),
                Callee::Builtin(row) => self.rows.row_class(*row).map_or_else(ETy::default, ETy::of),
                Callee::Invoke => ETy::default(),
            },
            Expr::Index { recv, .. } => {
                let rt = self.ety_of(*recv);
                match rt.class {
                    Some(ClassRef::Builtin(BuiltinClass::List | BuiltinClass::MutableList | BuiltinClass::Array | BuiltinClass::Map | BuiltinClass::MutableMap)) => rt.elem.map_or_else(ETy::default, ETy::of),
                    _ => ETy::default(),
                }
            }
            _ => ETy::default(),
        }
    }

    /// Whether an expression never completes normally (`return`, `throw`, `break`, `continue`,
    /// a block ending in one).
    fn ir_jumps(&self, e: ExprId) -> bool {
        match self.p.expr(e) {
            Expr::Return { .. } | Expr::Throw(_) | Expr::Break(_) | Expr::Continue(_) => true,
            Expr::Block(items) => items.last().is_some_and(|&x| self.ir_jumps(x)),
            _ => false,
        }
    }

    /// The type both of two branches have.
    fn join(&self, a: ETy, b: ETy) -> ETy {
        if a == b {
            return a;
        }
        match (a.class, b.class) {
            (Some(x), Some(y)) if self.is_sub(x, y) => ETy::of(y),
            (Some(x), Some(y)) if self.is_sub(y, x) => ETy::of(x),
            _ => ETy::default(),
        }
    }

    /// The type of a member read (`argc: None`) or call on a receiver of type `rt`.
    fn member_ret(&self, rt: ETy, name: &str, argc: Option<usize>, type_args: &[Ty]) -> ETy {
        let Some(c) = rt.class else { return ETy::default() };
        let ta = type_args.first().map(|t| t.class);
        // The scope functions that give their receiver back (a project member of the name wins).
        if matches!(name, "also" | "apply" | "takeIf" | "takeUnless") && argc == Some(1) && !matches!(c, ClassRef::Project(k) if !self.class_funs(k, name, false).is_empty()) {
            return rt;
        }
        match c {
            ClassRef::Project(k) => match argc {
                None => match self.class_prop(k, name) {
                    Some((owner, _)) => self.prop_ret(owner, name),
                    None => ETy::default(),
                },
                // Overloads of one arity could declare different types (an override's and its
                // base's are the same, or the override's narrower): only where all agree.
                Some(n) => {
                    let rets: Vec<ETy> = self.class_funs(k, name, false).into_iter().filter(|&g| self.takes(g, n, &[])).map(|g| self.fun_ret(g)).collect();
                    if rets.windows(2).all(|w| w[0] == w[1]) {
                        rets.first().copied().unwrap_or_default()
                    } else {
                        ETy::default()
                    }
                }
            },
            ClassRef::Psi(pc) => self.psi_ret(pc, name, argc, ta),
            ClassRef::Host(HostClass::FqName) => match (name, argc) {
                ("asString", Some(0)) => ETy::of(ClassRef::Builtin(BuiltinClass::String)),
                ("shortName", Some(0)) => ETy::of(ClassRef::Host(HostClass::Name)),
                ("parent", Some(0)) => ETy::of(ClassRef::Host(HostClass::FqName)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::Name) => match (name, argc) {
                ("asString", Some(0)) | ("identifier", None) => ETy::of(ClassRef::Builtin(BuiltinClass::String)),
                _ => ETy::default(),
            },
            // `KaNamedSymbol.name` (`detekt/analysis.rs`).
            ClassRef::Host(HostClass::KaVariableSymbol) => match (name, argc) {
                ("name", None) => ETy::of(ClassRef::Host(HostClass::Name)),
                _ => ETy::default(),
            },
            // `successfulVariableAccessCall()` and the call's `symbol` (`detekt/analysis.rs`).
            ClassRef::Host(HostClass::KaCallInfo) => match (name, argc) {
                ("successfulVariableAccessCall", Some(0)) => ETy::of(ClassRef::Host(HostClass::KaVariableAccessCall)),
                ("singleFunctionCallOrNull", Some(0)) => ETy::of(ClassRef::Host(HostClass::KaFunctionCall)),
                _ => ETy::default(),
            },
            // A function call, its symbol and its mapping's signatures (`detekt/analysis.rs`). A
            // map's `elem` is the class of its values.
            ClassRef::Host(HostClass::KaFunctionCall) => match (name, argc) {
                ("argumentMapping" | "valueArgumentMapping", None) => ETy::coll(ClassRef::Builtin(BuiltinClass::Map), Some(ClassRef::Host(HostClass::KaVariableSignature))),
                ("symbol", None) => ETy::of(ClassRef::Host(HostClass::KaFunctionSymbol)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::ClassId) => match (name, argc) {
                ("packageFqName", None) | ("asSingleFqName", Some(0)) => ETy::of(ClassRef::Host(HostClass::FqName)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::KaFunctionSymbol | HostClass::KaConstructorSymbol) => match (name, argc) {
                ("containingClassId", None) => ETy::of(ClassRef::Host(HostClass::ClassId)),
                ("valueParameters", None) => ETy::coll(ClassRef::Builtin(BuiltinClass::List), Some(ClassRef::Host(HostClass::KaVariableSymbol))),
                ("callableId", None) => ETy::of(ClassRef::Host(HostClass::CallableId)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::CallableId) => match (name, argc) {
                ("packageName" | "className", None) | ("asSingleFqName", Some(0)) => ETy::of(ClassRef::Host(HostClass::FqName)),
                ("callableName", None) => ETy::of(ClassRef::Host(HostClass::Name)),
                ("classId", None) => ETy::of(ClassRef::Host(HostClass::ClassId)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::AstNode) => match (name, argc) {
                ("elementType", None) => ETy::of(ClassRef::Host(HostClass::ElementType)),
                ("text" | "chars", None) => ETy::of(ClassRef::Builtin(BuiltinClass::String)),
                ("startOffset" | "textLength", None) => ETy::of(ClassRef::Builtin(BuiltinClass::Int)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::VirtualFile) => match (name, argc) {
                ("path" | "name", None) => ETy::of(ClassRef::Builtin(BuiltinClass::String)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::AnnotationUseSiteTarget) => match (name, argc) {
                ("renderName", None) => ETy::of(ClassRef::Builtin(BuiltinClass::String)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::KaVariableSignature) => match (name, argc) {
                ("name", None) => ETy::of(ClassRef::Host(HostClass::Name)),
                ("symbol", None) => ETy::of(ClassRef::Host(HostClass::KaVariableSymbol)),
                _ => ETy::default(),
            },
            ClassRef::Host(HostClass::KaVariableAccessCall) => match (name, argc) {
                ("symbol", None) => ETy::of(ClassRef::Host(HostClass::KaVariableSymbol)),
                _ => ETy::default(),
            },
            ClassRef::Builtin(b) => builtin_ret(b, rt.elem, name, argc, ta),
            ClassRef::Host(_) => ETy::default(),
        }
    }

    /// A PSI member's declared type: psiUtil's generic lookups give their type argument, the rest
    /// what the most specific declaring class of `lower_types.rs` declares.
    fn psi_ret(&self, pc: PsiClass, name: &str, argc: Option<usize>, ta: Option<ClassRef>) -> ETy {
        let psi = |n: &str| psic::by_name(n).map_or_else(ETy::default, |p| ETy::of(ClassRef::Psi(p)));
        match (name, argc) {
            ("getStrictParentOfType" | "getNonStrictParentOfType" | "getParentOfType" | "findDescendantOfType", Some(_)) => return ta.map_or_else(ETy::default, ETy::of),
            ("collectDescendantsOfType", Some(_)) => return ETy::coll(ClassRef::Builtin(BuiltinClass::List), ta),
            ("getChildrenOfType", Some(0)) => return ETy::coll(ClassRef::Builtin(BuiltinClass::Array), ta),
            ("containingClass", Some(0)) => return psi("KtClass"),
            ("getCallNameExpression", Some(0)) => return psi("KtSimpleNameExpression"),
            ("getQualifiedExpressionForSelector", Some(0)) => return psi("KtQualifiedExpression"),
            // `org.jetbrains.kotlin.idea.references.mainReference` (`detekt/analysis.rs`).
            ("mainReference", None) if self.gen == ApiGen::V2 => return ETy::of(ClassRef::Host(HostClass::KtReference)),
            _ => {}
        }
        if argc.unwrap_or(0) != 0 {
            return ETy::default();
        }
        let mut best: Option<(PsiClass, &str)> = None;
        for &(owner, member, ret) in lower_types::PSI_RETURNS {
            if member != name {
                continue;
            }
            let Some(d) = psic::by_name(owner) else { continue };
            if !psic::is_subclass(self.gen, pc, d) {
                continue;
            }
            // Every override's type is a subtype of what an overridden declaration says: the most
            // specific declaring class's is the closest.
            match best {
                Some((b, _)) if !psic::is_subclass(self.gen, d, b) => {}
                _ => best = Some((d, ret)),
            }
        }
        best.map_or_else(ETy::default, |(_, ret)| self.java_ety(ret))
    }

    /// A Java type as `javap` prints it (`java.util.List<org.jetbrains.kotlin.psi.KtParameter>`).
    fn java_ety(&self, t: &str) -> ETy {
        let one = |s: &str| -> Option<ClassRef> {
            let s = s.trim().trim_start_matches("? extends ");
            match s {
                "boolean" => Some(ClassRef::Builtin(BuiltinClass::Boolean)),
                "int" => Some(ClassRef::Builtin(BuiltinClass::Int)),
                "java.lang.String" => Some(ClassRef::Builtin(BuiltinClass::String)),
                _ => match external_fq(s) {
                    Some(TyRes::Class(c @ (ClassRef::Psi(_) | ClassRef::Host(_)))) => Some(c),
                    _ => None,
                },
            }
        };
        if let Some(e) = t.strip_suffix("[]") {
            return ETy::coll(ClassRef::Builtin(BuiltinClass::Array), self.elems_ok().then(|| one(e)).flatten());
        }
        if let Some(e) = t.strip_prefix("java.util.List<").and_then(|r| r.strip_suffix('>')) {
            return ETy::coll(ClassRef::Builtin(BuiltinClass::List), self.elems_ok().then(|| one(e)).flatten());
        }
        if t.contains('<') {
            return ETy::default();
        }
        one(t).map_or_else(ETy::default, ETy::of)
    }

    /// The declared result type of a project function (a getter: its property's type).
    fn fun_ret(&self, fun: FunId) -> ETy {
        let Some(&(file, node)) = self.fun_nodes.get(&fun) else { return ETy::default() };
        let fm = &self.p.funs[fun as usize];
        let f = self.kt(file);
        let tree = f.tree;
        if matches!(fm.kind, FunKind::Getter) {
            let decl = tree.parent_of(node).unwrap_or(node);
            return self.decl_ety(file, decl, fm.owner, &self.type_params(file, decl));
        }
        if !matches!(fm.kind, FunKind::TopLevel | FunKind::Member) {
            return ETy::default();
        }
        // The type after the parameter list: `fun f(…): T`.
        let Some(plist) = tree.child(node, K::ValueParameterList) else { return ETy::default() };
        let Some(tref) = tree.children(node).skip_while(|&c| c != plist).find(|&c| tree.k(c) == K::TypeReference) else { return ETy::default() };
        let mut tparams = self.type_params(file, node);
        let mut k = fm.owner;
        while let Some(c) = k {
            tparams.extend(self.cm[c as usize].tparams.iter().cloned());
            k = self.p.classes[c as usize].outer;
        }
        self.tref_ety(file, tref, fm.owner, &tparams)
    }

    /// A class property's declared type.
    fn prop_ret(&self, owner: ClassId, name: &str) -> ETy {
        match self.prop_nodes.get(&(owner, name.to_string())) {
            Some(&(file, node)) => self.decl_ety(file, node, Some(owner), &[]),
            None => ETy::default(),
        }
    }

    /// The declared type of a parameter, property or variable (its `TypeReference` child).
    fn decl_ety(&self, file: u32, decl: u32, ctx: Option<ClassId>, tparams: &[String]) -> ETy {
        let f = self.kt(file);
        match f.tree.child(decl, K::TypeReference) {
            Some(t) => self.tref_ety(file, t, ctx, tparams),
            None => ETy::default(),
        }
    }

    /// A type reference: its class and, for a collection, its element (`List<KtParameter>`).
    fn tref_ety(&self, file: u32, tref: u32, ctx: Option<ClassId>, tparams: &[String]) -> ETy {
        let TyRes::Class(c) = self.type_ref(file, tref, ctx, tparams).0 else { return ETy::default() };
        let mut t = ETy::of(c);
        if !matches!(c, ClassRef::Builtin(b) if collection_like(b)) || !self.elems_ok() {
            return t;
        }
        let f = self.kt(file);
        let tree = f.tree;
        let mut u = tref;
        while let Some(x) = tree.children(u).find(|&x| matches!(tree.k(x), K::NullableType | K::TypeReference | K::UserType)) {
            u = x;
            if tree.k(x) == K::UserType {
                break;
            }
        }
        let arg = tree.child(u, K::TypeArgumentList).and_then(|l| tree.children(l).find(|&p| tree.k(p) == K::TypeProjection));
        if let Some(p) = arg {
            if tree.child(p, K::ModifierList).is_none() {
                if let Some(at) = tree.child(p, K::TypeReference) {
                    if let TyRes::Class(e) = self.type_ref(file, at, ctx, tparams).0 {
                        t.elem = Some(e);
                    }
                }
            }
        }
        t
    }

    /// Whether element classes are trusted: no unchecked generic cast (`as List<KtX>`) in the
    /// module (a list it makes could hold anything).
    fn elems_ok(&self) -> bool {
        !self.unchecked_casts
    }

    /// The parameter types of a lambda passed last to a library function `name` on a receiver
    /// of type `rt` (`forEach { it }` over a `List<KtParameter>`: `it` is a `KtParameter`).
    fn lambda_param_tys(&self, rt: ETy, name: &str) -> Option<Vec<ETy>> {
        if matches!(name, "let" | "also" | "takeIf" | "takeUnless") {
            return rt.known().then(|| vec![rt]);
        }
        let (Some(ClassRef::Builtin(b)), Some(e)) = (rt.class, rt.elem) else { return None };
        if !collection_like(b) {
            return None;
        }
        let e = ETy::of(e);
        match name {
            "forEach" | "map" | "mapNotNull" | "flatMap" | "filter" | "filterNot" | "any" | "all" | "none" | "count" | "first" | "firstOrNull" | "last" | "lastOrNull" | "single" | "singleOrNull" | "find" | "findLast" | "sumOf" | "maxByOrNull" | "minByOrNull" | "maxOf" | "minOf" | "sortedBy" | "sortedByDescending" | "groupBy" | "associateBy" | "associateWith" | "associate" | "partition" | "onEach" | "takeWhile" | "dropWhile" | "distinctBy" | "indexOfFirst" | "indexOfLast" | "firstNotNullOfOrNull" | "firstNotNullOf" | "joinToString" => Some(vec![e]),
            "forEachIndexed" | "mapIndexed" | "filterIndexed" | "mapIndexedNotNull" => Some(vec![ETy::of(ClassRef::Builtin(BuiltinClass::Int)), e]),
            _ => None,
        }
    }

    /// The stable locals (parameters, `val`s) a condition proves an instance of a class when it
    /// holds (`positive`) or when it does not: `x is T`, `!(…)`, `&&` (holding), `||` (failing).
    fn casts(&self, cx: &Cx, cond: u32, positive: bool, out: &mut Vec<(String, ClassRef)>) {
        let f = self.kt(cx.file);
        let tree = f.tree;
        match tree.k(cond) {
            K::Parenthesized => {
                if let Some(c) = tree.first_child(cond) {
                    self.casts(cx, c, positive, out);
                }
            }
            K::Prefix if f.op_kind(cond) == T::Excl => {
                if let Some(c) = tree.children(cond).find(|&c| tree.k(c) != K::OperationRef) {
                    self.casts(cx, c, !positive, out);
                }
            }
            K::Binary => {
                let op = f.op_kind(cond);
                let mut kids = tree.children(cond).filter(|&c| tree.k(c) != K::OperationRef);
                let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return };
                if (op == T::AndAnd && positive) || (op == T::OrOr && !positive) {
                    self.casts(cx, l, positive, out);
                    self.casts(cx, r, positive, out);
                }
            }
            K::IsExpr => {
                let negated = f.op_kind(cond) == T::NotIs;
                if negated == positive {
                    return;
                }
                let (Some(x), Some(tref)) = (tree.first_child(cond), tree.child(cond, K::TypeReference)) else { return };
                if tree.k(x) != K::NameRef {
                    return;
                }
                let name = f.text_str(x).trim_matches('`').to_string();
                if let TyRes::Class(c) = self.type_ref(cx.file, tref, cx.class(), &cx.tparams()).0 {
                    out.push((name, c));
                }
            }
            _ => {}
        }
    }

    /// Narrow stable locals for a scope (`casts`); `pop_casts` ends it.
    fn push_casts(&self, cx: &mut Cx, casts: Vec<(String, ClassRef)>) -> Vec<(usize, String, u16)> {
        let mut marks = Vec::new();
        for (name, c) in casts {
            let Some((v, l)) = self.lookup_local(cx, &name) else { continue };
            if l.mutable || l.delegated || l.fun {
                continue;
            }
            if let STy::Class(cur) = l.ty {
                if self.is_sub(cur, c) {
                    continue;
                }
            }
            let fi = cx.frames.len() - 1 - v.depth as usize;
            cx.frames[fi].locals.push(LocalV { name: name.clone(), slot: l.slot, mutable: false, delegated: false, fun: false, ty: STy::Class(c), elem: None, cast: true, recv_fn: false });
            marks.push((fi, name, l.slot));
        }
        marks
    }

    fn pop_casts(&self, cx: &mut Cx, marks: Vec<(usize, String, u16)>) {
        for (fi, name, slot) in marks.into_iter().rev() {
            let Some(fr) = cx.frames.get_mut(fi) else { continue };
            if let Some(i) = fr.locals.iter().rposition(|l| l.cast && l.name == name && l.slot == slot) {
                fr.locals.remove(i);
            }
        }
    }

    /// `expr` with the casts a condition proves in force.
    fn expr_cast(&mut self, cx: &mut Cx, n: u32, cond: u32, positive: bool) -> R<ExprId> {
        let mut c = Vec::new();
        self.casts(cx, cond, positive, &mut c);
        let marks = self.push_casts(cx, c);
        let r = self.expr(cx, n);
        self.pop_casts(cx, marks);
        r
    }

    /// The casts a guard statement proves for the statements after it: `if (cond) jump` with no
    /// `else` proves what `cond` failing does.
    fn guard_casts(&self, cx: &Cx, s: u32) -> Option<Vec<(String, ClassRef)>> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        if tree.k(s) != K::If || tree.child(s, K::Else).is_some() {
            return None;
        }
        let cond = tree.child(s, K::Condition).and_then(|c| tree.first_child(c))?;
        let then = tree.child(s, K::Then).and_then(|c| tree.first_child(c))?;
        if !self.syn_jumps(&f, then) {
            return None;
        }
        let mut out = Vec::new();
        self.casts(cx, cond, false, &mut out);
        (!out.is_empty()).then_some(out)
    }

    /// Whether a statement never completes normally (syntax: `return`, `throw`, `break`,
    /// `continue`, a block ending in one).
    fn syn_jumps(&self, f: &KtFile, n: u32) -> bool {
        let tree = f.tree;
        match tree.k(n) {
            K::Return | K::Throw | K::Break | K::Continue => true,
            K::Block => tree.children(n).last().is_some_and(|l| self.syn_jumps(f, l)),
            K::Parenthesized => tree.first_child(n).is_some_and(|c| self.syn_jumps(f, c)),
            _ => false,
        }
    }

    /// A call or read on state shared by every file (a global, an object's or companion's
    /// property) that changes it.
    fn shared_mutation_check(&self, cx: &Cx, n: u32, recv: ExprId, name: &str) -> R<()> {
        if !MUTATORS.contains(&name) {
            return Ok(());
        }
        if self.is_shared(recv) {
            let f = self.kt(cx.file);
            return self.refuse(cx, n, RefusalKind::SharedState, short(f.text_str(n)));
        }
        Ok(())
    }

    fn is_shared(&self, e: ExprId) -> bool {
        match self.p.expr(e) {
            Expr::Global(_) | Expr::Object(_) => true,
            Expr::Get { recv: Recv::Object(_), .. } => true,
            Expr::Get { recv: Recv::Expr(r), .. } => matches!(self.p.expr(*r), Expr::Object(_)),
            _ => false,
        }
    }

    /// `X.sel` where `X` names a class.
    fn static_select(&mut self, cx: &mut Cx, n: u32, c: ClassRef, sel: u32, written: &str) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let (name, is_call) = match tree.k(sel) {
            K::NameRef => (f.text_str(sel).trim_matches('`').to_string(), false),
            K::Call => match tree.first_child(sel).filter(|&x| tree.k(x) == K::NameRef) {
                Some(x) => (f.text_str(x).trim_matches('`').to_string(), true),
                None => return self.syntax(cx, sel, "selector"),
            },
            _ => return self.syntax(cx, sel, "selector"),
        };
        match c {
            ClassRef::Project(pc) => {
                let kind = self.p.classes[pc as usize].kind;
                if kind == ClassKind::Enum && !is_call {
                    if let Some(ord) = self.enum_entry_ordinal(pc, &name) {
                        return Ok(self.emit(cx, n, Expr::EnumEntry { class: pc, ordinal: ord }));
                    }
                }
                // An enum's statics (the evaluator's `enum_static`): `entries`, `values()`,
                // `valueOf(name)`, unless the enum declares a member of that name.
                if kind == ClassKind::Enum && self.class_prop(pc, &name).is_none() && self.class_funs(pc, &name, false).is_empty() {
                    let argc = is_call.then(|| {
                        let ca = call_args(&f, sel);
                        ca.args.len() + ca.lambdas.len()
                    });
                    match (name.as_str(), argc) {
                        ("entries", None) => {
                            let s = self.sym(&name);
                            return Ok(self.emit(cx, n, Expr::Get { recv: Recv::Object(pc), name: s, safe: false }));
                        }
                        ("values", Some(0)) | ("valueOf", Some(1)) => return self.call_with_target(cx, sel, Target::Method { recv: Recv::Object(pc), name }),
                        ("entries" | "values" | "valueOf", _) => return self.syntax(cx, n, "enum entries"),
                        _ => {}
                    }
                }
                // A nested class's constructor.
                if is_call {
                    if let Some(&(_, nested)) = self.cm[pc as usize].nested.iter().find(|(nn, _)| *nn == name) {
                        self.project_ctor(cx, sel, nested)?;
                        return self.call_with_target(cx, sel, Target::Ctor(nested));
                    }
                }
                let holder = if matches!(kind, ClassKind::Object | ClassKind::Companion) { Some(pc) } else { self.p.classes[pc as usize].companion };
                let Some(o) = holder else { return Err(self.unknown(cx, sel, &name, Some(written))) };
                if is_call {
                    self.call(cx, sel, Some((Recv::Object(o), false, STy::Class(ClassRef::Project(o)))))
                } else {
                    if self.class_prop(o, &name).is_none() && self.class_funs(o, &name, false).is_empty() {
                        return Err(self.unknown(cx, sel, &name, Some(written)));
                    }
                    let s = self.sym(&name);
                    Ok(self.emit(cx, n, Expr::Get { recv: Recv::Object(o), name: s, safe: false }))
                }
            }
            other => {
                let argc = if is_call {
                    let ca = call_args(&f, sel);
                    Some(ca.args.len() + ca.lambdas.len())
                } else {
                    None
                };
                match self.rows.static_member(other, &name, argc, self.gen) {
                    Some((row, constant)) if !is_call && constant => Ok(self.emit(cx, n, Expr::Constant(row))),
                    Some((row, _)) => {
                        let recv = match other {
                            ClassRef::Host(h) => Recv::Static(h),
                            _ => Recv::None,
                        };
                        if is_call {
                            self.call_with_target(cx, sel, Target::Builtin { row, recv })
                        } else {
                            Ok(self.emit(cx, n, Expr::Call { callee: Callee::Builtin(row), recv, safe: false, args: Box::new([]), type_args: Box::new([]) }))
                        }
                    }
                    None => Err(self.unknown(cx, sel, &name, Some(written))),
                }
            }
        }
    }

    /// Whether a name that is no value starts a package path (`java.util.…`, the module's own
    /// packages, an imported package).
    fn is_package_root(&self, file: u32, name: &str) -> bool {
        const ROOTS: &[&str] = &["java", "javax", "kotlin", "kotlinx", "org", "com", "io", "dev", "android", "androidx", "net"];
        if !name.starts_with(|c: char| c.is_ascii_lowercase()) {
            return false;
        }
        if ROOTS.contains(&name) {
            return true;
        }
        let here = self.idx.file(file);
        let starts = |p: &str| p == name || p.strip_prefix(name).is_some_and(|r| r.starts_with('.'));
        starts(&here.package) || here.imports.iter().any(|i| starts(&i.path))
    }

    /// `a.b.C(…)` / `a.b.C` / `a.b.f(…)` written with its package.
    fn package_select(&mut self, cx: &mut Cx, n: u32, segs: &[String], sel: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let (name, is_call) = match tree.k(sel) {
            K::NameRef => (f.text_str(sel).trim_matches('`').to_string(), false),
            K::Call => match tree.first_child(sel).filter(|&x| tree.k(x) == K::NameRef) {
                Some(x) => (f.text_str(x).trim_matches('`').to_string(), true),
                None => return self.syntax(cx, sel, "selector"),
            },
            _ => return self.syntax(cx, sel, "selector"),
        };
        let mut full = segs.to_vec();
        full.push(name.clone());
        let written = full.join(".");
        match self.fq_type(&written) {
            Some(TyRes::Class(ClassRef::Project(c))) => {
                if is_call {
                    self.project_ctor(cx, sel, c)?;
                    return self.call_with_target(cx, sel, Target::Ctor(c));
                }
                let holder = if matches!(self.p.classes[c as usize].kind, ClassKind::Object | ClassKind::Companion) { Some(c) } else { self.p.classes[c as usize].companion };
                return match holder {
                    Some(o) => Ok(self.emit(cx, n, Expr::Object(o))),
                    None => self.syntax(cx, n, "class as a value"),
                };
            }
            Some(TyRes::Class(c)) if is_call => {
                let ca = call_args(&f, sel);
                return match self.rows.constructor(c, ca.args.len() + ca.lambdas.len(), self.gen) {
                    Some(row) => self.call_with_target(cx, sel, Target::Builtin { row, recv: Recv::None }),
                    None => Err(self.unknown_ctor(cx, n, &name)),
                };
            }
            Some(TyRes::Typed(t)) => return self.refuse(cx, n, RefusalKind::Typed, t),
            Some(TyRes::Mutation(t)) => return self.refuse(cx, n, RefusalKind::PsiMutation, t),
            _ => {}
        }
        if let Some(k) = full.iter().find_map(|s| admit::known_refusal(s)) {
            return self.refuse(cx, n, k, written);
        }
        let kind = if name.starts_with(|c: char| c.is_ascii_uppercase()) { RefusalKind::UnknownClass(written.clone()) } else { RefusalKind::UnknownMember(written.clone()) };
        self.refuse(cx, n, kind, written)
    }

    /// A call whose target is already known (a static member, a nested constructor).
    fn call_with_target(&mut self, cx: &mut Cx, n: u32, target: Target) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let ca = call_args(&f, n);
        let name = tree.first_child(n).map(|c| f.text_str(c).to_string()).unwrap_or_default();
        let mut args = Vec::new();
        for (aname, e, spread, a) in &ca.args {
            if *spread {
                return self.syntax(cx, *a, "spread argument");
            }
            let (inner, label) = unlabel(&f, *e);
            let it = !NO_IT.contains(&name.as_str());
            let value = if tree.k(inner) == K::Lambda { self.lambda(cx, inner, label.or(Some(name.clone())), None, it)? } else { self.expr(cx, *e)? };
            let aname = aname.as_ref().map(|s| self.sym(s));
            args.push(Arg { name: aname, value, spread: false });
        }
        for (l, label) in &ca.lambdas {
            let value = self.lambda(cx, *l, label.clone().or(Some(name.clone())), None, !NO_IT.contains(&name.as_str()))?;
            args.push(Arg { name: None, value, spread: false });
        }
        let mut type_args = Vec::new();
        for t in &ca.type_args {
            if let Some(tref) = tree.child(*t, K::TypeReference) {
                type_args.push(self.ty(cx, tref)?);
            }
        }
        let (callee, recv) = match target {
            Target::Ctor(c) => (Callee::Ctor(c), Recv::None),
            Target::Builtin { row, recv } => (Callee::Builtin(row), recv),
            Target::Fun { fun, recv } => (Callee::Fun(fun), recv),
            Target::Method { recv, name } => {
                let s = self.sym(&name);
                (Callee::Method(s), recv)
            }
            Target::Ext { funs, recv } => (Callee::Ext(funs.into_boxed_slice()), recv),
            Target::Invoke(e) => (Callee::Invoke, Recv::Expr(e)),
            Target::PropInvoke { recv, name } => {
                let s = self.sym(&name);
                let e = self.emit(cx, n, Expr::Get { recv, name: s, safe: false });
                (Callee::Invoke, Recv::Expr(e))
            }
        };
        Ok(self.emit(cx, n, Expr::Call { callee, recv, safe: false, args: args.into_boxed_slice(), type_args: type_args.into_boxed_slice() }))
    }

    fn super_call(&mut self, cx: &mut Cx, n: u32, sup: u32, sel: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let qualifier = match tree.child(sup, K::TypeReference) {
            Some(t) => Some(self.ty(cx, t)?.class),
            None => None,
        };
        let dispatch = self.receivers(cx).into_iter().find(|(_, r)| r.slot == RecvSlot::Dispatch);
        let Some((this, _)) = dispatch else { return self.syntax(cx, n, "super outside a class") };
        let recv = Recv::Super { this, qualifier };
        match tree.k(sel) {
            K::Call => {
                let Some(c) = tree.first_child(sel).filter(|&c| tree.k(c) == K::NameRef) else { return self.syntax(cx, sel, "super call") };
                let name = f.text_str(c).trim_matches('`').to_string();
                self.call_with_target(cx, sel, Target::Method { recv, name })
            }
            K::NameRef => {
                let name = f.text_str(sel).trim_matches('`').to_string();
                let s = self.sym(&name);
                Ok(self.emit(cx, n, Expr::Get { recv, name: s, safe: false }))
            }
            _ => self.syntax(cx, sel, "super"),
        }
    }

    // --- Operators ------------------------------------------------------------------------------

    fn binary(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let mut kids = tree.children(n).filter(|&c| tree.k(c) != K::OperationRef);
        let (Some(l), Some(r)) = (kids.next(), kids.next()) else { return self.syntax(cx, n, "binary expression") };
        let op = f.op_kind(n);
        let bin = match op {
            T::Eq => return self.assign(cx, n, l, r),
            T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq => {
                let bop = match op {
                    T::PlusEq => BinOp::Add,
                    T::MinusEq => BinOp::Sub,
                    T::MulEq => BinOp::Mul,
                    T::DivEq => BinOp::Div,
                    _ => BinOp::Rem,
                };
                return self.aug_assign(cx, n, l, r, bop);
            }
            T::AndAnd | T::OrOr => {
                let ln = l;
                let l = self.expr(cx, l)?;
                // `x is T && x.f()`, `x !is T || x.f()`.
                let r = self.expr_cast(cx, r, ln, op == T::AndAnd)?;
                return Ok(self.emit(cx, n, Expr::Logic { and: op == T::AndAnd, l, r }));
            }
            T::Elvis => {
                let l = self.expr(cx, l)?;
                let r = self.expr(cx, r)?;
                return Ok(self.emit(cx, n, Expr::Elvis { l, r }));
            }
            T::Plus => BinOp::Add,
            T::Minus => BinOp::Sub,
            T::Mul => BinOp::Mul,
            T::Div => BinOp::Div,
            T::Perc => BinOp::Rem,
            T::Lt => BinOp::Lt,
            T::LtEq => BinOp::Le,
            T::Gt => BinOp::Gt,
            T::GtEq => BinOp::Ge,
            T::EqEq => BinOp::Eq,
            T::ExclEq => BinOp::Ne,
            T::EqEqEq => BinOp::Same,
            T::ExclEqEq => BinOp::NotSame,
            T::Range => BinOp::RangeTo,
            T::RangeUntil => BinOp::RangeUntil,
            T::In => BinOp::In,
            T::NotIn => BinOp::NotIn,
            T::Ident => {
                let name = String::from_utf8_lossy(f.op_text(n)).into_owned();
                if name == "until" {
                    BinOp::RangeUntil
                } else {
                    // An infix call: `a to b`, `a downTo b`, a project `infix fun`.
                    return self.infix(cx, n, l, r, &name);
                }
            }
            _ => return self.syntax(cx, n, "operator"),
        };
        let le = self.expr(cx, l)?;
        let re = self.expr(cx, r)?;
        Ok(self.emit(cx, n, Expr::Binary { op: bin, l: le, r: re }))
    }

    fn infix(&mut self, cx: &mut Cx, n: u32, l: u32, r: u32, name: &str) -> R<ExprId> {
        let le = self.expr(cx, l)?;
        let sty = match self.ety_of(le).class {
            Some(c) => STy::Class(c),
            None => self.static_ty(cx, l),
        };
        let target = self.member_call_target(cx, n, Recv::Expr(le), sty, name, 1)?;
        let re = self.expr(cx, r)?;
        let (callee, recv) = match target {
            Target::Fun { fun, recv } => (Callee::Fun(fun), recv),
            Target::Method { recv, name } => {
                let s = self.sym(&name);
                (Callee::Method(s), recv)
            }
            Target::Ext { funs, recv } => (Callee::Ext(funs.into_boxed_slice()), recv),
            _ => return self.syntax(cx, n, "infix call"),
        };
        Ok(self.emit(cx, n, Expr::Call { callee, recv, safe: false, args: Box::new([Arg { name: None, value: re, spread: false }]), type_args: Box::new([]) }))
    }

    /// The place an assignment writes.
    fn lvalue(&mut self, cx: &mut Cx, n: u32, target: u32, write: bool) -> R<(LValue, Option<bool>)> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        match tree.k(target) {
            K::NameRef => {
                let name = f.text_str(target).trim_matches('`').to_string();
                if let Some((v, l)) = self.lookup_local(cx, &name) {
                    if l.delegated || l.fun {
                        return self.syntax(cx, n, "assignment to a delegated local");
                    }
                    return Ok((LValue::Local(v), Some(l.mutable)));
                }
                if name == "field" {
                    if let Some((d, fr)) = cx.frames.iter().rev().enumerate().find(|(_, fr)| fr.field.is_some()) {
                        return Ok((LValue::Field { this: ThisRef { depth: d as u16, slot: RecvSlot::Dispatch }, field: fr.field.unwrap_or(0) }, Some(true)));
                    }
                }
                for (t, r) in self.receivers(cx) {
                    if let STy::Class(ClassRef::Project(c)) = r.ty {
                        if let Some((_, m)) = self.class_prop(c, &name) {
                            if matches!(self.p.classes[c as usize].kind, ClassKind::Object | ClassKind::Companion) && write {
                                return self.refuse(cx, n, RefusalKind::SharedState, short(f.text_str(n)));
                            }
                            let s = self.sym(&name);
                            return Ok((LValue::Prop { recv: Recv::This(t), name: s }, Some(m)));
                        }
                    }
                }
                for o in self.static_scopes(cx) {
                    if self.class_prop(o, &name).is_some() {
                        if write {
                            return self.refuse(cx, n, RefusalKind::SharedState, short(f.text_str(n)));
                        }
                        let s = self.sym(&name);
                        return Ok((LValue::Prop { recv: Recv::Object(o), name: s }, Some(false)));
                    }
                }
                if let Some(g) = self.top_global(cx.file, &name).map(|t| (t.global, t.mutable)) {
                    if write {
                        return self.refuse(cx, n, RefusalKind::SharedState, short(f.text_str(n)));
                    }
                    return Ok((LValue::Global(g.0), Some(g.1)));
                }
                Err(self.unknown(cx, target, &name, None))
            }
            K::DotQualified => {
                let mut kids = tree.children(target);
                let (Some(r), Some(sel)) = (kids.next(), kids.next()) else { return self.syntax(cx, n, "assignment") };
                if tree.k(sel) != K::NameRef {
                    return self.syntax(cx, n, "assignment");
                }
                let name = f.text_str(sel).trim_matches('`').to_string();
                let s = self.sym(&name);
                if tree.k(r) == K::This {
                    let (t, sty) = self.this_ref(cx, r)?;
                    let m = match sty {
                        STy::Class(ClassRef::Project(c)) => {
                            if matches!(self.p.classes[c as usize].kind, ClassKind::Object | ClassKind::Companion) && write {
                                return self.refuse(cx, n, RefusalKind::SharedState, short(f.text_str(n)));
                            }
                            self.class_prop(c, &name).map(|(_, m)| m)
                        }
                        _ => None,
                    };
                    return Ok((LValue::Prop { recv: Recv::This(t), name: s }, m));
                }
                let sty = self.static_ty(cx, r);
                let e = self.expr(cx, r)?;
                if self.is_shared(e) || matches!(self.p.expr(e), Expr::Object(_)) {
                    return self.refuse(cx, n, RefusalKind::SharedState, short(f.text_str(n)));
                }
                let m = match sty {
                    STy::Class(ClassRef::Project(c)) => self.class_prop(c, &name).map(|(_, m)| m),
                    _ => None,
                };
                Ok((LValue::Prop { recv: Recv::Expr(e), name: s }, m))
            }
            K::ArrayAccess => {
                let Some(r) = tree.first_child(target) else { return self.syntax(cx, n, "index") };
                let e = self.expr(cx, r)?;
                if self.is_shared(e) {
                    return self.refuse(cx, n, RefusalKind::SharedState, short(f.text_str(n)));
                }
                let index = self.indices(cx, target)?;
                Ok((LValue::Index { recv: e, index }, Some(true)))
            }
            K::Parenthesized => match tree.first_child(target) {
                Some(c) => self.lvalue(cx, n, c, write),
                None => self.syntax(cx, n, "assignment"),
            },
            _ => self.syntax(cx, n, "assignment target"),
        }
    }

    fn assign(&mut self, cx: &mut Cx, n: u32, l: u32, r: u32) -> R<ExprId> {
        let (target, _) = self.lvalue(cx, n, l, true)?;
        let value = self.expr(cx, r)?;
        Ok(self.emit(cx, n, Expr::Assign { target, value }))
    }

    fn aug_assign(&mut self, cx: &mut Cx, n: u32, l: u32, r: u32, op: BinOp) -> R<ExprId> {
        let (target, mutable) = self.lvalue(cx, n, l, true)?;
        let mode = match (&target, mutable) {
            (LValue::Index { .. }, _) => AugMode::Reassign,
            (_, Some(true)) => AugMode::Reassign,
            (_, Some(false)) => AugMode::Mutate,
            (_, None) => return self.syntax(cx, n, "compound assignment to a library property"),
        };
        let value = self.expr(cx, r)?;
        Ok(self.emit(cx, n, Expr::AugAssign { target, op, value, mode }))
    }

    fn prefix(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let Some(e) = tree.children(n).find(|&c| tree.k(c) != K::OperationRef) else { return self.syntax(cx, n, "prefix") };
        match f.op_kind(n) {
            T::Excl | T::Minus | T::Plus => {
                let op = match f.op_kind(n) {
                    T::Excl => UnOp::Not,
                    T::Minus => UnOp::Neg,
                    _ => UnOp::Plus,
                };
                let e = self.expr(cx, e)?;
                Ok(self.emit(cx, n, Expr::Unary { op, e }))
            }
            T::PlusPlus | T::MinusMinus => {
                let (target, mutable) = self.lvalue(cx, n, e, true)?;
                if mutable == Some(false) {
                    return self.syntax(cx, n, "increment of a val");
                }
                let delta = if f.op_kind(n) == T::PlusPlus { 1 } else { -1 };
                Ok(self.emit(cx, n, Expr::IncDec { target, delta, prefix: true }))
            }
            _ => self.syntax(cx, n, "prefix operator"),
        }
    }

    fn postfix(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let Some(e) = tree.children(n).find(|&c| tree.k(c) != K::OperationRef) else { return self.syntax(cx, n, "postfix") };
        match f.op_kind(n) {
            T::ExclExcl => {
                let e = self.expr(cx, e)?;
                Ok(self.emit(cx, n, Expr::NotNull(e)))
            }
            T::PlusPlus | T::MinusMinus => {
                let (target, mutable) = self.lvalue(cx, n, e, true)?;
                if mutable == Some(false) {
                    return self.syntax(cx, n, "increment of a val");
                }
                let delta = if f.op_kind(n) == T::PlusPlus { 1 } else { -1 };
                Ok(self.emit(cx, n, Expr::IncDec { target, delta, prefix: false }))
            }
            _ => self.syntax(cx, n, "postfix operator"),
        }
    }

    // --- Control flow ---------------------------------------------------------------------------

    fn when(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let mark = cx.top().locals.len();
        let mut subject = None;
        let mut subject_slot = None;
        // The stable local the subject names (`when (x)`, `when (val y = …)`), for `is` branches.
        let mut subject_name = None;
        if let Some(s) = tree.children(n).find(|&c| tree.k(c) != K::WhenEntry) {
            if tree.k(s) == K::Property {
                let Some(name) = f.name(s).map(|x| String::from_utf8_lossy(x).into_owned()) else { return self.syntax(cx, s, "when subject") };
                let Some(init) = tree.children(s).find(|&x| is_expr_kind(tree.k(x))) else { return self.syntax(cx, s, "when subject") };
                let init = self.expr(cx, init)?;
                subject = Some(init);
                let mut ty = self.decl_ety_cx(cx, s);
                if tree.child(s, K::TypeReference).is_none() {
                    ty = self.ety_of(init);
                }
                subject_slot = Some(cx.declare_t(&name, false, ty));
                let r = self.recv_fn_decl(cx.file, s, cx.class(), &cx.tparams(), ty.class);
                cx.set_recv_fn(r);
                subject_name = Some(name);
            } else {
                subject = Some(self.expr(cx, s)?);
                if tree.k(s) == K::NameRef {
                    subject_name = Some(f.text_str(s).trim_matches('`').to_string());
                }
            }
        }
        let mut branches = Vec::new();
        let mut els = None;
        for entry in tree.children(n).filter(|&c| tree.k(c) == K::WhenEntry) {
            let mut conds = Vec::new();
            let mut guard = None;
            let mut body = None;
            // What the entry's only condition proves in its body: `is T` of the subject, or a
            // subject-less `x is T`.
            let ccs: Vec<u32> = tree.children(entry).filter(|&c| matches!(tree.k(c), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern)).collect();
            let mut proved = Vec::new();
            if let [c] = ccs[..] {
                match tree.k(c) {
                    K::WhenConditionIsPattern => {
                        let negated = f.own_token(c, T::NotIs).is_some() || tree.child(c, K::OperationRef).is_some_and(|o| f.first_tok(o).kind == T::NotIs);
                        if let (false, Some(name), Some(t)) = (negated, &subject_name, tree.child(c, K::TypeReference)) {
                            if let TyRes::Class(k) = self.type_ref(cx.file, t, cx.class(), &cx.tparams()).0 {
                                proved.push((name.clone(), k));
                            }
                        }
                    }
                    K::WhenConditionExpr if subject.is_none() => {
                        if let Some(e) = tree.first_child(c) {
                            self.casts(cx, e, true, &mut proved);
                        }
                    }
                    _ => {}
                }
            }
            for c in tree.children(entry) {
                match tree.k(c) {
                    K::WhenConditionExpr => {
                        let Some(e) = tree.first_child(c) else { return self.syntax(cx, c, "when condition") };
                        conds.push(WhenCond::Value(self.expr(cx, e)?));
                    }
                    K::WhenConditionInRange => {
                        let negated = tree.child(c, K::OperationRef).is_some_and(|o| f.first_tok(o).kind == T::NotIn);
                        let Some(e) = tree.children(c).find(|&x| tree.k(x) != K::OperationRef) else { return self.syntax(cx, c, "when condition") };
                        conds.push(WhenCond::In { range: self.expr(cx, e)?, negated });
                    }
                    K::WhenConditionIsPattern => {
                        let negated = f.own_token(c, T::NotIs).is_some() || tree.child(c, K::OperationRef).is_some_and(|o| f.first_tok(o).kind == T::NotIs);
                        let Some(t) = tree.child(c, K::TypeReference) else { return self.syntax(cx, c, "when condition") };
                        conds.push(WhenCond::Is { ty: self.ty(cx, t)?, negated });
                    }
                    K::WhenGuard => {
                        let Some(e) = tree.first_child(c) else { return self.syntax(cx, c, "when guard") };
                        guard = Some(self.expr(cx, e)?);
                    }
                    _ if is_expr_kind(tree.k(c)) => {
                        let marks = self.push_casts(cx, std::mem::take(&mut proved));
                        let b = self.branch(cx, c);
                        self.pop_casts(cx, marks);
                        body = Some(b?);
                    }
                    _ => {}
                }
            }
            let body = match body {
                Some(b) => b,
                None => self.unit(cx, entry),
            };
            if conds.is_empty() {
                if guard.is_some() {
                    return self.syntax(cx, entry, "else with a guard");
                }
                els = Some(body);
            } else {
                branches.push(WhenBranch { conds: conds.into_boxed_slice(), guard, body });
            }
        }
        cx.top().locals.truncate(mark);
        Ok(self.emit(cx, n, Expr::When(Box::new(When { subject, subject_slot, branches: branches.into_boxed_slice(), els }))))
    }

    fn new_loop(&self, cx: &mut Cx, label: Option<String>) -> LoopId {
        let fr = cx.top();
        let id = fr.next_loop;
        fr.next_loop += 1;
        fr.loops.push((label, id));
        id
    }

    fn for_loop(&mut self, cx: &mut Cx, n: u32, label: Option<String>) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let Some(range) = tree.child(n, K::LoopRange).and_then(|r| tree.first_child(r)) else { return self.syntax(cx, n, "for") };
        let iter = self.expr(cx, range)?;
        let mark = cx.top().locals.len();
        let Some(prm) = tree.child(n, K::ValueParameter) else { return self.syntax(cx, n, "for") };
        let binding = match tree.child(prm, K::DestructuringDeclaration) {
            Some(d) => self.destructure(cx, d, false),
            None => {
                let name = f.name(prm).map(|x| String::from_utf8_lossy(x).into_owned()).unwrap_or_else(|| "_".into());
                let mut ty = self.decl_ety_cx(cx, prm);
                let it = self.ety_of(iter);
                if !ty.known() && matches!(it.class, Some(ClassRef::Builtin(b)) if collection_like(b)) {
                    ty = it.elem.map_or_else(ETy::default, ETy::of);
                }
                let slot = cx.declare_t(&name, false, ty);
                let r = self.recv_fn_decl(cx.file, prm, cx.class(), &cx.tparams(), ty.class);
                cx.set_recv_fn(r);
                Binding::Slot(slot)
            }
        };
        let id = self.new_loop(cx, label);
        let body = match tree.child(n, K::Body).and_then(|b| tree.first_child(b)) {
            Some(b) => self.expr(cx, b)?,
            None => self.unit(cx, n),
        };
        cx.top().loops.pop();
        cx.top().locals.truncate(mark);
        Ok(self.emit(cx, n, Expr::For { binding, iter, body, id }))
    }

    fn while_loop(&mut self, cx: &mut Cx, n: u32, label: Option<String>) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let do_while = tree.k(n) == K::DoWhile;
        let Some(cond) = tree.child(n, K::Condition).and_then(|c| tree.first_child(c)) else { return self.syntax(cx, n, "while") };
        let id = self.new_loop(cx, label);
        let mark = cx.top().locals.len();
        let (cond, body) = if do_while {
            // The condition sees the body's locals.
            let body = match tree.child(n, K::Body).and_then(|b| tree.first_child(b)) {
                Some(b) if tree.k(b) == K::Block => {
                    let mut out = Vec::new();
                    for s in tree.children(b) {
                        out.push(self.stmt(cx, s)?);
                    }
                    self.emit(cx, b, Expr::Block(out.into_boxed_slice()))
                }
                Some(b) => self.expr(cx, b)?,
                None => self.unit(cx, n),
            };
            (self.expr(cx, cond)?, body)
        } else {
            let c = self.expr(cx, cond)?;
            let body = match tree.child(n, K::Body).and_then(|b| tree.first_child(b)) {
                Some(b) => self.expr(cx, b)?,
                None => self.unit(cx, n),
            };
            (c, body)
        };
        cx.top().locals.truncate(mark);
        cx.top().loops.pop();
        Ok(self.emit(cx, n, Expr::While { cond, body, do_while, id }))
    }

    fn find_loop(&self, cx: &Cx, n: u32, label: Option<&str>) -> R<LoopRef> {
        for fr in cx.frames.iter().rev() {
            let hit = match label {
                None => fr.loops.last(),
                Some(l) => fr.loops.iter().rev().find(|(x, _)| x.as_deref() == Some(l)),
            };
            if let Some(&(_, id)) = hit {
                return Ok(LoopRef { owner: fr.fun, id });
            }
            if !fr.lambda {
                break;
            }
        }
        self.syntax(cx, n, "break / continue target")
    }

    fn ret(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let label = label_of(&f, n);
        let target = match &label {
            Some(l) => cx.frames.iter().rev().find(|fr| fr.labels.iter().any(|x| x == l)).map(|fr| if fr.lambda { ReturnTarget::Lambda(fr.fun) } else { ReturnTarget::Fun(fr.fun) }),
            None => cx.frames.iter().rev().find(|fr| !fr.lambda).filter(|fr| fr.fun != NO_FUN).map(|fr| ReturnTarget::Fun(fr.fun)),
        };
        let Some(target) = target else { return self.syntax(cx, n, "return target") };
        let value = match tree.children(n).find(|&c| tree.k(c) != K::LabelQualifier) {
            Some(v) => Some(self.expr(cx, v)?),
            None => None,
        };
        Ok(self.emit(cx, n, Expr::Return { target, value }))
    }

    // --- Lambdas and references -----------------------------------------------------------------

    /// A lambda; `it`: whether one without a parameter list has the implicit `it` (not where it
    /// is called with no argument: `run { }`, `lazy { }`, a lambda with receiver).
    fn lambda(&mut self, cx: &mut Cx, n: u32, label: Option<String>, recv: Option<STy>, it: bool) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let ptys = self.lambda_params.take();
        let Some(lit) = tree.child(n, K::FunctionLiteral) else { return self.syntax(cx, n, "lambda") };
        let plist = tree.child(lit, K::ValueParameterList);
        let arrow = f.own_token(lit, T::Arrow).is_some();
        let lsym = label.as_ref().map(|l| self.sym(l));
        let fun = Fun { name: self.sym("<lambda>"), kind: FunKind::Lambda, owner: None, receiver: recv.map(|r| Ty { class: match r { STy::Class(c) => c, STy::Unknown => ClassRef::Builtin(BuiltinClass::Any) }, nullable: true }), params: Box::new([]), frame_size: 0, body: Body::Abstract, mods: Mods::default(), label: lsym, pos: self.pos(cx.file, n) };
        self.p.funs.push(fun);
        let fid = (self.p.funs.len() - 1) as FunId;
        let mut frame = Frame::new(fid, true, cx.class());
        if let Some(l) = &label {
            frame.labels.push(l.clone());
        }
        if let Some(r) = recv {
            frame.recv.push(RecvV { slot: RecvSlot::Extension, ty: r, labels: label.iter().cloned().collect() });
        }
        cx.frames.push(frame);
        let r = self.lambda_body(cx, lit, plist, arrow || !it, ptys.unwrap_or_default());
        let size = cx.top().next_slot;
        cx.frames.pop();
        let (params, body) = r?;
        let fm = &mut self.p.funs[fid as usize];
        fm.params = params.into_boxed_slice();
        fm.body = Body::Expr(body);
        fm.frame_size = size;
        Ok(self.emit(cx, n, Expr::Lambda(fid)))
    }

    /// `ptys`: what the callee proves of the parameters' types (`forEach` over a typed list).
    fn lambda_body(&mut self, cx: &mut Cx, lit: u32, plist: Option<u32>, arrow: bool, ptys: Vec<ETy>) -> R<(Vec<Param>, ExprId)> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let mut params = Vec::new();
        match plist {
            Some(l) if arrow || tree.children(l).next().is_some() => {
                for (i, prm) in tree.children(l).filter(|&p| tree.k(p) == K::ValueParameter).enumerate() {
                    if let Some(d) = tree.child(prm, K::DestructuringDeclaration) {
                        let slot = cx.declare("<destructured>", false, STy::Unknown);
                        let binding = self.destructure(cx, d, false);
                        let name = self.sym("<destructured>");
                        params.push(Param { name, slot, default: None, ty: None, destructure: Some(binding) });
                    } else {
                        let pname = f.name(prm).map(|x| String::from_utf8_lossy(x).into_owned()).unwrap_or_else(|| "_".into());
                        let mut ty = self.decl_ety_cx(cx, prm);
                        if !ty.known() {
                            ty = ptys.get(i).copied().unwrap_or_default();
                        }
                        let slot = cx.declare_t(&pname, false, ty);
                        let r = self.recv_fn_decl(cx.file, prm, cx.class(), &cx.tparams(), ty.class);
                        cx.set_recv_fn(r);
                        let name = self.sym(&pname);
                        params.push(Param { name, slot, default: None, ty: None, destructure: None });
                    }
                }
            }
            _ if arrow => {}
            _ => {
                let ty = if ptys.len() == 1 { ptys[0] } else { ETy::default() };
                let slot = cx.declare_t("it", false, ty);
                let name = self.sym("it");
                params.push(Param { name, slot, default: None, ty: None, destructure: None });
            }
        }
        let body = match tree.child(lit, K::Block) {
            Some(b) => {
                let mut out = Vec::new();
                for s in tree.children(b) {
                    out.push(self.stmt(cx, s)?);
                }
                self.emit(cx, b, Expr::Block(out.into_boxed_slice()))
            }
            None => self.unit(cx, lit),
        };
        Ok((params, body))
    }

    fn callable_ref(&mut self, cx: &mut Cx, n: u32) -> R<ExprId> {
        let f = self.kt(cx.file);
        let tree = f.tree;
        let kids: Vec<u32> = tree.children(n).collect();
        let Some(&target) = kids.last() else { return self.syntax(cx, n, "callable reference") };
        if tree.k(target) != K::NameRef {
            return self.syntax(cx, n, "callable reference");
        }
        let name = f.text_str(target).trim_matches('`').to_string();
        let s = self.sym(&name);
        if kids.len() == 1 {
            // `::name`: a local, a member of `this` (bound), a project function or class, a row.
            if self.lookup_local(cx, &name).is_some() {
                return self.syntax(cx, n, "reference to a local");
            }
            for (t, r) in self.receivers(cx) {
                if let STy::Class(ClassRef::Project(c)) = r.ty {
                    if !self.class_funs(c, &name, false).is_empty() || self.class_prop(c, &name).is_some() {
                        let recv = self.emit(cx, n, Expr::This(t));
                        return Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Bound { recv, name: s })));
                    }
                }
            }
            let tops = self.top_funs(cx.file, &name, Some(false), false);
            if tops.len() == 1 {
                return Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Fun(tops[0]))));
            }
            if tops.len() > 1 {
                return self.refuse(cx, n, RefusalKind::StaticDispatch, format!("::{name}"));
            }
            match self.type_name(cx.file, &[name.clone()], cx.class(), &cx.tparams()) {
                TyRes::Class(ClassRef::Project(c)) => {
                    self.project_ctor(cx, n, c)?;
                    return Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Ctor(c))));
                }
                TyRes::Class(cr) => {
                    return match self.rows.constructor(cr, 1, self.gen) {
                        Some(row) => Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Builtin(row)))),
                        None => Err(self.unknown_ctor(cx, n, &name)),
                    };
                }
                _ => {}
            }
            let file = cx.file;
            let explicit = self.explicit_pkg(file, &name);
            let vis = |pkg: &str| self.pkg_visible(file, pkg, &name);
            if let Some(row) = self.rows.top_level(&name, None, self.gen, &vis, explicit.as_deref()) {
                return Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Builtin(row))));
            }
            return Err(self.unknown(cx, n, &name, None));
        }
        let recv = kids[0];
        if tree.k(recv) == K::This {
            let (t, _) = self.this_ref(cx, recv)?;
            let r = self.emit(cx, recv, Expr::This(t));
            return Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Bound { recv: r, name: s })));
        }
        if let Some(segs) = name_chain(&f, recv) {
            if !self.is_value_name(cx, &segs[0]) {
                match self.type_name(cx.file, &segs, cx.class(), &cx.tparams()) {
                    TyRes::Class(c) => return Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Unbound { class: c, name: s }))),
                    res => return Err(self.type_refusal(&res, &segs.join("."), cx.file, recv)),
                }
            }
        }
        let r = self.expr(cx, recv)?;
        Ok(self.emit(cx, n, Expr::CallableRef(RefTarget::Bound { recv: r, name: s })))
    }

    // --- Class relations ------------------------------------------------------------------------

    /// Whether `a` is `b` or a subtype of it (project classes, PSI, the host and builtin
    /// hierarchies).
    fn is_sub(&self, a: ClassRef, b: ClassRef) -> bool {
        if a == b || b == ClassRef::Builtin(BuiltinClass::Any) {
            return true;
        }
        match a {
            ClassRef::Project(c) => {
                if let ClassRef::Project(bc) = b {
                    return self.all_supers(c).contains(&bc);
                }
                std::iter::once(c).chain(self.all_supers(c)).any(|k| self.cm[k as usize].host_bases.iter().any(|&h| admit::is_sub(self.gen, ClassRef::Host(h), b)))
            }
            _ => admit::is_sub(self.gen, a, b),
        }
    }

    /// Whether one value could be an instance of both (one is a subtype of the other, or either
    /// is an interface some class could implement with the other).
    fn may_overlap(&self, a: ClassRef, b: ClassRef) -> bool {
        if self.is_sub(a, b) || self.is_sub(b, a) {
            return true;
        }
        let iface = |c: ClassRef| match c {
            ClassRef::Psi(p) => p.info().kind == psic::PsiKind::Interface,
            ClassRef::Project(p) => self.p.classes[p as usize].kind == ClassKind::Interface,
            _ => false,
        };
        if let (ClassRef::Psi(x), ClassRef::Psi(y)) = (a, b) {
            // Some PSI class implements both.
            return (0..super::psi::gen::CLASSES.len()).any(|i| {
                let c = PsiClass(i as u16);
                psic::is_subclass(self.gen, c, x) && psic::is_subclass(self.gen, c, y)
            });
        }
        iface(a) || iface(b)
    }

    // --- Providers ------------------------------------------------------------------------------

    fn lower_providers(&mut self) {
        for c in 0..self.cm.len() as ClassId {
            if !self.cm[c as usize].host_bases.contains(&HostClass::RuleSetProvider) {
                continue;
            }
            let instance = self.class_funs(c, "instance", false).into_iter().next();
            let mut factories: Vec<(ClassId, Result<Factory, Refusal>)> = Vec::new();
            if let Some(inst) = instance {
                let mut seen = Vec::new();
                self.collect_factories(inst, inst, &mut factories, &mut seen, 0);
            }
            self.providers.push(ProviderLow { class: c, factories });
        }
    }

    fn is_rule_class(&self, c: ClassId) -> bool {
        self.cm[c as usize].host_bases.iter().any(|h| matches!(h, HostClass::Rule | HostClass::BaseRule))
    }

    /// The rule classes a provider's code makes, and how (`instance` and the project functions
    /// and globals it reaches).
    fn collect_factories(&mut self, inst: FunId, fun: FunId, out: &mut Vec<(ClassId, Result<Factory, Refusal>)>, seen: &mut Vec<FunId>, depth: u32) {
        if seen.contains(&fun) || depth > 8 {
            return;
        }
        seen.push(fun);
        let Body::Expr(root) = self.p.funs[fun as usize].body else { return };
        let mut stack = vec![root];
        let mut order = Vec::new();
        while let Some(e) = stack.pop() {
            order.push(e);
            let mut kids = Vec::new();
            admit::expr_children(&self.p, e, &mut kids);
            for k in kids.into_iter().rev() {
                stack.push(k);
            }
        }
        for e in order {
            match self.p.expr(e).clone() {
                Expr::CallableRef(RefTarget::Ctor(c)) if self.is_rule_class(c) => push_factory(out, c, Ok(Factory::Ctor(c))),
                Expr::Lambda(l) => {
                    if let Some((c, fac)) = self.lambda_factory(l) {
                        push_factory(out, c, fac);
                    }
                }
                Expr::Call { callee: Callee::Ctor(c), args, .. } if self.is_rule_class(c) => {
                    // (A call inside a lambda is the lambda's: lambdas are not descended.)
                    let config_param = (fun == inst).then(|| self.p.funs[inst as usize].params.first().map(|p| p.slot)).flatten();
                    let plain = args.len() == 1 && args[0].name.is_none() && config_param.is_some_and(|s| matches!(self.p.expr(args[0].value), Expr::Local(VarRef { depth: 0, slot }) if *slot == s));
                    if plain {
                        push_factory(out, c, Ok(Factory::Ctor(c)));
                    } else if fun == inst {
                        let fac = self.synth_factory(inst, e);
                        push_factory(out, c, fac);
                    } else {
                        let r = Refusal::new(RefusalKind::Provider, "rule constructed in a helper", self.p.loc(self.p.pos(e)));
                        push_factory(out, c, Err(r));
                    }
                }
                Expr::Call { callee: Callee::Fun(f2), .. } => self.collect_factories(inst, f2, out, seen, depth + 1),
                Expr::Global(g) => {
                    // Globals have no `FunId`: their initialiser is scanned directly.
                    if let Body::Expr(ge) = self.p.globals[g as usize].init {
                        self.collect_in_expr(ge, out);
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_in_expr(&mut self, root: ExprId, out: &mut Vec<(ClassId, Result<Factory, Refusal>)>) {
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            match self.p.expr(e).clone() {
                Expr::CallableRef(RefTarget::Ctor(c)) if self.is_rule_class(c) => push_factory(out, c, Ok(Factory::Ctor(c))),
                Expr::Lambda(l) => {
                    if let Some((c, fac)) = self.lambda_factory(l) {
                        push_factory(out, c, fac);
                    }
                    continue;
                }
                _ => {}
            }
            admit::expr_children(&self.p, e, &mut stack);
        }
    }

    /// `{ config -> RuleX(config) }` / `{ RuleX(it) }`: the rule class and its factory.
    fn lambda_factory(&self, l: FunId) -> Option<(ClassId, Result<Factory, Refusal>)> {
        let fm = &self.p.funs[l as usize];
        let Body::Expr(b) = fm.body else { return None };
        let mut e = b;
        loop {
            match self.p.expr(e) {
                Expr::Block(items) if items.len() == 1 => e = items[0],
                Expr::Return { value: Some(v), .. } => e = *v,
                _ => break,
            }
        }
        let Expr::Call { callee: Callee::Ctor(c), args, .. } = self.p.expr(e) else { return None };
        let c = *c;
        if !self.is_rule_class(c) {
            return None;
        }
        if fm.params.len() != 1 {
            return Some((c, Err(Refusal::new(RefusalKind::Provider, "rule factory lambda", self.p.loc(fm.pos)))));
        }
        let plain = args.len() == 1 && args[0].name.is_none() && matches!(self.p.expr(args[0].value), Expr::Local(VarRef { depth: 0, slot }) if *slot == fm.params[0].slot);
        if plain {
            return Some((c, Ok(Factory::Ctor(c))));
        }
        if self.captures(b, 0) {
            return Some((c, Err(Refusal::new(RefusalKind::Provider, "rule factory captures the provider's state", self.p.loc(fm.pos)))));
        }
        Some((c, Ok(Factory::Fun(l))))
    }

    /// Whether an expression (of a frame `depth` frames below the lambda) reads a local or
    /// receiver of a frame outside the lambda.
    fn captures(&self, root: ExprId, depth: u16) -> bool {
        let mut stack = vec![(root, depth)];
        while let Some((e, d)) = stack.pop() {
            match self.p.expr(e) {
                Expr::Local(v) | Expr::DelegatedLocal(v) if v.depth > d => return true,
                Expr::This(t) if t.depth > d => return true,
                Expr::Call { recv: Recv::This(t), .. } | Expr::Get { recv: Recv::This(t), .. } if t.depth > d => return true,
                Expr::Lambda(l) => {
                    if let Body::Expr(b) = self.p.funs[*l as usize].body {
                        stack.push((b, d + 1));
                    }
                }
                _ => {}
            }
            let mut kids = Vec::new();
            admit::expr_children(&self.p, e, &mut kids);
            stack.extend(kids.into_iter().map(|k| (k, d)));
        }
        false
    }

    /// 1.x `RuleX(config, extra)` inside `instance(config)`: the call re-lowered as a function of
    /// the configuration.
    fn synth_factory(&mut self, inst: FunId, call: ExprId) -> Result<Factory, Refusal> {
        let (file, node) = self.nodes[call as usize];
        let Some(pname) = self.p.funs[inst as usize].params.first().map(|p| self.p.sym(p.name).to_string()) else {
            return Err(Refusal::new(RefusalKind::Provider, "instance()", self.p.loc(self.p.pos(call))));
        };
        let fun = Fun { name: self.sym("<factory>"), kind: FunKind::Lambda, owner: None, receiver: None, params: Box::new([]), frame_size: 0, body: Body::Abstract, mods: Mods::default(), label: None, pos: self.pos(file, node) };
        self.p.funs.push(fun);
        let fid = (self.p.funs.len() - 1) as FunId;
        let mut cx = Cx { file, frames: vec![Frame::new(fid, true, None)] };
        let slot = cx.declare(&pname, false, STy::Unknown);
        let name = self.sym(&pname);
        match self.expr(&mut cx, node) {
            Ok(e) => {
                let fm = &mut self.p.funs[fid as usize];
                fm.params = Box::new([Param { name, slot, default: None, ty: None, destructure: None }]);
                fm.body = Body::Expr(e);
                fm.frame_size = cx.frames[0].next_slot;
                Ok(Factory::Fun(fid))
            }
            Err(r) => Err(Refusal { kind: RefusalKind::Provider, construct: format!("rule factory: {}", r.construct), loc: r.loc, via: vec![r.kind.id()] }),
        }
    }
}

fn push_factory(out: &mut Vec<(ClassId, Result<Factory, Refusal>)>, c: ClassId, f: Result<Factory, Refusal>) {
    if !out.iter().any(|(k, _)| *k == c) {
        out.push((c, f));
    }
}

/// `a.b.c` of plain names: its segments.
fn name_chain(f: &KtFile, n: u32) -> Option<Vec<String>> {
    let tree = f.tree;
    match tree.k(n) {
        K::NameRef => Some(vec![f.text_str(n).trim_matches('`').to_string()]),
        K::DotQualified => {
            let mut kids = tree.children(n);
            let (l, r) = (kids.next()?, kids.next()?);
            if tree.k(r) != K::NameRef {
                return None;
            }
            let mut segs = name_chain(f, l)?;
            segs.push(f.text_str(r).trim_matches('`').to_string());
            Some(segs)
        }
        _ => None,
    }
}

/// A construct's text for a refusal: the first line, at most 60 characters.
fn short(s: &str) -> String {
    let line = s.lines().next().unwrap_or("").trim();
    let mut out: String = line.chars().take(60).collect();
    if out.len() < line.len() || s.lines().nth(1).is_some() {
        out.push('…');
    }
    out
}

/// A Kotlin string or character escape.
fn unescape(e: &str) -> Option<String> {
    let rest = e.strip_prefix('\\')?;
    Some(match rest {
        "n" => "\n".into(),
        "t" => "\t".into(),
        "r" => "\r".into(),
        "b" => "\u{8}".into(),
        "\\" => "\\".into(),
        "\"" => "\"".into(),
        "'" => "'".into(),
        "$" => "$".into(),
        u if u.starts_with('u') && u.len() == 5 => {
            // A surrogate (half of a pair written as two escapes) has no UTF-8 form, and the IR's
            // strings are UTF-8: refused (`string escape`) rather than replaced.
            let v = u32::from_str_radix(&u[1..], 16).ok()?;
            String::from_utf16(&[v as u16]).ok()?
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// A readable form of the program (tests, `expected-ir.txt` of the language fixtures).
// ---------------------------------------------------------------------------------------------

/// The program as text: classes, functions and globals with their bodies as s-expressions.
/// Rows print as `row`, so the text does not depend on the table's numbering.
pub fn render(p: &Program) -> String {
    let mut out = String::new();
    let fname = |f: FunId| -> String {
        let fm = &p.funs[f as usize];
        match fm.owner {
            Some(c) => format!("{}.{}", p.sym(p.classes[c as usize].name), p.sym(fm.name)),
            None => p.sym(fm.name).to_string(),
        }
    };
    let body = |b: &Body| -> String {
        match b {
            Body::Expr(e) => expr_text(p, *e),
            Body::Abstract => "abstract".into(),
            Body::Refused(r) => format!("REFUSED {}", p.refusals[*r as usize].message()),
        }
    };
    for (i, c) in p.classes.iter().enumerate() {
        out.push_str(&format!("class #{i} {} {:?}", p.sym(c.fq), c.kind));
        if let Some(s) = c.superclass {
            out.push_str(&format!(" : {}", super_text(p, s)));
        }
        for s in c.interfaces.iter() {
            out.push_str(&format!(" , {}", super_text(p, *s)));
        }
        out.push('\n');
        if let Some(r) = c.init_refused {
            out.push_str(&format!("  init REFUSED {}\n", p.refusals[r as usize].message()));
        }
        let params: Vec<String> = c.ctor_params.iter().map(|q| format!("{}@{}", p.sym(q.name), q.slot)).collect();
        if !params.is_empty() || !c.super_args.is_empty() {
            let sa: Vec<String> = c.super_args.iter().map(|a| arg_text(p, a)).collect();
            out.push_str(&format!("  ctor ({}) super ({})\n", params.join(", "), sa.join(", ")));
        }
        for s in c.init.iter() {
            match s {
                InitStep::Field { field, init } => out.push_str(&format!("  init field {} = {}\n", p.sym(c.fields[*field as usize].name), expr_text(p, *init))),
                InitStep::Delegate { field, delegate } => out.push_str(&format!("  init field {} by {}\n", p.sym(c.fields[*field as usize].name), expr_text(p, *delegate))),
                InitStep::Block(b) => out.push_str(&format!("  init {}\n", expr_text(p, *b))),
            }
        }
        for e in c.entries.iter() {
            let a: Vec<String> = e.args.iter().map(|a| arg_text(p, a)).collect();
            out.push_str(&format!("  entry {}({})\n", p.sym(e.name), a.join(", ")));
        }
    }
    for (i, f) in p.funs.iter().enumerate() {
        if matches!(f.kind, FunKind::Lambda | FunKind::Local) {
            continue;
        }
        let params: Vec<String> = f.params.iter().map(|q| format!("{}@{}", p.sym(q.name), q.slot)).collect();
        let recv = f.receiver.map(|r| format!("{}.", ty_text(p, &r))).unwrap_or_default();
        out.push_str(&format!("fun #{i} {:?} {recv}{}({}) = {}\n", f.kind, fname(i as FunId), params.join(", "), body(&f.body)));
    }
    for (i, g) in p.globals.iter().enumerate() {
        out.push_str(&format!("global #{i} {} = {}\n", p.sym(g.fq), body(&g.init)));
    }
    out
}

fn super_text(p: &Program, s: SuperRef) -> String {
    match s {
        SuperRef::Project(c) => p.sym(p.classes[c as usize].name).to_string(),
        SuperRef::Host(h) => format!("{h:?}"),
    }
}

fn arg_text(p: &Program, a: &Arg) -> String {
    match a.name {
        Some(n) => format!("{}={}", p.sym(n), expr_text(p, a.value)),
        None => expr_text(p, a.value),
    }
}

fn recv_text(p: &Program, r: &Recv) -> String {
    match r {
        Recv::None => "_".into(),
        Recv::Expr(e) => expr_text(p, *e),
        Recv::This(t) => this_text(*t),
        Recv::Implicit(ts) => format!("implicit{:?}", ts.iter().map(|t| this_text(*t)).collect::<Vec<_>>()),
        Recv::Object(o) => format!("object:{}", p.sym(p.classes[*o as usize].name)),
        Recv::Static(h) => format!("static:{h:?}"),
        Recv::Super { this, qualifier } => format!("super{}:{}", qualifier.map(|q| format!("<{}>", admit::class_name(q))).unwrap_or_default(), this_text(*this)),
    }
}

fn this_text(t: ThisRef) -> String {
    let s = match t.slot {
        RecvSlot::Dispatch => "this",
        RecvSlot::Extension => "ext",
    };
    format!("{s}^{}", t.depth)
}

fn ty_text(p: &Program, t: &Ty) -> String {
    let n = match t.class {
        ClassRef::Project(c) => p.sym(p.classes[c as usize].name).to_string(),
        c => admit::class_name(c),
    };
    if t.nullable {
        format!("{n}?")
    } else {
        n
    }
}

fn lvalue_text(p: &Program, l: &LValue) -> String {
    match l {
        LValue::Local(v) => format!("${}^{}", v.slot, v.depth),
        LValue::Field { this, field } => format!("{}.#{field}", this_text(*this)),
        LValue::Prop { recv, name } => format!("{}.{}", recv_text(p, recv), p.sym(*name)),
        LValue::Global(g) => format!("global:{}", p.sym(p.globals[*g as usize].name)),
        LValue::Index { recv, index } => format!("{}[{}]", expr_text(p, *recv), index.iter().map(|i| expr_text(p, *i)).collect::<Vec<_>>().join(", ")),
    }
}

fn fun_ref(p: &Program, f: FunId) -> String {
    let fm = &p.funs[f as usize];
    match fm.owner {
        Some(c) => format!("{}.{}#{f}", p.sym(p.classes[c as usize].name), p.sym(fm.name)),
        None => format!("{}#{f}", p.sym(fm.name)),
    }
}

fn lambda_text(p: &Program, f: FunId) -> String {
    let fm = &p.funs[f as usize];
    let params: Vec<String> = fm
        .params
        .iter()
        .map(|q| match &q.destructure {
            Some(Binding::Destructure(s)) => format!("({})", s.iter().map(|x| x.map_or("_".to_string(), |x| format!("${x}"))).collect::<Vec<_>>().join(", ")),
            _ => format!("{}@{}", p.sym(q.name), q.slot),
        })
        .collect();
    let label = fm.label.map(|l| format!("{}@", p.sym(l))).unwrap_or_default();
    let recv = fm.receiver.map(|r| format!(" recv {}", ty_text(p, &r))).unwrap_or_default();
    let b = match fm.body {
        Body::Expr(e) => expr_text(p, e),
        Body::Abstract => "abstract".into(),
        Body::Refused(r) => format!("REFUSED {}", p.refusals[r as usize].message()),
    };
    format!("{label}{{#{f}{recv} ({}) -> {b}}}", params.join(", "))
}

/// An expression as an s-expression.
pub fn expr_text(p: &Program, e: ExprId) -> String {
    let x = |e: ExprId| expr_text(p, e);
    match p.expr(e) {
        Expr::Lit(l) => match l {
            Lit::Str(s) => format!("{:?}", p.sym(*s)),
            Lit::Char(c) => format!("'{}'", char::from_u32(*c as u32).unwrap_or('?')),
            l => format!("{l:?}"),
        },
        Expr::Template(parts) => {
            let s: Vec<String> = parts
                .iter()
                .map(|t| match t {
                    TemplatePart::Str(s) => format!("{:?}", p.sym(*s)),
                    TemplatePart::Expr(e) => x(*e),
                })
                .collect();
            format!("(template {})", s.join(" "))
        }
        Expr::Local(v) => format!("${}^{}", v.slot, v.depth),
        Expr::Let { slot, init, delegated } => format!("(let{} ${slot} {})", if *delegated { " by" } else { "" }, init.map(x).unwrap_or_default()),
        Expr::DelegatedLocal(v) => format!("$by{}^{}", v.slot, v.depth),
        Expr::Destructure { binding, init } => format!("(destructure {binding:?} {})", x(*init)),
        Expr::LocalFun { slot, fun } => format!("(localfun ${slot} {})", lambda_text(p, *fun)),
        Expr::Assign { target, value } => format!("(= {} {})", lvalue_text(p, target), x(*value)),
        Expr::AugAssign { target, op, value, mode } => format!("({op:?}= {mode:?} {} {})", lvalue_text(p, target), x(*value)),
        Expr::IncDec { target, delta, prefix } => format!("(incdec {delta} {} {})", if *prefix { "pre" } else { "post" }, lvalue_text(p, target)),
        Expr::This(t) => this_text(*t),
        Expr::Field { this, field } => format!("{}.#{field}", this_text(*this)),
        Expr::Get { recv, name, safe } => format!("{}{}{}", recv_text(p, recv), if *safe { "?." } else { "." }, p.sym(*name)),
        Expr::Global(g) => format!("global:{}", p.sym(p.globals[*g as usize].name)),
        Expr::Object(o) => format!("object:{}", p.sym(p.classes[*o as usize].name)),
        Expr::EnumEntry { class, ordinal } => format!("{}#{ordinal}", p.sym(p.classes[*class as usize].name)),
        Expr::Constant(_) => "row".into(),
        Expr::Call { callee, recv, safe, args, type_args } => {
            let c = match callee {
                Callee::Fun(f) => format!("fun:{}", fun_ref(p, *f)),
                Callee::Ext(fs) => format!("ext:[{}]", fs.iter().map(|f| fun_ref(p, *f)).collect::<Vec<_>>().join(" ")),
                Callee::Method(s) => format!("method:{}", p.sym(*s)),
                Callee::Builtin(_) => "row".into(),
                Callee::Ctor(c) => format!("new:{}", p.sym(p.classes[*c as usize].name)),
                Callee::Invoke => "invoke".into(),
            };
            let a: Vec<String> = args.iter().map(|a| arg_text(p, a)).collect();
            let t = if type_args.is_empty() { String::new() } else { format!("<{}>", type_args.iter().map(|t| ty_text(p, t)).collect::<Vec<_>>().join(", ")) };
            format!("({c}{t}{} {} [{}])", if *safe { "?" } else { "" }, recv_text(p, recv), a.join(", "))
        }
        Expr::Lambda(f) => lambda_text(p, *f),
        Expr::CallableRef(t) => match t {
            RefTarget::Fun(f) => format!("::{}", fun_ref(p, *f)),
            RefTarget::Ctor(c) => format!("::new:{}", p.sym(p.classes[*c as usize].name)),
            RefTarget::Bound { recv, name } => format!("{}::{}", x(*recv), p.sym(*name)),
            RefTarget::Unbound { class, name } => format!("{}::{}", ty_text(p, &Ty { class: *class, nullable: false }), p.sym(*name)),
            RefTarget::Builtin(_) => "::row".into(),
            RefTarget::Class(c) => format!("{}::class", ty_text(p, &Ty { class: *c, nullable: false })),
        },
        Expr::Block(items) => format!("{{{}}}", items.iter().map(|i| x(*i)).collect::<Vec<_>>().join("; ")),
        Expr::If { cond, then, els } => format!("(if {} {}{})", x(*cond), x(*then), els.map(|e| format!(" {}", x(e))).unwrap_or_default()),
        Expr::When(w) => {
            let mut s = String::from("(when");
            if let Some(sub) = w.subject {
                s.push_str(&format!(" {}{}", w.subject_slot.map(|k| format!("${k}=")).unwrap_or_default(), x(sub)));
            }
            for b in w.branches.iter() {
                let conds: Vec<String> = b
                    .conds
                    .iter()
                    .map(|c| match c {
                        WhenCond::Value(v) => x(*v),
                        WhenCond::Is { ty, negated } => format!("{}is {}", if *negated { "!" } else { "" }, ty_text(p, ty)),
                        WhenCond::In { range, negated } => format!("{}in {}", if *negated { "!" } else { "" }, x(*range)),
                    })
                    .collect();
                s.push_str(&format!(" [{}{} -> {}]", conds.join(", "), b.guard.map(|g| format!(" if {}", x(g))).unwrap_or_default(), x(b.body)));
            }
            if let Some(e) = w.els {
                s.push_str(&format!(" [else -> {}]", x(e)));
            }
            s.push(')');
            s
        }
        Expr::For { binding, iter, body, id } => format!("(for#{id} {binding:?} {} {})", x(*iter), x(*body)),
        Expr::While { cond, body, do_while, id } => format!("({}#{id} {} {})", if *do_while { "do-while" } else { "while" }, x(*cond), x(*body)),
        Expr::Break(l) => format!("(break {}#{})", owner_text(l.owner), l.id),
        Expr::Continue(l) => format!("(continue {}#{})", owner_text(l.owner), l.id),
        Expr::Return { target, value } => {
            let t = match target {
                ReturnTarget::Fun(f) => format!("fun#{f}"),
                ReturnTarget::Lambda(f) => format!("lambda#{f}"),
            };
            format!("(return@{t}{})", value.map(|v| format!(" {}", x(v))).unwrap_or_default())
        }
        Expr::Throw(e) => format!("(throw {})", x(*e)),
        Expr::Binary { op, l, r } => format!("({op:?} {} {})", x(*l), x(*r)),
        Expr::Logic { and, l, r } => format!("({} {} {})", if *and { "&&" } else { "||" }, x(*l), x(*r)),
        Expr::Unary { op, e } => format!("({op:?} {})", x(*e)),
        Expr::Elvis { l, r } => format!("(?: {} {})", x(*l), x(*r)),
        Expr::NotNull(e) => format!("(!! {})", x(*e)),
        Expr::Is { e, ty, negated } => format!("({}is {} {})", if *negated { "!" } else { "" }, x(*e), ty_text(p, ty)),
        Expr::As { e, ty, safe } => format!("(as{} {} {})", if *safe { "?" } else { "" }, x(*e), ty_text(p, ty)),
        Expr::Index { recv, index } => format!("{}[{}]", x(*recv), index.iter().map(|i| x(*i)).collect::<Vec<_>>().join(", ")),
    }
}

fn owner_text(f: FunId) -> String {
    if f == NO_FUN {
        "init".into()
    } else {
        format!("#{f}")
    }
}
