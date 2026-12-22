//! lint's `KeepRuleDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/KeepRuleDetector.kt`.
//! Issues:
//! - ReflectionAnnotation: Missing Reflection Annotation (kotlin-semantic)
//!
//! `androidx.annotation.keep:keep-android` has the annotations the detector asks for
//! (`@UsesReflectionToAccessMethod`, `@UsesReflectionToAccessField`, `@UsesReflectionToConstruct`),
//! and a later version of the detector in its own `lint.jar`, under an id of its own
//! (`androidx_annotation_keep`). Both read the same annotations and stay silent where the class
//! path does not have them. What the two do is here once, with `Version` where they differ.
//!
//! A finding is one of:
//! - `Class.forName(…)` in a method (or property initializer) that looks up no member;
//! - a member looked up on a `Class` (`getDeclaredMethod("x")`, `clazz.declaredFields`), reported
//!   where the value it gives is invoked, read or instantiated in the same method, and at the
//!   lookup where it is not;
//! - `KClass.members` and the properties of `kotlin.reflect.full` like it.
//!
//! The message names the class and the member as the detector worked them out, from constants,
//! casts, assignments and types; where greenlight cannot say what it came to, nothing is reported.

use super::compose_retain::java_name;
use super::dataflow::{self, DataFlowHandler, FlowState};
use super::rtl::is_value_class;
use super::types::Typed;
use crate::rules::prelude::*;
use crate::sem::infer::{Cand, Qual, Val};
use crate::sem::solve::is_assignment;
use crate::sem::stub::{flag, Piece};
use crate::sem::ty::{self, Null, Ty, Variance};
use crate::sem::{Cls, Local, Sig};
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static REFLECTION_ANNOTATION: RuleMeta = RuleMeta {
    id: "ReflectionAnnotation",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&REFLECTION_ANNOTATION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        check_file(cx, Version::Lint, &REFLECTION_ANNOTATION, out);
    }
}

/// Whose detector: lint's own, or the one in keep-android's `lint.jar`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Version {
    Lint,
    Library,
}

pub(super) const ACCESS_METHOD: &str = "UsesReflectionToAccessMethod";
const ACCESS_FIELD: &str = "UsesReflectionToAccessField";
const CONSTRUCT: &str = "UsesReflectionToConstruct";
const PACKAGE: &str = "androidx.annotation.keep.";

const CLASS: &str = "java.lang.Class";
const INIT: &str = "<init>";

/// A name the detector works with: `None` where it found none, which is not the same as
/// greenlight not knowing (an `Option` around it).
type Name = Option<String>;

/// The member kinds, by the annotation each needs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Method,
    Construct,
    Field,
}

impl Kind {
    fn annotation(self) -> &'static str {
        match self {
            Kind::Method => ACCESS_METHOD,
            Kind::Construct => CONSTRUCT,
            Kind::Field => ACCESS_FIELD,
        }
    }
}

/// A member's parameter types.
#[derive(Clone, PartialEq)]
enum Params {
    /// The detector has none to compare.
    None,
    /// What it takes for them.
    List(Vec<String>),
    /// It has some, and greenlight does not know which.
    Unsure,
}

/// A result or field type: its name, and whether it is a primitive.
#[derive(Clone, PartialEq)]
enum Returns {
    None,
    Is(String, bool),
    Unsure,
}

/// A reflective use to report, or to find covered by an annotation.
#[derive(Clone)]
struct Use {
    /// The call or expression it is reported at, and the name in it.
    node: u32,
    at: u32,
    kind: Kind,
    /// The member's name, empty where there is none.
    member: String,
    params: Params,
    returns: Returns,
}

impl Use {
    /// A method looked up as `<init>` is a constructor to the detector.
    fn kind(&self) -> Kind {
        if self.kind == Kind::Method && self.member == INIT { Kind::Construct } else { self.kind }
    }
}

/// Whether the file's module has the library's annotation `name`. The class path is every module's:
/// where there is a model, it says which of them the library is for.
pub(super) fn has_annotation(cx: &mut Typed, name: &str) -> bool {
    let artifacts = ["androidx.annotation.keep:keep-android", "androidx.annotation.keep:keep-jvm", "androidx.annotation.keep:keep"];
    cx.sem.class(&format!("{PACKAGE}{name}")).is_some() && artifacts.iter().any(|a| cx.module_has_library(a) != Some(false))
}

/// Whether the annotations are the library's: a project with its own has no `lint.jar` for them.
fn has_library(cx: &mut Typed) -> bool {
    matches!(cx.sem.class(&format!("{PACKAGE}{ACCESS_METHOD}")), Some(Cls::Lib(_)))
}

pub(super) fn check_file(cx: &mut Typed, version: Version, issue: &'static RuleMeta, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let mut available: Option<bool> = None;
    let (mut found, mut failed, mut narrowing) = (Vec::new(), false, None);
    for n in 0..tree.len() {
        if tree.k(n) != K::NameRef {
            continue;
        }
        let name = unquote(f.text_str(n));
        let call = tree.parent_of(n).filter(|&p| tree.k(p) == K::Call && tree.first_child(p) == Some(n));
        let wanted = match call {
            Some(_) => name == "forName" || is_lookup(name) || (version == Version::Library && name == "newInstance"),
            None => lookup_of_property(name).is_some() || is_kotlin_reflection(name),
        };
        // The annotations are missing in most projects: asked once, where there is something to say.
        if !wanted || !*available.get_or_insert_with(|| [ACCESS_METHOD, ACCESS_FIELD, CONSTRUCT].iter().all(|a| has_annotation(cx, a)) && (version == Version::Lint || has_library(cx))) {
            continue;
        }
        let mut c = Checker { cx, version, found: &mut found, failed: &mut failed, narrowing: &mut narrowing };
        let _ = match call {
            Some(call) if name == "forName" => c.for_name(call, n),
            Some(call) => c.member_lookup(Some(call), n, name),
            None => match lookup_of_property(name) {
                Some(getter) => c.member_lookup(None, n, getter),
                None => c.kotlin_reflection(n, name),
            },
        };
    }
    // The detector's own failure ends lint's work on a file: what it had by then is not known.
    if !failed {
        for (node, at, message) in found {
            out.report(issue, node, at, message);
        }
    }
}

/// `X::class.name`, with a project's own `name`: the library's version takes the class for it.
fn is_name_of_literal(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    qualified_parts(f, deparenthesize(f, e)).is_some_and(|(recv, sel)| {
        let name = if tree.k(sel) == K::Call { callee_name(f, sel) } else { Some(f.text(sel)) };
        matches!(name, Some(b"name" | b"getName" | b"getCanonicalName")) && tree.k(deparenthesize(f, recv)) == K::ClassLiteral
    })
}

/// The methods of `Class` that look up a member (or all of them).
fn is_lookup(name: &str) -> bool {
    is_named_lookup(name)
        || matches!(
            name,
            "getConstructor" | "getDeclaredConstructor" | "getConstructors" | "getMethods" | "getFields" | "getDeclaredConstructors" | "getDeclaredMethods" | "getDeclaredFields"
        )
}

fn is_named_lookup(name: &str) -> bool {
    matches!(name, "getMethod" | "getField" | "getDeclaredMethod" | "getDeclaredField")
}

/// The lookup Kotlin's synthetic property is (`clazz.declaredMethods`).
fn lookup_of_property(name: &str) -> Option<&'static str> {
    Some(match name {
        "constructors" => "getConstructors",
        "methods" => "getMethods",
        "fields" => "getFields",
        "declaredConstructors" => "getDeclaredConstructors",
        "declaredMethods" => "getDeclaredMethods",
        "declaredFields" => "getDeclaredFields",
        _ => return None,
    })
}

fn is_kotlin_reflection(name: &str) -> bool {
    matches!(
        name,
        "members"
            | "declaredMembers"
            | "declaredFunctions"
            | "declaredMemberFunctions"
            | "declaredMemberProperties"
            | "staticFunctions"
            | "staticProperties"
            | "memberFunctions"
            | "primaryConstructor"
    )
}

/// The declaration an annotation would go on (`getAnnotationTarget`): the nearest `UMethod`,
/// `UField` or `UClass`.
struct Target {
    decl: u32,
    /// The expression of a property it is around, with the code the detector then looks through.
    flow: u32,
    /// What else belongs to the same `UMethod`: a constructor has every `init` block, its
    /// parameters' defaults and the super type calls.
    more: Vec<u32>,
}

/// `None` where the target is a class, or is written so that lint sees the code more than once.
fn target(f: &KtFile, n: u32) -> Option<Target> {
    let tree = f.tree;
    let mut child = n;
    while let Some(p) = tree.parent_of(child) {
        match tree.k(p) {
            K::Fun if !is_local(f, p) && f.name(p).is_some() => return Some(Target { decl: p, flow: p, more: Vec::new() }),
            K::SecondaryConstructor => return Some(Target { decl: p, flow: p, more: without_primary(f, p) }),
            K::PropertyAccessor => return Some(Target { decl: p, flow: p, more: Vec::new() }),
            K::ClassInitializer => {
                let body = tree.parent_of(p)?;
                let class = tree.parent_of(body)?;
                let object = tree.k(class) == K::ObjectDeclaration && tree.parent_of(class).is_some_and(|o| tree.k(o) != K::ObjectLiteral);
                if !(object || tree.k(class) == K::Class) {
                    return None;
                }
                let blocks = tree.children(body).filter(|&c| c != p && tree.k(c) == K::ClassInitializer);
                let rest = [K::PrimaryConstructor, K::SuperTypeList].into_iter().filter_map(|k| tree.child(class, k));
                return Some(Target { decl: p, flow: p, more: blocks.chain(rest).chain(without_primary(f, p)).collect() });
            }
            K::Property if !is_local(f, p) => {
                return (tree.k(child) == K::PropertyDelegate || is_expression(tree.k(child))).then(|| Target { decl: p, flow: child, more: Vec::new() });
            }
            K::PrimaryConstructor | K::SuperTypeList | K::EnumEntry | K::AnnotationEntry | K::Script | K::File => return None,
            _ => {}
        }
        child = p;
    }
    None
}

/// Whether lint comes across the code at all: it does not go into what is left out of the classes
/// it takes a file for, nor into what a call calls where that is no name.
pub(super) fn is_visited(cx: &mut Typed, n: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut child = n;
    while let Some(p) = tree.parent_of(child) {
        let seen = match tree.k(p) {
            K::Call => tree.first_child(p) != Some(child) || tree.k(child) == K::NameRef,
            K::WhenGuard => false,
            // Only a local one is a declaration.
            K::DestructuringDeclaration => !tree.parent_of(p).is_some_and(|b| matches!(tree.k(b), K::File | K::ClassBody)),
            K::PropertyAccessor => {
                let property = tree.parent_of(p);
                let class = property.and_then(|p| tree.parent_of(p)).and_then(|b| tree.parent_of(b));
                let site = if f.own_token(p, T::Ident).is_some_and(|t| f.tok_text(t) == b"set") { "set" } else { "get" };
                !class.is_some_and(|c| is_value_class(f, c)) && !property.is_some_and(|p| is_reified(f, p)) && !is_synthetic(cx, p, &[""]) && !property.is_some_and(|p| is_synthetic(cx, p, &[site]))
            }
            K::Property if !is_local(f, p) && tree.k(child) != K::PropertyAccessor => {
                // A field of a class made of several files is in none of them.
                !(is_top_level(f, p) && is_multifile(f)) && !is_synthetic(cx, p, &["", "field", "property"])
            }
            K::ClassInitializer => match tree.parent_of(p).and_then(|b| tree.parent_of(b)) {
                Some(class) => tree.k(class) != K::EnumEntry && !is_value_class(f, class) && !has_hidden_constructor(cx, class) && !is_quiet(f, class),
                None => false,
            },
            K::PrimaryConstructor | K::SuperTypeList => !tree.parent_of(p).is_some_and(|c| has_hidden_constructor(cx, c)),
            _ => true,
        };
        if !seen {
            return false;
        }
        child = p;
    }
    true
}

/// Whether a property has a `reified` type parameter: lint finds no accessor of it. (It does find such a
/// function.)
fn is_reified(f: &KtFile, property: u32) -> bool {
    f.tree.child(property, K::TypeParameterList).is_some_and(|l| f.tree.children(l).any(|t| f.has_modifier(t, Soft::Reified)))
}

/// `@JvmSynthetic`, on one of the sites: Java, and lint with it, does not see the declaration.
fn is_synthetic(cx: &mut Typed, decl: u32, sites: &[&str]) -> bool {
    let f = cx.f;
    let on_site: Vec<u32> = f.annotations(decl).filter(|&a| sites.contains(&use_site(f, a))).collect();
    on_site.into_iter().any(|a| f.annotation_name(a) == b"JvmSynthetic" || cx.annotation_fq_in(a, &mut None).as_deref() == Some("kotlin.jvm.JvmSynthetic"))
}

/// Whether the class's primary constructor is one Java does not see.
fn has_hidden_constructor(cx: &mut Typed, class: u32) -> bool {
    let f = cx.f;
    let Some(primary) = f.tree.child(class, K::PrimaryConstructor) else { return false };
    is_synthetic(cx, primary, &[""]) || f.annotations(primary).any(|a| f.text_str(a).contains("HIDDEN"))
}

/// Whether an annotation on a constructor silences lint: that is for the `init` blocks too.
fn is_quiet(f: &KtFile, class: u32) -> bool {
    let tree = f.tree;
    let primary = tree.child(class, K::PrimaryConstructor);
    let secondary = tree.child(class, K::ClassBody).into_iter().flat_map(|b| tree.children(b)).filter(|&c| tree.k(c) == K::SecondaryConstructor);
    primary.into_iter().chain(secondary).any(|c| f.annotations(c).any(|a| matches!(f.annotation_name(a), b"Suppress" | b"SuppressLint")))
}

/// The code in the same `UMethod` as an `init` block or a constructor of a class that has no primary
/// one: `init` blocks run in the others.
fn without_primary(f: &KtFile, n: u32) -> Vec<u32> {
    let tree = f.tree;
    let Some(body) = tree.parent_of(n) else { return Vec::new() };
    if tree.parent_of(body).is_none_or(|c| tree.child(c, K::PrimaryConstructor).is_some()) {
        return Vec::new();
    }
    let constructors = tree.children(body).filter(|&c| tree.k(c) == K::SecondaryConstructor).collect::<Vec<_>>();
    let blocks = tree.children(body).filter(|&c| !constructors.is_empty() && tree.k(c) == K::ClassInitializer);
    blocks.chain(constructors.iter().copied()).filter(|&c| c != n).collect()
}

fn is_multifile(f: &KtFile) -> bool {
    let tree = f.tree;
    tree.children(0).filter(|&c| tree.k(c) == K::FileAnnotationList).flat_map(|l| tree.descendants(l)).any(|a| tree.k(a) == K::NameRef && f.text(a) == b"JvmMultifileClass")
}

/// Whether the code is in a `UMethod`, at any distance.
fn in_method(f: &KtFile, n: u32) -> bool {
    method_around(f, n).is_some()
}

