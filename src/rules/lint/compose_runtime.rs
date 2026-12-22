//! Androidx compose runtime lint: the checks that ship inside the library's AAR.
//!
//! Two registries, as lint 9.6 loads them from `androidx.compose.runtime` 1.13.0:
//!
//! - `RuntimeIssueRegistry` (`runtime`'s `lint.jar`), source
//!   https://github.com/androidx/androidx/tree/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint
//!   (`compose/lint/common` has the helpers they share);
//! - `RetainIssueRegistry` (`runtime-retain`'s `lint.jar`), source
//!   https://github.com/androidx/androidx/tree/androidx-main/compose/runtime/runtime-retain-lint/src/main/java/androidx/compose/runtime/retain/lint
//!
//! Ported: ComposableNaming, ComposableLambdaParameterNaming, ComposableLambdaParameterPosition,
//! CompositionLocalNaming, AutoboxingStateCreation, RememberReturnType (runtime) and
//! RetainUnitType (retain). The registries' checks that need resolved types have modules of their
//! own on the typed pass: `compose_coroutine_creation`, `unremembered_state`,
//! `mutable_collection_mutable_state`, `autoboxing_state_value_property`,
//! `remember_in_composition`, `frequently_changing_value`, `opaque_unit_key`, `produce_state`,
//! `compose_retain`, `composable_flow_operator` and `composable_state_flow_value`. Kotlin only
//! (greenlight does not read Java).
//!
//! The four naming issues are about declarations, and names and imports decide them:
//!
//! - `ComposableNamingDetector` and `ComposableLambdaParameterDetector` visit every `UMethod`
//!   annotated `androidx.compose.runtime.Composable` and ask whether it returns `Unit`. A method is
//!   a top-level or member function (a local function is a lambda in UAST, and is not visited) or
//!   a property's getter. (Setters and constructors are methods too, but `@Composable` cannot be
//!   put on them in code that compiles: they are not looked at.)
//! - `CompositionLocalNamingDetector` visits every `UVariable` that is neither a parameter nor a
//!   local property, which leaves the fields: the properties that have a backing field.
//!
//! What they need from the compiler, and greenlight does not have:
//!
//! - the return type of a function whose body is an expression and whose return type is not
//!   written (`@Composable fun Foo() = Column { … }`), and of a getter of a property whose type
//!   is not written. Nothing is reported about those: this is the one known gap of the two
//!   `Composable…` detectors.
//! - the type of a property that is not written and whose initializer is something other than a
//!   call of one of the runtime's `compositionLocalOf` factories (`val x = LocalFoo`). Nothing is
//!   reported about those either.
//! - whether a type is an alias of `Unit` or of a function type: a type is taken as written.
//!
//! The three call checks are about the type the compiler infers for a generic call, and are
//! ported for the calls whose type the source spells out (see each section): an explicit type
//! argument, a literal argument where nothing else constrains the type, a lambda whose result is
//! a statement. Every other call is left alone: a call whose type needs the declarations of other
//! files or libraries (`remember { startServices() }`, `mutableStateOf(count)`) is the known gap.
//!
//! The calls are matched as lint matches them, by the declaration they resolve to: the callee's
//! simple name and the file's imports (an aliased import too: `import …mutableStateOf as msf`
//! makes `msf(0)` that call, and lint reports it at `msf`), or a call qualified with the package.