fn method_around(f: &KtFile, n: u32) -> Option<u32> {
    let tree = f.tree;
    std::iter::successors(tree.parent_of(n), |&p| tree.parent_of(p)).find(|&p| match tree.k(p) {
        K::Fun => !is_local(f, p) && f.name(p).is_some(),
        K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer => true,
        _ => false,
    })
}

fn unquote(s: &str) -> &str {
    s.trim_matches('`')
}

/// The value of an expression as `ConstantEvaluator` sees it.
enum Const {
    /// The value, and whether it is one to the compiler too (a literal, a `const val`, and what is
    /// made of them).
    Is(Value, bool),
    /// Not a constant.
    No,
    Unsure,
}

#[derive(PartialEq)]
enum Value {
    Text(String),
    Char(char),
    Int(i64),
    Bool(bool),
}

impl Value {
    fn is_text(&self) -> bool {
        matches!(self, Value::Text(_) | Value::Char(_))
    }

    fn written(&self) -> String {
        match self {
            Value::Text(s) => s.clone(),
            Value::Char(c) => c.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Bool(b) => b.to_string(),
        }
    }
}

/// `ConstantEvaluator.evaluateString`: a string, and nothing else.
enum Str {
    Is(String),
    No,
    Unsure,
}

/// Where a name is declared.
enum Source {
    Local(u32),
    Property(u32),
    /// Nowhere the detector looks: a lambda's `it`, a Java field.
    None,
}

/// What an expression's type says of the class it stands for.
enum FromType {
    Class(Name),
    /// `Class<*>`: the detector goes on to where the value comes from.
    Open,
}

struct Checker<'c, 's, 'a> {
    cx: &'c mut Typed<'s, 'a>,
    version: Version,
    /// What is reported: the node, where in the file, the message.
    found: &'c mut Vec<(u32, u32, String)>,
    /// The detector throws on this file.
    failed: &'c mut bool,
    /// Asked for once, where there is a class to name.
    narrowing: &'c mut Option<Narrowing>,
}

// Every step answers `None` where greenlight cannot say what the detector does: nothing is
// reported then.
impl Checker<'_, '_, '_> {
    fn library(&self) -> bool {
        self.version == Version::Library
    }

    // --- Class.forName ---

    fn for_name(&mut self, call: u32, callee: u32) -> Option<()> {
        let f = self.cx.f;
        let tree = f.tree;
        if self.owner_of(call)? != CLASS {
            return None;
        }
        let first = arg_expression(f, value_args(f, call).next()?)?;
        let target = target(f, call)?;
        if self.has_member_lookup(&target)? {
            return None;
        }
        let class = match string(self.cx, first) {
            Str::Is(s) => Some(s),
            Str::Unsure => return None,
            Str::No if self.library() && is_name_of_literal(f, first) => return None,
            Str::No => {
                let p = outer(f, call)?;
                match tree.k(p) {
                    // `is` is a cast to lint, as `as` is.
                    K::BinaryWithType | K::IsExpr => self.cast_class(tree.child(p, K::TypeReference)?)?,
                    K::DotQualified | K::SafeQualified => match self.as_subclass(p)? {
                        Some(fq) if self.library() && is_low_level(&fq) => None,
                        Some(fq) => Some(platform_name(&fq)?.to_string()),
                        None => None,
                    },
                    _ => None,
                }
            }
        };
        if self.library() && !class.as_deref().map_or(Some(true), |c| self.applicable(c))? {
            return None;
        }
        let found = Use { node: call, at: callee, kind: Kind::Method, member: String::new(), params: Params::None, returns: Returns::None };
        self.report(&target, &class, &found, false)
    }

    /// The class in the cast `Class.forName(name) as Class<X>`.
    fn cast_class(&mut self, type_ref: u32) -> Option<Name> {
        let t = self.cx.sem.type_of_ref(type_ref);
        let Ty::Class { fq, args, .. } = &t else { return None };
        if !is_whole(&t) {
            return None;
        }
        if &**fq != CLASS {
            // The detector takes the argument of any type that has one.
            return (args.len() != 1).then_some(None);
        }
        let arg = args.first()?;
        let bound = match arg.variance {
            Variance::Star => return Some((!self.library()).then(|| "?".to_string())),
            Variance::Out => "? extends ",
            Variance::In => "? super ",
            Variance::Inv => "",
        };
        let fq = match &arg.ty {
            Ty::Class { fq, args, .. } if args.is_empty() || bound.is_empty() || self.library() => fq.to_string(),
            Ty::Param { name, .. } if arg.variance != Variance::In => match lost_params(self.cx.f, type_ref)? {
                true => name.to_string(),
                false if !bound.is_empty() && !self.library() => name.to_string(),
                false => ty::fq_of(&self.upper_bound(type_ref, name)??)?.to_string(),
            },
            _ => return None,
        };
        if self.library() {
            if is_low_level(&fq) {
                return Some(None);
            }
            return Some(Some(platform_name(&fq)?.to_string()));
        }
        Some(Some(format!("{bound}{}", platform_name(&fq)?)))
    }

    /// The class of `….asSubclass(X::class.java)`: `Some(None)` where the qualified expression is
    /// no such call.
    fn as_subclass(&mut self, qualified: u32) -> Option<Option<String>> {
        let f = self.cx.f;
        let (_, call) = qualified_parts(f, qualified)?;
        if f.tree.k(call) != K::Call || callee_name(f, call) != Some(b"asSubclass") {
            return Some(None);
        }
        if self.owner_of(call)? != CLASS {
            return None;
        }
        let arg = arg_expression(f, value_args(f, call).next()?)?;
        if f.tree.k(arg) == K::NameRef {
            return Some(None);
        }
        self.named_class(java_of_literal(f, arg)?).map(Some)
    }

    /// The class `X` of `X::class`: not of a value's (`x::class`).
    fn named_class(&mut self, literal: u32) -> Option<String> {
        let named = self.cx.f.tree.first_child(literal)?;
        match self.cx.sem.qualifier(named) {
            Qual::Class(fq) if self.cx.sem.class(&fq).is_some() => Some(fq.to_string()),
            _ => None,
        }
    }

    /// The same, where it is written without arguments in Java too.
    fn plain_class(&mut self, literal: u32) -> Option<String> {
        let fq = self.named_class(literal)?;
        (self.type_params(&fq)? == 0).then_some(fq)
    }

    fn type_params(&mut self, fq: &str) -> Option<usize> {
        let class = self.cx.sem.class(fq)?;
        Some(self.cx.sem.class_tparams(&class).len())
    }

    /// `hasMemberReflectionCalls`: a call by one of the lookups' names, whatever it is a member of.
    fn has_member_lookup(&mut self, target: &Target) -> Option<bool> {
        let tree = self.cx.f.tree;
        let mut sure = Some(false);
        for root in std::iter::once(target.flow).chain(target.more.iter().copied()) {
            for n in std::iter::once(root).chain(tree.descendants(root)) {
                match self.is_member_lookup(n) {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => sure = None,
                }
            }
        }
        sure
    }

    fn is_member_lookup(&mut self, n: u32) -> Option<bool> {
        let f = self.cx.f;
        let tree = f.tree;
        if tree.k(n) != K::NameRef {
            return Some(false);
        }
        let name = unquote(f.text_str(n));
        let Some(p) = tree.parent_of(n) else { return Some(false) };
        if tree.k(p) == K::Call && tree.first_child(p) == Some(n) {
            let new = self.library() && name == "newInstance";
            if !is_lookup(name) && !new {
                // lint knows a function by its own name, not the one it was imported as.
                let alias = imports(f).any(|i| i.alias == Some(f.text(n)) && std::str::from_utf8(i.last()).is_ok_and(|l| is_lookup(unquote(l))));
                return (!alias).then_some(false);
            }
            let cands = self.cx.sem.call_cands(p).ok()?;
            return self.all(&cands, |c| {
                // A value called (`getMethod("x")` of a function type) is a call of `invoke`.
                &*c.sig.name == name && (!new || &*c.sig.owner == CLASS)
            });
        }
        if lookup_of_property(name).is_none() || matches!(tree.k(p), K::ValueArgumentName | K::UserType) {
            return Some(false);
        }
        match self.getter(n) {
            Some(_) => Some(true),
            None => self.is_no_getter(n).then_some(false),
        }
    }

    fn all(&self, cands: &[Cand], mut ask: impl FnMut(&Cand) -> bool) -> Option<bool> {
        let first = ask(cands.first()?);
        cands.iter().all(|c| ask(c) == first).then_some(first)
    }

    /// The Java getter a name reads, on its receiver or an implicit one.
    fn getter(&mut self, n: u32) -> Option<Arc<Sig>> {
        if is_selector(self.cx.f, n) {
            return self.cx.getter(n).map(|c| c.sig);
        }
        let f = self.cx.f;
        match self.cx.sem.resolve_value(n, f.text(n)) {
            Val::Unknown(_) => self.cx.sem.implicit_java_accessor(n, false).map(|c| c.sig),
            _ => None,
        }
    }

    /// Whether a name that reads no Java getter is known to read something else.
    fn is_no_getter(&mut self, n: u32) -> bool {
        let f = self.cx.f;
        match receiver_of(f, n) {
            Some(recv) => self.cx.sem.selector_props(recv, n).is_ok(),
            None => !matches!(self.cx.sem.resolve_value(n, f.text(n)), Val::Unknown(_)),
        }
    }

    /// The class every function a call can mean is a member of.
    fn owner_of(&mut self, call: u32) -> Option<String> {
        let f = self.cx.f;
        // Which `forName` a named argument means depends on its name: this is the one with one parameter.
        if callee_name(f, call) == Some(b"forName") {
            let args: Vec<u32> = value_args(f, call).collect();
            let named = args.first().and_then(|&a| f.tree.child(a, K::ValueArgumentName)).map(|n| f.text(n));
            if named.is_some_and(|n| n != b"className" || args.len() > 1) {
                return None;
            }
        }
        self.cx.for_all_callees(call, |_, c| Some(c.sig.owner.to_string()))
    }

    // --- Members ---

    /// A call of `Class.getX`, or a property that reads it: `at` is its name.
    fn member_lookup(&mut self, call: Option<u32>, at: u32, name: &str) -> Option<()> {
        let f = self.cx.f;
        let owner = match call {
            Some(c) => self.owner_of(c)?,
            None => self.getter(at)?.owner.to_string(),
        };
        if owner != CLASS {
            return None;
        }
        let target = target(f, at)?;
        // Without a name that can be read there is nothing to report, whatever the class.
        let args: Vec<u32> = call.map(|c| value_args(f, c).collect()).unwrap_or_default();
        let member = if is_named_lookup(name) {
            match string(self.cx, arg_expression(f, *args.first()?)?) {
                Str::Is(s) => s,
                _ => return None,
            }
        } else {
            String::new()
        };
        let class = match receiver_of(f, call.unwrap_or(at)) {
            Some(recv) => self.class_of(recv, 0)?,
            None => self.implicit_class(call?)?,
        };
        if let Some(c) = &class {
            if !self.applicable(c)? {
                return None;
            }
        }
        let field = name.contains("Field");
        let node = call.unwrap_or(at);
        let mut uses = if name == "newInstance" { Vec::new() } else { self.uses_of(&target, call, at, name, &member)? };
        if uses.is_empty() {
            let (kind, member, params) = match name {
                "getMethod" | "getDeclaredMethod" if self.library() => (Kind::Method, member, self.param_types(&args[1..])),
                "getMethod" | "getDeclaredMethod" => (Kind::Method, member, Params::List(Vec::new())),
                "getField" | "getDeclaredField" => (Kind::Field, member, Params::None),
                "getFields" | "getDeclaredFields" => (Kind::Field, "*".to_string(), Params::None),
                "getMethods" | "getDeclaredMethods" => (Kind::Method, "*".to_string(), Params::List(Vec::new())),
                "getConstructors" | "getDeclaredConstructors" => (Kind::Construct, INIT.to_string(), Params::None),
                _ => (Kind::Construct, INIT.to_string(), Params::List(Vec::new())),
            };
            uses.push(Use { node, at, kind, member, params, returns: Returns::None });
        }
        for found in uses {
            let mut class = class.clone();
            // `getMethod("<init>")` is a constructor's here too.
            if self.library() && class.is_none() && found.member == INIT && f.tree.k(found.node) == K::Call {
                let Some(cast) = self.constructed_type(found.node) else { continue };
                class = cast;
                if !class.as_deref().map_or(Some(true), |c| self.applicable(c)).unwrap_or(false) {
                    continue;
                }
            }
            let _ = self.report(&target, &class, &found, field);
        }
        Some(())
    }

    /// Where the looked-up members are used (`DataFlowAnalyzer.receiver`).
    fn uses_of(&mut self, target: &Target, call: Option<u32>, at: u32, name: &str, member: &str) -> Option<Vec<Use>> {
        let f = self.cx.f;
        if !f.tree.descendants(target.flow).any(|n| self.may_use_member(n)) {
            return Some(Vec::new());
        }
        let args: Vec<u32> = call.map(|c| value_args(f, c).collect()).unwrap_or_default();
        let params = match name {
            "getConstructor" | "getDeclaredConstructor" => self.param_types(&args),
            "getMethod" | "getDeclaredMethod" => self.param_types(&args[1..]),
            // The constructor of an array read as a value: no arguments.
            _ => Params::List(Vec::new()),
        };
        let mut seeds = vec![call.unwrap_or(at)];
        if call.is_none() && is_selector(f, at) {
            seeds.extend(f.tree.parent_of(at));
        }
        let mut found = LookedUp { flow: target.flow, named: is_named_lookup(name), member, params, field: name.contains("Field"), uses: Vec::new(), unsure: false };
        let state = dataflow::analyze(self.cx, target.flow, &seeds, &mut found);
        let entered = enters_with_late(f, target.flow, &state, call);
        (!state.uncertain && !state.failed_resolve && !found.unsure && !entered).then_some(found.uses)
    }

    /// Whether a node may be one of the calls `uses_of` is after.
    fn may_use_member(&mut self, n: u32) -> bool {
        let f = self.cx.f;
        if f.tree.k(n) != K::Call {
            return false;
        }
        let Some(callee) = f.tree.first_child(n) else { return false };
        if f.tree.k(callee) != K::NameRef {
            return true;
        }
        match unquote(f.text_str(callee)) {
            "invoke" | "get" | "newInstance" | "first" | "firstOrNull" | "find" | "findLast" | "single" | "singleOrNull" => true,
            // `method(null)`, of a variable.
            _ => receiver_of(f, n).is_none() && !matches!(self.cx.sem.resolve_value(callee, f.text(callee)), Val::Unknown(_) | Val::Classifier(_)),
        }
    }

    // --- The class a `Class` value stands for (`getJavaClassType`) ---

    fn class_of(&mut self, e: u32, depth: u32) -> Option<Name> {
        if depth > 8 {
            // `this.clazz = clazz`: the detector goes round until its stack is full.
            *self.failed = true;
            return None;
        }
        let f = self.cx.f;
        let tree = f.tree;
        match tree.k(e) {
            K::Parenthesized => self.class_of(tree.first_child(e)?, depth + 1),
            K::BinaryWithType => {
                if self.library() {
                    let of_operand = self.class_of(tree.first_child(e)?, depth + 1)?;
                    if of_operand.is_some() {
                        return Some(of_operand);
                    }
                }
                self.class_of_type(e)?.known()
            }
            K::DotQualified | K::SafeQualified => {
                let (recv, sel) = qualified_parts(f, e)?;
                match tree.k(sel) {
                    K::NameRef if f.text(sel) == b"javaClass" => match self.cx.sem.selector_props(recv, sel) {
                        Ok(props) if props.iter().all(|p| &*p.owner == "kotlin.jvm") => self.class_of_java_class(e, recv),
                        // A project's own.
                        Ok(_) => self.class_of_variable(e, sel, depth),
                        Err(_) => None,
                    },
                    K::NameRef => self.class_of_variable(e, sel, depth),
                    K::Call => self.class_of_call(e, sel),
                    _ => None,
                }
            }
            K::NameRef if f.text(e) == b"javaClass" && self.is_java_class(e) => {
                if self.cx.sem.may_be_smart_cast(e, b"this") || self.is_narrowed(e, true) {
                    return None;
                }
                let t = self.cx.sem.this_type(e);
                if (is_nullable(&t) && !self.is_safe_receiver(e)) || self.is_expected_otherwise(e, &t) {
                    return None;
                }
                is_whole(&t).then(|| self.class_of_value(e, &t, Variance::Inv))?
            }
            K::NameRef => self.class_of_variable(e, e, depth),
            K::Null => Some(Some("null".to_string())),
            // `val c: Class<*> = x!!`: the declared type is that of `x!!` too.
            K::Postfix if takes_declared_type(f, e) => None,
            K::This | K::Call | K::Postfix | K::ArrayAccess => self.class_of_type(e)?.known(),
            _ => None,
        }
    }

    /// `val c: Class<Any> = javaClass`: what it is put in says which `T` it is the `Class<T>` of.
    fn is_expected_otherwise(&mut self, e: u32, this: &Ty) -> bool {
        let f = self.cx.f;
        let tree = f.tree;
        let Some(p) = tree.parent_of(outermost_parens(f, e)) else { return false };
        let expected = match tree.k(p) {
            K::Property | K::ValueParameter => match declared_type(f, p) {
                Some(t) => self.cx.sem.type_of_ref(t),
                None => return false,
            },
            K::Binary if f.op_kind(p) == T::Eq => match tree.first_child(p) {
                Some(to) => self.cx.sem.type_of(to),
                None => return false,
            },
            _ => return false,
        };
        matches!(expected, Ty::Class { args, .. } if args.iter().any(|a| a.variance == Variance::Inv && ty::fq_of(&a.ty) != ty::fq_of(this)))
    }

    /// `x.javaClass`: lint's own version does not say which class that is.
    fn class_of_java_class(&mut self, e: u32, recv: u32) -> Option<Name> {
        if !ty::is_class(&self.cx.sem.type_of(e), CLASS) {
            return None;
        }
        if !self.library() {
            return Some(None);
        }
        if self.is_narrowed(recv, true) {
            return None;
        }
        let t = self.cx.sem.type_of(recv);
        let fq = ty::fq_of(&t).filter(|_| is_whole(&t))?;
        if is_low_level(fq) {
            return Some(None);
        }
        // `Unit` is `void` to lint where it is a variable's type, and a class where a call gives it.
        if fq == "kotlin.Unit" {
            return None;
        }
        self.class_name(fq).map(Some)
    }

    fn class_of_call(&mut self, e: u32, call: u32) -> Option<Name> {
        let f = self.cx.f;
        match callee_name(f, call) {
            Some(b"asSubclass") => match self.as_subclass(e)? {
                // A generic one is written with its arguments, by both.
                Some(fq) if self.type_params(&fq)? > 0 => None,
                Some(fq) => self.class_name(&fq).map(Some),
                None => self.class_of_type(e)?.known(),
            },
            Some(b"forName" | b"loadClass") => {
                if !matches!(self.owner_of(call)?.as_str(), CLASS | "java.lang.ClassLoader") {
                    return None;
                }
                let first = arg_expression(f, value_args(f, call).next()?)?;
                match string(self.cx, first) {
                    Str::No if self.library() && is_name_of_literal(f, first) => None,
                    // It is read as a type then, with what every Java file imports.
                    Str::Is(s) if is_type_name(&s) => (!self.is_implicitly_imported(&s)?).then_some(Some(s)),
                    Str::Is(_) => {
                        *self.failed = true;
                        None
                    }
                    Str::No => Some(None),
                    _ => None,
                }
            }
            _ => self.class_of_type(e)?.known(),
        }
    }

    /// Whether lint reads a name as another class's: `String` is `java.lang.String`, and `var` none.
    fn is_implicitly_imported(&mut self, name: &str) -> Option<bool> {
        if name == "var" {
            return Some(true);
        }
        let first = name.split('.').next().unwrap_or(name);
        if !first.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Some(false);
        }
        Some(self.cx.api()?.class(&format!("java/lang/{first}")).is_some())
    }

    /// Kotlin's `javaClass`, on an implicit receiver.
    fn is_java_class(&mut self, e: u32) -> bool {
        matches!(self.cx.sem.resolve_value(e, b"javaClass"), Val::Top(sigs) if sigs.iter().all(|s| &*s.owner == "kotlin.jvm"))
    }

    /// The class of a value of type `t`, as the argument of its `Class`.
    fn class_of_value(&mut self, at: u32, t: &Ty, variance: Variance) -> Option<Name> {
        match t {
            Ty::Class { fq, args, .. } if args.is_empty() || self.library() => self.class_name(fq).map(Some),
            Ty::Param { name, .. } => match (lost_params(self.cx.f, at)?, variance) {
                (true, Variance::Out) => Some(Some(name.to_string())),
                // The library's looks the name up in the method around.
                (true, Variance::Inv) if self.library() && type_param(self.cx.f, at, name)?.0 == method_around(self.cx.f, at)? => self.class_of_bound(at, name),
                (true, Variance::Inv) => Some(None),
                (true, _) => None,
                (false, _) if !self.library() => Some(Some(name.to_string())),
                (false, _) => self.class_of_bound(at, name).filter(|c| c.is_some() || variance == Variance::Inv),
            },
            _ => None,
        }
    }

    /// The class a type parameter stands for: none where it has no bound worth a name.
    fn class_of_bound(&mut self, at: u32, name: &str) -> Option<Name> {
        match self.upper_bound(at, name)? {
            Some(bound) => {
                let fq = ty::fq_of(&bound)?;
                self.class_name(fq).map(Some)
            }
            None => Some(None),
        }
    }

    /// A name (`e`, or its selector `name`): its type, and where its value comes from.
    fn class_of_variable(&mut self, e: u32, name: u32, depth: u32) -> Option<Name> {
        let f = self.cx.f;
        if !self.library() {
            let from_type = self.class_of_type(e);
            if let Some(FromType::Class(c)) = from_type {
                return Some(c);
            }
            let value = self.value_of(e, name)??;
            // `val c = javaClass` has a type, if not one the resolver knows. `val c: Class<out Any>`
            // has one that names no class.
            if from_type.is_none() && !(f.text(value) == b"javaClass" && matches!(self.cx.sem.type_of(e), Ty::Unknown)) {
                return None;
            }
            let class = self.class_of(value, depth + 1)?;
            return (!is_assigned(f, value) || self.is_class_by_type(value, &class)).then_some(class);
        }
        // The last assignment to anything of this name in the method, before it or after.
        if let Some(value) = assigned_by_name(f, name)? {
            let c = self.class_of(value, depth + 1)?;
            if c.is_some() {
                return Some(c);
            }
        }
        let value = self.value_of(e, name);
        if let Some(Some(value)) = value {
            let c = self.class_of(value, depth + 1)?;
            if c.is_some() {
                return Some(c);
            }
        }
        match self.class_of_type(e)? {
            FromType::Class(c) => (value.is_some() || !self.may_be_field(name)).then_some(c),
            // The value came from an unknown class. Anything else is `java.lang.Class` itself.
            FromType::Open => value?.is_some_and(|v| !self.is_narrowed(e, true) || self.is_class_by_type(v, &None)).then_some(None),
        }
    }

    /// Whether a property of another file may be read as a field or a parameter, which has a value
    /// greenlight does not see: it is by its getter where it has one of its own.
    fn may_be_field(&mut self, name: u32) -> bool {
        let f = self.cx.f;
        let sigs = match receiver_of(f, name) {
            Some(recv) => self.cx.sem.selector_props(recv, name).map(|p| p.to_vec()).unwrap_or_default(),
            None => match self.cx.sem.resolve_value(name, f.text(name)) {
                Val::Member(m) => vec![m.sig],
                Val::Top(sigs) => sigs.to_vec(),
                _ => Vec::new(),
            },
        };
        sigs.is_empty() || sigs.iter().any(|s| s.decl.is_some() && s.flags & (flag::GETTER | flag::DELEGATED | flag::ABSTRACT) == 0)
    }

    fn source(&mut self, name: u32) -> Option<Source> {
        let f = self.cx.f;
        if let Some(recv) = receiver_of(f, name) {
            return match self.cx.sem.selector_props(recv, name) {
                Ok(props) => match props.first() {
                    Some(p) => self.cx.sem.node_of_sig(p).map(Source::Property),
                    None => Some(Source::None),
                },
                Err(_) => None,
            };
        }
        let sig = match self.cx.sem.resolve_value(name, f.text(name)) {
            Val::Local(Local::Var(d)) => return Some(Source::Local(d)),
            Val::Local(Local::It(_)) => return Some(Source::None),
            Val::Local(Local::CtorParam(d)) | Val::NodeMember(d) => return Some(Source::Property(d)),
            Val::Member(m) => m.sig,
            Val::Top(sigs) if sigs.len() == 1 => sigs[0].clone(),
            _ => return None,
        };
        self.cx.sem.node_of_sig(&sig).map(Source::Property)
    }

    /// The expression a variable has its value from (`UastLintUtils.findLastAssignment`):
    /// `Some(None)` where it has none, `None` where that is not known.
    fn value_of(&mut self, e: u32, name: u32) -> Option<Option<u32>> {
        match self.source(name)? {
            // The assignments to a variable are looked for in the method around it.
            Source::Local(_) if !in_method(self.cx.f, e) => Some(None),
            Source::Local(d) => self.local_value(e, d),
            Source::Property(d) if self.cx.f.tree.k(d) == K::ValueParameter => match initializer(self.cx.f, d) {
                // Read in a method, it is the parameter with its default.
                Some(default) => Some(in_method(self.cx.f, e).then_some(default)),
                None => Some(None),
            },
            Source::Property(d) => Some(field_initializer(self.cx.f, d)),
            Source::None => Some(None),
        }
    }

    fn local_value(&mut self, at: u32, decl: u32) -> Option<Option<u32>> {
        let f = self.cx.f;
        let tree = f.tree;
        if tree.k(decl) != K::Property {
            // A parameter has its default for an initializer.
            return (tree.k(decl) == K::ValueParameter).then(|| initializer(f, decl));
        }
        let first = initializer(f, decl);
        if f.own_token(decl, T::Val).is_some() && first.is_some() {
            return Some(first);
        }
        if tree.child(decl, K::PropertyDelegate).is_some() {
            return None;
        }
        let method = method_around(f, at)?;
        let mut last = first;
        for b in tree.descendants(method) {
            if tree.k(b) != K::Binary || !is_assignment(f.op_kind(b)) || f.span(b).1 > f.span(at).0 {
                continue;
            }
            let (l, r) = (tree.first_child(b)?, tree.last_child(b)?);
            if tree.k(l) == K::NameRef && f.text(l) == f.text(at) {
                match self.cx.sem.resolve_value(l, f.text(l)) {
                    Val::Local(Local::Var(d)) if d == decl => last = Some(r),
                    Val::Unknown(_) => return None,
                    _ => {}
                }
            }
        }
        Some(last)
    }

    /// The receiver of a call without one: only its type says anything.
    fn implicit_class(&mut self, call: u32) -> Option<Name> {
        if self.is_narrowed(self.cx.f.tree.first_child(call)?, true) || (is_nullable(&self.cx.sem.this_type(call)) && !self.is_safe_receiver(call)) {
            return None;
        }
        let cands = self.cx.sem.call_cands(call).ok()?;
        let mut found: Option<Ty> = None;
        for c in &cands {
            let t = c.env.iter().find(|(n, _)| &**n == "T").map(|(_, t)| t.clone())?;
            if found.as_ref().is_some_and(|f| *f != t) {
                return None;
            }
            found = Some(t);
        }
        match found? {
            Ty::Class { fq, args, .. } if args.is_empty() => self.class_name(&fq).map(Some),
            _ => None,
        }
    }

    /// Whether the type of a value says the class it was found to stand for, or nothing: after
    /// `c = value` the variable has that type, for as long as the flow keeps it.
    fn is_class_by_type(&mut self, value: u32, class: &Name) -> bool {
        // `X::class.java` of a class that is no builtin.
        if self.cx.f.text(value).ends_with(b"::class.java") && class.as_deref().is_some_and(|c| c.contains('.') && !c.starts_with("java.") && !c.starts_with("kotlin.")) {
            return true;
        }
        match self.cx.sem.type_of(value) {
            Ty::Class { fq, args, .. } if &*fq == CLASS && args.len() == 1 => match &args[0].ty {
                _ if args[0].variance == Variance::Star => true,
                Ty::Class { fq, .. } => class.as_deref().is_some_and(|c| platform_name(fq) == Some(c)),
                _ => false,
            },
            _ => false,
        }
    }

    /// `T` of an expression of type `Class<T>`.
    fn class_of_type(&mut self, e: u32) -> Option<FromType> {
        let found = self.class_of_unnarrowed_type(e)?;
        // A cast says its type itself.
        let narrowed = self.cx.f.tree.k(e) != K::BinaryWithType && self.is_narrowed(e, !matches!(found, FromType::Open));
        (!narrowed).then_some(found)
    }

    fn class_of_unnarrowed_type(&mut self, e: u32) -> Option<FromType> {
        let mut t = self.cx.sem.type_of(e);
        if matches!(&t, Ty::Class { args, .. } if args.len() == 1 && args[0].variance != Variance::Star && matches!(args[0].ty, Ty::Unknown)) {
            t = self.own_member_type(e)?;
        }
        let Ty::Class { fq, args, .. } = &t else { return None };
        if &**fq != CLASS || args.len() != 1 || !is_whole(&t) {
            return None;
        }
        let arg = &args[0];
        if arg.variance == Variance::Star {
            return Some(FromType::Open);
        }
        // `if (b) k else k` of a `Class<in X>` is a `Class<*>`: only what is written is known.
        if arg.variance == Variance::In && !self.has_declared_type(e) {
            return None;
        }
        match &arg.ty {
            // `Class<Gen<*>>`: lint's own version goes one argument too deep.
            Ty::Class { args, .. } if !self.library() && args.len() == 1 && args[0].variance == Variance::Star && arg.variance == Variance::Inv => {
                Some(FromType::Class(Some("?".to_string())))
            }
            t => self.class_of_value(e, t, arg.variance).map(FromType::Class),
        }
    }

    /// Whether an expression is a name declared with a type, or a cast to one.
    fn has_declared_type(&mut self, e: u32) -> bool {
        let f = self.cx.f;
        match f.tree.k(e) {
            K::NameRef => match self.source(e) {
                Some(Source::Local(d) | Source::Property(d)) => declared_type(f, d).is_some(),
                _ => false,
            },
            k => k == K::BinaryWithType,
        }
    }

    /// Whether the compiler may know more of a value than the resolver says: a name in it, or one
    /// it has its type from, was compared (`c == X::class.java`), cast, or, with `assigned`, given
    /// another value before.
    fn is_narrowed(&mut self, e: u32, assigned: bool) -> bool {
        let f = self.cx.f;
        let narrowing = match self.narrowing.take() {
            Some(n) => n,
            None => Narrowing::of(self.cx),
        };
        let narrowed = narrowing.reaches(f, e, assigned);
        *self.narrowing = Some(narrowing);
        narrowed
    }

    /// Whether the nearest receiver is the one of `x?.apply { … }` or `x?.run { … }`, which is not
    /// null whatever the type of `x`.
    fn is_safe_receiver(&mut self, at: u32) -> bool {
        let f = self.cx.f;
        let tree = f.tree;
        let mut n = at;
        while let Some(p) = tree.ancestor(n, &[K::Lambda, K::Fun, K::Class, K::ObjectDeclaration, K::Property]) {
            if tree.k(p) == K::Lambda {
                let sig = self.cx.sem.lambda_sig(p);
                if !sig.known {
                    return false;
                }
                if sig.recv.is_some() {
                    let Some(call) = tree.ancestor(p, &[K::Call]) else { return false };
                    return matches!(tree.first_child(call).map(|c| f.text(c)), Some(b"apply" | b"run"))
                        && tree.parent_of(call).is_some_and(|q| tree.k(q) == K::SafeQualified && tree.last_child(q) == Some(call));
                }
            } else if tree.k(p) != K::Property || receiver_type(f, p).is_some() {
                return false;
            }
            n = p;
        }
        false
    }

    /// The declared type of a property of the class around, read there: the resolver's has no type
    /// parameters of that class.
    fn own_member_type(&mut self, e: u32) -> Option<Ty> {
        let f = self.cx.f;
        let tree = f.tree;
        if tree.k(e) != K::NameRef {
            return None;
        }
        let Source::Property(decl) = self.source(e)? else { return None };
        let class = tree.ancestor(decl, &[K::Class])?;
        let mut p = tree.parent_of(e)?;
        while p != class {
            match tree.k(p) {
                // Another receiver may have a class argument for the parameter.
                K::Lambda => {
                    let sig = self.cx.sem.lambda_sig(p);
                    if !sig.known || sig.recv.is_some() {
                        return None;
                    }
                }
                K::Fun | K::Property if receiver_type(f, p).is_some() || tree.child(p, K::TypeParameterList).is_some() => return None,
                K::Class | K::ObjectDeclaration => return None,
                _ => {}
            }
            p = tree.parent_of(p)?;
        }
        Some(self.cx.sem.type_of_ref(declared_type(f, decl)?))
    }

    /// The first bound of a type parameter in scope that is no base type too general to name
    /// (`getValidUpperBound`).
    fn upper_bound(&mut self, at: u32, name: &str) -> Option<Option<Ty>> {
        let tree = self.cx.f.tree;
        let (decl, param) = type_param(self.cx.f, at, name)?;
        if tree.child(decl, K::TypeConstraintList).is_some() {
            return None;
        }
        let Some(r) = tree.child(param, K::TypeReference) else { return Some(None) };
        let t = self.cx.sem.type_of_ref(r);
        let fq = ty::fq_of(&t).filter(|_| is_whole(&t))?;
        Some((!is_low_level(fq)).then(|| t.clone()))
    }

    /// A class's name as lint writes it, erased. `None` for one of Kotlin's own: those are
    /// platform classes, of which nothing is reported, or not known to be.
    fn class_name(&mut self, fq: &str) -> Option<String> {
        let name = plain_name(fq)?;
        let class = self.cx.sem.class(fq)?;
        if !self.library() {
            // An inner class of a generic one is written with the outer's arguments, and a
            // generic one with its own.
            let outer = fq.rsplit_once('.').and_then(|(o, _)| self.cx.sem.class(o));
            if !self.cx.sem.class_tparams(&class).is_empty() || outer.is_some_and(|o| !self.cx.sem.class_tparams(&o).is_empty()) {
                return None;
            }
        }
        Some(name.to_string())
    }

    /// `isApplicableClassName`: not a class of the platform.
    fn applicable(&mut self, class: &str) -> Option<bool> {
        let platform = |p: &[&str]| p.iter().any(|p| class.starts_with(p));
        if platform(&["android.", "java.", "javax.", "dalvik."]) || self.library() && platform(&["com.android.internal.", "libcore."]) {
            return Some(false);
        }
        if !platform(&["org.", "com.android.", "com.google."]) {
            return Some(true);
        }
        let api = self.cx.api()?;
        let mut path = class.replace('.', "/");
        loop {
            if api.class(&path).is_some() {
                return Some(false);
            }
            // `com.google.Outer.Nested` is `com/google/Outer$Nested`.
            let Some(i) = path.rfind('/') else { return Some(true) };
            path.replace_range(i..=i, "$");
        }
    }

    /// What `newInstance()` is cast to, right there or where the variable it goes to is
    /// (`findEnclosingCastTargetType`).
    fn constructed_type(&mut self, call: u32) -> Option<Name> {
        let f = self.cx.f;
        let tree = f.tree;
        let p = outer(f, call)?;
        match tree.k(p) {
            K::BinaryWithType | K::IsExpr => self.cast_target(tree.child(p, K::TypeReference)?),
            K::Property | K::ValueParameter => {
                let Some(method) = method_around(f, call) else { return Some(None) };
                let name = f.name(p)?;
                let mut found = None;
                for c in tree.descendants(method) {
                    // lint calls the subject `it` in `when (…) { is X -> … }`.
                    if name == b"it" && tree.k(c) == K::WhenConditionIsPattern {
                        return None;
                    }
                    if !matches!(tree.k(c), K::BinaryWithType | K::IsExpr) {
                        continue;
                    }
                    let operand = deparenthesize(f, tree.first_child(c)?);
                    if tree.k(operand) == K::NameRef && f.text(operand) == name {
                        if let Some(t) = self.cast_target(tree.child(c, K::TypeReference)?)? {
                            found = Some(t);
                        }
                    }
                }
                Some(found)
            }
            _ => Some(None),
        }
    }

    fn cast_target(&mut self, type_ref: u32) -> Option<Name> {
        let t = match self.cx.sem.type_of_ref(type_ref) {
            Ty::Param { name, .. } if lost_params(self.cx.f, type_ref)? => return Some(Some(name.to_string())),
            Ty::Param { name, .. } => match self.upper_bound(type_ref, &name)? {
                Some(b) => b,
                None => return Some(None),
            },
            t => t,
        };
        let fq = ty::fq_of(&t).filter(|_| is_whole(&t))?;
        if is_low_level(fq) {
            return Some(None);
        }
        self.class_name(fq).map(Some)
    }

    // --- Kotlin reflection ---

    fn kotlin_reflection(&mut self, n: u32, name: &str) -> Option<()> {
        let f = self.cx.f;
        // The file class of `kotlin.reflect.full` is `KClasses`; a project's own is another.
        let full = |sigs: &[Arc<Sig>]| !sigs.is_empty() && sigs.iter().all(|s| !s.member && &*s.owner == "kotlin.reflect.full" && s.decl.is_none());
        let known = match receiver_of(f, n) {
            Some(recv) => {
                let props = self.cx.sem.selector_props(recv, n).ok()?;
                // The resolver's `KClass` is that of every platform, without the JVM's `members`.
                full(&props) || name == "members" && props.is_empty() && ty::is_class(&self.cx.sem.type_of(recv), "kotlin.reflect.KClass")
            }
            None => matches!(self.cx.sem.resolve_value(n, f.text(n)), Val::Top(sigs) if full(&sigs)),
        };
        if !known {
            return None;
        }
        let target = target(f, n)?;
        let kind = if name.ends_with("Properties") { Kind::Field } else { Kind::Method };
        let found = Use { node: n, at: n, kind, member: String::new(), params: Params::None, returns: Returns::None };
        self.report(&target, &None, &found, false)
    }

    // --- Parameter types ---

    /// The types a lookup's arguments name (`setParameterList`).
    fn param_types(&mut self, args: &[u32]) -> Params {
        let f = self.cx.f;
        let mut out = Vec::new();
        for &a in args {
            let name = arg_expression(f, a).filter(|_| !f.text(a).starts_with(b"*")).and_then(|e| self.param_type(e));
            match name {
                Some(n) => out.push(n),
                None => return Params::Unsure,
            }
        }
        Params::List(out)
    }

    /// `X::class` as an annotation's argument, `X::class.java` as a lookup's.
    fn param_type(&mut self, e: u32) -> Option<String> {
        let f = self.cx.f;
        let (literal, sel) = match f.tree.k(e) {
            K::ClassLiteral => (e, ""),
            K::DotQualified => {
                let (l, s) = qualified_parts(f, e)?;
                (l, f.text_str(s))
            }
            _ => return None,
        };
        if f.tree.k(literal) != K::ClassLiteral {
            return None;
        }
        let fq = &*self.plain_class(literal)?;
        if is_primitive(fq) {
            // The annotation's is the primitive, by its text; `Int::class.java` is boxed.
            return match sel {
                "" if f.text_str(literal).strip_suffix("::class") == fq.strip_prefix("kotlin.") => fq.strip_prefix("kotlin.").map(str::to_string),
                "java" => java_name(fq).map(str::to_string),
                _ => None,
            };
        }
        if !matches!(sel, "" | "java") {
            return None;
        }
        platform_name(fq).map(str::to_string)
    }

    // --- Annotations ---

    /// Whether an annotation on the target or around it covers the use, or may.
    fn covered(&mut self, target: &Target, class: &str, found: &Use) -> bool {
        let f = self.cx.f;
        let tree = f.tree;
        let mut decl = Some(target.decl);
        let mut child = target.flow;
        while let Some(d) = decl {
            for entry in self.annotations_of(d, child) {
                let mut ctx = None;
                let Some(fq) = self.cx.annotation_fq_in(entry, &mut ctx) else { continue };
                let kind = match fq.strip_prefix(PACKAGE) {
                    Some(ACCESS_METHOD) => Kind::Method,
                    Some(ACCESS_FIELD) => Kind::Field,
                    Some(CONSTRUCT) => Kind::Construct,
                    _ => continue,
                };
                if !self.rules_out(entry, kind, class, found) {
                    return true;
                }
            }
            child = d;
            decl = tree.parent_of(d);
        }
        false
    }

    /// The annotations lint finds on a declaration it goes through on the way out from `child`.
    fn annotations_of(&mut self, decl: u32, child: u32) -> Vec<u32> {
        let f = self.cx.f;
        let tree = f.tree;
        let own = |d: u32, sites: &[&str]| -> Vec<u32> { f.annotations(d).filter(|&a| sites.contains(&use_site(f, a))).collect() };
        match tree.k(decl) {
            K::Property if !is_local(f, decl) => {
                if tree.k(child) == K::PropertyAccessor {
                    // `@get:X val p get() = …`: on the getter; without it, on the property alone.
                    let site = if f.own_token(child, T::Ident).is_some_and(|t| f.tok_text(t) == b"set") { "set" } else { "get" };
                    own(decl, &[site, "property", "delegate", "all"])
                } else {
                    own(decl, &["", "field", "property", "delegate", "all"])
                }
            }
            K::ClassInitializer => {
                // The constructor's.
                let class = tree.ancestor(decl, &[K::Class, K::ObjectDeclaration]);
                let primary = class.and_then(|c| tree.child(c, K::PrimaryConstructor));
                let others = without_primary(f, decl).into_iter().filter(|&c| tree.k(c) == K::SecondaryConstructor);
                primary.into_iter().chain(others).flat_map(|c| f.annotations(c).collect::<Vec<_>>()).collect()
            }
            K::File => tree.children(decl).filter(|&l| tree.k(l) == K::FileAnnotationList).flat_map(|l| tree.descendants(l)).filter(|&a| tree.k(a) == K::AnnotationEntry).collect(),
            _ => f.annotations(decl).collect(),
        }
    }

    /// `!Reflection.contains`: the annotation is for something else.
    fn rules_out(&mut self, entry: u32, kind: Kind, class: &str, found: &Use) -> bool {
        let f = self.cx.f;
        let tree = f.tree;
        if tree.child(entry, K::ValueArgumentList).is_some_and(|l| tree.children(l).any(|a| tree.child(a, K::ValueArgumentName).is_none())) {
            // Arguments by position are left out below.
            return false;
        }
        if !class.is_empty() {
            let named = match annotation_arg(f, entry, "className") {
                Some(e) => match string(self.cx, e) {
                    Str::Is(s) => Some(s),
                    _ => return false,
                },
                None => match annotation_arg(f, entry, "classConstant") {
                    Some(e) => match self.class_constant(e) {
                        Some(s) => Some(s),
                        None => return false,
                    },
                    None => None,
                },
            };
            if named.as_deref().unwrap_or("") != class {
                return true;
            }
        }
        if (kind == Kind::Field) != (found.kind == Kind::Field) {
            return true;
        }
        let member = match kind {
            Kind::Construct => Some(INIT.to_string()),
            Kind::Method | Kind::Field => match annotation_arg(f, entry, if kind == Kind::Field { "fieldName" } else { "methodName" }) {
                Some(e) => match string(self.cx, e) {
                    Str::Is(s) => Some(s),
                    _ => return false,
                },
                None => None,
            },
        };
        if let Some(m) = member.filter(|m| !matches!(m.as_str(), "" | "*")) {
            if m != found.member && (kind == Kind::Field || !found.member.is_empty()) {
                return true;
            }
        }
        if kind != Kind::Field && self.annotation_params(entry, &found.params) {
            return true;
        }
        let (by_name, by_class) = if kind == Kind::Field { ("fieldTypeName", "fieldType") } else { ("returnTypeName", "returnType") };
        if annotation_arg(f, entry, by_name).is_some() {
            return false;
        }
        let Some(e) = annotation_arg(f, entry, by_class) else { return false };
        match (self.literal_returns(e), &found.returns) {
            // Two primitives are written in different ways, and `Int::class` may be an `Integer`.
            (Returns::Is(a, a_prim), Returns::Is(b, b_prim)) => a != *b && !(a_prim && *b_prim) && java_name(&a) != Some(b.as_str()) && java_name(b) != Some(a.as_str()),
            _ => false,
        }
    }

    /// Whether the annotation's parameters are others than those found.
    fn annotation_params(&mut self, entry: u32, found: &Params) -> bool {
        let f = self.cx.f;
        let Params::List(found) = found else { return false };
        let (list, names) = match annotation_arg(f, entry, "parameterTypes") {
            Some(l) => (l, false),
            None => match annotation_arg(f, entry, "parameterTypeNames") {
                Some(l) => (l, true),
                None => return false,
            },
        };
        let items: Vec<u32> = match f.tree.k(list) {
            K::CollectionLiteral => f.tree.children(list).collect(),
            K::Call if callee_name(f, list) == Some(b"arrayOf") => value_args(f, list).filter_map(|a| arg_expression(f, a)).collect(),
            _ => return false,
        };
        let mut types = Vec::new();
        for i in items {
            let t = if names {
                match string(self.cx, i) {
                    Str::Is(s) => Some(s),
                    _ => None,
                }
            } else {
                self.param_type(i)
            };
            match t {
                Some(t) => types.push(t),
                None => return false,
            }
        }
        types != *found
    }

    /// The name of an annotation's `classConstant`.
    fn class_constant(&mut self, e: u32) -> Option<String> {
        if self.cx.f.tree.k(e) != K::ClassLiteral {
            return None;
        }
        let fq = self.named_class(e)?;
        // A generic class is written with its arguments, and is never the one found.
        let args = if self.type_params(&fq)? == 0 { "" } else { "<?>" };
        Some(format!("{}{args}", platform_name(&fq)?))
    }

    fn literal_returns(&mut self, e: u32) -> Returns {
        if self.cx.f.tree.k(e) != K::ClassLiteral {
            return Returns::Unsure;
        }
        match self.plain_class(e) {
            Some(fq) => returns(&ty::cls(&fq)),
            None => Returns::Unsure,
        }
    }

    // --- The report ---

    fn report(&mut self, target: &Target, class: &Name, found: &Use, field: bool) -> Option<()> {
        let class = class.as_deref();
        if !is_visited(self.cx, found.node) || self.covered(target, class.unwrap_or(""), found) {
            return None;
        }
        let f = self.cx.f;
        let class = if self.library() { class.filter(|c| !matches!(*c, "" | "null" | "?")) } else { class };
        let member = Some(found.member.as_str()).filter(|m| !m.is_empty());
        let what = match (class, member) {
            (None, None) => " code".to_string(),
            (Some(c), None) => format!(" `{c}`"),
            (None, Some(m)) => format!(" `{m}`"),
            (Some(c), Some(m)) => format!(" `{c}.{m}`"),
        };
        let message = format!(
            "This {} {}{what}{} reflectively, so it should be annotated with `@{}(...)`",
            if in_method(f, found.node) { "method" } else { "code" },
            if field { "references" } else { "calls" },
            if member.is_some() && !field { "()" } else { "" },
            found.kind().annotation(),
        );
        self.found.push((found.node, f.span(found.at).0, message));
        Some(())
    }
}