use super::types::Typed;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static COMPOSABLE_NAMING: RuleMeta = RuleMeta {
    id: "ComposableNaming",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static LAMBDA_PARAMETER_NAMING: RuleMeta = RuleMeta {
    id: "ComposableLambdaParameterNaming",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static LAMBDA_PARAMETER_POSITION: RuleMeta = RuleMeta {
    id: "ComposableLambdaParameterPosition",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static COMPOSITION_LOCAL_NAMING: RuleMeta = RuleMeta {
    id: "CompositionLocalNaming",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

/// `AutoboxingStateCreationDetector`: `Category.PERFORMANCE`, `Severity.INFORMATIONAL`, scope
/// `JAVA_FILE` only (not test sources).
pub static AUTOBOXING_STATE_CREATION: RuleMeta = RuleMeta {
    id: "AutoboxingStateCreation",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

/// `RememberDetector`: `Category.CORRECTNESS`, `Severity.ERROR`.
pub static REMEMBER_RETURN_TYPE: RuleMeta = RuleMeta {
    id: "RememberReturnType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

/// `RetainDetector.RetainUnitType` (the retain registry): `Category.CORRECTNESS`, `Severity.ERROR`.
pub static RETAIN_UNIT_TYPE: RuleMeta = RuleMeta {
    id: "RetainUnitType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &COMPOSABLE_NAMING,
    &LAMBDA_PARAMETER_NAMING,
    &LAMBDA_PARAMETER_POSITION,
    &COMPOSITION_LOCAL_NAMING,
    &AUTOBOXING_STATE_CREATION,
    &REMEMBER_RETURN_TYPE,
    &RETAIN_UNIT_TYPE,
];

/// Issues of these registries that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[
];

const RUNTIME: &[u8] = b"androidx.compose.runtime";
const COMPOSABLE: &[&str] = &["androidx.compose.runtime.Composable"];
/// `JvmName`, `JvmStatic`, `JvmField`: in `kotlin.jvm`, imported into every file.
const JVM_STATIC: &[&str] = &["kotlin.jvm.JvmStatic"];
const JVM_FIELD: &[&str] = &["kotlin.jvm.JvmField"];
const JVM_NAME: &[&str] = &["kotlin.jvm.JvmName"];
const UNIT: &[&str] = &["kotlin.Unit"];

/// The functions of `androidx.compose.runtime` that return a `ProvidableCompositionLocal`.
const LOCAL_FACTORIES: &[&str] = &[
    "androidx.compose.runtime.compositionLocalOf",
    "androidx.compose.runtime.staticCompositionLocalOf",
    "androidx.compose.runtime.compositionLocalWithComputedDefaultOf",
    "androidx.compose.runtime.compositionLocalWithHostDefaultOf",
];

/// `CompositionLocal` is sealed and `ProvidableCompositionLocal`'s constructor is internal: these
/// are the only two types that inherit from `CompositionLocal` that code outside the runtime can
/// name.
const LOCAL_TYPES: &[&str] = &["androidx.compose.runtime.CompositionLocal", "androidx.compose.runtime.ProvidableCompositionLocal"];

/// The top-level functions whose calls these checks look at, or at whose arguments they look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Callee {
    MutableStateOf,
    StructuralEqualityPolicy,
    Remember,
    Retain,
    RememberSaveable,
    ListSaver,
    MapSaver,
    Saver,
    AutoSaver,
}

/// Each callee's fully qualified name.
pub(super) const CALLEES: &[(Callee, &str)] = &[
    (Callee::MutableStateOf, "androidx.compose.runtime.mutableStateOf"),
    (Callee::Remember, "androidx.compose.runtime.remember"),
    (Callee::Retain, "androidx.compose.runtime.retain.retain"),
    (Callee::StructuralEqualityPolicy, "androidx.compose.runtime.structuralEqualityPolicy"),
    (Callee::RememberSaveable, "androidx.compose.runtime.saveable.rememberSaveable"),
    (Callee::ListSaver, "androidx.compose.runtime.saveable.listSaver"),
    (Callee::MapSaver, "androidx.compose.runtime.saveable.mapSaver"),
    (Callee::Saver, "androidx.compose.runtime.saveable.Saver"),
    (Callee::AutoSaver, "androidx.compose.runtime.saveable.autoSaver"),
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Fun, K::Property, K::PrimaryConstructor, K::Call]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let kind = f.tree.k(n);
        if kind == K::Call {
            // The simple names first: one byte comparison for every other call of the file.
            if let Some(name @ (b"mutableStateOf" | b"remember" | b"retain")) = callee_name(f, n) {
                call(f, n, name, out);
            }
            return;
        }
        if kind == K::PrimaryConstructor {
            constructor_properties(f, n, out);
            return;
        }
        // Functions and properties as lint sees them, methods and fields: not local ones.
        if !matches!(f.tree.parent_of(n).map(|p| f.tree.k(p)), Some(K::File) | Some(K::ClassBody)) {
            return;
        }
        if kind == K::Fun {
            function(f, n, out);
        } else {
            accessors(f, n, out);
            composition_local(f, n, out);
        }
    }

    /// Calls through an aliased import (`import androidx.compose.runtime.remember as rem`), which
    /// `node` does not see by name. A file without such an import costs one pass over its imports.
    fn wants_kt_file(&self) -> bool {
        true
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        for_aliased_calls(f, &[Callee::MutableStateOf, Callee::Remember, Callee::Retain], |f, n, name, out| call(f, n, name, out), out);
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn typed_issues(&self) -> Option<&'static [&'static RuleMeta]> {
        static TYPED: [&RuleMeta; 3] = [&AUTOBOXING_STATE_CREATION, &REMEMBER_RETURN_TYPE, &RETAIN_UNIT_TYPE];
        Some(&TYPED)
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        if let Some(name @ (b"mutableStateOf" | b"remember" | b"retain")) = callee_name(cx.f, n) {
            typed_call(cx, n, name, out);
        }
    }
}

fn call(f: &KtFile, n: u32, name: &[u8], out: &mut Sink) {
    match resolve_call(f, n, name) {
        Some(Callee::MutableStateOf) => autoboxing(f, n, None, out),
        Some(Callee::Remember) => remembers_unit(f, n, name, &REMEMBER_RETURN_TYPE, None, out),
        Some(Callee::Retain) => remembers_unit(f, n, name, &RETAIN_UNIT_TYPE, None, out),
        _ => {}
    }
}

/// The typed pass: what `call` leaves to types (a value that is no literal, a lambda that ends
/// in a call), with the expression types the resolver finds.
fn typed_call(cx: &mut Typed, n: u32, name: &[u8], out: &mut Sink) {
    let f = cx.f;
    let which = resolve_call(f, n, name);
    if which.is_none() {
        return;
    }
    let mut type_of = |e: u32| cx.sem.type_of(e);
    match which {
        Some(Callee::MutableStateOf) => autoboxing(f, n, Some(&mut type_of), out),
        Some(Callee::Remember) => remembers_unit(f, n, name, &REMEMBER_RETURN_TYPE, Some(&mut type_of), out),
        Some(Callee::Retain) => remembers_unit(f, n, name, &RETAIN_UNIT_TYPE, Some(&mut type_of), out),
        _ => {}
    }
}

/// An expression's type from the resolver, for the typed pass.
type TypeOf<'t> = Option<&'t mut dyn FnMut(u32) -> crate::sem::ty::Ty>;

// --- resolving calls by the file's imports ------------------------------------------------------

/// The last segment of a fully qualified name.
pub(super) fn last_segment(fq: &str) -> &[u8] {
    let b = fq.as_bytes();
    match b.iter().rposition(|&c| c == b'.') {
        Some(i) => &b[i + 1..],
        None => b,
    }
}

fn package_of(fq: &str) -> &[u8] {
    let b = fq.as_bytes();
    &b[..b.iter().rposition(|&c| c == b'.').unwrap_or(0)]
}

fn fq_of(c: Callee) -> &'static str {
    CALLEES.iter().find(|(k, _)| *k == c).map(|(_, fq)| *fq).unwrap_or("")
}

/// Which of `CALLEES` a call whose callee is the simple name `name` resolves to, as lint's
/// `visitMethodCall` would see it: unqualified, through the file's imports (`refers_to`, aliases
/// included), or qualified with the callee's package (`androidx.compose.runtime.remember { … }`).
/// A call on any other receiver is a member or an extension: none of these.
pub(super) fn resolve_call(f: &KtFile, call: u32, name: &[u8]) -> Option<Callee> {
    if let Some(p) = f.tree.parent_of(call).filter(|&p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)) {
        let (receiver, selector) = qualified_parts(f, p)?;
        if selector != call {
            // The call is the receiver: `remember { … }.toString()`.
            return resolve_unqualified(f, name);
        }
        if f.tree.k(p) != K::DotQualified {
            return None;
        }
        let r = f.text(receiver);
        return CALLEES.iter().find(|(_, fq)| last_segment(fq) == name && package_of(fq) == r).map(|(c, _)| *c);
    }
    resolve_unqualified(f, name)
}

fn resolve_unqualified(f: &KtFile, name: &[u8]) -> Option<Callee> {
    // An explicit import of the name (or under it, as an alias) decides.
    if let Some(path) = imported(f, name) {
        return CALLEES.iter().find(|(_, fq)| fq.as_bytes() == path).map(|(c, _)| *c);
    }
    CALLEES.iter().find(|(_, fq)| last_segment(fq) == name && refers_to(f, name, fq)).map(|(c, _)| *c)
}

/// Whether a declaration of this file may be what a call of `name` resolves to, rather than the
/// library function the file's imports name: the compiler looks at local declarations, then at
/// the members of the classes around the call (and their companions), then (below an explicit
/// import of the name, above a `*` import) at the declarations of the file's package, before the
/// imports. lint resolves the call, so a call one of those declarations takes is not the library's
/// (measured: a member `remember`, a local `fun remember` declared before the call, a parameter or
/// local `val` of a function type, a top-level `fun remember` of the file under `import …*`; an
/// explicit import beats the file's own top-level function, and a local function declared after
/// the call does not count). Whether such a declaration is applicable to the call's arguments is
/// the compiler's question: any one of the name counts here (a miss, never a guess). For a call
/// on a receiver (`a.name(…)`) only extension functions can be in the way. What other files
/// declare (the package's other files, supertypes, receivers of lambdas) is not seen.
///
/// Only asked where a finding is about to be reported.
pub(super) fn shadowed(f: &KtFile, call: u32, name: &[u8]) -> bool {
    let qualified = f
        .tree
        .parent_of(call)
        .filter(|&p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified))
        .and_then(|p| qualified_parts(f, p))
        .is_some_and(|(_, s)| s == call);
    let declares = |d: u32| -> bool {
        match f.tree.k(d) {
            K::Fun => f.name(d) == Some(name) && (!qualified || receiver_type(f, d).is_some()),
            K::Property | K::Class | K::ObjectDeclaration => !qualified && f.name(d) == Some(name),
            _ => false,
        }
    };
    let mut child = call;
    while let Some(p) = f.tree.parent_of(child) {
        match f.tree.k(p) {
            // Local declarations count from where they are declared on.
            K::Block => {
                if f.tree.children(p).take_while(|&s| s < child).any(|s| declares(s)) {
                    return true;
                }
            }
            K::ClassBody => {
                for m in f.tree.children(p) {
                    if declares(m) {
                        return true;
                    }
                    if f.tree.k(m) == K::ObjectDeclaration && is_companion(f, m) {
                        if let Some(body) = f.tree.child(m, K::ClassBody) {
                            if f.tree.children(body).any(|c| declares(c)) {
                                return true;
                            }
                        }
                    }
                }
                if !qualified {
                    let ctor = f.tree.parent_of(p).and_then(|c| f.tree.child(c, K::PrimaryConstructor));
                    if ctor.is_some_and(|c| value_params(f, c).any(|prm| f.name(prm) == Some(name))) {
                        return true;
                    }
                }
            }
            K::Fun | K::FunctionLiteral | K::SecondaryConstructor | K::PropertyAccessor | K::PrimaryConstructor if !qualified => {
                if f.tree.k(child) != K::ValueParameterList && value_params(f, p).any(|prm| f.name(prm) == Some(name)) {
                    return true;
                }
            }
            K::File => {
                // An explicit import of the name (or an alias) comes before the package.
                if imported(f, name).is_none() && f.tree.children(p).any(|d| declares(d)) {
                    return true;
                }
            }
            _ => {}
        }
        child = p;
    }
    false
}