impl FromType {
    /// The class, where nothing but the type can say it: of a `Class<*>` the detector takes
    /// `java.lang.Class` itself then, of which it reports nothing.
    fn known(self) -> Option<Name> {
        match self {
            FromType::Class(c) => Some(c),
            FromType::Open => None,
        }
    }
}

// --- Constants ----------------------------------------------------------------------------------

fn string(cx: &mut Typed, e: u32) -> Str {
    match constant(cx, e, 0) {
        Const::Is(Value::Text(s), _) => Str::Is(s),
        Const::Is(..) | Const::No => Str::No,
        Const::Unsure => Str::Unsure,
    }
}

fn constant(cx: &mut Typed, e: u32, depth: u32) -> Const {
    if depth > 8 {
        return Const::Unsure;
    }
    let f = cx.f;
    let tree = f.tree;
    match tree.k(e) {
        K::Parenthesized => tree.first_child(e).map_or(Const::Unsure, |c| constant(cx, c, depth + 1)),
        K::StringTemplate => {
            let written = tree.children(e).any(|c| matches!(tree.k(c), K::LiteralStringEntry | K::EscapeStringEntry));
            let null = tree.children(e).any(|c| tree.k(c) != K::LiteralStringEntry && tree.first_child(c).is_some_and(|v| tree.k(v) == K::Null));
            let Some(mut parts) = template_parts(cx, e, depth) else { return Const::Unsure };
            // `null` is one the compiler writes in, and nothing else does.
            if null || parts.iter().any(|p| matches!(p, Const::Unsure)) {
                return Const::Unsure;
            }
            if parts.iter().any(|p| matches!(p, Const::No)) {
                return Const::No;
            }
            // One value on its own stays what it is, a number too.
            if parts.len() == 1 {
                return parts.swap_remove(0);
            }
            let is = |p: &Const, text: fn(&Value) -> bool| matches!(p, Const::Is(v, _) if text(v));
            let known = parts.iter().all(|p| matches!(p, Const::Is(_, true)));
            let string = |v: &Value| matches!(v, Value::Text(_));
            if !parts.is_empty() && !parts.iter().any(|p| is(p, string)) {
                // Numbers and characters are added up, but not in a sum.
                if depth == 0 && !parts.iter().any(|p| is(p, |v| matches!(v, Value::Bool(_)))) { Const::No } else { Const::Unsure }
            } else if parts.len() > 1 && !is(&parts[0], string) && !is(&parts[1], string) {
                Const::Unsure
            } else if known || parts.iter().all(|p| is(p, Value::is_text)) {
                Const::Is(Value::Text(joined(&parts)), known)
            } else if written {
                // With a number between them only the compiler joins strings.
                Const::No
            } else {
                Const::Unsure
            }
        }
        K::Binary => {
            let (Some(l), Some(r)) = (tree.first_child(e), tree.last_child(e)) else { return Const::Unsure };
            let op = f.op_kind(e);
            if op == T::Elvis {
                return match constant(cx, l, depth + 1) {
                    Const::No => Const::No,
                    _ => Const::Unsure,
                };
            }
            match (op, constant(cx, l, depth + 1), constant(cx, r, depth + 1)) {
                (T::OrOr, Const::Is(Value::Bool(true), _), _) | (T::OrOr, _, Const::Is(Value::Bool(true), _)) => Const::Is(Value::Bool(true), false),
                (T::AndAnd, Const::Is(Value::Bool(false), _), _) | (T::AndAnd, _, Const::Is(Value::Bool(false), _)) => Const::Is(Value::Bool(false), false),
                (T::OrOr | T::AndAnd, Const::Unsure, _) | (T::OrOr | T::AndAnd, _, Const::Unsure) => Const::Unsure,
                // `0 / x` and `x and false` are what the one side makes them.
                (T::Div | T::Perc | T::Ident, _, _) => Const::Unsure,
                (_, Const::No, _) | (_, _, Const::No) => Const::No,
                // As in a template, a number is only joined by the compiler.
                (T::Plus, Const::Is(l @ (Value::Text(_) | Value::Char(_)), l_known), Const::Is(r, r_known))
                    if matches!(l, Value::Text(_)) && (r.is_text() || l_known && r_known) || matches!(r, Value::Text(_)) =>
                {
                    Const::Is(Value::Text(l.written() + &r.written()), l_known && r_known && matches!(l, Value::Text(_)))
                }
                (T::OrOr | T::AndAnd, Const::Is(Value::Bool(b), l), Const::Is(Value::Bool(_), r)) => Const::Is(Value::Bool(b), l && r),
                (T::EqEq, Const::Is(l, l_known), Const::Is(r, r_known)) => Const::Is(Value::Bool(l == r), l_known && r_known),
                (T::ExclEq, Const::Is(l, l_known), Const::Is(r, r_known)) => Const::Is(Value::Bool(l != r), l_known && r_known),
                (T::Lt | T::LtEq | T::Gt | T::GtEq, Const::Is(Value::Int(l), l_known), Const::Is(Value::Int(r), r_known)) => {
                    let holds = match op {
                        T::Lt => l < r,
                        T::LtEq => l <= r,
                        T::Gt => l > r,
                        _ => l >= r,
                    };
                    Const::Is(Value::Bool(holds), l_known && r_known)
                }
                _ => Const::Unsure,
            }
        }
        K::Prefix if f.op_kind(e) == T::Excl => match tree.last_child(e).map(|c| constant(cx, c, depth + 1)) {
            Some(Const::Is(Value::Bool(b), known)) => Const::Is(Value::Bool(!b), known),
            Some(Const::No) => Const::No,
            _ => Const::Unsure,
        },
        K::NameRef => match cx.sem.resolve_value(e, f.text(e)) {
            // Outside a method the detector does not look for a variable's value; in a sum it still
            // may find one.
            Val::Local(Local::Var(_)) if !in_method(f, e) => if depth == 0 { Const::No } else { Const::Unsure },
            Val::Local(Local::Var(d)) => match asked_about(cx, e, d) {
                Some(false) => local_constant(cx, d, depth),
                // In a template it may take the value.
                Some(true) if depth == 0 => Const::No,
                _ => Const::Unsure,
            },
            Val::Local(Local::It(_)) => Const::No,
            Val::Member(m) => property_constant(cx, e, &m.sig, depth),
            Val::Top(sigs) if sigs.len() == 1 => property_constant(cx, e, &sigs[0], depth),
            Val::NodeMember(d) => declared_constant(cx, e, d, depth),
            // Nor for a parameter's.
            Val::Local(Local::CtorParam(d)) if initializer(f, d).is_none() || !in_method(f, e) => Const::No,
            _ => Const::Unsure,
        },
        K::DotQualified | K::SafeQualified => {
            let Some((recv, sel)) = qualified_parts(f, e) else { return Const::Unsure };
            if tree.k(sel) == K::Call {
                return match (callee_name(f, sel), called_constant(cx, sel)) {
                    // A function of a value that is none.
                    (Some(b"toString" | b"plus" | b"trimIndent" | b"trimMargin" | b"intern"), _) if matches!(constant(cx, recv, depth + 1), Const::No) => Const::No,
                    (_, called) => called,
                };
            }
            if cx.getter(sel).is_some() {
                return Const::No;
            }
            match cx.sem.selector_props(recv, sel) {
                Ok(props) if !props.is_empty() => property_constant(cx, e, &props[0].clone(), depth),
                _ => Const::Unsure,
            }
        }
        K::Call => called_constant(cx, e),
        K::BoolConst => Const::Is(Value::Bool(f.text(e) == b"true"), true),
        K::IntConst if f.text(e).iter().all(u8::is_ascii_digit) => f.text_str(e).parse().map_or(Const::Unsure, |i| Const::Is(Value::Int(i), true)),
        K::CharConst => {
            let inner = f.text_str(e).strip_prefix('\'').and_then(|s| s.strip_suffix('\''));
            let mut chars = inner.unwrap_or_default().chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Const::Is(Value::Char(c), true),
                _ => inner.and_then(escaped).map_or(Const::Unsure, |c| Const::Is(Value::Char(c), true)),
            }
        }
        // A value the evaluator does not look into, even where every branch is the same.
        K::Postfix if f.op_kind(e) == T::ExclExcl => Const::No,
        K::When | K::Try | K::This | K::Null | K::IsExpr => Const::No,
        K::ArrayAccess => element_constant(cx, e),
        K::If => {
            let Some(condition) = tree.child(e, K::Condition).and_then(|c| tree.first_child(c)) else { return Const::Unsure };
            let branch = match constant(cx, condition, depth + 1) {
                Const::Is(Value::Bool(b), _) => tree.child(e, if b { K::Then } else { K::Else }),
                Const::No => return Const::No,
                _ => return Const::Unsure,
            };
            branch.and_then(|b| tree.first_child(b)).map_or(Const::Unsure, |b| match tree.k(b) {
                K::Block => Const::Unsure,
                _ => constant(cx, b, depth + 1).of_variable(),
            })
        }
        _ => Const::Unsure,
    }
}