/// Runs `visit` on every call whose callee is an alias that the file's imports give one of
/// `callees` under another name. Nothing is allocated, and the tree is not walked, unless the
/// file has such an import.
pub(super) fn for_aliased_calls(f: &KtFile, callees: &[Callee], visit: impl Fn(&KtFile, u32, &[u8], &mut Sink), out: &mut Sink) {
    let mut aliases: Vec<&[u8]> = Vec::new();
    for i in imports(f) {
        let Some(alias) = i.alias else { continue };
        let own = callees.iter().any(|&c| {
            let fq = fq_of(c);
            fq.as_bytes() == i.path && alias != last_segment(fq)
        });
        // An alias that is itself one of the simple names `node` looks for is handled there.
        if own && !callees.iter().any(|&c| last_segment(fq_of(c)) == alias) && !aliases.contains(&alias) {
            aliases.push(alias);
        }
    }
    if aliases.is_empty() {
        return;
    }
    for n in f.tree.descendants(0) {
        if f.tree.k(n) == K::Call {
            if let Some(name) = callee_name(f, n).filter(|name| aliases.contains(name)) {
                visit(f, n, name, out);
            }
        }
    }
}

/// The callee's name node, where lint's `getNameLocation(call)` is.
fn callee_start(f: &KtFile, call: u32) -> u32 {
    f.tree.first_child(call).map_or_else(|| f.span(call).0, |c| f.span(c).0)
}

/// Every argument of a call in source order, as UAST's `valueArguments` lists them: the value
/// arguments, then the trailing lambdas.
fn all_args<'a>(f: &'a KtFile, call: u32) -> impl Iterator<Item = u32> + 'a {
    value_args(f, call).chain(f.tree.children(call).filter(move |&c| f.tree.k(c) == K::LambdaArgument))
}

/// The expression an argument passes (a lambda argument's lambda, as written, label or
/// annotations included).
fn arg_expr(f: &KtFile, arg: u32) -> Option<u32> {
    if f.tree.k(arg) == K::LambdaArgument {
        f.tree.first_child(arg)
    } else {
        arg_expression(f, arg)
    }
}

fn arg_name<'a>(f: &KtFile<'a>, arg: u32) -> Option<&'a [u8]> {
    f.tree.child(arg, K::ValueArgumentName).map(|n| f.text(n))
}

/// The single type argument of a call, as a `TypeReference`; None when there is none.
/// `Some(None)` when there are several (or the list is malformed).
fn type_argument(f: &KtFile, call: u32) -> Option<Option<u32>> {
    let list = f.tree.child(call, K::TypeArgumentList)?;
    let mut projections = f.tree.children(list).filter(|&c| f.tree.k(c) == K::TypeProjection);
    let first = projections.next();
    if projections.next().is_some() {
        return Some(None);
    }
    Some(first.and_then(|p| f.tree.child(p, K::TypeReference)))
}