/// The values in a string template; `None` for one greenlight cannot read.
fn template_parts(cx: &mut Typed, e: u32, depth: u32) -> Option<Vec<Const>> {
    let f = cx.f;
    let tree = f.tree;
    let mut parts = Vec::new();
    for c in tree.children(e) {
        parts.push(match tree.k(c) {
            K::LiteralStringEntry => Const::Is(Value::Text(f.text_str(c).to_string()), true),
            K::EscapeStringEntry => Const::Is(Value::Text(escaped(f.text_str(c))?.to_string()), true),
            K::ShortTemplateEntry | K::LongTemplateEntry => constant(cx, tree.first_child(c)?, depth + 1),
            _ => return None,
        });
    }
    Some(parts)
}

fn joined(parts: &[Const]) -> String {
    let written = |p: &Const| match p {
        Const::Is(v, _) => v.written(),
        _ => "null".to_string(),
    };
    parts.iter().map(written).collect()
}

/// `a[0]`: what an array was made with is read.
fn element_constant(cx: &mut Typed, e: u32) -> Const {
    let f = cx.f;
    let Some(array) = f.tree.first_child(e) else { return Const::Unsure };
    if f.tree.k(array) == K::NameRef {
        match cx.sem.resolve_value(array, f.text(array)) {
            Val::Local(Local::It(_)) => return Const::No,
            Val::Local(Local::Var(d)) if f.tree.k(d) == K::ValueParameter && initializer(f, d).is_none() => return Const::No,
            _ => {}
        }
    }
    match cx.sem.type_of(array) {
        Ty::Class { fq, .. } if !fq.ends_with("Array") && &*fq != "kotlin.String" => Const::No,
        _ => Const::Unsure,
    }
}

/// Whether the variable a name reads is in the condition of an `if` around it: the evaluator takes
/// the value for another one then (`surroundedByVariableCheck`).
fn asked_about(cx: &mut Typed, name: u32, decl: u32) -> Option<bool> {
    let f = cx.f;
    let tree = f.tree;
    let mut n = name;
    while let Some(p) = tree.parent_of(n) {
        if tree.k(p) == K::If && tree.k(n) != K::Condition {
            let condition = tree.child(p, K::Condition)?;
            for c in tree.descendants(condition).filter(|&c| tree.k(c) == K::NameRef && f.text(c) == f.text(name)) {
                match cx.sem.resolve_value(c, f.text(c)) {
                    Val::Local(Local::Var(d)) if d == decl => return Some(true),
                    Val::NodeMember(d) if d == decl => return Some(true),
                    Val::Member(m) if cx.sem.node_of_sig(&m.sig) == Some(decl) => return Some(true),
                    Val::Unknown(_) => return None,
                    _ => {}
                }
            }
        }
        n = p;
    }
    Some(false)
}

/// A call is no constant, but for the functions of a string the evaluator runs itself.
fn called_constant(cx: &mut Typed, call: u32) -> Const {
    match callee_name(cx.f, call) {
        None => Const::Unsure,
        Some(name) if is_evaluated(name) => Const::Unsure,
        Some(_) if cx.callees(call).is_ok() => Const::No,
        _ => Const::Unsure,
    }
}

/// The functions the compiler, or the evaluator, works out on a constant.
fn is_evaluated(name: &[u8]) -> bool {
    matches!(
        name,
        b"toString" | b"plus" | b"trimIndent" | b"trimMargin" | b"format" | b"intern" | b"get" | b"compareTo" | b"equals"
            | b"toByte" | b"toShort" | b"toInt" | b"toLong" | b"toFloat" | b"toDouble" | b"toChar" | b"toUByte" | b"toUShort" | b"toUInt" | b"toULong"
            | b"minus" | b"times" | b"div" | b"rem" | b"mod" | b"floorDiv" | b"unaryMinus" | b"unaryPlus" | b"inc" | b"dec"
            | b"not" | b"and" | b"or" | b"xor" | b"inv" | b"shl" | b"shr" | b"ushr"
    )
}

fn local_constant(cx: &mut Typed, decl: u32, depth: u32) -> Const {
    let f = cx.f;
    let tree = f.tree;
    let value = match tree.k(decl) {
        // A parameter has its default for an initializer.
        K::ValueParameter => match initializer(f, decl) {
            Some(default) => constant(cx, default, depth + 1),
            None => Const::No,
        },
        K::DestructuringEntry => Const::No,
        K::Property if tree.child(decl, K::PropertyDelegate).is_some() => Const::No,
        K::Property => {
            let Some(init) = initializer(f, decl) else { return Const::Unsure };
            if f.own_token(decl, T::Var).is_some() && is_reassigned(f, decl) {
                return Const::Unsure;
            }
            constant(cx, init, depth + 1)
        }
        _ => Const::Unsure,
    };
    value.of_variable()
}

impl Const {
    /// The value of what is no `const val`.
    fn of_variable(self) -> Const {
        match self {
            Const::Is(v, _) => Const::Is(v, false),
            c => c,
        }
    }
}

/// The value of a property read by `at`, a name or a qualified one.
fn property_constant(cx: &mut Typed, at: u32, sig: &Sig, depth: u32) -> Const {
    match cx.sem.node_of_sig(sig) {
        Some(d) => declared_constant(cx, at, d, depth),
        // A property of another file may have a constant for an initializer.
        None if sig.decl.is_some() && sig.flags & (flag::VAR | flag::GETTER | flag::DELEGATED) != 0 => Const::No,
        None => {
            let written = sig.decl.filter(|_| sig.flags & flag::CONST != 0).and_then(|d| cx.sem.w.files[d.0 as usize].const_str(d.1));
            let text = written.and_then(|pieces| {
                let text = |p: &Piece| match p {
                    Piece::Lit(s) => Some(s.to_string()),
                    Piece::Ref(_) => None,
                };
                pieces.iter().map(text).collect::<Option<String>>()
            });
            text.map_or(Const::Unsure, |t| Const::Is(Value::Text(t), true))
        }
    }
}

fn declared_constant(cx: &mut Typed, at: u32, decl: u32, depth: u32) -> Const {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(decl) == K::ValueParameter {
        // A property of the constructor, by its name alone, is the parameter with its default. An
        // enum entry's is read through its arguments.
        let class = tree.ancestor(decl, &[K::Class]);
        return match initializer(f, decl) {
            _ if class.is_none_or(|c| is_enum(f, c)) => Const::Unsure,
            Some(_) if tree.k(at) == K::NameRef && f.own_token(decl, T::Var).is_some() => Const::Unsure,
            Some(default) if tree.k(at) == K::NameRef && in_method(f, at) => match asked_about(cx, at, decl) {
                Some(false) => constant(cx, default, depth + 1).of_variable(),
                Some(true) if depth == 0 => Const::No,
                _ => Const::Unsure,
            },
            _ => Const::No,
        };
    }
    if tree.k(decl) != K::Property {
        return Const::Unsure;
    }
    if tree.child(decl, K::PropertyDelegate).is_some() || tree.child(decl, K::PropertyAccessor).is_some() {
        return Const::No;
    }
    let Some(init) = initializer(f, decl) else { return Const::No };
    if f.own_token(decl, T::Var).is_some() {
        return if f.has_annotation(decl, &[b"JvmField"]) { Const::Unsure } else { Const::No };
    }
    if f.has_modifier(decl, Soft::Const) {
        if tree.k(init) != K::StringTemplate {
            return constant(cx, init, depth + 1);
        }
        return match template_parts(cx, init, depth + 1) {
            Some(parts) if parts.iter().all(|p| matches!(p, Const::Is(_, true))) => Const::Is(Value::Text(joined(&parts)), true),
            _ => Const::Unsure,
        };
    }
    if tree.k(init) != K::StringTemplate {
        return constant(cx, init, depth + 1).of_variable();
    }
    // A template that is the initializer is read in another way, which writes `null` for what is
    // no string and has no value for an empty one, but where the name alone is a constant to the
    // compiler.
    let Some(parts) = template_parts(cx, init, depth + 1) else { return Const::Unsure };
    if parts.iter().any(|p| matches!(p, Const::Unsure)) {
        return Const::Unsure;
    }
    let of_instance = tree.ancestor(decl, &[K::Class, K::ObjectDeclaration]).is_some_and(|c| tree.k(c) == K::Class || tree.parent_of(c).is_some_and(|o| tree.k(o) == K::ObjectLiteral));
    let known = parts.iter().all(|p| matches!(p, Const::Is(_, true)));
    if known && of_instance && f.has_annotation(decl, &[b"JvmField"]) {
        return Const::Unsure;
    }
    let known = known && tree.k(at) == K::NameRef && !(of_instance && f.has_modifier(decl, Soft::Private));
    if parts.is_empty() && !known {
        return Const::No;
    }
    let parts: Vec<Const> = parts.into_iter().map(|p| if known || matches!(p, Const::Is(Value::Text(_), _)) { p } else { Const::No }).collect();
    Const::Is(Value::Text(joined(&parts)), false)
}

// --- Smart casts ----------------------------------------------------------------------------------

/// What the compiler may smart cast in a file, beyond what the resolver follows: by name, in the
/// member of the file it is in.
struct Narrowing {
    names: Vec<Narrowed>,
    /// In a member, a name and one its type may be from.
    from: Vec<(u32, Box<str>, Box<str>)>,
}

struct Narrowed {
    /// What does it.
    by: u32,
    member: u32,
    /// The offset from which it holds.
    from: u32,
    name: Box<str>,
    assigned: bool,
}

impl Narrowing {
    fn of(cx: &mut Typed) -> Narrowing {
        let f = cx.f;
        let tree = f.tree;
        let mut found = Narrowing { names: Vec::new(), from: Vec::new() };
        let mut followed = Vec::new();
        for n in 0..tree.len() {
            match tree.k(n) {
                K::Binary => {
                    let (op, Some(l), Some(r)) = (f.op_kind(n), tree.first_child(n), tree.last_child(n)) else { continue };
                    if op == T::Eq {
                        found.assigned(f, n, l, r);
                    } else if matches!(op, T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq) {
                        let identity = matches!(op, T::EqEqEq | T::ExclEqEq);
                        found.compared(cx, l, r, identity);
                        found.compared(cx, r, l, identity);
                    } else if op == T::Ident && !is_kotlin_infix(f.op_text(n)) {
                        // `o isA x` may be a function with a contract too.
                        found.add(f, n, narrowed_name(f, l), false);
                        found.add(f, n, narrowed_name(f, r), false);
                    }
                }
                K::Prefix if f.op_kind(n) == T::Excl => {
                    let Some(value) = tree.last_child(n) else { continue };
                    let of = cx.sem.type_of(value);
                    if !matches!(of, Ty::Unknown) && !ty::is_class(&of, "kotlin.Boolean") {
                        found.add(f, n, narrowed_name(f, value), false);
                    }
                }
                K::WhenConditionExpr => {
                    let subject = tree.parent_of(n).and_then(|e| tree.parent_of(e)).and_then(|w| tree.first_child(w));
                    let (Some(subject), Some(value)) = (subject, tree.first_child(n)) else { continue };
                    if tree.k(subject) == K::Property {
                        found.add(f, n, f.name(subject).map(|n| unquote(std::str::from_utf8(n).unwrap_or_default())), false);
                    } else if tree.k(subject) != K::WhenEntry {
                        found.compared(cx, subject, value, false);
                    }
                }
                K::BinaryWithType | K::IsExpr => {
                    let (Some(value), Some(to)) = (tree.first_child(n), tree.child(n, K::TypeReference)) else { continue };
                    found.cast(cx, n, value, to, &mut followed);
                }
                K::WhenConditionIsPattern => {
                    let subject = tree.parent_of(n).and_then(|e| tree.parent_of(e)).and_then(|w| tree.first_child(w));
                    let (Some(subject), Some(to)) = (subject, tree.child(n, K::TypeReference)) else { continue };
                    found.cast(cx, n, subject, to, &mut followed);
                }
                K::Call => found.called(cx, n),
                K::DotQualified | K::SafeQualified | K::ArrayAccess | K::LoopRange => found.read(cx, n),
                K::Property if is_local(f, n) => {
                    let Some(init) = initializer(f, n) else { continue };
                    if declared_type(f, n).is_none() || same_value(f, init).is_some() {
                        found.typed_from(f, n, init);
                    }
                }
                K::DestructuringDeclaration => {
                    let Some(init) = tree.last_child(n).filter(|&i| is_expression(tree.k(i))) else { continue };
                    for entry in tree.children(n).filter(|&c| tree.k(c) == K::DestructuringEntry) {
                        found.typed_from(f, entry, init);
                    }
                }
                K::For => {
                    let (Some(each), Some(range)) = (tree.descendants(n).find(|&c| tree.k(c) == K::ValueParameter), tree.children(n).find(|&c| tree.k(c) == K::LoopRange)) else { continue };
                    for entry in std::iter::once(each).chain(tree.descendants(each)).filter(|&c| matches!(tree.k(c), K::ValueParameter | K::DestructuringEntry)) {
                        found.typed_from(f, entry, range);
                    }
                }
                _ => {}
            }
        }
        // `val a = b; if (a is X) b`: the resolver does not always say what `b` is then.
        for (cast, name) in followed {
            let member = member_of(f, cast);
            let aliases: Vec<Box<str>> = found.from.iter().filter(|(m, to, from)| *m == member && &**to == name && found.from.iter().any(|(m, a, b)| *m == member && a == from && b == to)).map(|(_, _, from)| from.clone()).collect();
            for alias in aliases {
                found.add(f, cast, Some(&alias), false);
            }
        }
        found
    }

    /// `value is To`, `value as To`. The resolver follows a name through them, but not the
    /// arguments of its type.
    fn cast<'a>(&mut self, cx: &mut Typed<'_, 'a>, cast: u32, value: u32, to: u32, followed: &mut Vec<(u32, &'a str)>) {
        let f = cx.f;
        let tree = f.tree;
        let value = deparenthesize(f, value);
        let name = match tree.k(value) {
            K::NameRef | K::This if !(tree.k(cast) == K::BinaryWithType && f.op_kind(cast) != T::As) => narrowed_name(f, value),
            // `when (val x = …)`
            K::Property => f.name(value).and_then(|n| std::str::from_utf8(n).ok()).map(unquote),
            _ => None,
        };
        match name {
            Some(name) if !matches!(cx.sem.type_of_ref(to), Ty::Class { args, .. } if args.iter().any(|a| a.variance != Variance::Star)) => followed.push((cast, name)),
            Some(name) => self.add(f, cast, Some(name), false),
            None => self.add(f, cast, narrowed_name(f, value), false),
        }
    }

    fn add(&mut self, f: &KtFile, at: u32, name: Option<&str>, assigned: bool) {
        if let Some(name) = name {
            let from = if assigned { f.span(at).1 } else { f.span(at).0 };
            self.names.push(Narrowed { by: at, member: member_of(f, at), from, name: name.into(), assigned });
        }
    }

    /// `value` was compared with `other`: it is what that is then. The equality of anything but a
    /// `Class` may be the class's own, which says nothing.
    fn compared(&mut self, cx: &mut Typed, value: u32, other: u32, identity: bool) {
        let f = cx.f;
        let value = deparenthesize(f, value);
        let Some(name) = narrowed_name(f, value) else { return };
        if f.tree.k(deparenthesize(f, other)) == K::Null {
            return;
        }
        let is_class = |t: &Ty| matches!(t, Ty::Unknown) || ty::is_class(t, CLASS);
        if !identity && !is_class(&cx.sem.type_of(value)) {
            return;
        }
        // A `Class<*>` says no more than what there was.
        if matches!(cx.sem.type_of(other), Ty::Class { fq, args, .. } if &*fq == CLASS && args.len() == 1 && args[0].variance == Variance::Star) {
            return;
        }
        self.add(f, value, Some(name), false);
    }

    /// A function with a contract may say that what it is called on or with is of some class
    /// (`returns(true) implies (this@isFoo is Foo)`). Of Kotlin's own only `kotlin.test` does; what
    /// `require(…)` is given is in the file.
    fn called(&mut self, cx: &mut Typed, call: u32) {
        let f = cx.f;
        let mut values: Vec<Option<&str>> = value_args(f, call).filter_map(|a| arg_expression(f, a)).map(|e| narrowed_name(f, e)).collect();
        values.push(receiver_of(f, call).map_or(Some("this"), |r| narrowed_name(f, r)));
        if values.iter().all(Option::is_none) {
            return;
        }
        let may_say = |s: &Sig| s.flags & flag::CONTRACT != 0 && (s.decl.is_some() || !s.owner.starts_with("kotlin") || &*s.owner == "kotlin.test");
        if cx.sem.call_cands(call).is_ok_and(|cands| cands.iter().any(|c| may_say(&c.sig))) {
            for name in values {
                self.add(f, call, name, false);
            }
        }
    }

    /// What a `MutableList<in Foo>` gives is no `Foo`, as the resolver has it: neither is what is
    /// read from it known, nor the elements of a loop over it.
    fn read(&mut self, cx: &mut Typed, access: u32) {
        let f = cx.f;
        let tree = f.tree;
        let Some(from) = tree.first_child(access) else { return };
        let of = cx.sem.type_of(from);
        if !matches!(&of, Ty::Class { args, .. } if args.iter().any(|a| a.variance == Variance::In)) {
            return;
        }
        // A `Class<in Foo>` itself is one the detector names.
        if !ty::is_class(&of, CLASS) {
            self.add(f, access, narrowed_name(f, from), false);
        }
        if let Some(selector) = tree.last_child(access).filter(|_| matches!(tree.k(access), K::DotQualified | K::SafeQualified)) {
            let name = if tree.k(selector) == K::Call { tree.first_child(selector) } else { Some(selector) };
            self.add(f, access, name.and_then(|n| narrowed_name(f, n)), false);
        }
    }

    fn assigned(&mut self, f: &KtFile, assignment: u32, to: u32, value: u32) {
        let to = deparenthesize(f, to);
        if f.tree.k(to) != K::NameRef {
            return;
        }
        let name = unquote(f.text_str(to));
        self.add(f, assignment, Some(name), true);
        if let Some(value) = same_value(f, value) {
            self.link(f, assignment, name, value);
        }
    }

    /// `val a = b.c`: the type of `a` is from `b` and `c`. The two of `val a = b` are one value.
    fn typed_from(&mut self, f: &KtFile, decl: u32, value: u32) {
        let Some(name) = f.name(decl).and_then(|n| std::str::from_utf8(n).ok()) else { return };
        let name = unquote(name);
        if let Some(alias) = same_value(f, value) {
            self.link(f, decl, name, alias);
            return;
        }
        for n in names_in(f, value) {
            self.from.push((member_of(f, decl), name.into(), n.into()));
        }
    }

    fn link(&mut self, f: &KtFile, at: u32, a: &str, b: &str) {
        let member = member_of(f, at);
        self.from.push((member, a.into(), b.into()));
        self.from.push((member, b.into(), a.into()));
    }

    /// Whether something in the expression, or in the calls its lambdas are passed to, is narrowed
    /// where it is.
    fn reaches(&self, f: &KtFile, e: u32, assigned: bool) -> bool {
        let tree = f.tree;
        let (member, at) = (member_of(f, e), f.span(e).0);
        let mut names = names_in(f, e);
        let own = names.len();
        // An implicit receiver, or a lambda's parameter.
        names.push("this");
        let mut n = e;
        while let Some(p) = tree.parent_of(n) {
            if tree.k(p) == K::Call && tree.k(n) != K::NameRef {
                names.extend(receiver_of(f, p).into_iter().flat_map(|r| names_in(f, r)));
                let others = value_args(f, p).filter(|&a| a != n && !tree.descendants(a).any(|d| d == e));
                names.extend(others.flat_map(|a| names_in(f, a)));
            }
            n = p;
        }
        let mut i = 0;
        while i < names.len() {
            let name = names[i];
            // A cast in the expression itself holds for what comes after it.
            let at = if i < own { last_use(f, e, name).unwrap_or(at) } else { at };
            if is_null_there(f, e, name) || self.names.iter().any(|n| {
                n.member == member && n.from <= at && &*n.name == name && (assigned || !n.assigned) && (i < own || !gives_type(f, n.by, e, &names[..own]))
            }) {
                return true;
            }
            for (m, to, from) in &self.from {
                if *m == member && &**to == name && !names.contains(&&**from) {
                    names.push(from);
                }
            }
            i += 1;
        }
        false
    }
}