/// The class a type reference names, if one of `fqs`: as written, a simple name through the
/// file's imports or a qualified one. A nullable type only if `nullable` (then `Int` and `Int?`
/// alike); a function type, `Int` behind an alias are none.
fn type_names(f: &KtFile, ty: u32, fqs: &[&'static str], nullable: bool) -> Option<&'static str> {
    let mut user = f.tree.children(ty).find(|&c| f.tree.k(c) != K::ModifierList)?;
    if nullable && f.tree.k(user) == K::NullableType {
        user = f.tree.children(user).find(|&c| f.tree.k(c) != K::ModifierList)?;
    }
    if f.tree.k(user) != K::UserType || f.tree.child(user, K::TypeArgumentList).is_some() {
        return None;
    }
    fqs.iter().copied().find(|fq| names(f, user, &[fq]))
}

// --- ComposableNaming, ComposableLambdaParameterNaming, ComposableLambdaParameterPosition -------

fn function(f: &KtFile, fun: u32, out: &mut Sink) {
    let Some(modifiers) = f.tree.child(fun, K::ModifierList) else { return };
    if !has_annotation(f, modifiers, b"", COMPOSABLE) {
        return;
    }
    // `PsiMethod.returnsUnit`: the return type as written, or `Unit` for a block body or no body.
    // With an expression body and no type written, the type is the compiler's to infer.
    let unit = match return_type(f, fun) {
        Some(ty) => is_unit(f, ty),
        None if f.own_token(fun, T::Eq).is_some() => return,
        None => true,
    };
    // Operators cannot be renamed, and an override is named by what it overrides.
    if !f.modifier_list_has(modifiers, Soft::Operator) && !f.modifier_list_has(modifiers, Soft::Override) {
        if let Some(message) = f.name(fun).and_then(|name| naming(starts_uppercase(name), unit)) {
            for _ in 0..times(f, fun, modifiers) {
                out.report_name(&COMPOSABLE_NAMING, f, fun, message);
            }
        }
    }
    if unit {
        lambda_parameter(f, fun, modifiers, out);
    }
}

/// What `ComposableNamingDetector` says about a method, if anything.
fn naming(uppercase: bool, unit: bool) -> Option<&'static str> {
    if unit && !uppercase {
        Some("Composable functions that return Unit should start with an uppercase letter")
    } else if !unit && uppercase {
        Some("Composable functions with a return type should start with a lowercase letter")
    } else {
        None
    }
}

/// A `@JvmStatic` member of a companion object is two methods to lint, the companion's and the
/// static one of the class that has the companion, and both are visited: whatever is reported
/// about it is reported twice, at the same place. (In any other object it is one method.)
fn in_companion(f: &KtFile, member: u32) -> bool {
    f.tree.parent_of(member).and_then(|body| f.tree.parent_of(body)).is_some_and(|o| f.tree.k(o) == K::ObjectDeclaration && is_companion(f, o))
}

/// How many times lint reports what it has to say about a function: twice for a `@JvmStatic`
/// function of a companion object.
pub(super) fn times(f: &KtFile, fun: u32, modifiers: u32) -> u32 {
    if in_companion(f, fun) && has_annotation(f, modifiers, b"", JVM_STATIC) {
        2
    } else {
        1
    }
}

/// `name.first().isUpperCase()`: of the first UTF-16 unit, so a first character outside the
/// basic plane (a surrogate, to Kotlin) is never uppercase. `Character.isUpperCase` as the JDK
/// answers it (its Unicode version, not Rust's: U+A7CB is an uppercase letter only to newer ones).
fn starts_uppercase(name: &[u8]) -> bool {
    let Some(&first) = name.first() else { return false };
    if first.is_ascii() {
        return first.is_ascii_uppercase();
    }
    let len = match first {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => return false,
    };
    name.get(..len).and_then(|b| std::str::from_utf8(b).ok()).and_then(|s| s.chars().next()).is_some_and(java::is_upper_case)
}

/// A composable function that returns `Unit` and has exactly one composable lambda parameter:
/// that parameter is to be called `content` (unless the lambda takes arguments) and to come last.
fn lambda_parameter(f: &KtFile, fun: u32, modifiers: u32, out: &mut Sink) {
    let (mut only, mut count, mut last) = (None, 0, 0);
    for p in value_params(f, fun) {
        last = p;
        if let Some(function_type) = composable_function_type(f, p) {
            count += 1;
            only = Some((p, function_type));
        }
    }
    let Some((p, function_type)) = only else { return };
    if count != 1 {
        return;
    }
    let takes_arguments = f.tree.child(function_type, K::ValueParameterList).is_some_and(|l| f.tree.first_child(l).is_some());
    if !takes_arguments && f.name(p) != Some(b"content") {
        for _ in 0..times(f, fun, modifiers) {
            out.report_name(&LAMBDA_PARAMETER_NAMING, f, p, "Composable lambda parameter should be named `content`");
        }
    }
    if p != last {
        for _ in 0..times(f, fun, modifiers) {
            out.report_name(&LAMBDA_PARAMETER_POSITION, f, p, "Composable lambda parameter should be the last parameter so it can be used as a trailing lambda");
        }
    }
}

/// The function type of a parameter that is a composable lambda: its type is a function type,
/// or a nullable one (`KtFunctionType`, or `KtNullableType` around one; an alias is neither), and
/// `@Composable` is on the type, or on the lambda that is the parameter's default value.
fn composable_function_type(f: &KtFile, param: u32) -> Option<u32> {
    let ty = declared_type(f, param)?;
    let mut composable = false;
    let mut function_type = None;
    for c in f.tree.children(ty) {
        match f.tree.k(c) {
            K::ModifierList => composable |= has_annotation(f, c, b"", COMPOSABLE),
            K::FunctionType => function_type = Some(c),
            K::NullableType => {
                for inner in f.tree.children(c) {
                    match f.tree.k(inner) {
                        K::ModifierList => composable |= has_annotation(f, inner, b"", COMPOSABLE),
                        K::FunctionType => function_type = Some(inner),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let function_type = function_type?;
    if !composable {
        // `content: () -> Unit = @Composable {}`, `= @Composable fun() {}`: the annotation on a
        // lambda that is the default value counts too (`UVariable.isComposable`), but not through
        // parentheses or a label. The annotations of an expression are one `Annotated` node in
        // the compiler's tree, or the function's own modifiers; here each annotation may be an
        // `Annotated` of its own, so walk down through them.
        let mut e = initializer(f, param)?;
        loop {
            match f.tree.k(e) {
                K::Annotated => {
                    composable |= f.tree.children(e).any(|c| f.tree.k(c) == K::AnnotationEntry && is_annotation(f, c, b"", COMPOSABLE));
                    e = f.tree.last_child(e)?;
                }
                K::Lambda => break,
                K::Fun => {
                    composable |= f.tree.child(e, K::ModifierList).is_some_and(|l| has_annotation(f, l, b"", COMPOSABLE));
                    break;
                }
                _ => return None,
            }
        }
    }
    composable.then_some(function_type)
}

/// A property's getter is a method too. Its name is not the property's: lint takes the name
/// from the source element when that has one, and the accessor (`get() = …`) has none, so the
/// name is the JVM one, `getFoo` or `isFoo`, which never starts with an uppercase letter, unless
/// `@JvmName` gives another. Only a getter the compiler generates (no `get` written) is named as
/// the property. So a composable getter that returns `Unit` is reported whatever the property is
/// called, and one that returns a value almost never.
fn accessors(f: &KtFile, prop: u32, out: &mut Sink) {
    let modifiers = f.tree.child(prop, K::ModifierList);
    let getter = f.tree.children(prop).find(|&c| f.tree.k(c) == K::PropertyAccessor && accessor_keyword(f, c) == Soft::Get);
    let getter_modifiers = getter.and_then(|g| f.tree.child(g, K::ModifierList));
    if modifiers.is_none() && getter_modifiers.is_none() {
        return;
    }
    let composable = getter_modifiers.is_some_and(|l| has_annotation(f, l, b"", COMPOSABLE))
        || modifiers.is_some_and(|l| has_annotation(f, l, b"get", COMPOSABLE));
    if !composable || modifiers.is_some_and(|l| f.modifier_list_has(l, Soft::Override)) {
        return;
    }
    if getter.is_none() {
        // No getter is generated for a private property (unless it is delegated), a constant or
        // a `@JvmField`: there is no method to report.
        let l = modifiers.unwrap();
        if (f.modifier_list_has(l, Soft::Private) && f.tree.child(prop, K::PropertyDelegate).is_none())
            || f.modifier_list_has(l, Soft::Const)
            || has_annotation(f, l, b"", JVM_FIELD)
        {
            return;
        }
    }
    // The getter's type is the property's; written on the property, or on the getter.
    let Some(ty) = declared_type(f, prop).or_else(|| getter.and_then(|g| return_type(f, g))) else { return };
    let unit = is_unit(f, ty);
    let uppercase = if getter.is_some() {
        let jvm_name = getter_modifiers
            .and_then(|l| annotation(f, l, b"", JVM_NAME))
            .or_else(|| modifiers.and_then(|l| annotation(f, l, b"get", JVM_NAME)));
        match jvm_name {
            Some(entry) => {
                let name = value_args(f, entry).next().and_then(|a| arg_expression(f, a)).and_then(|e| plain_string(f, e));
                let Some(name) = name else { return };
                starts_uppercase(name)
            }
            None => false,
        }
    } else {
        // The property is the source element, and has a name: `@JvmName` does not matter.
        f.name(prop).is_some_and(starts_uppercase)
    };
    let Some(message) = naming(uppercase, unit) else { return };
    let is_static = in_companion(f, prop)
        && (getter_modifiers.is_some_and(|l| has_annotation(f, l, b"", JVM_STATIC))
            || modifiers.is_some_and(|l| has_annotation(f, l, b"", JVM_STATIC) || has_annotation(f, l, b"get", JVM_STATIC)));
    for _ in 0..if is_static { 2 } else { 1 } {
        out.report_name(&COMPOSABLE_NAMING, f, prop, message);
    }
}

/// The getter of a property declared in a primary constructor (`class C(@get:Composable val x: Int)`)
/// is one the compiler generates: named as the property, and absent when the property is private
/// or a `@JvmField`.
fn constructor_properties(f: &KtFile, constructor: u32, out: &mut Sink) {
    for p in value_params(f, constructor) {
        let Some(l) = f.tree.child(p, K::ModifierList) else { continue };
        if !has_annotation(f, l, b"get", COMPOSABLE)
            || (f.own_token(p, T::Val).is_none() && f.own_token(p, T::Var).is_none())
            || f.modifier_list_has(l, Soft::Override)
            || f.modifier_list_has(l, Soft::Private)
            || has_annotation(f, l, b"", JVM_FIELD)
        {
            continue;
        }
        let (Some(name), Some(ty)) = (f.name(p), declared_type(f, p)) else { continue };
        if let Some(message) = naming(starts_uppercase(name), is_unit(f, ty)) {
            out.report_name(&COMPOSABLE_NAMING, f, p, message);
        }
    }
}

/// `get` or `set`: the accessor's first token after its modifiers.
fn accessor_keyword(f: &KtFile, accessor: u32) -> Soft {
    let at = match f.tree.child(accessor, K::ModifierList) {
        Some(l) => f.tree.tok_end[l as usize],
        None => f.tree.tok_start[accessor as usize],
    };
    f.tok(at).soft()
}

/// Whether a type, as written, is `Unit`. `Unit?` is too: lint compares the canonical text of
/// the Java type, which is `kotlin.Unit` for both. A type alias of this file is expanded (lint
/// sees `typealias U = Unit` as `Unit`); one declared in another file is taken as written, which
/// is the one way `ComposableNaming` can say "with a return type" about a function returning `Unit`.
fn is_unit(f: &KtFile, ty: u32) -> bool {
    is_unit_at(f, ty, 0)
}

fn is_unit_at(f: &KtFile, ty: u32, depth: u32) -> bool {
    let Some(mut user) = f.tree.children(ty).find(|&c| f.tree.k(c) != K::ModifierList) else { return false };
    if f.tree.k(user) == K::NullableType {
        let Some(inner) = f.tree.children(user).find(|&c| f.tree.k(c) != K::ModifierList) else { return false };
        user = inner;
    }
    if f.tree.k(user) != K::UserType {
        return false;
    }
    if names(f, user, UNIT) {
        return true;
    }
    // A simple name that a top-level `typealias` of this file declares (and no import hides).
    let Some(simple) = f.tree.first_child(user).filter(|&c| f.tree.k(c) == K::NameRef).map(|c| f.text(c)) else { return false };
    if depth > 8 || f.tree.child(user, K::TypeArgumentList).is_some() || imported(f, simple).is_some() {
        return false;
    }
    let alias = f.tree.children(0).find(|&d| f.tree.k(d) == K::TypeAlias && f.name(d) == Some(simple));
    alias.and_then(|a| f.tree.child(a, K::TypeReference)).is_some_and(|t| is_unit_at(f, t, depth + 1))
}

// --- CompositionLocalNaming ---------------------------------------------------------------------

fn composition_local(f: &KtFile, prop: u32, out: &mut Sink) {
    let Some(name) = f.name(prop) else { return };
    // `name.startsWith("Local", ignoreCase = true)`
    if name.len() >= 5 && name[..5].eq_ignore_ascii_case(b"Local") {
        return;
    }
    // The field of a delegated property is the delegate (`name$delegate`, a `Lazy`).
    if f.tree.child(prop, K::PropertyDelegate).is_some() {
        return;
    }
    match declared_type(f, prop) {
        // The type as written, nullable or not.
        Some(ty) => {
            let Some(mut user) = f.tree.children(ty).find(|&c| f.tree.k(c) != K::ModifierList) else { return };
            if f.tree.k(user) == K::NullableType {
                let Some(inner) = f.tree.children(user).find(|&c| f.tree.k(c) != K::ModifierList) else { return };
                user = inner;
            }
            if f.tree.k(user) != K::UserType || !names(f, user, LOCAL_TYPES) {
                return;
            }
            // lint visits fields: with an initializer there is one.
            if initializer(f, prop).is_none() && !has_backing_field(f, prop) {
                return;
            }
        }
        // The type of the initializer, known when that is a call of one of the runtime's factories.
        None => {
            let Some(init) = initializer(f, prop) else { return };
            let mut call = deparenthesize(f, init);
            let mut qualified = false;
            if f.tree.k(call) == K::DotQualified {
                // `androidx.compose.runtime.compositionLocalOf { … }`
                let Some((receiver, selector)) = qualified_parts(f, call) else { return };
                if f.text(receiver) != RUNTIME {
                    return;
                }
                call = selector;
                qualified = true;
            }
            if f.tree.k(call) != K::Call {
                return;
            }
            let Some(callee) = callee_name(f, call) else { return };
            let factory = if qualified { LOCAL_FACTORIES.iter().any(|fq| last_segment(fq) == callee) } else { resolves(f, callee, LOCAL_FACTORIES, false) };
            if !factory {
                return;
            }
        }
    }
    out.report_name(&COMPOSITION_LOCAL_NAMING, f, prop, "CompositionLocal properties should be prefixed with `Local`");
}

/// Whether a property without an initializer has a field in the class lint sees: it is not
/// abstract (nor a member of an interface, nor an `expect`), and it is `lateinit`, or one of its
/// accessors is the default one. (Kotlin also gives a field to a property whose accessors say
/// `field`, but such a property needs an initializer, and with an initializer there is a field
/// anyway; lint reports nothing for one without.)
fn has_backing_field(f: &KtFile, prop: u32) -> bool {
    if let Some(l) = f.tree.child(prop, K::ModifierList) {
        if f.modifier_list_has(l, Soft::Abstract) || f.modifier_list_has(l, Soft::Expect) {
            return false;
        }
        if f.modifier_list_has(l, Soft::Lateinit) {
            return true;
        }
    }
    // Members of an interface and of an `expect` class are abstract.
    if let Some(class) = f.tree.parent_of(prop).and_then(|body| f.tree.parent_of(body)).filter(|&c| f.tree.k(c) == K::Class) {
        if is_interface(f, class) || f.has_modifier(class, Soft::Expect) {
            return false;
        }
    }
    let (mut getter, mut setter) = (false, false);
    for c in f.tree.children(prop) {
        // `get` alone, or `private set`, is still the default accessor.
        if f.tree.k(c) == K::PropertyAccessor && f.tree.children(c).any(|b| f.tree.k(b) != K::ModifierList) {
            match accessor_keyword(f, c) {
                Soft::Get => getter = true,
                _ => setter = true,
            }
        }
    }
    !getter || (f.own_token(prop, T::Var).is_some() && !setter)
}

// --- AutoboxingStateCreation --------------------------------------------------------------------
//
// `mutableStateOf(value, policy)` is reported when the policy is the default or a call of
// `structuralEqualityPolicy()`, and the `T` the compiler infers is non-null `Int`, `Long`, `Float`
// or `Double`. greenlight knows `T` in two cases:
//
// - a type argument is written: `mutableStateOf<Int>(…)` (`Int?`, an alias of `Int`, `Number`
//   are not reported; an alias is the gap);
// - the value is a numeric literal and nothing outside the call constrains `T`: the call is the
//   initializer or delegate of a property whose type is not written, the expression body of a
//   function whose return type is not written, a statement whose value is not used, the receiver
//   of a call, or the result of a `remember { }` / `retain { }` / `rememberSaveable { }` (without a
//   type argument or a saver) that is itself in one of those places. Elsewhere (`val s:
//   MutableState<Long> = mutableStateOf(0)`, an argument, a branch of an `if`) the expected type
//   may make `T` another type: not reported (the gap).
// - on the typed pass, a value that is no literal, in the same places: its type as the resolver
//   finds it (`maybe() ?: a`, `count()`), a non-null `Int`, `Long`, `Float` or `Double`.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prim {
    Int,
    Long,
    Float,
    Double,
}

const PRIMS: &[&str] = &["kotlin.Int", "kotlin.Long", "kotlin.Float", "kotlin.Double"];

impl Prim {
    fn of(fq: &str) -> Prim {
        match fq {
            "kotlin.Int" => Prim::Int,
            "kotlin.Long" => Prim::Long,
            "kotlin.Float" => Prim::Float,
            _ => Prim::Double,
        }
    }

    fn replacement(self) -> &'static str {
        match self {
            Prim::Int => "mutableIntStateOf",
            Prim::Long => "mutableLongStateOf",
            Prim::Float => "mutableFloatStateOf",
            Prim::Double => "mutableDoubleStateOf",
        }
    }
}

fn autoboxing(f: &KtFile, call: u32, mut typed: TypeOf, out: &mut Sink) {
    // `usesStructuralEqualityPolicy` takes the second of `valueArguments`, which are in source
    // order: `mutableStateOf(policy = structuralEqualityPolicy(), value = 0)` looks at `0`, which
    // is no call of the policy, and nothing is reported (a quirk).
    let (mut count, mut second, mut value) = (0, None, None);
    for (i, a) in all_args(f, call).enumerate() {
        count += 1;
        if i == 1 {
            second = Some(a);
        }
        match arg_name(f, a) {
            Some(b"value") => value = Some(a),
            None if i == 0 => value = Some(a),
            _ => {}
        }
    }
    if count > 2 {
        return;
    }
    if let Some(policy) = second {
        // `skipParenthesizedExprDown`, then the call must resolve to the runtime's
        // `structuralEqualityPolicy` (a property holding that policy does not count).
        let Some(mut e) = arg_expr(f, policy) else { return };
        while f.tree.k(e) == K::Parenthesized {
            let Some(inner) = f.tree.last_child(e) else { return };
            e = inner;
        }
        if f.tree.k(e) == K::DotQualified {
            let Some((_, selector)) = qualified_parts(f, e) else { return };
            e = selector;
        }
        if f.tree.k(e) != K::Call {
            return;
        }
        let Some(policy_name) = callee_name(f, e) else { return };
        if resolve_call(f, e, policy_name) != Some(Callee::StructuralEqualityPolicy) {
            return;
        }
    }
    let prim = match type_argument(f, call) {
        _ if typed.is_some() && type_argument(f, call).is_some() => return,
        Some(Some(ty)) => match type_names(f, ty, PRIMS, false) {
            Some(fq) => Prim::of(fq),
            None => return,
        },
        Some(None) => return,
        None => {
            let Some(e) = value.and_then(|v| arg_expr(f, v)) else { return };
            let prim = match (literal_type(f, e), typed.as_mut()) {
                (Some((prim, _)), None) => prim,
                // A literal is the syntactic pass's.
                (Some(_), Some(_)) | (None, None) => return,
                // `T` is the value's type where nothing outside the call constrains it: a
                // non-null `Int`, `Long`, `Float` or `Double` (not a platform type).
                (None, Some(type_of)) => match type_of(e) {
                    crate::sem::ty::Ty::Class { fq, args, null: crate::classpath::Null::NotNull, .. } if args.is_empty() && PRIMS.contains(&&*fq) => Prim::of(&fq),
                    _ => return,
                },
            };
            if !unconstrained(f, call_expression(f, call)) {
                return;
            }
            prim
        }
    };
    if shadowed(f, call, callee_name(f, call).unwrap_or(b"")) {
        return;
    }
    out.report(&AUTOBOXING_STATE_CREATION, call, callee_start(f, call), format!("Prefer `{}` instead of `mutableStateOf`", prim.replacement()));
}

/// The expression a call is: the call, or the qualified expression whose selector it is.
pub(super) fn call_expression(f: &KtFile, call: u32) -> u32 {
    match f.tree.parent_of(call) {
        Some(p) if f.tree.k(p) == K::DotQualified && qualified_parts(f, p).is_some_and(|(_, s)| s == call) => p,
        _ => call,
    }
}

/// The type of a numeric literal where no type is expected, with the magnitude of the integer
/// literal it is made of (if it is one). `-1` is an `Int`, `-2147483648` too (the compiler folds
/// the sign into the literal), `2147483648` and `-2147483649` are `Long`s, `0xFFFFFFFF` too.
fn literal_type(f: &KtFile, e: u32) -> Option<(Prim, Option<u128>)> {
    match f.tree.k(e) {
        K::Parenthesized => literal_type(f, f.tree.last_child(e)?),
        K::IntConst => int_literal(f.text(e), false),
        K::FloatConst => {
            let t = f.text(e);
            Some((if matches!(t.last(), Some(b'f' | b'F')) { Prim::Float } else { Prim::Double }, None))
        }
        K::Prefix => {
            let op = f.op_text(e);
            if op != b"-" && op != b"+" {
                return None;
            }
            let inner = f.tree.last_child(e)?;
            if f.tree.k(inner) == K::IntConst {
                return int_literal(f.text(inner), op == b"-");
            }
            let (prim, magnitude) = literal_type(f, inner)?;
            // Whether the compiler folds a sign into `2147483648` through parentheses or a second
            // sign (an `Int` or a `Long`) is not measured: left alone.
            if magnitude == Some(2_147_483_648) {
                return None;
            }
            Some((prim, magnitude))
        }
        _ => None,
    }
}

fn int_literal(t: &[u8], negated: bool) -> Option<(Prim, Option<u128>)> {
    let (digits, long) = match t.last()? {
        b'L' => (&t[..t.len() - 1], true),
        // `1u`, `1U`: unsigned; `1l` does not compile.
        b'u' | b'U' | b'l' => return None,
        _ => (t, false),
    };
    if matches!(digits.last(), Some(b'u' | b'U')) {
        return None;
    }
    let (radix, body) = match digits {
        [b'0', b'x' | b'X', rest @ ..] => (16, rest),
        [b'0', b'b' | b'B', rest @ ..] => (2, rest),
        _ => (10, digits),
    };
    let mut v: u128 = 0;
    let mut any = false;
    for &c in body {
        if c == b'_' {
            continue;
        }
        let d = (c as char).to_digit(radix)? as u128;
        v = v.checked_mul(radix as u128)?.checked_add(d)?;
        any = true;
    }
    if !any {
        return None;
    }
    if long {
        return Some((Prim::Long, Some(v)));
    }
    // `-2147483648` is an `Int` (measured), but `-9223372036854775808` is no `Long`: lint reports
    // nothing for it (the literal is out of range; the compiler does not fold the sign into it).
    let (int_max, long_max) = if negated { (2_147_483_648, 9_223_372_036_854_775_807) } else { (2_147_483_647, 9_223_372_036_854_775_807) };
    if v <= int_max {
        Some((Prim::Int, Some(v)))
    } else if v <= long_max {
        Some((Prim::Long, Some(v)))
    } else {
        None
    }
}

/// Whether nothing outside an expression gives it an expected type that could change what the
/// compiler infers for it (see the section's comment for the places).
pub(super) fn unconstrained(f: &KtFile, mut e: u32) -> bool {
    loop {
        let Some(p) = f.tree.parent_of(e) else { return false };
        match f.tree.k(p) {
            K::Parenthesized => e = p,
            K::Property => return initializer(f, p) == Some(e) && declared_type(f, p).is_none(),
            K::PropertyDelegate => {
                return f.tree.parent_of(p).is_some_and(|prop| f.tree.k(prop) == K::Property && declared_type(f, prop).is_none());
            }
            K::DotQualified | K::SafeQualified => return f.tree.first_child(p) == Some(e),
            K::Fun => return body_expression(f, p) == Some(e) && return_type(f, p).is_none(),
            K::Block => {
                if f.tree.last_child(p) != Some(e) {
                    return true;
                }
                match f.tree.parent_of(p).map(|g| f.tree.k(g)) {
                    // The last statement of a function's or initializer's block, or of a loop.
                    Some(K::Fun | K::ClassInitializer | K::Body) => return true,
                    Some(K::FunctionLiteral) => match lambda_result_of(f, p) {
                        Some(call) => e = call,
                        None => return false,
                    },
                    _ => return false,
                }
            }
            _ => return false,
        }
    }
}

/// When a lambda's block is the calculation of a `remember`, `retain` or `rememberSaveable` call
/// whose type is what the lambda returns (no type argument, no saver), that call's expression.
pub(super) fn lambda_result_of(f: &KtFile, block: u32) -> Option<u32> {
    let mut lambda = f.tree.parent_of(f.tree.parent_of(block)?)?;
    // `l@{ … }`, `@A { … }`, `({ … })`: still the argument.
    while let Some(p) = f.tree.parent_of(lambda).filter(|&p| matches!(f.tree.k(p), K::Labeled | K::Annotated | K::Parenthesized)) {
        lambda = p;
    }
    let arg = f.tree.parent_of(lambda)?;
    let call = match f.tree.k(arg) {
        K::LambdaArgument => f.tree.parent_of(arg)?,
        K::ValueArgument => f.tree.parent_of(f.tree.parent_of(arg)?)?,
        _ => return None,
    };
    if f.tree.k(call) != K::Call || all_args(f, call).last() != Some(arg) || type_argument(f, call).is_some() {
        return None;
    }
    let name = callee_name(f, call)?;
    match resolve_call(f, call, name)? {
        Callee::Remember | Callee::Retain => {}
        Callee::RememberSaveable if !all_args(f, call).any(|a| matches!(arg_name(f, a), Some(b"saver" | b"stateSaver"))) => {}
        _ => return None,
    }
    if shadowed(f, call, name) {
        return None;
    }
    Some(call_expression(f, call))
}

// --- RememberReturnType, RetainUnitType ---------------------------------------------------------
//
// Both report a call whose type is `Unit` when `isReallyRememberingUnit` agrees. greenlight knows the
// type is `Unit` when the type argument is (`remember<Unit> { … }`), or when the calculation is a
// lambda whose result is a statement or of type `Unit` as written: no statement, an assignment,
// a loop, a declaration, an `if` without `else`, an `if` or `when` whose branches all are such, `Unit`.
// The compiler then infers `Unit` for the call wherever it stands (measured: also as the
// initializer of a property typed `Any`). On the typed pass, a lambda that ends in a call whose
// type the resolver finds is `Unit` too (`remember(a) { start(a) }`); one that ends in a name,
// or in a call the resolver cannot type, is the gap.
//
// `isReallyRememberingUnit` then looks at the lambda's last statement and asks that its UAST type
// equal the call's, unless the argument for the method's last parameter is no lambda. Measured
// with lint 9.6 and runtime 1.13.0, the two calls differ there:
//
// - `remember`: reported whenever its type is `Unit`, `remember { }` and a loop as the last
//   statement included. (lint's `PsiMethod` for `remember` lists the parameters the Compose
//   compiler adds, so the last one has no argument and the check answers `true`.)
// - `retain`: the lambda's last statement must have the type `Unit` in UAST: an assignment, an
//   `if`, a `when`, `Unit`; an empty lambda, a loop, a declaration or `return@retain` have none,
//   and are not reported. A lambda behind a label or annotations is no `KtLambdaExpression`, and
//   is reported whatever it ends with.

#[derive(Clone, Copy, PartialEq, Eq)]
enum LambdaResult {
    /// The last statement is an expression of type `Unit`.
    Typed,
    /// There is no last statement, or it is a statement: the lambda returns `Unit`, and UAST
    /// gives the statement no type.
    Untyped,
}

fn remembers_unit(f: &KtFile, call: u32, name: &[u8], issue: &'static RuleMeta, mut typed: TypeOf, out: &mut Sink) {
    let retain = std::ptr::eq(issue, &RETAIN_UNIT_TYPE);
    let message = if retain { "`retain` calls must not return `Unit`." } else { "`remember` calls must not return `Unit`" };
    match type_argument(f, call) {
        Some(_) if typed.is_some() => return,
        Some(Some(ty)) => {
            // `Unit?` too: lint compares the canonical text, `kotlin.Unit` for both.
            if type_names(f, ty, UNIT, true).is_some() && !shadowed(f, call, name) {
                out.report(issue, call, callee_start(f, call), message);
            }
            return;
        }
        Some(None) => return,
        None => {}
    }
    // The calculation is the last parameter, so the last argument.
    let Some(arg) = all_args(f, call).last() else { return };
    let Some(expr) = arg_expr(f, arg) else { return };
    let lambda = deparenthesize(f, expr);
    if f.tree.k(lambda) != K::Lambda {
        return;
    }
    // A labeled lambda's `sourcePsi` is the `KtLabeledExpression`, no `KtLambdaExpression`; an
    // annotated one's is the lambda (measured: `retain @A { }` is not reported, `retain l@{ }` is).
    // Parentheses are not measured: only what both answers agree on is reported then.
    let wrapped = f.tree.k(expr) == K::Labeled && f.tree.last_child(expr) == Some(lambda);
    let Some(block) = f.tree.child(lambda, K::FunctionLiteral).and_then(|l| f.tree.child(l, K::Block)) else { return };
    let result = match (lambda_result(f, block, name), typed.as_mut()) {
        (Some(r), None) => r,
        (Some(_), Some(_)) | (None, None) => return,
        // A lambda that ends in a call: its type, which the compiler infers for the call.
        (None, Some(type_of)) => {
            let Some(last) = f.tree.last_child(block) else { return };
            let is_call = match f.tree.k(last) {
                K::Call => true,
                K::DotQualified | K::SafeQualified => f.tree.last_child(last).is_some_and(|s| f.tree.k(s) == K::Call),
                _ => false,
            };
            if !is_call || crate::sem::ty::fq_of(&type_of(last)) != Some("kotlin.Unit") {
                return;
            }
            LambdaResult::Typed
        }
    };
    if retain && !wrapped && result != LambdaResult::Typed {
        return;
    }
    // A `return@label value` in the lambda is a result too, and makes the type another.
    if f.tree.descendants(block).any(|n| f.tree.k(n) == K::Return && f.tree.children(n).any(|c| f.tree.k(c) != K::LabelQualifier)) {
        return;
    }
    if shadowed(f, call, name) {
        return;
    }
    out.report(issue, call, callee_start(f, call), message);
}

fn lambda_result(f: &KtFile, block: u32, callee: &[u8]) -> Option<LambdaResult> {
    let Some(last) = f.tree.last_child(block) else { return Some(LambdaResult::Untyped) };
    match f.tree.k(last) {
        K::For | K::While | K::DoWhile | K::Property | K::DestructuringDeclaration | K::Class | K::ObjectDeclaration | K::TypeAlias => {
            Some(LambdaResult::Untyped)
        }
        K::Fun if f.name(last).is_some() => Some(LambdaResult::Untyped),
        // `return@remember`, without a value: the lambda returns `Unit`.
        K::Return => {
            let mut kids = f.tree.children(last);
            let label = kids.next().filter(|&l| f.tree.k(l) == K::LabelQualifier)?;
            let text = f.text(label);
            (kids.next().is_none() && text.len() == callee.len() + 1 && &text[1..] == callee).then_some(LambdaResult::Untyped)
        }
        _ if is_assignment(f, last) || unit_expression(f, last) => Some(LambdaResult::Typed),
        // `a[i] = b` is an assignment to the compiler (the lambda returns `Unit`), a call of
        // `set` to UAST, whose type is `set`'s.
        K::Binary if f.op_text(last) == b"=" => Some(LambdaResult::Untyped),
        _ => None,
    }
}

/// `a = b`, `a += b`, …: a statement, of type `Unit` in UAST. An indexed one (`a[i] = b`) is
/// another matter (see `lambda_result`).
fn is_assignment(f: &KtFile, n: u32) -> bool {
    f.tree.k(n) == K::Binary
        && matches!(f.op_text(n), b"=" | b"+=" | b"-=" | b"*=" | b"/=" | b"%=")
        && f.tree.first_child(n).is_some_and(|l| f.tree.k(l) != K::ArrayAccess)
}

/// A statement that leaves `Unit` as the value of the block it ends.
fn unit_statement(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::For | K::While | K::DoWhile | K::Property | K::DestructuringDeclaration | K::Class | K::ObjectDeclaration => true,
        K::Fun => f.name(n).is_some(),
        _ => is_assignment(f, n) || unit_expression(f, n),
    }
}

/// An expression whose type is `Unit` as written: an `if` without `else`, an `if` or `when`
/// whose branches all end in statements or `Unit`, a block that does, `Unit` itself.
fn unit_expression(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::Parenthesized => f.tree.last_child(n).is_some_and(|c| unit_expression(f, c)),
        K::Block => f.tree.last_child(n).is_none_or(|s| unit_statement(f, s)),
        K::If => {
            let Some(else_) = f.tree.child(n, K::Else) else { return true };
            let branch = |w: Option<u32>| w.and_then(|w| f.tree.first_child(w)).is_some_and(|b| unit_statement(f, b));
            branch(f.tree.child(n, K::Then)) && branch(Some(else_))
        }
        K::When => {
            let mut entries = f.tree.children(n).filter(|&c| f.tree.k(c) == K::WhenEntry).peekable();
            entries.peek().is_some()
                && entries.all(|entry| {
                    f.tree.last_child(entry).is_some_and(|b| {
                        !matches!(f.tree.k(b), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern | K::WhenGuard)
                            && unit_statement(f, b)
                    })
                })
        }
        K::NameRef => f.text(n) == b"Unit" && refers_to(f, b"Unit", "kotlin.Unit"),
        K::DotQualified => f.text(n) == b"kotlin.Unit",
        _ => false,
    }
}

// --- annotations and names, by the file's imports -----------------------------------------------

/// Whether a modifier list has an annotation that is one of `fqs`, with this use-site target
/// (`get` of `@get:Composable`; empty for none).
fn has_annotation(f: &KtFile, modifiers: u32, target: &[u8], fqs: &[&str]) -> bool {
    annotation(f, modifiers, target, fqs).is_some()
}

fn annotation(f: &KtFile, modifiers: u32, target: &[u8], fqs: &[&str]) -> Option<u32> {
    for c in f.tree.children(modifiers) {
        match f.tree.k(c) {
            K::AnnotationEntry if is_annotation(f, c, target, fqs) => return Some(c),
            // `@[A B]`, `@get:[A B]`
            K::Annotation if use_site_target(f, c) == target => {
                for e in f.tree.children(c) {
                    if f.tree.k(e) == K::AnnotationEntry && names_type(f, e, fqs) {
                        return Some(e);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn is_annotation(f: &KtFile, entry: u32, target: &[u8], fqs: &[&str]) -> bool {
    use_site_target(f, entry) == target && names_type(f, entry, fqs)
}

/// `get` of `@get:Composable` or `@get:[…]`; empty when there is none.
pub(super) fn use_site_target<'a>(f: &KtFile<'a>, entry: u32) -> &'a [u8] {
    let r = f.tok_range(entry);
    if r.len() >= 3 && f.tok(r.start).kind == T::At && f.tok(r.start + 2).kind == T::Colon {
        f.tok_text(r.start + 1)
    } else {
        b""
    }
}

/// Whether an annotation entry's type is one of `fqs`.
fn names_type(f: &KtFile, entry: u32, fqs: &[&str]) -> bool {
    let Some(ty) = f.tree.child(entry, K::TypeReference) else { return false };
    let Some(user) = f.tree.child(ty, K::UserType) else { return false };
    names(f, user, fqs)
}

/// Whether a `UserType` names one of `fqs`: written in full, or as a simple name that the file's
/// imports make it (`refers_to_type`, aliases included).
fn names(f: &KtFile, user: u32, fqs: &[&str]) -> bool {
    match f.tree.first_child(user) {
        Some(c) if f.tree.k(c) == K::NameRef => resolves(f, f.text(c), fqs, true),
        // Qualified: `androidx.compose.runtime.Composable`. The qualifier is the first child, the
        // name comes after it, and type arguments after that.
        Some(qualifier) if f.tree.k(qualifier) == K::UserType => {
            let q = f.text(qualifier);
            f.tree.children(user).nth(1).is_some_and(|n| {
                f.tree.k(n) == K::NameRef && fqs.iter().any(|fq| package_of(fq) == q && last_segment(fq) == f.text(n))
            })
        }
        _ => false,
    }
}

/// Whether the simple name `simple`, used in this file (as a type when `as_type`), is one of the
/// declarations `fqs`, as the compiler resolves it (`refers_to` / `refers_to_type`; an explicit
/// import under an alias decides by its path).
///
/// It runs for every annotation of every function and every typed property: a name that is none
/// of `fqs`' own costs one look at the import nodes, unless the file has an aliased import.
fn resolves(f: &KtFile, simple: &[u8], fqs: &[&str], as_type: bool) -> bool {
    if fqs.iter().any(|fq| last_segment(fq) == simple) {
        // An explicit import of this name from elsewhere, and an alias hiding it, rule it out.
        return fqs.iter().any(|fq| last_segment(fq) == simple && if as_type { refers_to_type(f, simple, fq) } else { refers_to(f, simple, fq) });
    }
    let has_alias = f.tree.child(0, K::ImportList).is_some_and(|l| f.tree.children(l).any(|d| f.tree.child(d, K::Name).is_some()));
    has_alias && imported(f, simple).is_some_and(|path| fqs.iter().any(|fq| fq.as_bytes() == path))
}