/// Whether a cast is why the expression, of the names given, has the type the resolver says:
/// `val c = x as T; c`, `(x as? T)?.run { this }`.
fn gives_type(f: &KtFile, cast: u32, e: u32, names: &[&str]) -> bool {
    let tree = f.tree;
    if tree.k(cast) != K::BinaryWithType {
        return false;
    }
    let mut n = cast;
    while let Some(p) = tree.parent_of(n) {
        match tree.k(p) {
            K::Parenthesized | K::Postfix => {}
            K::Binary if f.op_kind(p) == T::Elvis && tree.first_child(p) == Some(n) => {}
            K::Property => return f.name(p).and_then(|n| std::str::from_utf8(n).ok()).is_some_and(|n| names.contains(&unquote(n))),
            K::DotQualified | K::SafeQualified => return tree.first_child(p) == Some(n) && tree.last_child(p).is_some_and(|s| tree.descendants(s).any(|d| d == e)),
            _ => return false,
        }
        n = p;
    }
    false
}

/// Whether code is where a name was found to be null: it has no other type there.
fn is_null_there(f: &KtFile, e: u32, name: &str) -> bool {
    let tree = f.tree;
    let compares = |root: u32, op: T| {
        std::iter::once(root).chain(tree.descendants(root)).any(|b| {
            tree.k(b) == K::Binary && f.op_kind(b) == op && {
                let sides = [tree.first_child(b), tree.last_child(b)].map(|s| s.map(|s| deparenthesize(f, s)));
                sides.iter().flatten().any(|&s| tree.k(s) == K::Null) && sides.iter().flatten().any(|&s| narrowed_name(f, s) == Some(name))
            }
        })
    };
    let mut n = e;
    while let Some(p) = tree.parent_of(n) {
        let found = match (tree.k(p), tree.k(n)) {
            (K::If, K::Then) => tree.child(p, K::Condition).is_some_and(|c| compares(c, T::EqEq)),
            (K::If, K::Else) => tree.child(p, K::Condition).is_some_and(|c| compares(c, T::ExclEq)),
            (K::When, K::WhenEntry) if tree.children(n).any(|c| tree.k(c) == K::WhenConditionExpr && tree.first_child(c).is_some_and(|v| tree.k(v) == K::Null)) => {
                tree.first_child(p).is_some_and(|s| names_in(f, s).contains(&name) || f.name(s) == Some(name.as_bytes()))
            }
            // `c == null && …`, `c != null || …`, `c ?: …`
            (K::Binary, _) if tree.last_child(p) == Some(n) => {
                let left = tree.first_child(p).unwrap_or(p);
                match f.op_kind(p) {
                    T::AndAnd => compares(left, T::EqEq),
                    T::OrOr => compares(left, T::ExclEq),
                    T::Elvis => narrowed_name(f, left) == Some(name),
                    _ => false,
                }
            }
            (K::When, K::WhenEntry) => tree.children(p).take_while(|&c| c != n).any(|c| compares(c, T::ExclEq)) || tree.children(n).any(|c| tree.k(c) == K::WhenConditionExpr && compares(c, T::EqEq)),
            // `if (c != null) return` before it.
            (K::Block, _) => tree.children(p).take_while(|&c| c != n).any(|c| {
                let leaves = |t: u32| tree.descendants(t).any(|j| matches!(tree.k(j), K::Return | K::Throw | K::Break | K::Continue));
                match tree.k(c) {
                    K::If => tree.child(c, K::Then).is_some_and(leaves) && tree.child(c, K::Condition).is_some_and(|c| compares(c, T::ExclEq)),
                    K::While | K::DoWhile => compares(c, T::ExclEq),
                    K::Call => matches!(callee_name(f, c), Some(b"require" | b"check")) && compares(c, T::EqEq),
                    K::Property => compares(c, T::EqEq) || compares(c, T::ExclEq),
                    _ => false,
                }
            }),
            _ => false,
        };
        if found {
            return true;
        }
        n = p;
    }
    false
}

/// Kotlin's own infix functions, which say nothing of a value's class.
fn is_kotlin_infix(name: &[u8]) -> bool {
    matches!(name, b"to" | b"and" | b"or" | b"xor" | b"shl" | b"shr" | b"ushr" | b"until" | b"downTo" | b"step" | b"zip" | b"union" | b"intersect" | b"subtract" | b"matches")
}

/// The name a value is smart cast by: its own, or the last of a chain.
fn narrowed_name<'a>(f: &KtFile<'a>, value: u32) -> Option<&'a str> {
    let tree = f.tree;
    let value = deparenthesize(f, value);
    match tree.k(value) {
        K::This => Some("this"),
        K::NameRef => Some(unquote(f.text_str(value))),
        K::DotQualified | K::SafeQualified => tree.last_child(value).filter(|&s| tree.k(s) == K::NameRef).map(|s| unquote(f.text_str(s))).filter(|n| !matches!(*n, "javaClass" | "java")),
        K::BinaryWithType => tree.first_child(value).and_then(|v| narrowed_name(f, v)),
        _ => None,
    }
}

/// The name of the value an expression is: `b` of `b`, `b!!` and `b as T`.
fn same_value<'a>(f: &KtFile<'a>, value: u32) -> Option<&'a str> {
    let value = deparenthesize(f, value);
    match f.tree.k(value) {
        K::NameRef => Some(unquote(f.text_str(value))),
        K::Postfix | K::BinaryWithType => same_value(f, f.tree.first_child(value)?),
        _ => None,
    }
}

fn names_in<'a>(f: &KtFile<'a>, e: u32) -> Vec<&'a str> {
    let tree = f.tree;
    std::iter::once(e).chain(tree.descendants(e)).filter(|&n| tree.k(n) == K::NameRef).map(|n| unquote(f.text_str(n))).collect()
}

/// Where an expression has a name for the last time.
fn last_use(f: &KtFile, e: u32, name: &str) -> Option<u32> {
    let tree = f.tree;
    std::iter::once(e).chain(tree.descendants(e)).filter(|&n| tree.k(n) == K::NameRef && unquote(f.text_str(n)) == name).map(|n| f.span(n).0).max()
}

/// The outermost declaration around a node that is no class: a member of one, or of the file.
fn member_of(f: &KtFile, n: u32) -> u32 {
    let tree = f.tree;
    let mut member = n;
    for p in std::iter::successors(tree.parent_of(n), |&p| tree.parent_of(p)) {
        if !matches!(tree.k(p), K::Class | K::ObjectDeclaration | K::ClassBody | K::File) {
            member = p;
        }
    }
    member
}

/// Whether a value is what a variable was assigned, and not its initializer.
fn is_assigned(f: &KtFile, value: u32) -> bool {
    f.tree.parent_of(value).is_some_and(|p| f.tree.k(p) == K::Binary)
}

fn outermost_parens(f: &KtFile, mut e: u32) -> u32 {
    while let Some(p) = f.tree.parent_of(e).filter(|&p| f.tree.k(p) == K::Parenthesized) {
        e = p;
    }
    e
}

/// Whether a value is the whole initializer of a declaration with a type.
fn takes_declared_type(f: &KtFile, value: u32) -> bool {
    let tree = f.tree;
    tree.parent_of(outermost_parens(f, value)).is_some_and(|d| matches!(tree.k(d), K::Property | K::ValueParameter) && declared_type(f, d).is_some())
}

// --- Where a looked-up member goes ----------------------------------------------------------------

/// What a call on a tracked value is to the detector.
enum Called {
    Invoke,
    Get,
    NewInstance,
    /// `first { … }` and the like on an array.
    Filter,
    Other,
}

fn called(cx: &mut Typed, call: u32) -> Option<Called> {
    let cands = cx.sem.call_cands(call).ok()?;
    let mut found: Option<(Box<str>, Box<str>)> = None;
    for c in &cands {
        let this = (c.sig.owner.clone(), c.sig.name.clone());
        match &found {
            Some(f) if *f != this => {
                let special = |o: &str| o.starts_with("java.lang.reflect.");
                return if special(&f.0) || special(&this.0) { None } else { Some(Called::Other) };
            }
            _ => found = Some(this),
        }
    }
    let (owner, name) = found?;
    Some(match (&*owner, &*name) {
        ("java.lang.reflect.Method", "invoke") => Called::Invoke,
        ("java.lang.reflect.Field", "get") => Called::Get,
        ("java.lang.reflect.Constructor", "newInstance") => Called::NewInstance,
        ("kotlin.collections", "first" | "firstOrNull" | "find" | "findLast" | "single" | "singleOrNull") => Called::Filter,
        _ => Called::Other,
    })
}

/// `with(m!!) { … }`: the detector looks whether the argument is a tracked value before it has gone
/// through it, so only a name or the first call (`seed`) is one.
fn enters_with_late(f: &KtFile, flow: u32, state: &FlowState, seed: Option<u32>) -> bool {
    let tree = f.tree;
    tree.descendants(flow).any(|c| {
        if tree.k(c) != K::Call || callee_name(f, c) != Some(b"with") {
            return false;
        }
        let Some(arg) = value_args(f, c).next().and_then(|a| arg_expression(f, a)).map(|a| deparenthesize(f, a)) else { return false };
        let is_seed = seed.is_some_and(|s| arg == s || matches!(tree.k(arg), K::DotQualified | K::SafeQualified) && tree.last_child(arg) == Some(s));
        !matches!(tree.k(arg), K::NameRef | K::This) && !is_seed && state.instances.contains(&arg)
    })
}

/// Whether lint takes what a call returns for the value it is called on. A constructor's
/// `newInstance()` is of a type nothing says: it is no constructor.
fn returns_self(cx: &mut Typed, call: u32, state: &mut FlowState) -> bool {
    let Ok(cands) = cx.sem.call_cands(call) else { return dataflow::default_returns_self(cx, call, true, state) };
    if cands.iter().any(|c| returns_other(&c.sig)) {
        state.uncertain |= !cands.iter().all(|c| returns_other(&c.sig));
        return false;
    }
    // What lint makes of the signature of a function with a `reified` parameter, or a context, is
    // not known: the resolver has no more than that the first is `inline`. No call is one of a
    // hidden function.
    let is_unsure = |s: &Sig| s.flags & (flag::CONTEXT | flag::HIDDEN) != 0 || s.flags & flag::INLINE != 0 && s.decl.is_some() && s.recv.iter().chain([&s.ret]).any(names_param);
    if cands.iter().any(|c| is_unsure(&c.sig)) {
        state.uncertain = true;
        return false;
    }
    !matches!(called(cx, call), Some(Called::Invoke | Called::Get | Called::NewInstance)) && dataflow::default_returns_self(cx, call, true, state)
}

/// A function on a type parameter (`fun <T : AccessibleObject> T.open(): T`) or on an array
/// (`reversedArray`) returns something else to lint, whatever it does.
fn returns_other(sig: &Sig) -> bool {
    let is_array = |fq: &str| fq.starts_with("kotlin.") && fq.ends_with("Array");
    match &sig.recv {
        Some(Ty::Param { .. }) => !is_scope_function(sig),
        Some(Ty::Class { fq, .. }) => is_array(fq) && matches!(&sig.ret, Ty::Class { fq, .. } if is_array(fq)),
        _ => false,
    }
}

/// The functions of Kotlin's that return what they are called on, as lint knows.
fn is_scope_function(sig: &Sig) -> bool {
    &*sig.owner == "kotlin" && sig.decl.is_none() && matches!(&*sig.name, "apply" | "also" | "takeIf" | "takeUnless")
}

/// Whether a type names a type parameter.
fn names_param(t: &Ty) -> bool {
    match t {
        Ty::Param { .. } => true,
        Ty::Class { args, .. } => args.iter().any(|a| names_param(&a.ty)),
        Ty::Unknown => false,
    }
}

struct LookedUp<'m> {
    flow: u32,
    /// The lookup is of one member by name, `member`.
    named: bool,
    member: &'m str,
    params: Params,
    field: bool,
    uses: Vec<Use>,
    unsure: bool,
}

impl DataFlowHandler for LookedUp<'_> {
    fn returns_self(&mut self, cx: &mut Typed, call: u32, state: &mut FlowState) -> bool {
        returns_self(cx, call, state)
    }

    fn receiver(&mut self, cx: &mut Typed, call: u32) {
        let f = cx.f;
        let Some(at) = f.tree.first_child(call) else { return };
        let Some(called) = called(cx, call) else {
            self.unsure = true;
            return;
        };
        match called {
            Called::Invoke | Called::Get if self.named => {
                let field = matches!(called, Called::Get);
                self.uses.push(Use {
                    node: call,
                    at,
                    kind: if field { Kind::Field } else { Kind::Method },
                    member: self.member.to_string(),
                    params: if field { Params::None } else { self.params.clone() },
                    returns: cast_after(cx, call),
                });
            }
            Called::NewInstance => {
                self.uses.push(Use { node: call, at, kind: Kind::Construct, member: INIT.to_string(), params: self.params.clone(), returns: Returns::None });
            }
            Called::Filter => match filtered_name(cx, call) {
                Some(Some((equals, member))) => {
                    let kind = if self.field { Kind::Field } else { Kind::Method };
                    let mut last = Filtered { found: Use { node: equals, at: equals, kind, member, params: Params::None, returns: Returns::None }, unsure: false };
                    let state = dataflow::analyze(cx, self.flow, &[call], &mut last);
                    self.unsure |= last.unsure || state.uncertain || state.failed_resolve || enters_with_late(f, self.flow, &state, Some(call));
                    self.uses.push(last.found);
                }
                Some(None) => {}
                None => self.unsure = true,
            },
            _ => {}
        }
    }
}

/// `trackAccess`: the member an array was filtered for, reported where it is used last.
struct Filtered {
    found: Use,
    unsure: bool,
}

impl DataFlowHandler for Filtered {
    fn returns_self(&mut self, cx: &mut Typed, call: u32, state: &mut FlowState) -> bool {
        returns_self(cx, call, state)
    }

    fn receiver(&mut self, cx: &mut Typed, call: u32) {
        let f = cx.f;
        let Some(at) = f.tree.first_child(call) else { return };
        let args = value_args(f, call).count();
        let passed = |skip: usize| if args <= skip { Params::List(Vec::new()) } else { Params::Unsure };
        match called(cx, call) {
            Some(Called::Invoke | Called::Get) => {
                (self.found.node, self.found.at, self.found.params) = (call, at, passed(1));
            }
            Some(Called::NewInstance) => {
                (self.found.node, self.found.at, self.found.params) = (call, at, passed(0));
                if self.found.kind == Kind::Method {
                    (self.found.kind, self.found.member) = (Kind::Construct, INIT.to_string());
                }
            }
            Some(_) => {}
            None => self.unsure = true,
        }
    }
}

/// The comparison and the name in `first { it.name == "name" }`: `Some(None)` where the lambda is
/// something else (`findFilter`).
fn filtered_name(cx: &mut Typed, call: u32) -> Option<Option<(u32, String)>> {
    let f = cx.f;
    let tree = f.tree;
    let lambda = tree.children(call).filter(|&c| tree.k(c) == K::LambdaArgument).filter_map(|a| tree.child(a, K::Lambda)).next();
    let args: Vec<u32> = value_args(f, call).filter_map(|a| arg_expression(f, a)).collect();
    let lambda = match (lambda, args.as_slice()) {
        (Some(l), []) => l,
        (None, [a]) if tree.k(deparenthesize(f, *a)) == K::Lambda => deparenthesize(f, *a),
        _ => return Some(None),
    };
    let body = tree.child(lambda, K::FunctionLiteral).and_then(|l| tree.child(l, K::Block)).or_else(|| tree.child(lambda, K::Block))?;
    let mut statements = tree.children(body);
    let (Some(only), None) = (statements.next(), statements.next()) else { return Some(None) };
    let only = match tree.k(only) {
        K::Return => tree.last_child(only).filter(|&c| tree.k(c) != K::LabelQualifier)?,
        _ => only,
    };
    let only = deparenthesize(f, only);
    if tree.k(only) != K::Binary || !matches!(f.op_kind(only), T::EqEq | T::EqEqEq) {
        return Some(None);
    }
    let mut left = deparenthesize(f, tree.first_child(only)?);
    while tree.k(left) == K::Postfix && f.op_kind(left) == T::ExclExcl {
        left = deparenthesize(f, tree.first_child(left)?);
    }
    let is_name = |n: u32| match tree.k(n) {
        K::NameRef => f.text(n) == b"name",
        K::Call => callee_name(f, n) == Some(b"getName"),
        _ => false,
    };
    if !matches!(tree.k(left), K::DotQualified | K::SafeQualified) {
        // An implicit receiver may be a method as well.
        return if is_name(left) { None } else { Some(None) };
    }
    let (recv, sel) = qualified_parts(f, left)?;
    if !is_name(sel) {
        return Some(None);
    }
    let of = cx.sem.type_of(recv);
    if ty::fq_of(&of)? != "java.lang.reflect.Method" {
        return Some(None);
    }
    match string(cx, tree.last_child(only)?) {
        Str::Is(s) => Some(Some((only, s))),
        Str::No => Some(None),
        Str::Unsure => None,
    }
}

/// `invoke(…) as X`.
fn cast_after(cx: &mut Typed, call: u32) -> Returns {
    let f = cx.f;
    let tree = f.tree;
    let mut n = call;
    // The detector starts past what is around the call, which for a bare `invoke(…)` is the cast.
    if tree.parent_of(n).is_some_and(|p| matches!(tree.k(p), K::BinaryWithType | K::IsExpr)) {
        return Returns::None;
    }
    while let Some(p) = tree.parent_of(n) {
        match tree.k(p) {
            K::DotQualified | K::SafeQualified | K::Parenthesized => n = p,
            K::BinaryWithType | K::IsExpr => {
                let Some(r) = tree.child(p, K::TypeReference) else { return Returns::Unsure };
                let t = cx.sem.type_of_ref(r);
                return returns(&t);
            }
            _ => break,
        }
    }
    Returns::None
}

fn returns(t: &Ty) -> Returns {
    let Ty::Class { fq, args, null, .. } = t else { return Returns::Unsure };
    if is_primitive(fq) && *null == Null::NotNull {
        return Returns::Is(fq.to_string(), true);
    }
    match platform_name(fq) {
        Some(n) if args.is_empty() => Returns::Is(n.to_string(), false),
        _ => Returns::Unsure,
    }
}

// --- Syntax ---------------------------------------------------------------------------------------

/// The node around a call, past `recv.` and parentheses.
fn outer(f: &KtFile, call: u32) -> Option<u32> {
    let tree = f.tree;
    let mut n = call;
    if let Some(p) = tree.parent_of(n).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(n)) {
        n = p;
    }
    let mut p = tree.parent_of(n)?;
    while tree.k(p) == K::Parenthesized {
        p = tree.parent_of(p)?;
    }
    Some(p)
}

/// The class literal of `….java`.
fn java_of_literal(f: &KtFile, e: u32) -> Option<u32> {
    let (literal, sel) = qualified_parts(f, e).filter(|_| f.tree.k(e) == K::DotQualified)?;
    (f.tree.k(literal) == K::ClassLiteral && f.text(sel) == b"java").then_some(literal)
}

/// The declaration a type parameter in scope is of, and the parameter.
fn type_param(f: &KtFile, at: u32, name: &str) -> Option<(u32, u32)> {
    let tree = f.tree;
    std::iter::successors(tree.parent_of(at), |&p| tree.parent_of(p)).find_map(|d| {
        let list = tree.child(d, K::TypeParameterList)?;
        let param = tree.children(list).find(|&c| tree.k(c) == K::TypeParameter && f.name(c).is_some_and(|n| n == name.as_bytes()))?;
        Some((d, param))
    })
}

/// Whether a value may be null. Kotlin goes on to the receiver around an implicit one that may.
fn is_nullable(t: &Ty) -> bool {
    matches!(t, Ty::Class { null: Null::Nullable, .. } | Ty::Param { null: Null::Nullable, .. })
}

/// Whether every class in the type is known. One that is not makes the whole type an error to lint.
fn is_whole(t: &Ty) -> bool {
    match t {
        Ty::Class { args, .. } => args.iter().all(|a| a.variance == Variance::Star || is_whole(&a.ty)),
        Ty::Param { .. } => true,
        Ty::Unknown => false,
    }
}

/// Whether lint's type of an expression names type parameters that mean nothing to it: it does in
/// the value of a local variable. `None` where that is not known.
fn lost_params(f: &KtFile, at: u32) -> Option<bool> {
    let tree = f.tree;
    let mut in_function = false;
    let mut p = tree.parent_of(at)?;
    loop {
        match tree.k(p) {
            K::Property if is_local(f, p) => return (!in_function).then_some(true),
            K::Fun if is_local(f, p) || f.name(p).is_none() => in_function = true,
            K::Fun | K::Property | K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer | K::Class | K::ObjectDeclaration => return Some(false),
            _ => {}
        }
        p = tree.parent_of(p)?;
    }
}

fn is_selector(f: &KtFile, n: u32) -> bool {
    receiver_of(f, n).is_some()
}

/// `r` of `r.n` and `r?.n`.
fn receiver_of(f: &KtFile, n: u32) -> Option<u32> {
    let tree = f.tree;
    let p = tree.parent_of(n).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(n))?;
    tree.first_child(p).filter(|&r| r != n)
}

/// The value last assigned to a name in the method around, whatever the name is of. `None` where
/// that method has code elsewhere that assigns to it too.
fn assigned_by_name(f: &KtFile, name: u32) -> Option<Option<u32>> {
    let tree = f.tree;
    let Some(method) = method_around(f, name) else { return Some(None) };
    let roots: Vec<u32> = match (tree.k(method), tree.parent_of(method)) {
        (K::ClassInitializer, Some(body)) => tree.children(body).filter(|&c| tree.k(c) == K::ClassInitializer).collect(),
        _ => vec![method],
    };
    let others: Vec<u32> = without_primary(f, method).into_iter().filter(|c| !roots.contains(c)).collect();
    let named = |n: u32| match tree.k(n) {
        K::NameRef => Some(n),
        K::DotQualified | K::SafeQualified => tree.last_child(n).filter(|&s| tree.k(s) == K::NameRef),
        _ => None,
    };
    let assigned = |roots: &[u32]| {
        let assigns = |b: &u32| {
            let to = (tree.k(*b) == K::Binary && is_assignment(f.op_kind(*b))).then(|| tree.first_child(*b).and_then(named)).flatten();
            to.is_some_and(|l| unquote(f.text_str(l)) == unquote(f.text_str(name)))
        };
        roots.iter().flat_map(|&r| tree.descendants(r)).filter(assigns).last().and_then(|b| tree.last_child(b))
    };
    assigned(&others).is_none().then(|| assigned(&roots))
}

/// Whether anything in the block a local variable is in assigns to its name.
fn is_reassigned(f: &KtFile, decl: u32) -> bool {
    let tree = f.tree;
    let Some(block) = tree.parent_of(decl) else { return true };
    tree.descendants(block).any(|b| match tree.k(b) {
        K::Binary => is_assignment(f.op_kind(b)) && tree.first_child(b).is_some_and(|l| tree.k(l) == K::NameRef && f.text(l) == f.name(decl).unwrap_or_default()),
        _ => false,
    })
}

/// The initializer of a property that is read as a field: another one is read through its getter,
/// where the detector does not look.
fn field_initializer(f: &KtFile, decl: u32) -> Option<u32> {
    let tree = f.tree;
    let field = tree.k(decl) == K::Property && !is_local(f, decl) && tree.child(decl, K::PropertyAccessor).is_none() && (f.has_modifier(decl, Soft::Private) || f.has_annotation(decl, &[b"JvmField"]));
    field.then(|| initializer(f, decl))?
}

/// The site an annotation names (`@get:X`), empty without one.
fn use_site<'a>(f: &KtFile<'a>, entry: u32) -> &'a str {
    let tree = f.tree;
    let holder = tree.parent_of(entry).filter(|&p| tree.k(p) == K::Annotation).unwrap_or(entry);
    let Some(t) = f.text_str(holder).strip_prefix('@') else { return "" };
    match t.find(|c: char| !c.is_ascii_alphabetic()) {
        Some(end) if end > 0 && t[end..].trim_start().starts_with(':') => &t[..end],
        _ => "",
    }
}

fn annotation_arg(f: &KtFile, entry: u32, name: &str) -> Option<u32> {
    let tree = f.tree;
    let list = tree.child(entry, K::ValueArgumentList)?;
    let arg = tree.children(list).find(|&a| tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text_str(n).trim_matches('`') == name))?;
    arg_expression(f, arg)
}

/// The character an escape stands for.
fn escaped(s: &str) -> Option<char> {
    let mut c = s.strip_prefix('\\')?.chars();
    Some(match (c.next()?, c.as_str()) {
        ('t', "") => '\t',
        ('b', "") => '\u{8}',
        ('n', "") => '\n',
        ('r', "") => '\r',
        ('u', hex) => char::from_u32(u32::from_str_radix(hex, 16).ok()?)?,
        (c @ ('\'' | '"' | '\\' | '$'), "") => c,
        _ => return None,
    })
}

// --- Names of classes -----------------------------------------------------------------------------

/// Whether lint can read a class name as a type: the detector does, for a member lookup, and a name
/// that is none ends its work on the file.
fn is_type_name(s: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "abstract", "assert", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum", "extends", "false",
        "final", "finally", "for", "goto", "if", "implements", "import", "instanceof", "interface", "native", "new", "null", "package", "private",
        "protected", "public", "return", "static", "strictfp", "super", "switch", "synchronized", "this", "throw", "throws", "transient", "true", "try", "void",
        "volatile", "while", "_",
    ];
    // `int` is a type, and `a.int` none.
    const PRIMITIVES: &[&str] = &["boolean", "byte", "char", "double", "float", "int", "long", "short"];
    if s.contains('.') && s.split('.').any(|part| PRIMITIVES.contains(&part)) {
        return false;
    }
    s.split('.').all(|part| {
        let mut c = part.chars();
        c.next().is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '$')) && c.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$')) && !KEYWORDS.contains(&part)
    })
}

/// Whether a class can be named so in Java. Another one lint has no type for.
fn is_java_name(fq: &str) -> bool {
    fq.split('.').all(|part| part.chars().all(|c| c.is_alphanumeric() || c == '_') && !part.starts_with(|c: char| c.is_ascii_digit()) && part != "_")
}

/// A class's name in Java, where it is not one of Kotlin's own.
fn plain_name(fq: &str) -> Option<&str> {
    ((!fq.starts_with("kotlin.") || fq == "kotlin.Unit") && is_java_name(fq)).then_some(fq)
}

/// A class's name in Java. `None` for one of Kotlin's own that may stand for a Java type.
fn platform_name(fq: &str) -> Option<&str> {
    java_name(fq).or_else(|| plain_name(fq))
}

fn is_primitive(fq: &str) -> bool {
    matches!(fq, "kotlin.Boolean" | "kotlin.Byte" | "kotlin.Short" | "kotlin.Int" | "kotlin.Long" | "kotlin.Char" | "kotlin.Float" | "kotlin.Double")
}

/// `LOW_LEVEL_BASE_TYPES`: the types the library's detector takes for no class at all.
fn is_low_level(fq: &str) -> bool {
    matches!(
        java_name(fq).unwrap_or(fq),
        "java.lang.Object"
            | "java.lang.Cloneable"
            | "kotlin.Cloneable"
            | "java.lang.Comparable"
            | "java.io.Serializable"
            | "java.lang.Iterable"
            | "java.util.Iterator"
            | "java.util.Collection"
            | "java.util.List"
            | "java.util.Set"
            | "java.util.Map"
            | "java.util.Map.Entry"
            | "java.util.Queue"
            | "java.util.Deque"
            | "java.lang.Throwable"
            | "java.lang.Exception"
            | "java.lang.RuntimeException"
            | "java.lang.Error"
            | "java.lang.CharSequence"
            | "java.lang.Number"
            | "java.lang.AutoCloseable"
            | "java.io.Closeable"
    )
}
