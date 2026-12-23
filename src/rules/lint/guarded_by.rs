//! lint's `GuardedByDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/GuardedByDetector.kt`, with
//! `AbstractGuardedByDetector.kt`, `AbstractGuardedByVisitor.kt`, `GuardedByLockVisitor.kt`,
//! `GuardedByExpression.kt` and `GuardedByUtils.kt`.
//! Issues:
//! - GuardedBy: Unguarded accesses to fields and methods with @GuardedBy annotations
//!   (kotlin-semantic, opt-in: `default_active = false`)
//!
//! lint works on the light classes: the fields and methods the Kotlin declarations compile to.
//! A property is a field, a getter and a setter there, each with annotations of its own, and only
//! the one a use goes through is looked at. So the check first says what a declaration is made of
//! (`Var`, `Fun`, `Class`), then what a guard's text names (`guard`), then walks each method that
//! uses something guarded in the order lint does, with the locks held on the way (`Sets`).
//!
//! What is held is never less than what lint takes for held: a lock that is not resolved counts
//! as any lock (`Held::Any`). What is locked without a `try` around it (`Sets::open`) is never
//! more.

use super::compose_retain::java_name;
use super::synthetic_accessor::facade_simple_name;
use super::types::Typed;
use crate::classpath::{param_flags, CallableKind, Null, Variance};
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::fx::{FxMap, FxSet};
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclId, DeclKind, Hint};
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, Level, Local, Sig, SigKind};
use std::rc::Rc;
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static GUARDED_BY: RuleMeta = RuleMeta {
    id: "GuardedBy",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&GUARDED_BY];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const NAMES: &[&str] = &["GuardedBy"];

/// The annotations of that name whose Java targets are fields and methods: on a property without
/// a use-site target they go on its field. Where another one goes is not known here.
const ON_FIELDS: &[&str] = &[
    "androidx.annotation.GuardedBy",
    "com.google.errorprone.annotations.concurrent.GuardedBy",
    "javax.annotation.concurrent.GuardedBy",
    "net.jcip.annotations.GuardedBy",
];

const UNSAFE_RELEASE: &str = "Locks must be properly released in the case of an exception being thrown. Try using withLock() or a try/finally expression";
const UNSAFE_REFERENCE: &str = "This member should be guarded by a lock; saving a reference to it is unsafe";

const LOCK: &str = "java.util.concurrent.locks.Lock";
const SEMAPHORE: &str = "java.util.concurrent.Semaphore";

/// `GuardedByDetector.UNSUPPORTED_LOCK_TYPES`, with what is reported for a guard of the type.
const UNSUPPORTED: &[(&str, &str)] = &[
    ("java.util.concurrent.locks.ReadWriteLock", "Checking `GuardedBy` locks of type java.util.concurrent.locks.ReadWriteLock is not currently supported"),
    ("kotlinx.coroutines.sync.Mutex", "To guard on Mutexes, '@GuardedByMutex' should be used instead."),
];

/// Stands for the name of an annotation that is not the compiler's but called like one that
/// changes what a declaration compiles to.
const OTHER: &str = "?";

/// A guard of a class that no Kotlin file and no library has: the guard's text, and the class.
const ABSENT: u16 = 1;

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
        if !cx.any_may_be_annotated(NAMES) {
            return;
        }
        let f = cx.f;
        // The members of local classes and object literals are not among the project's names.
        let mut own: FxSet<&str> = FxSet::default();
        for a in (0..f.tree.len()).filter(|&n| f.tree.k(n) == K::AnnotationEntry) {
            if cx.annotation_fq(a).is_some_and(|q| q.rsplit('.').next() == Some(NAMES[0])) {
                let d = f.tree.ancestor(a, &[K::ModifierList]).and_then(|m| f.tree.parent_of(m));
                let d = d.and_then(|d| if f.tree.k(d) == K::PropertyAccessor { f.tree.parent_of(d) } else { Some(d) });
                own.extend(d.and_then(|d| f.name_node(d)).map(|n| name_of(f, n)));
            }
        }
        // Nor are the names imports give them.
        let fs = cx.sem.fs;
        for i in fs.imports.iter().filter(|i| i.aliased) {
            if cx.may_be_annotated_in_project(i.path.rsplit('.').next().unwrap_or(&i.path), NAMES) {
                own.insert(&i.name);
            }
        }
        let invoke = own.contains("invoke") || cx.may_be_annotated_in_project("invoke", NAMES);
        let Some(cur) = cx.sem.w.file_index(fs.file) else { return };
        let mut g = Guarding { cx, f, cur, own, invoke, used: Vec::new(), overridden: FxMap::default(), casts: FxMap::default(), cast_types: FxMap::default(), classes: FxMap::default(), vars: FxMap::default(), funs: FxMap::default(), sound: FxMap::default(), nothings: None, free: None, left_out: FxMap::default(), parts: FxMap::default(), absent: None, absents: Vec::new(), crashed: false, validating: false };
        g.used = (0..f.tree.len()).filter(|&n| f.tree.k(n) == K::NameRef && g.may_be_guarded(n)).collect();
        if !g.used.is_empty() || !g.own.is_empty() {
            let before = out.raw.len();
            g.declarations(out);
            g.uses(out);
            if g.crashed {
                out.raw.truncate(before);
            } else {
                for (n, off, text, class) in &g.absents {
                    out.fact(ABSENT, *n, *off, text.as_bytes(), class.as_bytes(), b"", 0);
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        for f in p.own(ABSENT) {
            if !p.java_may_declare(p.s(f.b)) {
                out.report(&GUARDED_BY, f, unresolved(&String::from_utf8_lossy(p.s(f.a))));
            }
        }
    }
}

fn unresolved(guard: &str) -> String {
    format!("Could not resolve lock identifier `{guard}`")
}

// --- what the declarations are ----------------------------------------------------------------

/// A node of a project file: the file's index in `World::files`, and the node.
type At = (u32, u32);

fn name_of<'a>(f: &KtFile<'a>, n: u32) -> &'a str {
    f.text_str(n).trim_matches('`')
}

/// Where a declaration stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Class(u32),
    File,
    /// In a function's body, or nowhere light classes have it.
    Local,
}

/// The class a light class is.
#[derive(Clone, PartialEq, Eq, Debug)]
enum C {
    /// A class, object or enum entry of a project file.
    Src(At),
    /// The class of a file's top-level declarations.
    Facade(u32),
    Lib(Box<str>),
}

/// Whether two are one class to Java, which has one for `List` and `MutableList`.
fn same_class(a: &C, b: &C) -> bool {
    let java = |fq: &str| match fq {
        "kotlin.collections.ListIterator" | "kotlin.collections.MutableListIterator" => "java.util.ListIterator".to_string(),
        "kotlin.Cloneable" => "java.lang.Cloneable".to_string(),
        "kotlin.Annotation" => "java.lang.annotation.Annotation".to_string(),
        _ => java_name(fq).unwrap_or(fq).to_string(),
    };
    a == b || matches!((a, b), (C::Lib(a), C::Lib(b)) if java(a) == java(b))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Class,
    Interface,
    Object,
    Companion,
    Entry,
    /// An object literal's.
    Anonymous,
}

struct Class {
    shape: Shape,
    name: Option<String>,
    inner: bool,
    /// The class-like node around it.
    around: Option<u32>,
    /// Whether it is a member of `around`, or of the file when there is none.
    member: bool,
    /// Whether it has members of an interface by delegation (`: I by x`).
    delegates: bool,
    companion: Option<u32>,
    /// The properties, the primary constructor's too, and the functions of its body.
    vars: Vec<(String, u32)>,
    funs: Vec<(String, u32)>,
    entries: Vec<(String, u32)>,
    /// Empty for a local or anonymous class.
    fq: Box<str>,
}

/// The guards one light element carries.
#[derive(Clone, Default)]
struct Guards {
    /// The annotations' values.
    values: Vec<Rc<str>>,
    /// Another annotation may be a guard, or a guard's value is not known.
    unknown: bool,
    /// There is a guard, whatever its value.
    any: bool,
}

#[derive(Clone, Default)]
struct Accessor {
    node: Option<u32>,
    body: bool,
    private: bool,
    synchronized: bool,
    /// Its JVM name is not the property's, or it has none (`@JvmName`, `@JvmSynthetic`, a hidden
    /// `@Deprecated`).
    renamed: bool,
    /// The name `@JvmName` gives it; empty where there is none to find.
    jvm: Option<String>,
    /// `@JvmSynthetic`: UAST has no method for it either.
    synthetic: bool,
    /// A hidden `@Deprecated`.
    hidden: bool,
    /// An internal member's: the JVM name has the module's in it.
    mangled: bool,
    guards: Guards,
}

impl Accessor {
    /// No light class shows it.
    fn is_absent(&self) -> bool {
        self.jvm.as_deref() == Some("")
    }
}

/// A property, a primary constructor's `val` or `var`, or an enum entry.
struct Var {
    name: String,
    owner: Owner,
    ctor: bool,
    /// An enum entry or an object: a field with no declaration of a property behind it.
    constant: bool,
    mutable: bool,
    lateinit: bool,
    private: bool,
    /// `const` or `@JvmField`: a field and no accessors.
    bare: bool,
    jvm_static: bool,
    delegated: bool,
    ext: bool,
    /// Whether it has a backing field.
    backing: bool,
    /// `expect`, `actual`, `external`, or a field no light class shows (`@JvmSynthetic`, a hidden
    /// `@Deprecated`): not looked into.
    odd: bool,
    /// An annotation changes how its type is written in Java (`@JvmSuppressWildcards`).
    wildcards: bool,
    field: Guards,
    get: Accessor,
    set: Accessor,
}

struct Fun {
    name: String,
    /// The JVM method's name, when it is known.
    jvm: Option<String>,
    /// An internal member: the JVM name has the module's in it.
    mangled: bool,
    /// `@JvmName`.
    renamed: bool,
    /// By `@Deprecated`, an `expect` function, or one a call is ambiguous with: no call resolves
    /// to its light method.
    hidden: bool,
    /// There is no one JVM method of the name.
    loose: bool,
    owner: Owner,
    ext: bool,
    jvm_static: bool,
    synchronized: bool,
    /// More than one JVM method, or none a class lists under its name.
    odd: bool,
    guards: Guards,
}

/// Whether a function may cast something the resolver does not know of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Casts {
    None,
    Unlikely,
    Some,
}

/// What of a property an access goes through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Via {
    Field,
    Get,
    Set,
    Nothing,
    Unknown,
}

enum RawValue {
    Missing,
    Str(String),
    Expr(u32),
    Many,
}

struct RawAnn {
    entry: u32,
    written: String,
    target: Option<String>,
    /// The name its one argument is given by.
    named: Option<String>,
    value: RawValue,
}

#[derive(Default)]
struct RawAccessor {
    node: Option<u32>,
    body: bool,
    private: bool,
    internal: bool,
    anns: Vec<RawAnn>,
}

struct RawVar {
    name: String,
    owner: Owner,
    ctor: bool,
    constant: bool,
    mutable: bool,
    lateinit: bool,
    private: bool,
    const_: bool,
    delegated: bool,
    ext: bool,
    backing: bool,
    odd: bool,
    wildcards: bool,
    anns: Vec<RawAnn>,
    get: RawAccessor,
    set: RawAccessor,
}

fn is_class_like(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::Class | K::ObjectDeclaration => true,
        K::EnumEntry => f.tree.child(n, K::ClassBody).is_some(),
        _ => false,
    }
}

/// Whether a class is what a `when` branch ends with, where UAST has nothing for it.
fn is_lost(f: &KtFile, class: u32) -> bool {
    f.tree.parent_of(class).is_some_and(|b| f.tree.k(b) == K::Block && f.tree.last_child(b) == Some(class) && f.tree.parent_of(b).is_some_and(|w| f.tree.k(w) == K::WhenEntry))
}

fn is_odd(f: &KtFile, n: u32) -> bool {
    is_expected(f, n) || [Soft::Actual, Soft::External].iter().any(|&m| f.has_modifier(n, m))
}

/// Whether a declaration is an `expect` one or in an `expect` class.
fn is_expected(f: &KtFile, n: u32) -> bool {
    f.has_modifier(n, Soft::Expect) || class_around(f, n).is_some_and(|c| is_expected(f, c))
}

/// The class, object or enum entry with a body around a node.
fn class_around(f: &KtFile, n: u32) -> Option<u32> {
    let mut from = n;
    while let Some(x) = f.tree.parent_of(from) {
        // What an object literal hands its supertypes is outside of it.
        let outside = f.tree.k(from) == K::SuperTypeList && f.tree.parent_of(x).is_some_and(|p| f.tree.k(p) == K::ObjectLiteral);
        if is_class_like(f, x) && !outside {
            return Some(x);
        }
        from = x;
    }
    None
}

/// Whether an expression's type is asked for (`is`, `when`) or cast.
fn is_cast(f: &KtFile, e: u32) -> bool {
    let mut at = e;
    while let Some(p) = f.tree.parent_of(at) {
        match f.tree.k(p) {
            K::Parenthesized => at = p,
            K::IsExpr | K::BinaryWithType | K::When => return f.tree.first_child(p) == Some(at),
            _ => return false,
        }
    }
    false
}

fn owner_of(f: &KtFile, n: u32) -> Owner {
    let Some(p) = f.tree.parent_of(n) else { return Owner::Local };
    match f.tree.k(p) {
        K::File => Owner::File,
        K::ClassBody => f.tree.parent_of(p).map_or(Owner::Local, Owner::Class),
        // A primary constructor's parameter.
        K::ValueParameterList => match f.tree.parent_of(p).filter(|&c| f.tree.k(c) == K::PrimaryConstructor).and_then(|c| f.tree.parent_of(c)) {
            Some(c) => Owner::Class(c),
            None => Owner::Local,
        },
        _ => Owner::Local,
    }
}

fn has_val_or_var(f: &KtFile, p: u32) -> bool {
    f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some()
}

fn read_anns(f: &KtFile, decl: u32) -> Vec<RawAnn> {
    let tree = f.tree;
    f.annotations(decl)
        .map(|entry| {
            let written = tree.child(entry, K::TypeReference).map_or("", |t| f.text_str(t)).split('<').next().unwrap_or("").trim().to_string();
            // `@get:Name`, or `@get:[Name Other]` where the target is the list's.
            let holder = tree.parent_of(entry).filter(|&p| tree.k(p) == K::Annotation).unwrap_or(entry);
            let target = f.text_str(holder).strip_prefix('@').and_then(|t| {
                let end = t.find(|c: char| !c.is_ascii_alphabetic())?;
                (end > 0 && t[end..].trim_start().starts_with(':')).then(|| t[..end].to_string())
            });
            let mut args = tree.child(entry, K::ValueArgumentList).into_iter().flat_map(|l| tree.children(l)).filter(|&a| tree.k(a) == K::ValueArgument);
            let (first, second) = (args.next(), args.next());
            let named = first.and_then(|a| tree.child(a, K::ValueArgumentName)).map(|n| f.text_str(n).trim_matches(['`', '=', ' ']).to_string());
            let value = match (first, second) {
                (None, _) => RawValue::Missing,
                (Some(_), Some(_)) => RawValue::Many,
                (Some(a), None) => match psi::arg_expression(f, a) {
                    Some(e) => match literal(f, e) {
                        Some(s) => RawValue::Str(s),
                        None => RawValue::Expr(e),
                    },
                    None => RawValue::Many,
                },
            };
            RawAnn { entry, written, target, named, value }
        })
        .collect()
}

/// The text of a string without templates or escapes.
fn literal(f: &KtFile, e: u32) -> Option<String> {
    if f.tree.k(e) != K::StringTemplate {
        return None;
    }
    let s = psi::plain_string(f, e)?;
    (!s.contains(&b'\\')).then(|| String::from_utf8_lossy(s).into_owned())
}

fn read_accessors(f: &KtFile, prop: u32) -> (RawAccessor, RawAccessor) {
    let tree = f.tree;
    let internal = f.has_modifier(prop, Soft::Internal);
    let (mut get, mut set) = (RawAccessor { internal, ..Default::default() }, RawAccessor { internal, ..Default::default() });
    for a in tree.children(prop).filter(|&c| tree.k(c) == K::PropertyAccessor) {
        let made = RawAccessor {
            node: Some(a),
            body: tree.child(a, K::Block).is_some() || f.own_token(a, T::Eq).is_some(),
            private: f.has_modifier(a, Soft::Private),
            internal: internal && ![Soft::Private, Soft::Protected].iter().any(|&m| f.has_modifier(a, m)) || f.has_modifier(a, Soft::Internal),
            anns: read_anns(f, a),
        };
        match f.tok(accessor_keyword(f, a)).soft() {
            Soft::Get => get = made,
            _ => set = made,
        }
    }
    (get, set)
}

/// The token `get` or `set` of an accessor.
fn accessor_keyword(f: &KtFile, a: u32) -> u32 {
    match f.tree.child(a, K::ModifierList) {
        Some(m) => f.tree.tok_end[m as usize],
        None => f.tree.tok_start[a as usize],
    }
}

fn read_var(f: &KtFile, n: u32) -> RawVar {
    let tree = f.tree;
    let kind = tree.k(n);
    let owner = owner_of(f, n);
    let constant = matches!(kind, K::EnumEntry | K::ObjectDeclaration);
    let ctor = kind == K::ValueParameter;
    let (get, set) = read_accessors(f, n);
    let mutable = f.own_token(n, T::Var).is_some();
    let lateinit = f.has_modifier(n, Soft::Lateinit);
    let delegated = tree.child(n, K::PropertyDelegate).is_some();
    let ext = kind == K::Property && psi::receiver_type(f, n).is_some();
    let odd = is_odd(f, n);
    let in_interface = matches!(owner, Owner::Class(c) if psi::is_interface(f, c));
    let uses_field = || {
        [get.node, set.node].into_iter().flatten().any(|a| tree.descendants(a).any(|x| tree.k(x) == K::NameRef && f.text(x) == b"field"))
    };
    let backing = constant
        || ctor
        || !delegated
            && !ext
            && !odd
            && !in_interface
            && !f.has_modifier(n, Soft::Abstract)
            && (lateinit || psi::initializer(f, n).is_some() || !get.body || mutable && !set.body || uses_field());
    let unnamed = if psi::is_companion(f, n) { "Companion" } else { "" };
    RawVar {
        name: f.name(n).map_or(unnamed.to_string(), |s| String::from_utf8_lossy(s).into_owned()),
        owner,
        ctor,
        constant,
        mutable,
        lateinit,
        private: f.has_modifier(n, Soft::Private),
        const_: f.has_modifier(n, Soft::Const),
        delegated,
        ext,
        backing,
        odd,
        wildcards: f.text_str(n).contains("Wildcard"),
        anns: read_anns(f, n),
        get,
        set,
    }
}

fn read_class(f: &KtFile, n: u32) -> Class {
    let tree = f.tree;
    let parent = tree.parent_of(n);
    let anonymous = parent.is_some_and(|p| tree.k(p) == K::ObjectLiteral);
    let shape = match tree.k(n) {
        K::EnumEntry => Shape::Entry,
        K::ObjectDeclaration if anonymous => Shape::Anonymous,
        K::ObjectDeclaration if psi::is_companion(f, n) => Shape::Companion,
        K::ObjectDeclaration => Shape::Object,
        _ if psi::is_interface(f, n) => Shape::Interface,
        _ => Shape::Class,
    };
    let text = |d: u32| f.name(d).map(|s| String::from_utf8_lossy(s).into_owned());
    let mut made = Class {
        shape,
        name: text(n).or_else(|| (shape == Shape::Companion).then(|| "Companion".to_string())),
        inner: f.has_modifier(n, Soft::Inner),
        around: class_around(f, n),
        member: parent.is_some_and(|p| matches!(tree.k(p), K::ClassBody | K::File)),
        delegates: tree.child(n, K::SuperTypeList).is_some_and(|l| tree.child(l, K::DelegatedSuperTypeEntry).is_some()),
        companion: None,
        vars: Vec::new(),
        funs: Vec::new(),
        entries: Vec::new(),
        fq: "".into(),
    };
    if let Some(pc) = tree.child(n, K::PrimaryConstructor) {
        for p in psi::value_params(f, pc).filter(|&p| has_val_or_var(f, p)) {
            made.vars.extend(text(p).map(|s| (s, p)));
        }
    }
    for c in psi::members(f, n) {
        match tree.k(c) {
            K::Property => made.vars.extend(text(c).map(|s| (s, c))),
            K::Fun => made.funs.extend(text(c).map(|s| (s, c))),
            K::EnumEntry => made.entries.extend(text(c).map(|s| (s, c))),
            K::ObjectDeclaration if psi::is_companion(f, c) => made.companion = Some(c),
            _ => {}
        }
    }
    made
}

/// Whether lint fails on the guards of a companion object's member: it offers a fix for a `this`,
/// and takes there to be one guard (`annotations.single()`).
fn is_fatal(guards: &Guards) -> bool {
    guards.values.iter().any(|g| g.ends_with("this")) && (guards.values.len() > 1 || guards.unknown)
}

fn is_known(t: &Ty) -> bool {
    match t {
        Ty::Class { args, .. } => args.iter().all(|a| a.variance == Variance::Star || is_known(&a.ty)),
        Ty::Param { .. } => true,
        Ty::Unknown => false,
    }
}

fn is_prefixed(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 2 && name.starts_with("is") && !b[2].is_ascii_lowercase()
}

fn capitalized(name: &str) -> String {
    let mut cs = name.chars();
    cs.next().map_or(String::new(), |c| c.to_ascii_uppercase().to_string() + cs.as_str())
}

/// The JVM names of a property's accessors (`JvmAbi.getterName`, `setterName`).
fn getter_name(name: &str) -> String {
    if is_prefixed(name) { name.to_string() } else { format!("get{}", capitalized(name)) }
}

fn setter_name(name: &str) -> String {
    format!("set{}", capitalized(if is_prefixed(name) { &name[2..] } else { name }))
}

/// Whether `KtLightMethod.getAccessedField` gets from an accessor's name back to the field's: it
/// takes what stands before a `$`, drops three letters and lowers the next.
fn maps_back(name: &str) -> bool {
    !is_prefixed(name) && !name.contains('$') && name.chars().next().is_some_and(|c| !c.is_uppercase())
}

/// Whether lint finds a property's accessors by its name: it does not capitalize as the compiler
/// does, which leaves letters outside ASCII as they are.
fn is_looked_up(name: &str) -> bool {
    !is_prefixed(name) && name.chars().next().is_some_and(|c| c.is_ascii() || c.to_uppercase().eq([c]))
}

// --- guards and locks -------------------------------------------------------------------------

/// The text a lock or guard stands behind (`o` of `o.lock`), without a `this` that says nothing.
#[derive(Clone, Debug, PartialEq)]
enum Q {
    None,
    Text(String, u32),
    Unsure,
}

impl Q {
    fn same(&self, other: &Q) -> Option<bool> {
        match (self, other) {
            (Q::Unsure, _) | (_, Q::Unsure) => None,
            (Q::None, Q::None) => Some(true),
            (Q::Text(a, _), Q::Text(b, _)) => same_text(a, b),
            _ => Some(false),
        }
    }
}

/// lint compares sources. Whether it has the white space and comments in them is not relied on.
fn same_text(a: &str, b: &str) -> Option<bool> {
    if a == b {
        return Some(true);
    }
    let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    if a.contains("/*") || b.contains("/*") || a.contains("//") || b.contains("//") || squeeze(a) == squeeze(b) {
        return None;
    }
    Some(false)
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Method {
    Fun(At),
    Get(At),
    Set(At),
    Lib(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Member {
    Field(At),
    Method(Method),
}

/// `GuardedByExpression`: what a guard names, or what is locked.
#[derive(Clone, Debug, PartialEq)]
struct Expr {
    kind: Kind,
    q: Q,
}

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    This(C),
    Class(C),
    /// A field, and whether it is static.
    Field(At, bool),
    /// A method, and whether a companion object declares it.
    Method(Method, bool),
    Itself(Member),
    /// A local variable or parameter: `ThisExpression` of its type's class, if that is known.
    Value(Option<C>),
    /// A field or method of a library.
    Foreign,
}

enum Look<X> {
    Found(X),
    Missing,
    Unknown,
}

/// A lock that is held.
#[derive(Clone, PartialEq)]
enum Held {
    Lock(Expr),
    /// One that is not known: it may be any.
    Any,
}

#[derive(Clone, Default)]
struct Sets {
    held: Vec<Held>,
    /// lint's `unprotectedLockSet`: locked by `lock()`, and not yet known to be released in a
    /// `finally`.
    open: Vec<Expr>,
}

/// What a name or a qualified name's selector means.
enum Named {
    Var(At),
    /// A parameter, or a parameter of a primary constructor that is no property.
    Param,
    /// A local variable, or an entry of a destructuring declaration.
    Local(u32),
    /// A `for` loop's variable, which lint resolves to nothing.
    Loop,
    It,
    /// `field` in an accessor.
    FieldWord,
    Class,
    /// Something of a library.
    Foreign,
    Unknown,
}

/// What a call does to the locks.
enum Callee {
    Synchronized,
    Lock,
    WithLock,
    /// A function lint knows to call its lambdas on the spot.
    Immediate,
    /// An inline function: what its parameters do with a lambda.
    Inline(Vec<u8>),
    Plain,
    Unknown,
}

struct Guarding<'x, 's, 'a> {
    cx: &'x mut Typed<'s, 'a>,
    f: &'a KtFile<'a>,
    cur: u32,
    /// The names of this file's guarded declarations, and those it imports others by.
    own: FxSet<&'a str>,
    /// Whether an `operator fun invoke` may be guarded.
    invoke: bool,
    /// The names that may be of something guarded, in source order.
    used: Vec<u32>,
    /// What `is_overridden` found.
    overridden: FxMap<At, bool>,
    /// The functions and accessors that may cast something the resolver does not know of.
    casts: FxMap<u32, Casts>,
    /// The types a function casts to, and whether it is `this` that it casts.
    cast_types: FxMap<u32, Rc<[(bool, Ty)]>>,
    classes: FxMap<At, Rc<Class>>,
    vars: FxMap<At, Rc<Var>>,
    funs: FxMap<At, Rc<Fun>>,
    /// What `is_sound` found.
    sound: FxMap<u32, bool>,
    /// What is compared with `null` and cannot be it, and the functions that is in.
    nothings: Option<Vec<(String, Option<u32>)>>,
    /// The project's top-level functions and extensions by name.
    free: Option<FxMap<Box<str>, Vec<DeclId>>>,
    /// What `is_left_out` found.
    left_out: FxMap<At, Option<bool>>,
    /// What `is_part` found.
    parts: FxMap<u32, bool>,
    /// The class the last guard asked for that only Java can declare (`class_symbol`).
    absent: Option<String>,
    /// The guards of such a class: the declaration, its offset, the guard's text and the class.
    absents: Vec<(u32, u32, String, String)>,
    /// lint fails on the file, and with it on what it would report there.
    crashed: bool,
    /// Whether the guard looked up is that of the declaration being validated.
    validating: bool,
}

impl<'x, 's, 'a> Guarding<'x, 's, 'a> {
    // --- declarations, read once ----------------------------------------------------------

    fn read<R>(&self, file: u32, op: impl FnOnce(&KtFile) -> R) -> R {
        self.cx.sem.w.with_file(file, self.cx.sem.fs.file, self.f, op)
    }

    fn decl_at(&self, at: At) -> Option<DeclId> {
        let decls = &self.cx.sem.w.files[at.0 as usize].decls;
        decls.iter().position(|d| d.node == at.1).map(|i| (at.0, i as u32))
    }

    fn at_decl(&self, id: DeclId) -> At {
        (id.0, self.cx.sem.w.decl(id).node)
    }

    /// The simple name of the class an annotation names, or `OTHER`, and its qualified name when
    /// that is known.
    fn annotation(&mut self, at: At, a: &RawAnn) -> (String, Option<String>) {
        let fq = if at.0 == self.cur {
            self.cx.annotation_fq(a.entry)
        } else {
            self.decl_at(at).and_then(|id| {
                let ctx = self.cx.sem.decl_ctx(id, false);
                let t = self.cx.sem.resolve_text(&a.written, &ctx);
                ty::fq_of(&t).map(str::to_string)
            })
        };
        let name = fq.as_deref().unwrap_or(&a.written);
        let simple = name.rsplit('.').next().unwrap_or(name);
        // Another's of the name: its `expect` and the alias that is the compiler's look the same.
        let other = matches!(simple, "JvmField" | "JvmName" | "JvmStatic" | "JvmSynthetic" | "Synchronized" | "Deprecated") && fq.as_deref().is_some_and(|q| !q.starts_with("kotlin.") && q != "java.lang.Deprecated");
        (if other { OTHER } else { simple }.to_string(), fq)
    }

    /// Adds `a` to `to` when it is a guard, which `simple` and `fq` say.
    fn add_guard(&mut self, at: At, a: &RawAnn, simple: &str, fq: Option<&str>, to: &mut Guards) {
        if simple != "GuardedBy" {
            return;
        }
        let Some(fq) = fq else {
            to.unknown = true;
            return;
        };
        to.any = true;
        if !ON_FIELDS.contains(&fq) {
            match self.gives_value(fq, a) {
                Some(true) => {}
                Some(false) => return,
                None => {
                    to.unknown = true;
                    return;
                }
            }
        }
        let value = match &a.value {
            RawValue::Missing => return,
            RawValue::Str(s) => Some(s.clone()),
            RawValue::Expr(e) if at.0 == self.cur => self.constant(*e),
            RawValue::Expr(_) | RawValue::Many => None,
        };
        match value {
            Some(v) => to.values.push(v.into()),
            None => to.unknown = true,
        }
    }

    /// Whether the one argument of an annotation of another library or the project's own is the
    /// `value` lint asks for. `None`: not known, or its default is.
    fn gives_value(&mut self, fq: &str, a: &RawAnn) -> Option<bool> {
        let names: Vec<Box<str>> = match self.cx.sem.class(fq)? {
            Cls::Proj(id) => {
                let w = self.cx.sem.w;
                let ctors: Vec<DeclId> = w.decl(id).children.iter().map(|&c| (id.0, c)).filter(|&c| w.decl(c).kind == DeclKind::Ctor).collect();
                match ctors[..] {
                    [c] => w.decl(c).params.iter().map(|p| p.name.clone()).collect(),
                    _ => return None,
                }
            }
            Cls::Lib(l) if l.origin == crate::classpath::Origin::Java => vec!["value".into()],
            Cls::Lib(_) => return None,
        };
        if !names.iter().any(|n| &**n == "value") {
            return Some(false);
        }
        match a.value {
            RawValue::Missing | RawValue::Many => None,
            _ => (a.named.as_deref().unwrap_or(&names[0]) == "value").then_some(true),
        }
    }

    /// The value of a string constant in this file.
    fn constant(&mut self, e: u32) -> Option<String> {
        let f = self.f;
        match f.tree.k(e) {
            K::Parenthesized => self.constant(f.tree.first_child(e)?),
            K::StringTemplate => {
                let mut out = String::new();
                for c in f.tree.children(e) {
                    match f.tree.k(c) {
                        K::LiteralStringEntry => out.push_str(f.text_str(c)),
                        K::ShortTemplateEntry | K::LongTemplateEntry => out.push_str(&self.constant(f.tree.first_child(c)?)?),
                        _ => return None,
                    }
                }
                Some(out)
            }
            K::Binary if f.op_kind(e) == T::Plus => {
                let (a, b) = (f.tree.first_child(e)?, f.tree.last_child(e)?);
                Some(self.constant(a)? + &self.constant(b)?)
            }
            K::NameRef | K::DotQualified => {
                let sel = if f.tree.k(e) == K::DotQualified { f.tree.last_child(e)? } else { e };
                let Named::Var(at) = self.named(sel) else { return None };
                self.read(at.0, |g| {
                    let of = |k| psi::initializer(g, at.1).filter(|_| g.has_modifier(at.1, k));
                    literal(g, of(Soft::Const)?)
                })
            }
            _ => None,
        }
    }

    fn accessor(&mut self, at: At, raw: &RawAccessor) -> Accessor {
        let mut made = Accessor { node: raw.node, body: raw.body, private: raw.private, ..Default::default() };
        for a in raw.anns.iter().filter(|a| a.target.is_none()) {
            self.mark_accessor(at, a, &mut made);
        }
        made
    }

    fn mark_accessor(&mut self, at: At, a: &RawAnn, to: &mut Accessor) {
        let (simple, fq) = self.annotation(at, a);
        match &*simple {
            "Synchronized" => to.synchronized = true,
            OTHER => to.renamed = true,
            "JvmName" => {
                to.renamed = true;
                if to.jvm.is_none() {
                    to.jvm = match &a.value {
                        RawValue::Str(s) => Some(s.clone()),
                        _ => None,
                    };
                }
            }
            "JvmSynthetic" => (to.renamed, to.jvm, to.synthetic) = (true, Some(String::new()), true),
            "Deprecated" if self.is_hidden(at, a) => (to.renamed, to.jvm, to.hidden) = (true, Some(String::new()), true),
            _ => {}
        }
        self.add_guard(at, a, &simple, fq.as_deref(), &mut to.guards);
    }

    /// Whether a `@Deprecated` is at the level that hides the declaration.
    fn is_hidden(&self, at: At, a: &RawAnn) -> bool {
        self.read(at.0, |f| f.text_str(a.entry).contains("HIDDEN"))
    }

    fn var(&mut self, at: At) -> Rc<Var> {
        if let Some(v) = self.vars.get(&at) {
            return v.clone();
        }
        let raw = self.read(at.0, |f| read_var(f, at.1));
        let (mut get, mut set) = (self.accessor(at, &raw.get), self.accessor(at, &raw.set));
        let (mut field, mut bare, mut jvm_static, mut odd) = (Guards::default(), raw.const_, false, raw.odd);
        for a in &raw.anns {
            match a.target.as_deref() {
                Some("get") => self.mark_accessor(at, a, &mut get),
                Some("set") => self.mark_accessor(at, a, &mut set),
                target @ (None | Some("field")) => {
                    let (simple, fq) = self.annotation(at, a);
                    match &*simple {
                        "JvmField" => bare = true,
                        "JvmStatic" => jvm_static = true,
                        "JvmSynthetic" | OTHER => odd = true,
                        "Deprecated" => odd |= self.is_hidden(at, a),
                        "GuardedBy" if target.is_none() && !fq.as_deref().is_some_and(|q| ON_FIELDS.contains(&q)) => field.unknown = true,
                        _ => self.add_guard(at, a, &simple, fq.as_deref(), &mut field),
                    }
                }
                Some(_) => {}
            }
        }
        if !raw.backing && !raw.delegated {
            field = Guards::default();
        }
        // `@PublishedApi` on a property keeps its accessors' names only in compiled classes.
        let kept = !self.same_module(at.0) && raw.anns.iter().any(|a| a.written.ends_with("PublishedApi"));
        let member = matches!(raw.owner, Owner::Class(_)) && !kept;
        get.mangled = raw.get.internal && member && !get.renamed;
        set.mangled = raw.set.internal && member && !set.renamed;
        let made = Rc::new(Var {
            name: raw.name,
            owner: raw.owner,
            ctor: raw.ctor,
            constant: raw.constant,
            mutable: raw.mutable,
            lateinit: raw.lateinit,
            private: raw.private,
            bare,
            jvm_static,
            delegated: raw.delegated,
            ext: raw.ext,
            backing: raw.backing,
            odd,
            wildcards: raw.wildcards,
            field,
            get,
            set,
        });
        self.vars.insert(at, made.clone());
        made
    }

    fn fun(&mut self, at: At) -> Rc<Fun> {
        if let Some(v) = self.funs.get(&at) {
            return v.clone();
        }
        let (name, owner, ext, internal, mut odd, anns) = self.read(at.0, |f| {
            let n = at.1;
            let reified = f.tree.child(n, K::TypeParameterList).is_some_and(|l| f.tree.children(l).any(|p| f.has_modifier(p, Soft::Reified)));
            (
                f.name(n).map_or(String::new(), |s| String::from_utf8_lossy(s).into_owned()),
                owner_of(f, n),
                psi::receiver_type(f, n).is_some(),
                f.has_modifier(n, Soft::Internal),
                reified || is_odd(f, n),
                read_anns(f, n),
            )
        });
        let (mut guards, mut jvm_static, mut synchronized, mut hidden) = (Guards::default(), false, false, false);
        let (mut jvm, mut renamed) = (Some(name.clone()), false);
        for a in anns.iter().filter(|a| a.target.is_none()) {
            let (simple, fq) = self.annotation(at, a);
            match &*simple {
                "JvmStatic" => jvm_static = true,
                "Synchronized" => synchronized = true,
                "JvmSynthetic" | OTHER => odd = true,
                "Deprecated" => hidden = self.is_hidden(at, a),
                "JvmName" => {
                    renamed = true;
                    jvm = match &a.value {
                        RawValue::Str(s) => Some(s.clone()),
                        _ => None,
                    }
                }
                _ => self.add_guard(at, a, &simple, fq.as_deref(), &mut guards),
            }
        }
        let written = |name: &str| anns.iter().any(|a| a.written.ends_with(name));
        let mangled = internal && owner != Owner::File && !renamed && !written("PublishedApi");
        let loose = odd || hidden || written("JvmOverloads");
        hidden |= self.read(at.0, |f| is_expected(f, at.1)) || self.is_beside_overridden(at);
        let made = Rc::new(Fun { name, jvm, mangled, renamed, hidden, loose, owner, ext, jvm_static, synchronized, odd, guards });
        self.funs.insert(at, made.clone());
        made
    }

    /// Whether a function does not override what it says: a type in its signature with
    /// one inside that is not known is no other function's. A call is then ambiguous.
    fn is_beside_overridden(&mut self, at: At) -> bool {
        if !self.read(at.0, |f| f.has_modifier(at.1, Soft::Override)) {
            return false;
        }
        let Some(id) = self.decl_at(at) else { return true };
        let sig = self.cx.sem.proj_sig(id);
        let texts = &self.cx.sem.w.decl(id).params;
        let whole = |i: usize| texts.get(i).is_some_and(|t| !t.ty.contains(['<', '(']));
        sig.params.iter().enumerate().any(|(i, p)| !is_known(&p.ty) && (p.vararg || !matches!(p.ty, Ty::Unknown) || !whole(i)))
            || sig.recv.as_ref().is_some_and(|t| !is_known(t))
            || self.cx.sem.w.decl(id).type_params.iter().any(|p| self.bounds(at, p).is_none_or(|b| !b.iter().all(is_known)))
    }

    fn class(&mut self, at: At) -> Rc<Class> {
        if let Some(c) = self.classes.get(&at) {
            return c.clone();
        }
        let mut made = self.read(at.0, |f| read_class(f, at.1));
        if let Some(id) = self.decl_at(at) {
            made.fq = self.cx.sem.w.decl(id).fq.clone();
        }
        let made = Rc::new(made);
        self.classes.insert(at, made.clone());
        made
    }

    /// Whether this file and that one are compiled together: another module's classes are
    /// compiled ones to lint.
    fn same_module(&self, file: u32) -> bool {
        let files = &self.cx.sem.w.files;
        files[file as usize].module == files[self.cur as usize].module
    }

    /// Whether a name can be of something guarded: `false` is certain, `true` says nothing.
    fn may_be_guarded(&mut self, n: u32) -> bool {
        let tree = self.f.tree;
        let name = name_of(self.f, n);
        name == "field"
            || self.own.contains(name)
            || self.cx.may_be_annotated_in_project(name, NAMES)
            || self.invoke && tree.parent_of(n).is_some_and(|p| tree.k(p) == K::Call && tree.first_child(p) == Some(n))
    }

    // --- classes --------------------------------------------------------------------------

    fn class_of(&mut self, t: &Ty) -> Option<C> {
        let fq = ty::fq_of(t)?;
        if let Some(id) = self.cx.sem.classifier(fq) {
            return (self.cx.sem.w.decl(id).kind != DeclKind::TypeAlias).then(|| C::Src(self.at_decl(id)));
        }
        if self.cx.sem.w.is_ambiguous(fq) || self.cx.sem.class(fq).is_none() {
            return None;
        }
        Some(C::Lib(fq.into()))
    }

    fn owner_class(&mut self, file: u32, owner: Owner) -> Option<C> {
        match owner {
            Owner::Class(n) => Some(C::Src((file, n))),
            Owner::File if self.is_part(file) => None,
            Owner::File => Some(C::Facade(file)),
            Owner::Local => None,
        }
    }

    /// Whether a file's top-level declarations are in a class with those of other files
    /// (`@JvmMultifileClass`).
    fn is_part(&mut self, file: u32) -> bool {
        if let Some(&p) = self.parts.get(&file) {
            return p;
        }
        let is = self.read(file, |f| {
            f.tree.child(0, K::FileAnnotationList).is_some_and(|l| f.tree.descendants(l).any(|n| f.tree.k(n) == K::NameRef && f.text(n) == b"JvmMultifileClass"))
        });
        self.parts.insert(file, is);
        is
    }

    /// The class around a class it is a member of.
    fn outer(&mut self, at: At) -> Option<At> {
        let c = self.class(at);
        c.around.filter(|_| c.member).map(|n| (at.0, n))
    }

    /// The light class a property's field is in: a companion object's fields are its outer
    /// class's, except that an interface has only the constants.
    fn field_class(&mut self, at: At, v: &Var) -> Option<C> {
        if let Owner::Class(n) = v.owner {
            let own = (at.0, n);
            if self.class(own).shape == Shape::Companion {
                let outer = self.outer(own)?;
                if v.bare || self.class(outer).shape != Shape::Interface {
                    return Some(C::Src(outer));
                }
            }
        }
        self.owner_class(at.0, v.owner)
    }

    fn is_static(&mut self, at: At, v: &Var) -> bool {
        match v.owner {
            Owner::File => true,
            Owner::Class(n) => v.constant || matches!(self.class((at.0, n)).shape, Shape::Object | Shape::Companion),
            Owner::Local => false,
        }
    }

    /// Whether the light class has a field for the property under its name.
    fn has_field(v: &Var) -> bool {
        v.backing && !v.delegated && !v.ext
    }

    /// The name lint prints for a class; `Some(None)` for an anonymous one.
    fn class_name(&mut self, c: &C) -> Option<Option<String>> {
        match c {
            C::Src(at) => {
                let c = self.class(*at);
                Some(if c.shape == Shape::Anonymous { None } else { c.name.clone() })
            }
            C::Facade(file) if *file == self.cur => Some(Some(facade_simple_name(self.f))),
            C::Facade(_) => None,
            C::Lib(fq) => Some(Some(fq.rsplit('.').next().unwrap_or(fq).to_string())),
        }
    }

    /// The classes a class inherits from, nearest first, and whether that is all of them.
    fn supers(&mut self, c: &C) -> (Vec<C>, bool) {
        let mut types: Vec<Ty> = Vec::new();
        let mut complete;
        match c {
            C::Facade(_) => return (Vec::new(), true),
            C::Lib(fq) => {
                let lin = self.cx.sem.lin(fq);
                complete = lin.complete;
                types.extend(lin.items.iter().skip(1).cloned());
            }
            C::Src(at) => {
                let info = self.class(*at);
                if let (Shape::Entry, Some(e)) = (info.shape, info.around) {
                    let own = C::Src((at.0, e));
                    let (mut all, complete) = self.supers(&own);
                    all.insert(0, own);
                    return (all, complete);
                }
                if !info.fq.is_empty() {
                    let lin = self.cx.sem.lin(&info.fq);
                    complete = lin.complete;
                    types.extend(lin.items.iter().skip(1).cloned());
                } else if at.0 == self.cur {
                    let (direct, all) = self.cx.sem.node_supers(at.1);
                    complete = all;
                    for t in direct {
                        if let Some(fq) = ty::fq_of(&t) {
                            let lin = self.cx.sem.lin(fq);
                            complete &= lin.complete;
                            types.extend(lin.items.iter().cloned());
                        }
                    }
                } else {
                    complete = false;
                }
            }
        }
        let mut out = Vec::new();
        for t in &types {
            match self.class_of(t) {
                Some(c) => out.push(c),
                // Without the standard library `Any` has no class: nobody has a field in it.
                None if ty::is_class(t, "kotlin.Any") => {}
                None => complete = false,
            }
        }
        (out, complete)
    }

    /// `InheritanceUtil.isInheritorOrSelf`.
    fn inherits(&mut self, sub: &C, sup: &C) -> Option<bool> {
        // Interfaces too.
        if same_class(sub, sup) || matches!(sup, C::Lib(fq) if matches!(&**fq, "kotlin.Any" | "java.lang.Object")) {
            return Some(true);
        }
        if matches!(sub, C::Facade(_)) || matches!(sup, C::Facade(_)) || matches!((sub, sup), (C::Lib(_), C::Src(_))) {
            return Some(false);
        }
        let (supers, complete) = self.supers(sub);
        if supers.iter().any(|c| same_class(c, sup)) {
            return Some(true);
        }
        complete.then_some(false)
    }

    fn is_a(&mut self, fq: &str, sup: &str) -> Option<bool> {
        if fq == sup {
            return Some(true);
        }
        let lin = self.cx.sem.lin(fq);
        if lin.items.iter().any(|t| ty::is_class(t, sup)) {
            return Some(true);
        }
        lin.complete.then_some(false)
    }

    /// The class of a `this`, labelled or not.
    fn this_class(&mut self, n: u32) -> Option<C> {
        let f = self.f;
        if let Some(q) = f.tree.child(n, K::LabelQualifier) {
            let label = f.text_str(q).trim_start_matches('@').trim_matches('`');
            let t = self.cx.sem.this_type(n);
            if !matches!(t, Ty::Unknown) {
                return self.class_of(&t);
            }
            let mut c = class_around(f, n);
            while let Some(x) = c {
                if f.name(x) == Some(label.as_bytes()) {
                    return (self.class((self.cur, x)).fq.is_empty()).then_some(C::Src((self.cur, x)));
                }
                c = class_around(f, x);
            }
            return None;
        }
        let mut cur = self.cx.sem.recv_cursor(n);
        // A name no declaration has: only the receivers are of interest.
        while let Some(l) = self.cx.sem.next_level(&mut cur, b"\0this") {
            match l {
                Level::Recv(r) => {
                    return match r.node {
                        Some(node) => Some(C::Src((self.cur, node))),
                        None => self.class_of(&r.ty),
                    }
                }
                Level::Unknown(_) | Level::File => return None,
                Level::Locals(_) => {}
            }
        }
        None
    }

    /// The class of an expression's type: Java has no name for an object literal's own, and its
    /// supertype's stands for it.
    fn type_class(&mut self, c: C) -> Option<C> {
        let C::Src(at) = &c else { return Some(c) };
        if self.class(*at).shape != Shape::Anonymous || at.0 != self.cur {
            return Some(c);
        }
        match self.cx.sem.node_supers(at.1) {
            (direct, true) if direct.is_empty() => Some(C::Lib("java.lang.Object".into())),
            (direct, true) if direct.len() == 1 => self.class_of(&direct[0]),
            _ => None,
        }
    }

    // --- what names mean ------------------------------------------------------------------

    /// The qualified expression a name or call is the selector of, or itself.
    fn whole(&self, n: u32) -> u32 {
        match self.qualified(n) {
            Some((q, _)) => q,
            None => n,
        }
    }

    /// `recv.n`, `recv?.n`: the expression and its receiver.
    fn qualified(&self, n: u32) -> Option<(u32, u32)> {
        let tree = self.f.tree;
        let q = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n))?;
        Some((q, tree.first_child(q).filter(|&r| r != n)?))
    }

    /// The property a name `n` is resolved to.
    fn sig_var(&mut self, n: u32, s: &Sig) -> Named {
        match s.decl.map(|id| self.at_decl(id)) {
            Some(at) => self.own_var(n, at),
            None => Named::Foreign,
        }
    }

    fn own_var(&mut self, n: u32, at: At) -> Named {
        if self.is_visible(n, at) && self.is_there(n, at) { Named::Var(at) } else { Named::Unknown }
    }

    /// Whether a member can be named at `n`: the resolver finds the private ones too, where the
    /// compiler goes on to what is around.
    fn is_visible(&mut self, n: u32, at: At) -> bool {
        if self.is_actual(at) {
            return false;
        }
        let (owner, private, protected) = self.read(at.0, |f| (owner_of(f, at.1), f.has_modifier(at.1, Soft::Private), f.has_modifier(at.1, Soft::Protected)));
        if !private && !protected {
            return true;
        }
        let Owner::Class(mut class) = owner else { return at.0 == self.cur };
        // A companion object's are the class's too.
        if self.class((at.0, class)).shape == Shape::Companion {
            class = self.class((at.0, class)).around.unwrap_or(class);
        }
        let mut around = class_around(self.f, n);
        while let Some(x) = around {
            if (self.cur, x) == (at.0, class) || protected && self.inherits(&C::Src((self.cur, x)), &C::Src((at.0, class))) != Some(false) {
                return true;
            }
            around = class_around(self.f, x);
        }
        false
    }

    /// Whether a member is in an `actual` class with its `expect` one beside it: a name in it is
    /// either's to lint.
    fn is_actual(&mut self, at: At) -> bool {
        let mut around = self.read(at.0, |f| class_around(f, at.1));
        while let Some(x) = around {
            let class = self.class((at.0, x));
            if self.read(at.0, |f| f.has_modifier(x, Soft::Actual)) && self.cx.sem.w.is_ambiguous(&class.fq) {
                return true;
            }
            around = class.around;
        }
        false
    }

    /// Whether what a member is taken from is what the resolver says it is.
    fn is_there(&mut self, n: u32, at: At) -> bool {
        if self.is_hidden_by_cast(n, at) {
            return false;
        }
        match self.qualified(n) {
            // What a member extension is called on is not what has it.
            Some((_, recv)) if self.read(at.0, |f| psi::receiver_type(f, at.1).is_some()) => self.is_sound(recv) && self.is_in_reach(n, at),
            Some((_, recv)) if self.f.tree.k(recv) == K::This => self.lambdas_are_sound(recv) && self.is_shown(recv, at),
            Some((_, recv)) => self.is_sound(recv) && self.is_shown(recv, at),
            None => self.is_in_reach(n, at) && self.lambdas_are_sound(n),
        }
    }

    /// Whether the receiver `recv` of a name or call shows the member `at`.
    fn is_shown(&mut self, recv: u32, at: At) -> bool {
        if self.f.tree.k(recv) == K::Super {
            return !self.read(at.0, |f| f.has_modifier(at.1, Soft::Private));
        }
        let class = if self.f.tree.k(recv) == K::This {
            self.this_class(recv)
        } else {
            match self.cx.sem.qualifier(recv) {
                Qual::Value => match self.cx.sem.type_of(recv) {
                    Ty::Param { .. } => return true,
                    t => self.class_of(&t),
                },
                // An object, or a class for its companion object.
                Qual::Class(c) => match self.class_of(&ty::cls(&c)) {
                    Some(C::Src(c)) => Some(C::Src(self.class(c).companion.map_or(c, |k| (c.0, k)))),
                    c => c,
                },
                _ => return true,
            }
        };
        self.shows(recv, class.as_ref(), at)
    }

    /// Whether a receiver of the class `c` has the member `at` for what stands at `n`. A subclass
    /// does not have the private ones, and a class does not see the protected ones of a value
    /// that is not of the class itself.
    fn shows(&mut self, n: u32, c: Option<&C>, at: At) -> bool {
        let (owner, private, protected) = self.read(at.0, |f| (owner_of(f, at.1), f.has_modifier(at.1, Soft::Private), f.has_modifier(at.1, Soft::Protected)));
        let Owner::Class(owner) = owner else { return true };
        if !private && !protected {
            return true;
        }
        let Some(c) = c else { return false };
        let owner = (at.0, owner);
        if private || self.class(owner).shape == Shape::Companion {
            return *c == C::Src(owner);
        }
        let mut around = class_around(self.f, n);
        while let Some(x) = around {
            let x = C::Src((self.cur, x));
            if x == C::Src(owner) || self.inherits(&x, &C::Src(owner)) == Some(true) && self.inherits(c, &x) == Some(true) {
                return true;
            }
            let C::Src((_, x)) = x else { break };
            around = class_around(self.f, x);
        }
        false
    }

    /// Whether the type of an expression hangs on no name that the resolver takes for another
    /// declaration than the compiler (`is_java_property`, `is_visible`, `is_in_reach`).
    fn is_sound(&mut self, e: u32) -> bool {
        if let Some(&known) = self.sound.get(&e) {
            return known;
        }
        self.sound.insert(e, true);
        let f = self.f;
        let tree = f.tree;
        let known = match tree.k(e) {
            K::Lambda | K::ObjectLiteral | K::Fun => true,
            K::NameRef if self.is_nothing(e) => false,
            K::NameRef if self.qualified(e).is_none() => match self.cx.sem.resolve_value(e, f.text(e)) {
                Val::Local(Local::Var(d)) if tree.k(d) == K::Property && self.is_reassigned(d) => false,
                // It may be one of its initializer's class all the same.
                Val::Local(Local::Var(d)) if tree.child(d, K::TypeReference).is_some() => {
                    let from = psi::initializer(f, d).filter(|_| tree.k(d) == K::Property);
                    from.is_none_or(|i| tree.descendants(i).collect::<Vec<_>>().into_iter().all(|x| tree.k(x) != K::NameRef || !matches!(self.cx.sem.resolve_value(x, f.text(x)), Val::Local(_)) || self.is_sound(x)))
                }
                Val::Local(Local::Var(d)) => match tree.ancestor(d, &[K::Lambda, K::For, K::DestructuringDeclaration]) {
                    _ if tree.k(d) == K::Property => psi::initializer(f, d).is_none_or(|i| self.is_sound(i)),
                    Some(x) if tree.k(x) == K::Lambda => self.lambdas_are_sound(d),
                    Some(x) => tree.children(x).all(|c| tree.k(c) == K::Body || self.is_sound(c)),
                    None => true,
                },
                Val::Local(Local::It(_)) => self.lambdas_are_sound(e),
                Val::Local(_) => true,
                _ => self.is_name_sound(e),
            },
            K::NameRef => self.is_name_sound(e),
            K::This => !self.is_this_cast(e) && self.lambdas_are_sound(e),
            K::Call => {
                let Some(all) = self.callees(e) else {
                    self.sound.insert(e, false);
                    return false;
                };
                let decl = all.first().and_then(|c| c.sig.decl).map(|id| self.at_decl(id));
                let there = decl.is_none_or(|at| self.is_visible(e, at) && self.is_there(e, at) && self.is_type_sound(at));
                there && !self.takes_cast_this(e) && tree.children(e).skip(1).all(|c| self.is_sound(c))
            }
            _ => tree.children(e).all(|c| self.is_sound(c)),
        };
        self.sound.insert(e, known);
        known
    }

    /// An expression's text without what may be written in it or not.
    fn path(&self, e: u32) -> String {
        let text: String = self.f.text_str(e).chars().filter(|c| !c.is_whitespace() && !matches!(c, '?' | '`')).collect();
        text.strip_prefix("this.").map_or_else(|| text.clone(), str::to_string)
    }

    /// Whether what `n` names is compared with `null` in the function though it cannot be `null`:
    /// where it is then, the compiler has it for a `Nothing`, and what is inferred from it too.
    fn is_nothing(&mut self, n: u32) -> bool {
        if self.nothings.is_none() {
            let f = self.f;
            let tree = f.tree;
            let mut found = Vec::new();
            for x in (0..tree.len() as u32).filter(|&x| tree.k(x) == K::Null) {
                let Some(p) = tree.parent_of(x) else { continue };
                let other = match tree.k(p) {
                    K::Binary if matches!(f.op_kind(p), T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEq) => tree.children(p).find(|&c| c != x && tree.k(c) != K::OperationRef),
                    K::WhenConditionExpr => tree.ancestor(p, &[K::When]).and_then(|w| tree.first_child(w)).filter(|&c| tree.k(c) != K::WhenEntry),
                    _ => None,
                };
                let Some(other) = other else { continue };
                let subject = if tree.k(other) == K::Property { psi::initializer(f, other).unwrap_or(other) } else { psi::deparenthesize(f, other) };
                if matches!(self.cx.sem.type_of(subject), Ty::Class { null: Null::Nullable, .. }) {
                    continue;
                }
                found.push((self.path(subject), self.method_around(subject)));
            }
            self.nothings = Some(found);
        }
        let nothings = self.nothings.take().unwrap_or_default();
        let around = self.method_around(n);
        let is = !nothings.is_empty() && {
            let path = self.path(self.whole(n));
            nothings.iter().any(|(p, m)| *m == around && *p == path)
        };
        self.nothings = Some(nothings);
        is
    }

    /// Whether a local variable is given a value of another class than its own somewhere: from
    /// there on it is one of that class, which the resolver does not follow.
    fn is_reassigned(&mut self, d: u32) -> bool {
        let f = self.f;
        let tree = f.tree;
        let (Some(name), Some(scope)) = (f.name(d), tree.parent_of(d)) else { return false };
        let name = String::from_utf8_lossy(name);
        let values: Vec<u32> = tree
            .descendants(scope)
            .filter(|&x| tree.k(x) == K::Binary && f.op_kind(x) == T::Eq)
            .filter(|&x| tree.first_child(x).is_some_and(|l| name_of(f, psi::deparenthesize(f, l)) == name))
            .filter_map(|x| tree.last_child(x))
            .collect();
        if values.is_empty() {
            return false;
        }
        let own = match tree.child(d, K::TypeReference) {
            Some(t) => self.cx.sem.type_of_ref(t),
            None => psi::initializer(f, d).map_or(Ty::Unknown, |i| self.cx.sem.type_of(i)),
        };
        values.into_iter().any(|v| ty::fq_of(&own).is_none() || ty::fq_of(&self.cx.sem.type_of(v)) != ty::fq_of(&own) || !self.is_sound(v))
    }

    fn is_name_sound(&mut self, n: u32) -> bool {
        match self.named(n) {
            Named::Unknown => false,
            Named::Var(at) => self.is_type_sound(at),
            _ => true,
        }
    }

    /// Whether the type of a property or a function's result is what the resolver says. An
    /// inferred one hangs on names too, and is not known for a call of an `expect` function: that
    /// can be the `actual` one.
    fn is_type_sound(&mut self, at: At) -> bool {
        let w = self.cx.sem.w;
        let doubled = |id: DeclId| w.decl(id).flags & (flag::EXPECT | flag::ACTUAL) != 0;
        let Some(id) = self.decl_at(at) else { return true };
        if doubled(id) {
            return false;
        }
        let hint = &w.decl(id).ret;
        if matches!(hint, Hint::Text(_)) {
            return true;
        }
        if at.0 != self.cur {
            return !matches!(hint, Hint::CallOf(name) if self.free(name, DeclKind::Fun).into_iter().any(doubled));
        }
        let f = self.f;
        let from = match f.tree.k(at.1) {
            K::Property => psi::initializer(f, at.1).or_else(|| f.tree.child(at.1, K::PropertyAccessor).and_then(|a| psi::body_expression(f, a))),
            K::Fun => psi::body_expression(f, at.1),
            _ => None,
        };
        from.filter(|&e| f.tree.k(e) != K::Block).is_none_or(|e| self.is_sound(e))
    }

    /// Whether what the lambdas around `n` are called on is sound: their `it`, their `this`.
    fn lambdas_are_sound(&mut self, n: u32) -> bool {
        let tree = self.f.tree;
        let mut at = n;
        while let Some(x) = tree.ancestor(at, &[K::Lambda, K::ClassBody]).filter(|&x| tree.k(x) == K::Lambda) {
            if let Some(call) = tree.ancestor(x, &[K::Call, K::Lambda]).filter(|&c| tree.k(c) == K::Call) {
                let recv = self.qualified(call).map(|q| q.1);
                let args = self.arguments(call);
                if !recv.into_iter().chain(args).all(|e| self.is_sound(e)) || self.takes_cast_this(call) {
                    return false;
                }
            }
            at = x;
        }
        true
    }

    /// Whether the implicit receiver that has a member is there at `n`: a nested class has no
    /// instance of the class around it, and a superclass's companion object is one, neither of
    /// which the resolver minds.
    fn is_in_reach(&mut self, n: u32, at: At) -> bool {
        let f = self.f;
        let owner = self.read(at.0, |f| owner_of(f, at.1));
        let mut around = class_around(f, n);
        while let Some(x) = around {
            for c in self.supers(&C::Src((self.cur, x))).0 {
                let C::Src(c) = c else { continue };
                let Some(companion) = self.class(c).companion.filter(|&k| (c.0, Owner::Class(k)) != (at.0, owner)) else { continue };
                let k = self.class((c.0, companion));
                if k.vars.iter().chain(&k.funs).any(|m| m.0 == name_of(f, n) || f.tree.first_child(n).is_some_and(|x| m.0 == name_of(f, x))) {
                    return false;
                }
            }
            around = class_around(f, x);
        }
        let owner = match owner {
            Owner::Class(o) => Some(C::Src((at.0, o))),
            _ => None,
        };
        // An extension is not called on a receiver that may be null: the compiler goes on to what
        // else has the name.
        let of = self.decl_at(at).and_then(|id| self.cx.sem.proj_sig(id).recv.clone());
        let of_class = of.as_ref().and_then(|t| self.class_of(t));
        let not_null = of.as_ref().is_some_and(|t| !matches!(t, Ty::Class { null: Null::Nullable, .. }));
        // A receiver further in may be cast to a class that has a member of the name.
        let mut may_hide = false;
        let mut cur = self.cx.sem.recv_cursor(n);
        while let Some(l) = self.cx.sem.next_level(&mut cur, b"\0this") {
            let Level::Recv(r) = l else { break };
            if not_null && self.qualified(n).is_none() && r.node.is_none() && self.may_be_null(n, &r.ty) {
                return false;
            }
            let class = match r.node {
                Some(node) => Some(C::Src((self.cur, node))),
                None => self.class_of(&r.ty),
            };
            if of.is_some() && self.qualified(n).is_none() && r.node.is_some_and(|c| !self.has_instance(n, c)) {
                let takes = match (&class, &of_class) {
                    (Some(c), Some(o)) => self.inherits(c, o) != Some(false),
                    _ => true,
                };
                if takes {
                    return false;
                }
            }
            if class.as_ref().is_none_or(|c| owner.as_ref().is_none_or(|o| self.inherits(c, o) == Some(false))) {
                may_hide = may_hide || self.casts_around(n) != Casts::None;
                continue;
            }
            // A receiver that may be null has no members, and one of a subclass no private ones:
            // the compiler goes on to what is around.
            if may_hide || r.node.is_none() && self.may_be_null(n, &r.ty) || !self.shows(n, class.as_ref(), at) {
                return false;
            }
            return r.node.is_none_or(|c| self.has_instance(n, c));
        }
        !may_hide
            && match owner {
                // Of a superclass's companion object, or imported.
                Some(C::Src(o)) => matches!(self.class(o).shape, Shape::Companion | Shape::Object),
                _ => true,
            }
    }

    /// Whether there is an instance of the class `node` around `n` there: a nested class has none.
    fn has_instance(&mut self, n: u32, node: u32) -> bool {
        if self.f.tree.k(node) != K::Class {
            return true;
        }
        let mut x = class_around(self.f, n);
        while let Some(c) = x.filter(|&c| c != node) {
            let info = self.class((self.cur, c));
            if info.member && !info.inner && !matches!(info.shape, Shape::Anonymous | Shape::Entry) {
                return false;
            }
            x = info.around;
        }
        true
    }

    /// Whether the implicit receiver of the type `t` at `n` can be null. In `x?.apply { }` it is
    /// not, which its type does not say.
    fn may_be_null(&mut self, n: u32, t: &Ty) -> bool {
        if !matches!(t, Ty::Class { null: Null::Nullable, .. }) {
            return false;
        }
        let tree = self.f.tree;
        let mut at = n;
        while let Some(x) = tree.ancestor(at, &[K::Lambda, K::ClassBody]).filter(|&x| tree.k(x) == K::Lambda) {
            if self.cx.sem.lambda_sig(x).recv.as_ref() == Some(t) {
                let call = tree.ancestor(x, &[K::Call, K::Lambda]).filter(|&c| tree.k(c) == K::Call);
                let safe = call.filter(|&c| tree.parent_of(c).is_some_and(|q| tree.k(q) == K::SafeQualified && tree.last_child(q) == Some(c)));
                return !safe.is_some_and(|c| self.for_callees(c, |_, s| Some(s.decl.is_none() && &*s.owner == "kotlin")) == Some(true));
            }
            at = x;
        }
        true
    }

    fn entry(&mut self, fq: &str, name: &str) -> Named {
        let Some(id) = self.cx.sem.classifier(fq) else { return Named::Foreign };
        let at = self.at_decl(id);
        match self.class(at).entries.iter().find(|e| e.0 == name) {
            Some(e) => Named::Var((at.0, e.1)),
            None => Named::Unknown,
        }
    }

    /// What `super.name` is, when the supertypes have one of the name and kind.
    fn super_member(&mut self, sup: u32, name: &str, kind: SigKind) -> Option<Arc<Sig>> {
        if self.f.tree.children(sup).next().is_some() {
            return None;
        }
        let (types, complete) = self.cx.sem.node_supers(class_around(self.f, sup)?);
        let mut found: Option<Arc<Sig>> = None;
        for t in &types {
            let (members, all) = self.cx.sem.members(t, name);
            if !all {
                return None;
            }
            for m in members.into_iter().filter(|m| m.sig.kind == kind) {
                if found.as_ref().is_some_and(|f| f.decl != m.sig.decl || f.decl.is_none()) {
                    return None;
                }
                found = Some(m.sig);
            }
        }
        found.filter(|_| complete)
    }

    /// The functions a call can mean.
    fn callees(&mut self, call: u32) -> Option<Rc<[super::types::Callee]>> {
        let f = self.f;
        // The resolver does not see a local function from inside it.
        let name = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef).map(|c| name_of(f, c));
        let mut at = call;
        while let Some(x) = f.tree.ancestor(at, &[K::Fun]).filter(|_| self.qualified(call).is_none()) {
            if owner_of(f, x) == Owner::Local && f.name_node(x).map(|n| name_of(f, n)) == name {
                return None;
            }
            at = x;
        }
        self.cx.callees_rc(call).ok()
    }

    /// The one function a call calls: a constructor and a function value's `invoke` are none.
    fn called(&mut self, call: u32) -> Option<Arc<Sig>> {
        if let Some((_, r)) = self.qualified(call).filter(|&(_, r)| self.f.tree.k(r) == K::Super) {
            let name = name_of(self.f, self.f.tree.first_child(call)?);
            return self.super_member(r, name, SigKind::Fun);
        }
        let callees = self.callees(call)?;
        let mut sig = callees.first()?.sig.clone();
        let one = callees.len() == 1 || sig.decl.is_some() && callees.iter().all(|c| c.sig.decl == sig.decl);
        if !one || sig.kind != SigKind::Fun || sig.flags & flag::FN_INVOKE != 0 {
            return None;
        }
        if sig.member && self.arguments(call).len() < sig.params.len() {
            if let Some(at) = sig.decl.map(|id| self.at_decl(id)).filter(|&at| self.is_overridden(at)) {
                sig = self.overriding(call, at, &sig)?;
            }
        }
        if let Some(at) = sig.decl.map(|id| self.at_decl(id)) {
            let through_value = self.f.tree.first_child(call).is_some_and(|c| *sig.name != *name_of(self.f, c)) && &*sig.name == "invoke";
            // The resolver has the `invoke` of the type a value is declared with.
            let there = if through_value {
                self.f.tree.first_child(call).is_none_or(|c| self.is_sound(c) && !self.cx.sem.may_be_smart_cast(call, name_of(self.f, c).as_bytes()))
            } else {
                self.is_there(call, at)
            };
            if !self.is_visible(call, at) || !there {
                return None;
            }
        }
        Some(sig)
    }

    /// What overrides the method `at` in the class a call is on, or the method: the resolver passes
    /// over an override in a call that leaves out arguments, as it does not say it has defaults.
    fn overriding(&mut self, call: u32, at: At, sig: &Sig) -> Option<Arc<Sig>> {
        let mut found = Vec::new();
        if let Some((_, recv)) = self.qualified(call) {
            let t = self.cx.sem.type_of(recv);
            let (all, complete) = self.cx.sem.members(&t, &sig.name);
            found = if complete { all } else { return None };
        } else {
            let mut cur = self.cx.sem.recv_cursor(call);
            while let Some(Level::Recv(r)) = self.cx.sem.next_level(&mut cur, sig.name.as_bytes()) {
                let (all, own, complete) = self.cx.sem.recv_members(&r, sig.name.as_bytes());
                if !complete || !own.is_empty() {
                    return None;
                }
                if all.iter().any(|m| m.sig.decl == sig.decl) {
                    found = all;
                    break;
                }
            }
        }
        let same = |s: &Sig| s.kind == SigKind::Fun && s.params.len() == sig.params.len() && s.recv.is_some() == sig.recv.is_some();
        let mut all = found.into_iter().map(|m| m.sig).filter(|s| same(s));
        let first = all.next()?;
        if first.decl == sig.decl {
            return Some(first);
        }
        // The others are what it overrides, when their parameters are the same.
        let params = |s: &Sig| s.params.iter().map(|p| (p.ty.clone(), p.vararg)).collect::<Vec<_>>();
        let over = first.decl.map(|id| self.at_decl(id)).is_some_and(|o| o != at && self.read(o.0, |f| f.has_modifier(o.1, Soft::Override)));
        (over && params(&first) == params(sig) && all.all(|s| params(&s) == params(sig))).then_some(first)
    }

    /// Whether a use of a member can be one of a subclass's override instead, which has guards of
    /// its own, or a use of an extension one of a member: the method has a smart cast the resolver
    /// does not follow (of an implicit receiver, by `===` or by a contract).
    fn may_be_cast(&mut self, n: u32, at: At) -> bool {
        let casts = self.casts_around(n);
        let ext = casts != Casts::None && self.read(at.0, |f| psi::receiver_type(f, at.1).is_some());
        let may_be = match casts {
            Casts::None => false,
            Casts::Unlikely if ext => self.has_member_like(at),
            _ => ext || self.is_overridden(at),
        };
        may_be || self.is_hidden_by_cast(n, at)
    }

    /// Whether a type that the functions around cast something to has another member of the name,
    /// which is then meant: `this` or a variable that is `this`, and for any receiver what the
    /// resolver follows no smart cast of (`a.b`, an object).
    fn is_hidden_by_cast(&mut self, n: u32, at: At) -> bool {
        let on_this = self.qualified(n).is_none_or(|(_, r)| self.f.tree.k(r) == K::This);
        let Some(m) = self.method_around(n) else { return false };
        let types = self.unseen_casts(m);
        let name = self.read(at.0, |f| f.name(at.1).map(|s| String::from_utf8_lossy(s).into_owned())).unwrap_or_default();
        let own = self.decl_at(at);
        types.iter().filter(|t| on_this || !t.0).any(|(_, t)| {
            let (all, complete) = self.cx.sem.members(t, &name);
            // The class's own come first, and then those of what it inherits from.
            !complete || all.first().is_some_and(|m| m.sig.decl.is_none() || m.sig.decl != own)
        }) || self.is_hidden_by_cast(m, at)
    }

    /// The types of the casts in a function that `casts_unseen` is about, and whether they are of
    /// `this`.
    fn unseen_casts(&mut self, m: u32) -> Rc<[(bool, Ty)]> {
        if let Some(known) = self.cast_types.get(&m) {
            return known.clone();
        }
        let tree = self.f.tree;
        let casts: Vec<u32> = tree.descendants(m).filter(|&x| matches!(tree.k(x), K::IsExpr | K::BinaryWithType | K::WhenConditionIsPattern)).collect();
        let mut types = Vec::new();
        for x in casts {
            if let (Some(this), Some(t)) = (self.casts_unseen(x), tree.child(x, K::TypeReference)) {
                types.push((this, self.cx.sem.type_of_ref(t)));
            }
        }
        let types: Rc<[(bool, Ty)]> = types.into();
        self.cast_types.insert(m, types.clone());
        types
    }

    /// Whether `this` may be of another class than its own at `n`: what is inferred from it is too.
    fn is_this_cast(&mut self, n: u32) -> bool {
        let Some(m) = self.method_around(n) else { return false };
        self.unseen_casts(m).iter().any(|t| t.0) || self.is_this_cast(m)
    }

    /// Whether a call without a receiver is of an extension on such a `this` (`apply { }`).
    fn takes_cast_this(&mut self, call: u32) -> bool {
        self.qualified(call).is_none() && self.is_this_cast(call) && self.callees(call).is_none_or(|all| all.iter().any(|c| c.sig.recv.is_some()))
    }

    /// Whether what a cast or type test is of is `this`, when the resolver does not follow it.
    fn casts_unseen(&mut self, cast: u32) -> Option<bool> {
        let f = self.f;
        let tree = f.tree;
        let of = if tree.k(cast) == K::WhenConditionIsPattern { tree.ancestor(cast, &[K::When]).unwrap_or(cast) } else { cast };
        let mut of = tree.first_child(of);
        // Nor does it take an `as?` that gives a value for a test of what is cast.
        let mut alias = tree.k(cast) == K::BinaryWithType && f.op_kind(cast) != T::As;
        while let Some(x) = of {
            of = match tree.k(x) {
                K::This => return Some(true),
                // What a call returns is no stable value.
                K::DotQualified | K::SafeQualified => return tree.last_child(x).is_some_and(|l| tree.k(l) == K::NameRef).then_some(false),
                K::Parenthesized | K::Labeled | K::Annotated => tree.last_child(x),
                K::Property => {
                    alias = true;
                    psi::initializer(f, x)
                }
                K::NameRef => match self.cx.sem.resolve_value(x, f.text(x)) {
                    Val::Local(Local::Var(d)) if tree.k(d) == K::Property && d < x => {
                        alias = true;
                        psi::initializer(f, d)
                    }
                    _ => return (alias || matches!(self.cx.sem.qualifier(x), Qual::Class(_))).then_some(false),
                },
                _ => return None,
            };
        }
        None
    }

    /// Whether a function around a place has such a cast.
    fn casts_around(&mut self, n: u32) -> Casts {
        let Some(m) = self.method_around(n) else { return Casts::None };
        if let Some(&known) = self.casts.get(&m) {
            return known;
        }
        let f = self.f;
        let nodes: Vec<u32> = f.tree.descendants(m).collect();
        let mut casts = self.casts_around(m);
        for x in nodes {
            casts = casts.max(match f.tree.k(x) {
                K::This if is_cast(f, x) => Casts::Some,
                // One that is a statement, as in `single { it === x }`, is no condition.
                K::Binary if matches!(f.op_kind(x), T::EqEqEq | T::ExclEqEq) && !f.tree.parent_of(x).is_some_and(|p| f.tree.k(p) == K::Block) => Casts::Some,
                K::Call => self.contract(x),
                _ => Casts::None,
            });
            if casts == Casts::Some {
                break;
            }
        }
        self.casts.insert(m, casts);
        casts
    }

    /// Whether a contract of what a call calls can make a smart cast.
    fn contract(&mut self, call: u32) -> Casts {
        let implies = |g: &Self, id: DeclId| g.read(id.0, |f| f.text_str(g.cx.sem.w.decl(id).node).contains("implies"));
        let Ok(all) = self.cx.callees_rc(call) else {
            let Some(callee) = self.f.tree.first_child(call) else { return Casts::None };
            let named = self.free(name_of(self.f, callee), DeclKind::Fun);
            return if named.into_iter().any(|id| implies(self, id)) { Casts::Some } else { Casts::None };
        };
        let mut casts = Casts::None;
        for c in all.iter().filter(|c| c.sig.flags & flag::CONTRACT != 0) {
            casts = casts.max(match c.sig.decl {
                Some(id) if implies(self, id) => Casts::Some,
                Some(_) => Casts::None,
                None if c.sig.owner.starts_with("kotlin") && &*c.sig.owner != "kotlin.test" => Casts::None,
                // Of a library's contracts nothing else is known. Of a function that takes another
                // they say how often that one is called.
                None if c.sig.params.iter().any(|p| ty::fq_of(&p.ty).is_some_and(ty::is_fn_class)) => Casts::Unlikely,
                None => Casts::Some,
            });
        }
        casts
    }

    /// Whether a class of the project has a member of a function's or property's name.
    fn has_member_like(&self, at: At) -> bool {
        let w = self.cx.sem.w;
        let Some(id) = self.decl_at(at) else { return true };
        let name = &w.decl(id).name;
        w.files.iter().any(|fs| fs.decls.iter().any(|d| d.name == *name && d.receiver.is_none() && d.parent != crate::sem::stub::NONE))
    }

    /// Whether a class of the project overrides a member, or has another of the name beside it.
    fn is_overridden(&mut self, at: At) -> bool {
        if let Some(&known) = self.overridden.get(&at) {
            return known;
        }
        let w = self.cx.sem.w;
        let mut found = false;
        if let Some(id) = self.decl_at(at).filter(|&id| w.decl(id).parent != crate::sem::stub::NONE) {
            let d = w.decl(id);
            let own = C::Src(self.at_decl((id.0, d.parent)));
            for (i, fs) in w.files.iter().enumerate() {
                for o in fs.decls.iter().filter(|o| o.name == d.name && o.kind == d.kind && o.parent != crate::sem::stub::NONE) {
                    let c = C::Src(self.at_decl((i as u32, o.parent)));
                    found |= c != own && self.inherits(&c, &own) != Some(false);
                }
            }
        }
        self.overridden.insert(at, found);
        found
    }

    /// Whether an unqualified name reads or writes a Java property (`tag` in `view.apply { }`),
    /// which the resolver passes over.
    fn is_java_property(&mut self, n: u32) -> bool {
        let name = name_of(self.f, n);
        let getters: Vec<String> = match name.as_bytes() {
            [b'i', b's', c, ..] if !c.is_ascii_lowercase() => vec![name.to_string()],
            [c, ..] if c.is_ascii_lowercase() => {
                // `getURL()` is `url` too.
                let run = name.bytes().position(|c| !c.is_ascii_lowercase()).map_or(name.len(), |i| if i > 1 && name.as_bytes()[i].is_ascii_uppercase() { i } else { i.max(1) });
                vec![format!("get{}", capitalized(name)), format!("get{}{}", name[..run].to_ascii_uppercase(), &name[run..])]
            }
            _ => return false,
        };
        let mut cur = self.cx.sem.recv_cursor(n);
        while let Some(l) = self.cx.sem.next_level(&mut cur, self.f.text(n)) {
            let Level::Recv(r) = l else { return false };
            if r.outer {
                continue;
            }
            let (found, own, _) = self.cx.sem.recv_members(&r, self.f.text(n));
            if !own.is_empty() || found.iter().any(|m| m.sig.kind == SigKind::Prop) {
                return false;
            }
            let types = match r.node {
                Some(node) => self.cx.sem.node_supers(node).0,
                None => vec![r.ty],
            };
            for t in &types {
                for g in &getters {
                    let (found, _) = self.cx.sem.members(t, g);
                    if found.iter().any(|m| m.sig.kind == SigKind::Fun && m.sig.params.is_empty() && m.sig.decl.is_none() && m.sig.flags & flag::STATIC == 0) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// What the declaration `d` of a local class is, for a name `n`.
    fn node_named(&mut self, n: u32, d: u32) -> Named {
        match self.f.tree.k(d) {
            K::Property | K::ValueParameter | K::EnumEntry => self.own_var(n, (self.cur, d)),
            K::Class | K::ObjectDeclaration => Named::Class,
            _ => Named::Unknown,
        }
    }

    fn named(&mut self, n: u32) -> Named {
        let f = self.f;
        let tree = f.tree;
        let name = name_of(f, n);
        if let Some((q, recv)) = self.qualified(n) {
            if tree.k(recv) == K::This {
                // The type of a local class is not known by name.
                if let Some(C::Src(at)) = self.this_class(recv) {
                    if self.class(at).fq.is_empty() {
                        return match self.cx.sem.node_members(at.1, name.as_bytes())[..] {
                            [m] if tree.k(m) != K::Fun => self.node_named(n, m),
                            _ => Named::Unknown,
                        };
                    }
                }
            }
            if tree.k(recv) == K::Super {
                return match self.super_member(recv, name, SigKind::Prop) {
                    Some(s) => self.sig_var(n, &s),
                    None => Named::Unknown,
                };
            }
            if matches!(self.cx.sem.qualifier(q), Qual::Class(_) | Qual::Package(_)) {
                return Named::Class;
            }
            // On a value that may be null, an extension comes before the member.
            if tree.k(q) == K::DotQualified && matches!(self.cx.sem.type_of(recv), Ty::Class { null: Null::Nullable, .. }) && self.may_be_guarded(n) && !self.free(name, DeclKind::Prop).is_empty() {
                return Named::Unknown;
            }
            return match self.cx.sem.selector_props(recv, n) {
                Ok(v) if v.first().is_some_and(|s| s.member || v.len() == 1) => self.sig_var(n, &v[0]),
                Ok(v) if !v.is_empty() => Named::Unknown,
                Ok(_) => match self.cx.sem.qualifier(recv) {
                    Qual::Class(c) => self.entry(&c, name),
                    _ => Named::Foreign,
                },
                Err(_) => Named::Unknown,
            };
        }
        let val = self.cx.sem.resolve_value(n, f.text(n));
        if !matches!(val, Val::Local(_) | Val::Unknown(_)) && self.is_java_property(n) {
            return Named::Unknown;
        }
        match val {
            Val::Local(Local::Var(d)) => match tree.k(d) {
                K::ValueParameter if tree.parent_of(d).is_some_and(|p| tree.k(p) == K::For) => Named::Loop,
                K::ValueParameter => Named::Param,
                K::Property | K::DestructuringEntry => Named::Local(d),
                _ => Named::Unknown,
            },
            Val::Local(Local::CtorParam(p)) if has_val_or_var(f, p) => Named::Unknown,
            Val::Local(Local::CtorParam(_)) => Named::Param,
            Val::Local(Local::It(_)) => Named::It,
            Val::Local(Local::Field) => Named::FieldWord,
            Val::Local(_) => Named::Unknown,
            Val::Member(m) => self.sig_var(n, &m.sig),
            Val::NodeMember(d) => self.node_named(n, d),
            Val::Top(v) if v.len() == 1 => self.sig_var(n, &v[0]),
            Val::Top(_) => Named::Unknown,
            Val::Classifier(_) | Val::Package(_) => Named::Class,
            Val::EnumEntry(fq) => self.entry(&fq, name),
            Val::Unknown(_) => Named::Unknown,
        }
    }

    /// Whether the expression is written to: assigned, `+=`, `++`. `None` inside parentheses.
    fn is_written(&self, e: u32) -> Option<bool> {
        let f = self.f;
        let mut at = e;
        while let Some(p) = f.tree.parent_of(at) {
            match f.tree.k(p) {
                K::Parenthesized | K::Labeled | K::Annotated => at = p,
                k => {
                    let written = match k {
                        K::Binary => f.tree.first_child(p) == Some(at) && crate::sem::solve::is_assignment(f.op_kind(p)),
                        K::Prefix | K::Postfix => matches!(f.op_kind(p), T::PlusPlus | T::MinusMinus),
                        _ => false,
                    };
                    return if written && at != e { None } else { Some(written) };
                }
            }
        }
        Some(false)
    }

    /// What of a property an access goes through. goes to in the light classes.
    fn via(v: &Var, written: Option<bool>) -> Via {
        if v.odd || v.owner == Owner::Local {
            return Via::Unknown;
        }
        if v.ctor || v.constant || v.bare {
            return Via::Field;
        }
        if v.delegated {
            return Via::Nothing;
        }
        if v.private && !v.get.body && !v.set.body {
            return Via::Field;
        }
        let Some(written) = written else { return Via::Unknown };
        match (v.private, written) {
            (true, false) if v.get.body => Via::Get,
            (true, true) if v.set.body => Via::Set,
            (true, _) => Via::Unknown,
            (false, false) => Via::Get,
            (false, true) if !v.mutable => Via::Unknown,
            (false, true) if v.set.private && !v.set.body => Via::Field,
            (false, true) => Via::Set,
        }
    }

    /// `via`, for a light class that may be without the property's accessors: then it is the
    /// field.
    fn via_in(&mut self, at: At, v: &Var, written: Option<bool>) -> Via {
        match Self::via(v, written) {
            // Of a value class's own value lint resolves no use.
            _ if self.shares_field(at, v) || v.ctor && self.is_value_class_member(at) => Via::Unknown,
            // Nor of a property with an accessor that `@Deprecated` hides.
            _ if v.get.hidden || v.set.hidden => Via::Unknown,
            Via::Get | Via::Set if (v.get.renamed || v.set.renamed) && self.has_value_class(at) => Via::Unknown,
            // With one accessor renamed, lint finds the other by its name, but not of every property.
            Via::Get if v.set.renamed => Via::Unknown,
            Via::Set if v.get.renamed => Via::Unknown,
            // Nor a write past a setter that is not there, unless the property is found another way.
            Via::Field if !v.private && !v.ctor && !v.constant && !v.bare && (v.get.renamed && !v.get.synthetic || self.companion_of_interface(at, v)) => Via::Unknown,
            // `field` is another word to lint too.
            Via::Get if v.name == "field" && v.get.guards.any => Via::Unknown,
            Via::Set if v.name == "field" && v.set.guards.any => Via::Unknown,
            Via::Get if v.get.is_absent() => Via::Unknown,
            Via::Set if v.set.is_absent() => Via::Unknown,
            known @ (Via::Get | Via::Set) => match self.is_accessor_left_out(at, v, known == Via::Get) {
                Some(false) => known,
                Some(true) if Self::has_field(v) => Via::Field,
                Some(true) => Via::Nothing,
                None => Via::Unknown,
            },
            known => known,
        }
    }

    /// Whether a property's type may be a value class.
    fn has_value_class(&mut self, at: At) -> bool {
        let t = self.type_of_var(at);
        self.is_value_class(&t) != Some(false)
    }

    /// Whether a function or a property's accessors are not in the light class: one of the types
    /// it declares is a value class (one it leaves to be inferred counts only in another module's
    /// compiled classes), or the accessors are a value class's own. `None`: not known.
    fn is_left_out(&mut self, at: At) -> Option<bool> {
        if let Some(&known) = self.left_out.get(&at) {
            return known;
        }
        let (types, of_value) = match self.decl_at(at) {
            Some(id) => {
                let w = self.cx.sem.w;
                let d = w.decl(id);
                let sig = self.cx.sem.proj_sig(id);
                let named = d.kind == DeclKind::Fun && d.parent == crate::sem::stub::NONE;
                let ret = (!named && matches!(d.ret, crate::sem::stub::Hint::Text(_)) || !self.same_module(at.0)).then(|| sig.ret.clone());
                let types: Vec<Ty> = sig.params.iter().map(|p| p.ty.clone()).chain(sig.recv.clone()).chain(ret).collect();
                (types, self.is_value_class_member(at))
            }
            // Of a local class or an object literal.
            None if at.0 == self.cur => {
                let f = self.f;
                let params = f.tree.child(at.1, K::ValueParameterList).into_iter().flat_map(|l| f.tree.children(l));
                let refs: Vec<u32> = params.chain([at.1]).flat_map(|n| f.tree.children(n)).filter(|&t| f.tree.k(t) == K::TypeReference).collect();
                (refs.into_iter().map(|t| self.cx.sem.type_of_ref(t)).collect(), false)
            }
            None => (vec![Ty::Unknown], false),
        };
        let mut out = Some(of_value && !self.is_ctor_property(at));
        for t in &types {
            match self.is_value_class(t) {
                Some(true) => {
                    out = Some(true);
                    break;
                }
                Some(false) => {}
                None if out == Some(false) => out = None,
                None => {}
            }
        }
        self.left_out.insert(at, out);
        out
    }

    /// `is_left_out` for one accessor: the getter of a top-level property is there, as only
    /// parameters and receivers change a top-level function's name.
    fn is_accessor_left_out(&mut self, at: At, v: &Var, getter: bool) -> Option<bool> {
        let out = self.is_left_out(at)?;
        if !out || !getter || v.owner != Owner::File {
            return Some(out);
        }
        let recv = self.decl_at(at).and_then(|id| self.cx.sem.proj_sig(id).recv.clone());
        recv.map_or(Some(false), |t| self.is_value_class(&t))
    }

    /// Whether a member of an enum entry's class is one UAST has no method for: it has those of the
    /// light class there, and not what the compiler gives another name.
    fn is_lost_in_entry(&mut self, at: At) -> bool {
        let Owner::Class(n) = self.read(at.0, |f| owner_of(f, at.1)) else { return false };
        self.class((at.0, n)).shape == Shape::Entry && self.is_left_out(at) != Some(false)
    }

    fn is_ctor_property(&self, at: At) -> bool {
        self.read(at.0, |f| f.tree.k(at.1) == K::ValueParameter)
    }

    fn var_guards(v: &Var, via: Via) -> Guards {
        match via {
            Via::Field => v.field.clone(),
            Via::Get => v.get.guards.clone(),
            Via::Set => v.set.guards.clone(),
            Via::Nothing | Via::Unknown => Guards::default(),
        }
    }

    /// The field an accessor is of, as `getAccessedField` finds it.
    fn accessed_field(&mut self, at: At, v: &Var) -> bool {
        Self::has_field(v) && maps_back(&v.name) && !self.companion_of_interface(at, v)
    }

    fn companion_of_interface(&mut self, at: At, v: &Var) -> bool {
        let Owner::Class(n) = v.owner else { return false };
        let own = (at.0, n);
        self.class(own).shape == Shape::Companion && self.outer(own).is_none_or(|o| self.class(o).shape == Shape::Interface)
    }

    fn type_of_var(&mut self, at: At) -> Ty {
        if let Some(id) = self.decl_at(at) {
            if self.cx.sem.w.decl(id).kind != DeclKind::Prop {
                return Ty::Unknown;
            }
            let t = self.cx.sem.proj_sig(id).ret.clone();
            if !matches!(t, Ty::Unknown) {
                return t;
            }
        }
        // The declaration alone does not say it: its initializer is here to look at.
        if at.0 == self.cur { self.cx.sem.val_type(&Val::NodeMember(at.1)) } else { Ty::Unknown }
    }

    // --- a guard's text -------------------------------------------------------------------

    /// The field `name` a class itself declares, and whether it is static.
    fn own_field(&mut self, c: &C, name: &str) -> Look<(At, bool)> {
        let mut found: Vec<(At, bool)> = Vec::new();
        match c {
            C::Facade(file) => {
                let nodes: Vec<u32> = self.cx.sem.w.files[*file as usize]
                    .decls
                    .iter()
                    .filter(|d| d.parent == crate::sem::stub::NONE && d.kind == DeclKind::Prop && &*d.name == name)
                    .map(|d| d.node)
                    .collect();
                for n in nodes {
                    let var = self.var((*file, n));
                    if var.odd {
                        return Look::Unknown;
                    }
                    if Self::has_field(&var) {
                        found.push(((*file, n), true));
                    }
                }
            }
            C::Src(at) => {
                let info = self.class(*at);
                let in_class = |vars: &[(String, u32)]| vars.iter().filter(|v| v.0 == name).map(|v| (at.0, v.1)).collect::<Vec<At>>();
                let mut vars = in_class(&info.vars);
                if let Some(c) = info.companion {
                    let companion = self.class((at.0, c));
                    vars.extend(in_class(&companion.vars));
                    if companion.name.as_deref() == Some(name) {
                        found.push(((at.0, c), true));
                    }
                }
                for v in vars {
                    let var = self.var(v);
                    // An interface has its companion object's constants, and the object has them too.
                    if var.odd || info.shape == Shape::Companion && self.companion_of_interface(v, &var) && self.read(v.0, |f| f.has_modifier(v.1, Soft::Const)) {
                        return Look::Unknown;
                    }
                    if Self::has_field(&var) && self.field_class(v, &var).as_ref() == Some(c) {
                        let fixed = self.is_static(v, &var);
                        found.push((v, fixed));
                    }
                }
                found.extend(in_class(&info.entries).into_iter().map(|e| (e, true)));
                if info.shape == Shape::Object && name == "INSTANCE" {
                    found.push((*at, true));
                }
            }
            C::Lib(fq) => {
                let Some(Cls::Lib(l)) = self.cx.sem.class(fq) else { return Look::Unknown };
                let has = |l: &crate::classpath::Class| {
                    l.members.iter().any(|m| &*m.name == name && matches!(m.kind, CallableKind::JavaField | CallableKind::Prop)) || l.enum_entries.iter().any(|e| &**e == name)
                };
                // A companion object's fields are the class's.
                let companion = match &l.companion {
                    Some(c) if &**c == name => return Look::Unknown,
                    Some(c) => self.cx.sem.class(&format!("{fq}.{c}")),
                    None => None,
                };
                let missing = match (&l.companion, companion) {
                    (None, _) => !has(&l),
                    (_, Some(Cls::Lib(c))) => !has(&l) && !has(&c),
                    _ => false,
                };
                return if missing { Look::Missing } else { Look::Unknown };
            }
        }
        match found.len() {
            0 => Look::Missing,
            1 => Look::Found(found[0]),
            _ => Look::Unknown,
        }
    }

    /// `findFieldByName(name, checkBases = true)`.
    fn field(&mut self, c: &C, name: &str) -> Look<(At, bool)> {
        match self.own_field(c, name) {
            Look::Missing => {}
            known => return known,
        }
        let (supers, complete) = self.supers(c);
        for s in supers {
            match self.own_field(&s, name) {
                Look::Missing => {}
                known => return known,
            }
        }
        if complete { Look::Missing } else { Look::Unknown }
    }

    /// The methods `name` a class itself declares, and whether each is static. `None`: not known.
    /// `mangled` is set when a declaration of the name has another in the light class.
    fn own_methods(&mut self, c: &C, name: &str, mangled: &mut bool) -> Option<Vec<(Method, bool)>> {
        let mut out = Vec::new();
        let mut funs: Vec<(At, bool)> = Vec::new();
        let mut vars: Vec<(At, bool)> = Vec::new();
        // The constructors are methods of the class's name.
        if !matches!(c, C::Facade(_)) && self.class_name(c)?.is_some_and(|n| n == name || n == "Any" && name == "Object") {
            return None;
        }
        match c {
            C::Facade(file) => {
                for d in self.cx.sem.w.files[*file as usize].decls.iter().filter(|d| d.parent == crate::sem::stub::NONE) {
                    match d.kind {
                        DeclKind::Fun => funs.push(((*file, d.node), true)),
                        DeclKind::Prop => vars.push(((*file, d.node), true)),
                        _ => {}
                    }
                }
            }
            C::Src(at) => {
                let info = self.class(*at);
                // The compiler makes them.
                let made = matches!(name, "toString" | "hashCode" | "equals" | "copy") || name.starts_with("component");
                if made && self.read(at.0, |f| f.has_modifier(at.1, Soft::Data) || f.has_modifier(at.1, Soft::Value) || f.has_modifier(at.1, Soft::Inline)) {
                    return None;
                }
                funs.extend(info.funs.iter().map(|x| ((at.0, x.1), false)));
                vars.extend(info.vars.iter().map(|x| ((at.0, x.1), false)));
                if let Some(c) = info.companion {
                    let companion = self.class((at.0, c));
                    for x in &companion.funs {
                        if self.fun((at.0, x.1)).jvm_static {
                            funs.push(((at.0, x.1), true));
                        }
                    }
                    for x in &companion.vars {
                        if self.var((at.0, x.1)).jvm_static {
                            vars.push(((at.0, x.1), true));
                        }
                    }
                }
            }
            C::Lib(fq) => {
                // The Java class of a mapped type has other methods.
                if fq.starts_with("kotlin.") && &**fq != "kotlin.Any" {
                    return None;
                }
                let Some(Cls::Lib(l)) = self.cx.sem.class(fq) else { return None };
                let any = |m: &crate::classpath::Callable| match m.kind {
                    CallableKind::Fun => &*m.name == name,
                    CallableKind::Prop => getter_name(&m.name) == name || setter_name(&m.name) == name,
                    _ => false,
                };
                if &**fq == "kotlin.Any" && matches!(name, "hashCode" | "toString") {
                    return Some(vec![(Method::Lib(name.to_string()), false)]);
                }
                // A Kotlin function's name in the class file is not kept (`@JvmName`).
                return (l.origin != crate::classpath::Origin::Kotlin && !l.members.iter().any(any)).then(Vec::new);
            }
        }
        for (at, fixed) in funs {
            let fun = self.fun(at);
            match &fun.jvm {
                Some(n) if n != name => {}
                Some(_) if fun.mangled => *mangled = true,
                Some(_) if !fun.renamed && self.is_left_out(at)? => {
                    // Those without the parameter are there.
                    if fun.loose {
                        return None;
                    }
                }
                Some(_) if !fun.loose => out.push((Method::Fun(at), fixed || fun.jvm_static)),
                _ => return None,
            }
        }
        for (at, fixed) in vars {
            let v = self.var(at);
            if v.bare || v.constant {
                continue;
            }
            let get = (&v.get, Method::Get(at), !v.private || v.get.body || v.delegated);
            let set = (&v.set, Method::Set(at), v.mutable && (!v.private && !v.set.private || v.set.body || v.delegated));
            for (a, m, exists) in [get, set] {
                if !exists || self.accessor_name(&m, a).is_some_and(|n| n != name) {
                    continue;
                }
                if v.odd || a.renamed && a.jvm.is_none() {
                    return None;
                }
                if a.mangled {
                    *mangled = true;
                } else if a.renamed || !self.is_accessor_left_out(at, &v, matches!(m, Method::Get(_)))? {
                    out.push((m, fixed || v.jvm_static));
                }
            }
        }
        Some(out)
    }

    fn delegates(&mut self, c: &C) -> bool {
        matches!(c, C::Src(at) if self.class(*at).delegates)
    }

    /// `findMethodsByName(name, checkBases = true)`. `None`: not known, or a method and one it
    /// overrides.
    fn methods(&mut self, c: &C, name: &str) -> Option<Vec<(Method, bool)>> {
        let mut mangled = false;
        let mut out = self.own_methods(c, name, &mut mangled)?;
        let (supers, complete) = self.supers(c);
        let mut delegates = self.delegates(c);
        for s in supers {
            let more = self.own_methods(&s, name, &mut mangled)?;
            if !out.is_empty() && !more.is_empty() {
                return None;
            }
            out.extend(more);
            delegates |= self.delegates(&s);
        }
        // Then the class may have a method of its own for the interface's.
        if delegates && !out.is_empty() {
            return None;
        }
        // `java.lang.Object` has them, whether the standard library is there or not, and whether the
        // class has one of its own or not.
        if !matches!(out[..], [(Method::Lib(_), _)]) && matches!(name, "equals" | "hashCode" | "toString" | "getClass" | "notify" | "notifyAll" | "wait" | "finalize" | "clone") {
            return None;
        }
        // What overrides an internal member is internal without saying so.
        (complete && !(mangled && !out.is_empty())).then_some(out)
    }

    /// The class around a class for a name's lookup, and whether only its static members count
    /// from there on.
    fn step_out(&mut self, c: &C, fixed: &mut bool) -> Look<C> {
        let C::Src(at) = c else { return Look::Missing };
        let info = self.class(*at);
        match info.shape {
            Shape::Entry => Look::Unknown,
            Shape::Anonymous => info.around.map_or(Look::Unknown, |n| Look::Found(C::Src((at.0, n)))),
            _ => {
                *fixed |= !info.inner;
                self.outer(*at).map_or(Look::Missing, |o| Look::Found(C::Src(o)))
            }
        }
    }

    fn field_outward(&mut self, c: &C, name: &str) -> Look<(At, bool)> {
        let (mut c, mut fixed) = (c.clone(), false);
        loop {
            match self.field(&c, name) {
                Look::Found(x) if !fixed || x.1 => return Look::Found(x),
                Look::Unknown => return Look::Unknown,
                _ => {}
            }
            match self.step_out(&c, &mut fixed) {
                Look::Found(o) => c = o,
                Look::Missing => return Look::Missing,
                Look::Unknown => return Look::Unknown,
            }
        }
    }

    fn method_outward(&mut self, c: &C, name: &str) -> Look<Method> {
        let (mut c, mut fixed) = (c.clone(), false);
        loop {
            let Some(mut found) = self.methods(&c, name) else { return Look::Unknown };
            found.retain(|m| !fixed || m.1);
            match found.len() {
                0 => {}
                1 => return Look::Found(found.remove(0).0),
                // One of several is not chosen.
                _ => return Look::Missing,
            }
            match self.step_out(&c, &mut fixed) {
                Look::Found(o) => c = o,
                Look::Missing => return Look::Missing,
                Look::Unknown => return Look::Unknown,
            }
        }
    }

    /// `findClassInOuterClasses`: a class or one of those whose instance it is in.
    fn class_outward(&mut self, c: &C, name: &str) -> Look<C> {
        let mut c = c.clone();
        loop {
            match self.class_name(&c) {
                Some(Some(n)) if n == name => return Look::Found(c),
                None => return Look::Unknown,
                _ => {}
            }
            let C::Src(at) = c else { return Look::Missing };
            let info = self.class(at);
            c = match info.shape {
                Shape::Entry => return Look::Unknown,
                Shape::Anonymous => match info.around {
                    Some(n) => C::Src((at.0, n)),
                    None => return Look::Unknown,
                },
                _ if info.inner => match self.outer(at) {
                    Some(o) => C::Src(o),
                    None => return Look::Missing,
                },
                _ => return Look::Missing,
            };
        }
    }

    /// `resolveClassSymbolInPackage` (in the package of the file being looked at, not the
    /// guard's), else `findClassInOuterClasses`.
    fn class_symbol(&mut self, c: &C, name: &str) -> Look<C> {
        let package = self.cx.sem.fs.package.clone();
        if !package.is_empty() && !name.is_empty() {
            let fq = format!("{package}.{name}");
            if let Some(c) = self.class_of(&ty::cls(&fq)) {
                return Look::Found(c);
            }
            if self.cx.sem.w.is_ambiguous(&fq) {
                return Look::Unknown;
            }
            let file = &self.cx.sem.w.files[self.cur as usize];
            if name == facade_simple_name(self.f) && file.decls.iter().any(|d| d.parent == crate::sem::stub::NONE && matches!(d.kind, DeclKind::Fun | DeclKind::Prop)) {
                return if self.is_part(self.cur) { Look::Unknown } else { Look::Found(C::Facade(self.cur)) };
            }
        }
        match self.class_outward(c, name) {
            // It can be a Java class of the package, or another file's.
            Look::Missing if name.starts_with(|c: char| c.is_uppercase()) && name != "Companion" => {
                if !package.is_empty() && self.is_class_elsewhere(name) && !self.is_facade(&package, name) {
                    self.absent = Some(format!("{package}.{name}"));
                }
                Look::Unknown
            }
            known => known,
        }
    }

    /// Whether the file knows a class of the name that is in another package: that one is meant,
    /// and not one of this package that nothing here shows (a generated one).
    fn is_class_elsewhere(&mut self, name: &str) -> bool {
        let sem = &mut *self.cx.sem;
        sem.fs.imports.iter().any(|i| !i.star && &*i.name == name)
            || ["kotlin", "java.lang"].iter().any(|p| sem.class(&format!("{p}.{name}")).is_some())
            || sem.w.files.iter().any(|fs| fs.decls.iter().any(|d| d.kind.is_classifier() && &*d.name == name))
    }

    /// Whether a file of the package compiles to a class of the name (`@file:JvmName`).
    fn is_facade(&self, package: &str, name: &str) -> bool {
        let files = &self.cx.sem.w.files;
        (0..files.len()).any(|i| {
            let has = |d: &crate::sem::stub::Decl| d.parent == crate::sem::stub::NONE && matches!(d.kind, DeclKind::Fun | DeclKind::Prop);
            *files[i].package == *package && files[i].decls.iter().any(has) && self.read(i as u32, facade_simple_name) == name
        })
    }

    /// `createGuardedByExprFromString`: what a guard on a member of `c` names, used behind `q`.
    fn guard(&mut self, text: &str, c: &C, member: &Member, q: Q) -> Look<Expr> {
        let found = |kind| Look::Found(Expr { kind, q: q.clone() });
        let tokens: Vec<&str> = text.split('.').collect();
        let (first, last) = (tokens[0], tokens[tokens.len() - 1]);
        if text == "itself" {
            return found(Kind::Itself(member.clone()));
        }
        if last == "this" {
            let target = if tokens.len() > 1 { self.class_outward(c, first) } else { Look::Found(c.clone()) };
            return match target {
                Look::Found(t) => found(Kind::This(t)),
                Look::Missing => Look::Missing,
                Look::Unknown => Look::Unknown,
            };
        }
        if last == "class" {
            if tokens.len() != 2 {
                return Look::Missing;
            }
            return match self.class_symbol(c, first) {
                Look::Found(t) => found(Kind::Class(t)),
                Look::Missing => Look::Missing,
                Look::Unknown => Look::Unknown,
            };
        }
        let method = last.strip_suffix("()");
        let instance = tokens.contains(&"this");
        if tokens.len() > 1 && !instance || tokens.len() > 2 {
            let target = if instance { self.class_outward(c, first) } else { self.class_symbol(c, first) };
            let target = match target {
                Look::Found(t) => t,
                Look::Missing => return Look::Missing,
                Look::Unknown => return Look::Unknown,
            };
            if let Some(name) = method {
                let Some(mut all) = self.methods(&target, name) else { return Look::Unknown };
                if instance {
                    all.retain(|m| !m.1);
                } else if let C::Src(at) = &target {
                    // Of the class an annotation is in, unless its package has it by the name, lint
                    // does not look at the companion object when it validates the guard.
                    let own = self.validating && target == *c && *self.class(*at).fq != *format!("{}.{first}", self.cx.sem.fs.package);
                    if let Some(n) = self.class(*at).companion.filter(|_| !own) {
                        let Some(more) = self.methods(&C::Src((at.0, n)), name) else { return Look::Unknown };
                        if more.iter().any(|m| matches!(m.0, Method::Lib(_))) {
                            return Look::Unknown;
                        }
                        all.extend(more);
                    }
                }
                return if all.len() == 1 { found(self.method_kind(all.remove(0).0)) } else { Look::Missing };
            }
            return match self.field(&target, last) {
                Look::Found((_, true)) if instance => Look::Missing,
                Look::Found((at, fixed)) => found(Kind::Field(at, fixed)),
                Look::Missing => Look::Missing,
                Look::Unknown => Look::Unknown,
            };
        }
        if let Some(name) = method {
            return match self.method_outward(c, name) {
                Look::Found(m) => found(self.method_kind(m)),
                Look::Missing => Look::Missing,
                Look::Unknown => Look::Unknown,
            };
        }
        match self.field_outward(c, last) {
            Look::Found((at, fixed)) => found(Kind::Field(at, fixed)),
            Look::Missing => Look::Missing,
            Look::Unknown => Look::Unknown,
        }
    }

    fn method_kind(&mut self, m: Method) -> Kind {
        let companion = match self.method_class(&m) {
            Some(C::Src(at)) => self.class(at).shape == Shape::Companion,
            _ => false,
        };
        Kind::Method(m, companion)
    }

    fn method_class(&mut self, m: &Method) -> Option<C> {
        match m {
            Method::Fun(at) => {
                let owner = self.fun(*at).owner;
                self.owner_class(at.0, owner)
            }
            Method::Get(at) | Method::Set(at) => {
                let owner = self.var(*at).owner;
                self.owner_class(at.0, owner)
            }
            Method::Lib(_) => Some(C::Lib("java.lang.Object".into())),
        }
    }

    fn method_name(&mut self, m: &Method) -> Option<String> {
        Some(match m {
            // The module's name is in an internal member's.
            // UAST gives one that no light class shows its own name.
            Method::Fun(at) => self.fun(*at).jvm.clone().filter(|_| !self.fun(*at).mangled && !(self.fun(*at).renamed && self.fun(*at).odd))?,
            Method::Get(at) => {
                let v = self.var(*at);
                self.accessor_name(m, &v.get).filter(|_| !v.get.mangled)?
            }
            Method::Set(at) => {
                let v = self.var(*at);
                self.accessor_name(m, &v.set).filter(|_| !v.set.mangled)?
            }
            Method::Lib(n) => n.clone(),
        })
    }

    /// The JVM name of the accessor `a` that `m` is; `None`: not known, or no accessor.
    fn accessor_name(&mut self, m: &Method, a: &Accessor) -> Option<String> {
        if a.renamed {
            return a.jvm.clone();
        }
        match m {
            Method::Get(at) => Some(getter_name(&self.var(*at).name)),
            Method::Set(at) => Some(setter_name(&self.var(*at).name)),
            _ => None,
        }
    }

    /// `className.selector` of a guard, for a message.
    fn guard_text(&mut self, e: &Expr) -> Option<String> {
        let of_method = |g: &mut Self, m: &Method| {
            let c = g.method_class(m)?;
            Some((c, format!("{}()", g.method_name(m)?)))
        };
        let (class, selector) = match &e.kind {
            Kind::This(c) => (c.clone(), "this".to_string()),
            Kind::Class(c) => (c.clone(), "class".to_string()),
            Kind::Field(at, _) | Kind::Itself(Member::Field(at)) => {
                let v = self.var(*at);
                if v.constant && self.class(*at).shape == Shape::Object {
                    (C::Src(*at), "INSTANCE".to_string())
                } else {
                    (self.field_class(*at, &v)?, v.name.clone())
                }
            }
            Kind::Method(m, companion) => {
                let (c, s) = of_method(self, m)?;
                match (&c, companion) {
                    (C::Src(at), true) => (C::Src(self.outer(*at)?), s),
                    _ => (c, s),
                }
            }
            Kind::Itself(Member::Method(m)) => of_method(self, m)?,
            Kind::Value(_) | Kind::Foreign => return None,
        };
        Some(match self.class_name(&class)? {
            Some(c) => format!("{c}.{selector}"),
            None => selector,
        })
    }

    /// The type a guard's lock is of when lint does not check such locks; `None`: not known.
    fn unsupported(&mut self, e: &Expr) -> Option<Option<&'static str>> {
        let (t, of) = match &e.kind {
            Kind::This(c) | Kind::Class(c) => return self.unsupported_class(c),
            Kind::Field(at, _) | Kind::Itself(Member::Field(at)) => {
                if self.var(*at).constant {
                    // An object is its own class, an enum entry's type is the enum.
                    let own = if self.class(*at).shape == Shape::Entry { self.class(*at).around.map(|n| (at.0, n))? } else { *at };
                    return self.unsupported_class(&C::Src(own));
                }
                (self.type_of_var(*at), *at)
            }
            Kind::Method(m, _) | Kind::Itself(Member::Method(m)) => match m {
                Method::Fun(at) => {
                    let t = self.decl_at(*at).map_or(Ty::Unknown, |id| self.cx.sem.proj_sig(id).ret.clone());
                    // The node is one of its own file.
                    let body = if at.0 == self.cur && matches!(t, Ty::Unknown) { psi::body_expression(self.f, at.1) } else { None };
                    let t = body.map_or(t, |e| self.cx.sem.type_of(e));
                    (t, *at)
                }
                Method::Get(at) => (self.type_of_var(*at), *at),
                Method::Set(_) | Method::Lib(_) => return Some(None),
            },
            _ => return Some(None),
        };
        let fq = match &t {
            Ty::Class { fq, .. } => fq.clone(),
            Ty::Param { name, .. } => {
                for bound in self.bounds(of, name)? {
                    if let Some(message) = self.unsupported_type(ty::fq_of(&bound)?)? {
                        return Some(Some(message));
                    }
                }
                return Some(None);
            }
            Ty::Unknown => return None,
        };
        self.unsupported_type(&fq)
    }

    fn unsupported_type(&mut self, fq: &str) -> Option<Option<&'static str>> {
        for (lock, message) in UNSUPPORTED {
            if self.is_a(fq, lock)? {
                return Some(Some(message));
            }
        }
        Some(None)
    }

    fn unsupported_class(&mut self, c: &C) -> Option<Option<&'static str>> {
        let (supers, complete) = self.supers(c);
        for (lock, message) in UNSUPPORTED {
            let is = |c: &C| matches!(c, C::Lib(fq) if &**fq == *lock);
            if is(c) || supers.iter().any(is) {
                return Some(Some(message));
            }
        }
        complete.then_some(None)
    }

    /// The upper bounds of the type parameter `name` that a declaration's type is.
    fn bounds(&mut self, of: At, name: &str) -> Option<Vec<Ty>> {
        let mut id = self.decl_at(of)?;
        let w = self.cx.sem.w;
        while !w.decl(id).type_params.iter().any(|p| &**p == name) {
            id.1 = w.decl(id).parent;
            if id.1 == crate::sem::stub::NONE {
                return None;
            }
        }
        let ctx = self.cx.sem.decl_ctx(id, true);
        Some(w.decl(id).type_param_bounds.iter().filter(|b| &*b.0 == name).map(|b| self.cx.sem.resolve_text(&b.1, &ctx)).collect())
    }

    // --- locks ----------------------------------------------------------------------------

    /// `trimTrivialThisExpr`.
    fn trim(&mut self, e: u32) -> Q {
        let f = self.f;
        let tree = f.tree;
        let (mut first, mut last) = (e, None);
        while matches!(tree.k(first), K::DotQualified | K::SafeQualified) {
            last = tree.last_child(first);
            let Some(r) = tree.first_child(first) else { return Q::Unsure };
            first = r;
        }
        let text = |n: u32| Q::Text(f.text_str(n).to_string(), n);
        if tree.k(first) != K::This {
            return text(e);
        }
        // As lint has it: of `this.a.b` only `a` is left.
        let trimmed = last.map_or(Q::None, text);
        match tree.child(first, K::LabelQualifier) {
            None => trimmed,
            Some(l) => {
                let label = f.text_str(l).trim_start_matches('@').trim_matches('`');
                match self.scope_is(e, first, label) {
                    Some(true) => trimmed,
                    Some(false) => text(e),
                    None => Q::Unsure,
                }
            }
        }
    }

    /// Whether the innermost scope with a receiver of `this`'s type is called `label`
    /// (`getCurrentLambdaScopeName`).
    fn scope_is(&mut self, e: u32, this: u32, label: &str) -> Option<bool> {
        let f = self.f;
        let tree = f.tree;
        let want = self.this_class(this)?;
        let mut p = tree.parent_of(e);
        while let Some(x) = p {
            p = tree.parent_of(x);
            match tree.k(x) {
                K::Lambda => {
                    let sig = self.cx.sem.lambda_sig(x);
                    if !sig.known {
                        return None;
                    }
                    let Some(recv) = &sig.recv else { continue };
                    let recv = self.class_of(recv)?;
                    if self.inherits(&want, &recv)? {
                        return self.lambda_name(x).map(|n| n == label);
                    }
                }
                K::Fun => {
                    let Some(r) = psi::receiver_type(f, x) else { continue };
                    if owner_of(f, x) == Owner::Local {
                        return None;
                    }
                    let t = self.cx.sem.type_of_ref(r);
                    if self.class_of(&t)? == want {
                        let plain = matches!(&t, Ty::Class { args, .. } if args.is_empty());
                        return if plain { f.name(x).map(|n| n == label.as_bytes()) } else { None };
                    }
                }
                K::Property if psi::receiver_type(f, x).is_some() => return None,
                _ if is_class_like(f, x) && want == C::Src((self.cur, x)) => return Some(self.class((self.cur, x)).name.as_deref() == Some(label)),
                _ => {}
            }
        }
        Some(false)
    }

    /// `getLambdaScopeLabel`: a lambda's label, else the name of the function it is passed to.
    fn lambda_name(&self, lambda: u32) -> Option<&'a str> {
        let f = self.f;
        let p = f.tree.parent_of(lambda)?;
        match f.tree.k(p) {
            K::Labeled => f.text_str(p).split('@').next().map(|l| l.trim_matches('`')),
            K::LambdaArgument | K::ValueArgument => {
                let mut call = f.tree.parent_of(p)?;
                if f.tree.k(call) == K::ValueArgumentList {
                    call = f.tree.parent_of(call)?;
                }
                let callee = f.tree.first_child(call).filter(|&c| f.tree.k(call) == K::Call && f.tree.k(c) == K::NameRef)?;
                Some(name_of(f, callee))
            }
            _ => None,
        }
    }

    /// `isFinalLock` of an expression a lock stands behind.
    fn is_final(&mut self, e: u32) -> Option<bool> {
        let f = self.f;
        match f.tree.k(e) {
            K::This | K::Call | K::ArrayAccess | K::Super => Some(true),
            K::ClassLiteral => Some(false),
            K::DotQualified | K::SafeQualified => {
                let (r, s) = (f.tree.first_child(e)?, f.tree.last_child(e)?);
                if self.is_final(s)? { self.is_final(r) } else { Some(false) }
            }
            K::NameRef => match self.named(e) {
                Named::Var(at) if !self.same_module(at.0) => None,
                Named::Var(at) => {
                    let v = self.var(at);
                    match self.via_in(at, &v, Some(false)) {
                        Via::Field => Some(!v.mutable),
                        Via::Get | Via::Nothing => Some(true),
                        Via::Set | Via::Unknown => None,
                    }
                }
                Named::Local(d) => Some(f.tree.k(d) == K::Property && f.own_token(d, T::Var).is_none()),
                Named::Param | Named::Loop | Named::It | Named::Class => Some(true),
                Named::FieldWord | Named::Foreign | Named::Unknown => None,
            },
            _ => None,
        }
    }

    /// `lockIsFinal`.
    fn lock_is_final(&mut self, l: &Expr) -> Option<bool> {
        if let Kind::Field(at, _) = &l.kind {
            let v = self.var(*at);
            if v.mutable || v.lateinit {
                return Some(false);
            }
        }
        match (&l.kind, &l.q) {
            (Kind::Class(_) | Kind::Itself(_), _) | (_, Q::None) => Some(true),
            (_, Q::Unsure) => None,
            (kind, Q::Text(_, n)) => {
                let library = matches!(kind, Kind::Foreign);
                self.is_final(*n).filter(|f| !f || !library)
            }
        }
    }

    fn field_lock(&mut self, at: At, q: Q) -> Look<Expr> {
        let v = self.var(at);
        if v.field.unknown {
            return Look::Unknown;
        }
        if v.field.values.iter().any(|g| &**g == "itself") {
            return Look::Found(Expr { kind: Kind::Itself(Member::Field(at)), q });
        }
        let fixed = self.is_static(at, &v);
        Look::Found(Expr { kind: Kind::Field(at, fixed), q })
    }

    /// `createLockRefFromSyncParam`, for a name, a qualified expression or a call.
    fn lock(&mut self, e: u32) -> Look<Expr> {
        let f = self.f;
        let tree = f.tree;
        let (sel, recv) = match tree.k(e) {
            K::DotQualified | K::SafeQualified => match (tree.last_child(e), tree.first_child(e)) {
                (Some(s), Some(r)) if s != r => (s, Some(r)),
                _ => return Look::Unknown,
            },
            _ => (e, None),
        };
        match tree.k(sel) {
            K::NameRef => {}
            K::Call => return self.call_lock(sel, recv),
            _ => return Look::Unknown,
        }
        let q = |g: &mut Self| recv.map_or(Q::None, |r| g.trim(r));
        match (f.text(sel), recv) {
            // The project's own of the name.
            (name @ (b"java" | b"javaClass" | b"javaObjectType" | b"javaPrimitiveType"), _) if self.is_named_by_project(sel, name) => {}
            (b"java", Some(r)) if tree.k(r) == K::ClassLiteral => return self.class_literal(r),
            (b"java" | b"javaClass", _) => return Look::Missing,
            (b"javaObjectType" | b"javaPrimitiveType", Some(_)) => return Look::Found(Expr { kind: Kind::Foreign, q: q(self) }),
            _ => {}
        }
        match self.named(sel) {
            // Its getter to lint, most often, which is not the field a guard names.
            Named::Var(at) if !self.same_module(at.0) || self.may_be_cast(sel, at) => Look::Unknown,
            Named::Var(at) => {
                let v = self.var(at);
                match self.via_in(at, &v, Some(false)) {
                    Via::Field => {
                        let q = q(self);
                        self.field_lock(at, q)
                    }
                    // By the getter's name lint finds the field.
                    Via::Get if v.get.renamed => Look::Unknown,
                    Via::Get if self.accessed_field(at, &v) => {
                        let q = q(self);
                        self.field_lock(at, q)
                    }
                    Via::Get | Via::Nothing => Look::Missing,
                    Via::Set | Via::Unknown => Look::Unknown,
                }
            }
            Named::Local(_) | Named::Param | Named::It => {
                let t = self.cx.sem.type_of(e);
                match self.has_class(&t) {
                    Some(true) => {
                        let c = self.class_of(&t);
                        Look::Found(Expr { kind: Kind::Value(c), q: self.trim(e) })
                    }
                    Some(false) => Look::Missing,
                    None => Look::Unknown,
                }
            }
            Named::Loop | Named::Class => Look::Missing,
            Named::Foreign => Look::Found(Expr { kind: Kind::Foreign, q: self.trim(e) }),
            Named::FieldWord | Named::Unknown => Look::Unknown,
        }
    }

    /// Whether a name is, or can be, of a variable of the project's own.
    fn is_named_by_project(&mut self, n: u32, name: &[u8]) -> bool {
        match self.named(n) {
            Named::Class | Named::Foreign => false,
            Named::Unknown => self.cx.sem.w.files.iter().any(|fs| fs.decls.iter().any(|d| d.name.as_bytes() == name && d.kind == DeclKind::Prop)),
            _ => true,
        }
    }

    /// Whether a variable's type is one of a class to Java, and not a primitive or an array.
    /// `None`: not known.
    fn has_class(&mut self, t: &Ty) -> Option<bool> {
        let Ty::Class { fq, null, .. } = t else { return matches!(t, Ty::Param { .. }).then_some(true) };
        let name = fq.strip_prefix("kotlin.").unwrap_or("");
        let primitive = matches!(name, "Boolean" | "Byte" | "Short" | "Int" | "Long" | "Char" | "Float" | "Double");
        if name.ends_with("Array") && !name.contains('.') || primitive && *null == Null::NotNull {
            return Some(false);
        }
        if ty::is_fn_class(fq) {
            return Some(true);
        }
        if primitive && *null == Null::Platform || matches!(self.cx.sem.class(fq)?, Cls::Lib(l) if l.flags & crate::classpath::class_flags::VALUE != 0) {
            return None;
        }
        Some(true)
    }

    fn call_lock(&mut self, call: u32, recv: Option<u32>) -> Look<Expr> {
        if self.for_callees(call, |_, s| Some(s.kind == SigKind::Ctor)) == Some(true) {
            return Look::Missing;
        }
        let Some(sig) = self.called(call) else { return Look::Unknown };
        let q = recv.map_or(Q::None, |r| self.trim(r));
        match sig.decl {
            Some(id) => {
                let kind = self.method_kind(Method::Fun(self.at_decl(id)));
                Look::Found(Expr { kind, q })
            }
            // `List.get` and the like are no methods lint finds.
            None if sig.member && sig.owner.starts_with("kotlin.") => Look::Unknown,
            None => Look::Found(Expr { kind: Kind::Foreign, q }),
        }
    }

    /// `X::class.java`.
    fn class_literal(&mut self, lit: u32) -> Look<Expr> {
        let Some(e) = self.f.tree.first_child(lit) else { return Look::Unknown };
        let c = if self.f.tree.k(e) == K::This {
            self.this_class(e)
        } else {
            match self.cx.sem.qualifier(e) {
                Qual::Class(c) => self.class_of(&ty::cls(&c)),
                _ => None,
            }
        };
        c.map_or(Look::Unknown, |c| Look::Found(Expr { kind: Kind::Class(c), q: Q::None }))
    }

    /// The lock of `lock.withLock { }`, `lock.lock()`, `lock.unlock()` (`createLockRefFromUCallExpr`),
    /// and the report that there is none.
    fn receiver_lock(&mut self, call: u32, report: bool, out: &mut Sink) -> Look<Expr> {
        let tree = self.f.tree;
        let found = match self.qualified(call) {
            None => Look::Missing,
            Some((_, r)) => match tree.k(r) {
                K::NameRef | K::DotQualified | K::SafeQualified => self.lock(r),
                K::This | K::Call | K::Parenthesized | K::Postfix => Look::Missing,
                // An element of an array or of a Kotlin collection resolves to no method.
                K::ArrayAccess => {
                    let t = tree.first_child(r).map_or(Ty::Unknown, |c| self.cx.sem.type_of(c));
                    match ty::fq_of(&t) {
                        Some("kotlin.Array" | "kotlin.collections.List" | "kotlin.collections.MutableList" | "kotlin.collections.Map" | "kotlin.collections.MutableMap") => Look::Missing,
                        _ => Look::Unknown,
                    }
                }
                _ => Look::Unknown,
            },
        };
        if report && matches!(found, Look::Missing) {
            self.report(self.whole(call), format!("Could not resolve lock for the expression {}", self.f.text_str(call)), out);
        }
        found
    }

    /// Whether holding `l` is holding what `g` names; `None`: not known.
    fn fulfils(&mut self, g: &Expr, l: &Expr) -> Option<bool> {
        match (&g.kind, &l.kind) {
            // Two that nothing stands before fit either way round (`isJavaLexicalThis`).
            (Kind::This(want), Kind::This(have)) if matches!((&g.q, &l.q), (Q::None, Q::None)) => self.related(have, want),
            (Kind::This(want), Kind::This(have)) => match g.q.same(&l.q) {
                Some(false) => Some(false),
                same => self.inherits(have, want).and_then(|i| if i { same } else { Some(false) }),
            },
            (Kind::This(want), Kind::Value(have)) => match g.q.same(&l.q) {
                Some(false) => Some(false),
                same => match have {
                    Some(have) => self.inherits(have, want).and_then(|i| if i { same } else { Some(false) }),
                    None => None,
                },
            },
            // A field that is the guarded member's own object: `synchronized(o.f) { o.f.x }`.
            (Kind::This(want), Kind::Field(at, _)) => {
                let name = self.var(*at).name.clone();
                let whole = match &l.q {
                    Q::None => Q::Text(name, 0),
                    Q::Text(t, _) => Q::Text(format!("{t}.{name}"), 0),
                    Q::Unsure => Q::Unsure,
                };
                match g.q.same(&whole) {
                    Some(false) => Some(false),
                    same => {
                        let t = self.type_of_var(*at);
                        let have = self.class_of(&t)?;
                        self.inherits(&have, want).and_then(|i| if i { same } else { Some(false) })
                    }
                }
            }
            (Kind::This(_), Kind::Foreign) => if matches!(g.q, Q::None) { Some(false) } else { None },
            (Kind::Class(want), Kind::Class(have)) => self.related(have, want),
            (Kind::Field(a, fixed), Kind::Field(b, _)) => {
                if a != b {
                    Some(false)
                } else if *fixed {
                    Some(true)
                } else {
                    g.q.same(&l.q)
                }
            }
            (Kind::Itself(m), Kind::Field(b, _)) => Some(*m == Member::Field(*b)),
            (Kind::Itself(m), Kind::Method(b, _)) => Some(*m == Member::Method(b.clone())),
            (Kind::Itself(m), Kind::Itself(b)) => Some(m == b),
            (Kind::Method(a, companion), Kind::Method(b, _)) => {
                if a != b {
                    Some(false)
                } else if *companion {
                    Some(true)
                } else {
                    g.q.same(&l.q)
                }
            }
            (Kind::Method(Method::Lib(_), _) | Kind::Itself(Member::Method(_)), Kind::Foreign) => None,
            _ => Some(false),
        }
    }

    /// Whether one of two classes inherits from the other.
    fn related(&mut self, a: &C, b: &C) -> Option<bool> {
        match (self.inherits(a, b), self.inherits(b, a)) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        }
    }

    /// Whether two locks are equal as lint's sets compare them.
    fn same_lock(&self, a: &Expr, b: &Expr) -> Option<bool> {
        let same = match (&a.kind, &b.kind) {
            (Kind::This(x), Kind::This(y)) | (Kind::Class(x), Kind::Class(y)) => same_class(x, y),
            (Kind::This(x), Kind::Value(y)) | (Kind::Value(y), Kind::This(x)) => match y {
                Some(y) => same_class(x, y),
                None => return a.q.same(&b.q).filter(|s| !s),
            },
            (Kind::Value(x), Kind::Value(y)) => match (x, y) {
                (Some(x), Some(y)) => same_class(x, y),
                _ => return a.q.same(&b.q).filter(|s| !s),
            },
            (Kind::Field(x, _), Kind::Field(y, _)) => x == y,
            (Kind::Method(x, _), Kind::Method(y, _)) => x == y,
            (Kind::Itself(x), Kind::Itself(y)) => x == y,
            (Kind::Foreign, Kind::Foreign) => return a.q.same(&b.q).filter(|s| !s),
            _ => false,
        };
        if same { a.q.same(&b.q) } else { Some(false) }
    }

    // --- the declarations' own guards -----------------------------------------------------

    fn report(&self, n: u32, message: String, out: &mut Sink) {
        out.report(&GUARDED_BY, n, self.f.span(n).0, message);
    }

    /// `visitField`, `visitMethod` and `visitParameter`: what is wrong with a guard itself, and
    /// the accesses the default accessors of a guarded field are.
    fn declarations(&mut self, out: &mut Sink) {
        let f = self.f;
        let tree = f.tree;
        let mut seen: FxSet<u32> = FxSet::default();
        for a in 0..tree.len() {
            if tree.k(a) != K::AnnotationEntry {
                continue;
            }
            // Of a declaration or of an accessor: the declaration is asked for as a whole.
            let Some(m) = tree.ancestor(a, &[K::ModifierList]) else { continue };
            let Some(mut d) = tree.parent_of(m) else { continue };
            if tree.k(d) == K::PropertyAccessor {
                d = tree.parent_of(d).unwrap_or(d);
            }
            if !seen.insert(d) || owner_of(f, d) == Owner::Local || self.is_in_lost(d) {
                continue;
            }
            match tree.k(d) {
                K::Fun => self.guarded_fun(d, out),
                K::Property => self.guarded_property(d, out),
                K::ValueParameter if has_val_or_var(f, d) => self.guarded_parameter(d, out),
                _ => {}
            }
        }
    }

    /// `validateGuardAnnotations` for the guards of one light element: `c` is its class, and
    /// `in_companion` that of the companion object the declaration is in, when `c` is not that.
    fn validate(&mut self, guards: &Guards, c: &C, member: &Member, in_companion: bool, n: u32, off: u32, out: &mut Sink) {
        for text in &guards.values {
            if in_companion {
                if let Some(Some(class)) = self.class_name(c) {
                    self.crashed |= is_fatal(guards);
                    if &**text == "this" || &**text == "Companion.this" || text.ends_with(".Companion.this") {
                        out.report(
                            &GUARDED_BY,
                            n,
                            off,
                            format!("GuardedBy annotations are not allowed to reference companion objects. Instead of '{text}', use '{class}.class' to guard on the class reference."),
                        );
                    } else if text.ends_with(".this") {
                        out.report(
                            &GUARDED_BY,
                            n,
                            off,
                            format!("GuardedBy annotations inside companion objects are not allowed to reference enclosing `this` class instance, as it would allow multiple instances of the class to be used as locks for the same member. Instead of '{text}', use '{class}.class' to guard on the class reference."),
                        );
                    }
                }
            }
            self.absent = None;
            self.validating = true;
            let guard = self.guard(text, c, member, Q::None);
            self.validating = false;
            match guard {
                Look::Missing => out.report(&GUARDED_BY, n, off, unresolved(text)),
                Look::Found(e) => {
                    if let Some(Some(message)) = self.unsupported(&e) {
                        out.report(&GUARDED_BY, n, off, message);
                    }
                    if self.lock_is_final(&e) == Some(false) {
                        out.report(&GUARDED_BY, n, off, format!("The lock `{text}` should be final, but is not"));
                    }
                }
                Look::Unknown => {
                    if let Some(class) = self.absent.take() {
                        self.absents.push((n, off, text.to_string(), class));
                    }
                }
            }
        }
    }

    /// Whether a place is in what UAST does not have: something of a `when`, a `@JvmSynthetic`
    /// accessor, or what is called where that is no name (`{ a }()`, `f(a)()`).
    fn is_in_lost(&mut self, mut n: u32) -> bool {
        let tree = self.f.tree;
        while let Some(x) = tree.ancestor(n, &[K::Class, K::WhenGuard, K::PropertyAccessor, K::Call]) {
            let lost = match tree.k(x) {
                K::WhenGuard => true,
                K::Call => tree.first_child(x).is_some_and(|c| tree.k(c) != K::NameRef && n < tree.end[c as usize]),
                K::PropertyAccessor => tree.parent_of(x).is_some_and(|p| {
                    let v = self.var((self.cur, p));
                    [&v.get, &v.set].iter().any(|a| a.synthetic && a.node == Some(x))
                }),
                _ => is_lost(self.f, x),
            };
            if lost {
                return true;
            }
            n = x;
        }
        false
    }

    fn name_start(&self, d: u32) -> u32 {
        self.f.span(self.f.name_node(d).unwrap_or(d)).0
    }

    fn guarded_fun(&mut self, d: u32, out: &mut Sink) {
        let at = (self.cur, d);
        let fun = self.fun(at);
        if !fun.guards.any || fun.odd || self.is_lost_in_entry(at) {
            return;
        }
        let Some(own) = self.owner_class(self.cur, fun.owner) else { return };
        let member = Member::Method(Method::Fun(at));
        let off = self.name_start(d);
        self.validate(&fun.guards, &own, &member, false, d, off, out);
        // The static method in the outer class.
        let there = if fun.renamed { Some(true) } else { self.is_left_out(at).map(|out| !out) };
        if let (true, C::Src(c)) = (fun.jvm_static && there != Some(false), &own) {
            if self.class(*c).shape == Shape::Companion {
                self.crashed |= is_fatal(&fun.guards);
                if let Some(o) = self.outer(*c).filter(|_| there.is_some()) {
                    self.validate(&fun.guards, &C::Src(o), &member, true, d, off, out);
                }
            }
        }
    }

    fn is_value_class_member(&mut self, at: At) -> bool {
        let w = self.cx.sem.w;
        self.decl_at(at).map(|id| (id.0, w.decl(id).parent)).is_some_and(|p| p.1 != crate::sem::stub::NONE && w.decl(p).flags & flag::VALUE != 0)
    }

    fn is_value_class(&mut self, t: &Ty) -> Option<bool> {
        let Ty::Class { fq, .. } = t else { return matches!(t, Ty::Param { .. }).then_some(false) };
        match self.cx.sem.class(fq)? {
            Cls::Proj(id) => Some(self.cx.sem.w.decl(id).flags & flag::VALUE != 0),
            Cls::Lib(l) => Some(l.flags & crate::classpath::class_flags::VALUE != 0),
        }
    }

    fn guarded_property(&mut self, d: u32, out: &mut Sink) {
        let at = (self.cur, d);
        let v = self.var(at);
        if v.odd {
            return;
        }
        let Some(own) = self.owner_class(self.cur, v.owner) else { return };
        if v.field.any {
            if let Some(c) = self.field_class(at, &v) {
                self.validate(&v.field, &c, &Member::Field(at), c != own, d, psi::psi_start(self.f, d), out);
            }
        }
        if self.is_value_class_member(at) || self.is_lost_in_entry(at) {
            return;
        }
        if (v.get.renamed || v.set.renamed) && self.has_value_class(at) {
            return;
        }
        let name = self.name_start(d);
        for (a, m, exists) in [(&v.get, Method::Get(at), true), (&v.set, Method::Set(at), v.mutable)] {
            if a.guards.any && exists && !a.renamed && !v.jvm_static && !v.bare && !v.delegated && (a.body || !v.private && !a.private) {
                self.validate(&a.guards, &own, &Member::Method(m), false, d, name, out);
            }
        }
        if v.field.any && !v.delegated && !v.bare && !v.private {
            self.default_accessors(at, &v, out);
        }
    }

    /// `visitField` for a guarded field: the accessors without a body read and write it.
    fn default_accessors(&mut self, at: At, v: &Rc<Var>, out: &mut Sink) {
        if self.shares_field(at, v) || !self.accessed_field(at, v) || !is_looked_up(&v.name) || v.wildcards {
            return;
        }
        if v.owner == Owner::Local {
            return;
        }
        // A companion object's accessors are not in the class its fields are in.
        if let Owner::Class(n) = v.owner {
            if self.class((at.0, n)).shape == Shape::Companion && !v.jvm_static {
                return;
            }
        }
        let t = self.type_of_var(at);
        if self.is_value_class(&t) != Some(false) {
            return;
        }
        if v.mutable && !v.set.body && !v.set.private && !v.set.renamed && !self.shares_setter(at, v) {
            self.default_accessor(at, v, &v.set, setter_name(&v.name), out);
        }
        // A `var`'s field is declared as its setter's parameter is, which can have wildcards the
        // getter's type has not: then lint does not find the getter.
        if !v.get.body && !v.get.renamed && (!v.mutable || self.same_in_java(&t)) {
            self.default_accessor(at, v, &v.get, getter_name(&v.name), out);
        }
    }

    /// Whether a class and its companion object both have a property of the name: two fields.
    fn shares_field(&mut self, at: At, v: &Var) -> bool {
        let Owner::Class(n) = v.owner else { return false };
        let info = self.class((at.0, n));
        let other = if info.shape == Shape::Companion { info.around } else { info.companion };
        other.is_some_and(|o| self.class((at.0, o)).vars.iter().any(|x| x.0 == v.name))
    }

    /// Whether `isX` and `x` are both properties of the class: two setters of one name.
    fn shares_setter(&mut self, at: At, v: &Var) -> bool {
        let Owner::Class(n) = v.owner else { return false };
        let want = setter_name(&v.name);
        self.class((at.0, n)).vars.iter().filter(|x| setter_name(&x.0) == want).count() != 1
    }

    fn default_accessor(&mut self, at: At, v: &Var, a: &Accessor, name: String, out: &mut Sink) {
        let f = self.f;
        let Some(own) = self.owner_class(at.0, v.owner) else { return };
        let Some(c) = self.field_class(at, v) else { return };
        let member = Member::Method(if a.node == v.get.node && name == getter_name(&v.name) { Method::Get(at) } else { Method::Set(at) });
        // `static` accessors are in the outer class.
        let holder = if v.jvm_static { c.clone() } else { own };
        let fixed = v.owner == Owner::File || v.jvm_static;
        let sets = self.held_by(a.synchronized, &a.guards, &holder, fixed, &member);
        let (n, off) = match a.node {
            Some(x) => (x, f.tok(accessor_keyword(f, x)).start),
            None => (at.1, self.name_start(at.1)),
        };
        for text in &v.field.values {
            let Look::Found(g) = self.guard(text, &c, &Member::Field(at), Q::None) else { continue };
            if self.unsupported(&g) != Some(None) || self.is_held(&g, &sets) {
                continue;
            }
            if let Some(t) = self.guard_text(&g) {
                out.report(&GUARDED_BY, n, off, format!("Access to `{}` in implicit accessor `{name}` should be guarded by `{t}`", v.name));
            }
        }
    }

    /// Whether a type is written the same as a method's result and as its parameter: no type
    /// argument gets a wildcard from the class's own variance.
    fn same_in_java(&mut self, t: &Ty) -> bool {
        let Ty::Class { fq, args, flex_mut, .. } = t else { return matches!(t, Ty::Param { .. }) };
        let variances: Vec<Variance> = match self.cx.sem.class(fq) {
            Some(Cls::Proj(id)) => self.cx.sem.w.decl(id).type_param_variance.clone(),
            Some(Cls::Lib(l)) => l.type_params.iter().map(|p| p.variance).collect(),
            None => return args.is_empty(),
        };
        args.iter().enumerate().all(|(i, a)| {
            if a.variance == Variance::Star {
                return true;
            }
            if !matches!(&a.ty, Ty::Class { args, .. } if args.is_empty()) && !matches!(a.ty, Ty::Param { .. }) {
                return false;
            }
            match (a.variance, variances.get(i)) {
                (Variance::In | Variance::Out, Some(Variance::Inv)) => true,
                // Java's `Set` is `MutableSet` and `Set` in one.
                (_, Some(Variance::Inv)) if !flex_mut => true,
                (Variance::Inv, Some(Variance::Inv)) | (Variance::Inv | Variance::Out, Some(Variance::Out)) => self.is_final_class(&a.ty),
                _ => false,
            }
        })
    }

    fn is_final_class(&mut self, t: &Ty) -> bool {
        let Some(fq) = ty::fq_of(t) else { return false };
        match self.cx.sem.class(fq) {
            Some(Cls::Proj(id)) => {
                let d = self.cx.sem.w.decl(id);
                d.kind == DeclKind::Class && d.flags & (flag::OPEN | flag::ABSTRACT | flag::SEALED) == 0
            }
            Some(Cls::Lib(l)) => l.kind == crate::classpath::ClassKind::Class && l.flags & crate::classpath::class_flags::FINAL != 0,
            None => false,
        }
    }

    fn guarded_parameter(&mut self, d: u32, out: &mut Sink) {
        let at = (self.cur, d);
        let v = self.var(at);
        let Some(own) = self.owner_class(self.cur, v.owner) else { return };
        let off = psi::psi_start(self.f, d);
        if v.field.any {
            self.validate(&v.field, &own, &Member::Field(at), false, d, off, out);
        }
        let found = |a: &Accessor| a.guards.any && !a.renamed && !a.mangled;
        if (found(&v.get) || found(&v.set) && v.mutable) && is_looked_up(&v.name) && !v.private && !v.bare {
            let t = self.type_of_var(at);
            if self.is_value_class(&t) == Some(false) {
                out.report(
                    &GUARDED_BY,
                    d,
                    off,
                    format!("@GuardedBy is not allowed to be specifically on getters or setters of constructor defined properties, but is on at least one of {}'s accessors", v.name),
                );
            }
        }
    }

    // --- the methods that use something guarded -------------------------------------------

    /// The handler: the methods with a use of a guarded member are walked, each once.
    fn uses(&mut self, out: &mut Sink) {
        let f = self.f;
        let tree = f.tree;
        let mut methods: Vec<u32> = Vec::new();
        for n in self.used.clone() {
            let Some(p) = tree.parent_of(n).filter(|_| !self.is_in_lost(n)) else { continue };
            match tree.k(p) {
                K::Call if tree.first_child(p) == Some(n) => {
                    if self.guarded_callee(p).is_some() {
                        methods.extend(self.method_around(p));
                    }
                }
                K::CallableRef if tree.last_child(p) == Some(n) => self.saved_reference(p, out),
                K::UserType | K::TypeReference | K::ValueArgumentName | K::LabelQualifier | K::ImportDirective | K::PackageDirective | K::TypeConstraint | K::OperationRef => {}
                _ if tree.ancestor(n, &[K::ImportDirective, K::PackageDirective, K::AnnotationEntry]).is_some() => {}
                _ => {
                    let named = match self.named(n) {
                        Named::FieldWord => self.field_word(n).map(|(at, via)| (at, Some(via))),
                        Named::Var(at) => Some((at, None)),
                        _ => None,
                    };
                    if let Some((at, via)) = named {
                        if !self.same_module(at.0) || self.may_be_cast(n, at) {
                            continue;
                        }
                        let v = self.var(at);
                        let guarded = match via.unwrap_or_else(|| self.via_in(at, &v, self.is_written(self.whole(n)))) {
                            Via::Field => v.field.any,
                            via @ (Via::Get | Via::Set) => Self::var_guards(&v, via).any || v.field.any && self.accessed_field(at, &v),
                            Via::Nothing | Via::Unknown => false,
                        };
                        if guarded {
                            methods.extend(self.method_around(n));
                        }
                    }
                }
            }
        }
        methods.sort_unstable();
        methods.dedup();
        for m in methods {
            self.analyze(m, out);
        }
    }

    /// The project function with a guard a call calls.
    fn guarded_callee(&mut self, call: u32) -> Option<At> {
        let name = self.f.tree.first_child(call)?;
        if !self.may_be_guarded(name) {
            return None;
        }
        let sig = self.called(call)?;
        let id = sig.decl?;
        if !self.same_module(id.0) || sig.params.iter().any(|p| !is_known(&p.ty)) && self.is_overloaded(id) {
            return None;
        }
        // One that takes just these arguments comes before one with a `vararg` or with defaults.
        let whole = !sig.params.iter().any(|p| p.vararg) && self.arguments(call).len() == sig.params.len();
        if !self.is_called_with(call, &sig).filter(|&fits| !fits || whole).unwrap_or_else(|| !self.has_rival(call, &sig)) || self.has_nearer(call, &sig) {
            return None;
        }
        let at = self.at_decl(id);
        let fun = self.fun(at);
        (fun.guards.any && !fun.hidden && !self.may_be_cast(call, at)).then_some(at)
    }

    /// Whether there is another function of the name beside one.
    fn is_overloaded(&self, id: DeclId) -> bool {
        let w = self.cx.sem.w;
        let d = w.decl(id);
        w.files[id.0 as usize].decls.iter().filter(|o| o.parent == d.parent && o.kind == d.kind && o.name == d.name).count() > 1
    }

    /// Whether a function takes the arguments of a call. The resolver only compares their number
    /// when it has found one function, where the compiler goes on to the next scope.
    fn is_called_with(&mut self, call: u32, sig: &Sig) -> Option<bool> {
        // A lambda's own type is not looked at.
        self.fits(call, sig).filter(|_| self.f.tree.child(call, K::LambdaArgument).is_none())
    }

    /// `is_called_with`, but for the lambda behind the parentheses.
    fn fits(&mut self, call: u32, sig: &Sig) -> Option<bool> {
        let f = self.f;
        let mut known = Some(true);
        for (i, a) in psi::value_args(f, call).enumerate() {
            let param = match f.tree.child(a, K::ValueArgumentName) {
                Some(n) => sig.params.iter().find(|p| *p.name == *name_of(f, n)),
                None => sig.params.get(i).or(sig.params.last().filter(|p| p.vararg)),
            };
            let fits = match (param, psi::arg_expression(f, a)) {
                (Some(p), Some(e)) => match (&self.cx.sem.type_of(e), &p.ty) {
                    (Ty::Class { fq: from, .. }, Ty::Class { fq: to, args, .. }) => match self.is_a(from, to) {
                        Some(true) if args.is_empty() => Some(true),
                        // `1` is a `Long` too.
                        Some(false) if !matches!(&**from, "kotlin.Int" | "kotlin.Array") && !ty::is_fn_class(from) => Some(false),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            };
            match fits {
                Some(true) => {}
                Some(false) => return Some(false),
                None => known = None,
            }
        }
        known
    }

    /// Whether a call can be of another function of the project: an overload, a top-level
    /// function, an extension or a member of a receiver further out.
    fn has_rival(&mut self, call: u32, sig: &Sig) -> bool {
        // One it overrides takes the same.
        let same = |s: &Sig| s.params.iter().map(|p| (&p.ty, p.vararg)).eq(sig.params.iter().map(|p| (&p.ty, p.vararg)));
        self.rivals(call, sig).is_none_or(|all| all.iter().any(|(member, s)| !member || !same(s)))
    }

    /// Whether another function has a parameter that cannot be null (`i: Int`) where this one's can
    /// (`i: Int?`), and else takes the same or less: the compiler prefers it, also when a superclass
    /// has it, and the resolver the class's own.
    fn has_nearer(&mut self, call: u32, sig: &Sig) -> bool {
        let nullable = |t: &Ty| matches!(t, Ty::Class { null: Null::Nullable, .. });
        if !sig.params.iter().any(|p| nullable(&p.ty)) {
            return false;
        }
        for (_, s) in self.rivals(call, sig).unwrap_or_default() {
            let mut pairs = s.params.iter().zip(&sig.params);
            if pairs.clone().any(|(a, b)| nullable(&b.ty) && !nullable(&a.ty))
                && pairs.all(|(a, b)| match (ty::fq_of(&a.ty), ty::fq_of(&b.ty)) {
                    (Some(a), Some(b)) => self.is_a(a, b) != Some(false),
                    _ => true,
                })
            {
                return true;
            }
        }
        false
    }

    /// The other functions of the project a call can be of by the number of its arguments, and
    /// whether they are members. `None` when a member extension has the name.
    fn rivals(&mut self, call: u32, sig: &Sig) -> Option<Vec<(bool, Arc<Sig>)>> {
        let mut all = Vec::new();
        let recv = self.qualified(call).map(|q| q.1);
        let count = self.arguments(call).len();
        let takes = |s: &Sig| s.params.iter().any(|p| p.vararg) || s.params.len() >= count && s.params.iter().filter(|p| !p.has_default).count() <= count;
        for id in self.free(&sig.name, DeclKind::Fun) {
            let other = self.cx.sem.proj_sig(id);
            if Some(id) != sig.decl && (recv.is_none() || other.recv.is_some()) && takes(&other) {
                all.push((false, other));
            }
        }
        let mut members = Vec::new();
        if let Some(recv) = recv {
            let t = self.cx.sem.type_of(recv);
            members.extend(self.cx.sem.members(&t, &sig.name).0);
        } else {
            let mut cur = self.cx.sem.recv_cursor(call);
            while let Some(Level::Recv(r)) = self.cx.sem.next_level(&mut cur, sig.name.as_bytes()) {
                let (found, own, _) = self.cx.sem.recv_members(&r, sig.name.as_bytes());
                if !own.is_empty() {
                    return None;
                }
                members.extend(found);
            }
        }
        all.extend(members.into_iter().map(|m| (true, m.sig)).filter(|(_, s)| s.decl != sig.decl && takes(s)));
        Some(all)
    }

    /// The project's functions or properties of a name that are top-level or extensions.
    fn free(&mut self, name: &str, kind: DeclKind) -> Vec<DeclId> {
        let w = self.cx.sem.w;
        let free = self.free.get_or_insert_with(|| {
            let mut free: FxMap<Box<str>, Vec<DeclId>> = FxMap::default();
            for (i, fs) in w.files.iter().enumerate() {
                for (k, d) in fs.decls.iter().enumerate() {
                    if matches!(d.kind, DeclKind::Fun | DeclKind::Prop) && (d.parent == crate::sem::stub::NONE || d.receiver.is_some()) {
                        free.entry(d.name.clone()).or_default().push((i as u32, k as u32));
                    }
                }
            }
            free
        });
        free.get(name).map_or(&[][..], |v| v).iter().copied().filter(|&id| w.decl(id).kind == kind).collect()
    }

    /// `getContainingUMethod`: the function, accessor or constructor a place is in. `None` for a
    /// constructor, which is not looked at.
    fn method_around(&self, n: u32) -> Option<u32> {
        let f = self.f;
        let tree = f.tree;
        let (mut below, mut p) = (n, tree.parent_of(n));
        while let Some(x) = p {
            match tree.k(x) {
                K::Fun if owner_of(f, x) != Owner::Local => return Some(x),
                K::PropertyAccessor => return Some(x),
                K::ClassInitializer | K::SecondaryConstructor => return None,
                // The default value of a `val` is its field's too: that one is in the class.
                K::ValueParameter if tree.ancestor(x, &[K::PrimaryConstructor, K::Fun, K::Lambda, K::PropertyAccessor]).is_some_and(|c| tree.k(c) == K::PrimaryConstructor) && !has_val_or_var(f, x) => return None,
                K::SuperTypeList if tree.parent_of(x).and_then(|c| tree.parent_of(c)).is_none_or(|l| tree.k(l) != K::ObjectLiteral) => return None,
                K::EnumEntry if tree.k(below) != K::ClassBody => return None,
                _ => {}
            }
            below = x;
            p = tree.parent_of(x);
        }
        None
    }

    /// The locks a method holds from the start.
    fn held_by(&mut self, synchronized: bool, guards: &Guards, c: &C, fixed: bool, member: &Member) -> Sets {
        let mut sets = Sets::default();
        if synchronized {
            let kind = if fixed { Kind::Class(c.clone()) } else { Kind::This(c.clone()) };
            sets.held.push(Held::Lock(Expr { kind, q: Q::None }));
        }
        if guards.unknown {
            sets.held.push(Held::Any);
        }
        for text in &guards.values {
            match self.guard(text, c, member, Q::None) {
                Look::Found(e) => sets.held.push(Held::Lock(e)),
                Look::Missing => {}
                Look::Unknown => sets.held.push(Held::Any),
            }
        }
        sets
    }

    /// `analyzeMethod` for a function or an accessor.
    fn analyze(&mut self, m: u32, out: &mut Sink) {
        let f = self.f;
        let accessor = f.tree.k(m) == K::PropertyAccessor;
        let (owner, jvm_static, synchronized, guards, member) = if accessor {
            let Some(p) = f.tree.parent_of(m) else { return };
            let at = (self.cur, p);
            if self.is_value_class_member(at) || self.is_lost_in_entry(at) {
                return;
            }
            let v = self.var(at);
            let (a, member) = if v.get.node == Some(m) { (&v.get, Method::Get(at)) } else { (&v.set, Method::Set(at)) };
            (v.owner, v.jvm_static, a.synchronized, a.guards.clone(), member)
        } else {
            let at = (self.cur, m);
            if self.is_lost_in_entry(at) {
                return;
            }
            let fun = self.fun(at);
            (fun.owner, fun.jvm_static, fun.synchronized, fun.guards.clone(), Method::Fun(at))
        };
        let Some(mut c) = self.owner_class(self.cur, owner) else { return };
        if let (true, C::Src(at)) = (jvm_static, &c) {
            if self.class(*at).shape == Shape::Companion {
                let Some(o) = self.outer(*at) else { return };
                c = C::Src(o);
            }
        }
        let mut sets = self.held_by(synchronized, &guards, &c, jvm_static || owner == Owner::File, &Member::Method(member));
        self.walk_function(m, &mut sets, out);
    }

    /// `visitCallableReferenceExpression` of the handler.
    fn saved_reference(&mut self, r: u32, out: &mut Sink) {
        let tree = self.f.tree;
        let mut p = tree.parent_of(r);
        while let Some(x) = p {
            match tree.k(x) {
                K::Call => {
                    if self.is_immediate(x) != Some(false) {
                        return;
                    }
                    break;
                }
                K::SuperTypeCallEntry | K::ObjectLiteral | K::EnumEntry | K::ConstructorDelegationCall => break,
                _ => p = tree.parent_of(x),
            }
        }
        if self.referenced(r).is_some() {
            self.report(r, UNSAFE_REFERENCE.to_string(), out);
        }
    }

    /// The guarded function or getter a callable reference names, when there is no other.
    fn referenced(&mut self, r: u32) -> Option<Member> {
        let f = self.f;
        let tree = f.tree;
        let sel = tree.last_child(r)?;
        let name = f.text(sel);
        let qualifier = tree.first_child(r).filter(|&q| q != sel);
        let mut sigs: Vec<Arc<Sig>> = Vec::new();
        let mut nodes: Vec<u32> = Vec::new();
        if let Some(q) = qualifier {
            let t = match self.cx.sem.qualifier(q) {
                Qual::Class(c) => self.cx.sem.self_type(&c),
                Qual::Value if self.is_sound(q) => self.cx.sem.type_of(q),
                _ => return None,
            };
            if matches!(t, Ty::Unknown) {
                return None;
            }
            let (found, complete) = self.cx.sem.members(&t, name_of(f, sel));
            if !complete {
                return None;
            }
            sigs.extend(found.into_iter().map(|m| m.sig));
        } else {
            let mut cur = self.cx.sem.cursor(r);
            while let Some(l) = self.cx.sem.next_level(&mut cur, name) {
                match l {
                    Level::Locals(l) if l.is_empty() => {}
                    Level::Locals(_) | Level::Unknown(_) => return None,
                    Level::Recv(recv) => {
                        let (found, own, complete) = self.cx.sem.recv_members(&recv, name);
                        if !complete {
                            return None;
                        }
                        if !found.is_empty() || !own.is_empty() {
                            sigs.extend(found.into_iter().map(|m| m.sig));
                            nodes = own;
                            break;
                        }
                    }
                    Level::File => {
                        let here = self.cx.sem.fs;
                        let top = self.cx.sem.w.top_level(&here.package, name_of(f, sel)).to_vec();
                        sigs.extend(top.into_iter().map(|id| self.cx.sem.proj_sig(id)));
                        break;
                    }
                }
            }
        }
        let mut all: Vec<Member> = Vec::new();
        for s in &sigs {
            // No reference is to a member extension: the compiler goes on to what else has the name.
            if s.member && s.recv.is_some() {
                return None;
            }
            let id = s.decl?;
            let at = self.at_decl(id);
            all.push(Member::Method(if s.kind == SigKind::Prop { Method::Get(at) } else { Method::Fun(at) }));
        }
        for n in nodes {
            if psi::receiver_type(f, n).is_some() {
                return None;
            }
            all.push(Member::Method(if f.tree.k(n) == K::Fun { Method::Fun((self.cur, n)) } else { Method::Get((self.cur, n)) }));
        }
        // Which of several is meant the resolver does not say.
        if all.len() > 1 {
            return None;
        }
        // The compiler makes one beside it.
        if let Some(Member::Method(Method::Fun(at))) = all.first() {
            let made = matches!(name, b"copy") || name.starts_with(b"component");
            if made && self.read(at.0, |f| class_around(f, at.1).is_some_and(|c| f.has_modifier(c, Soft::Data))) {
                return None;
            }
        }
        for m in &all {
            let guarded = match m {
                Member::Method(Method::Fun(at)) => self.same_module(at.0) && self.fun(*at).guards.any && !self.fun(*at).hidden,
                Member::Method(Method::Get(at)) => {
                    let v = self.var(*at);
                    self.same_module(at.0) && !v.ctor && self.via_in(*at, &v, Some(false)) == Via::Get && v.get.guards.any
                }
                _ => false,
            };
            let (Member::Field(at) | Member::Method(Method::Fun(at) | Method::Get(at) | Method::Set(at))) = m else { return None };
            if !guarded || self.is_actual(*at) || self.may_be_cast(r, *at) {
                return None;
            }
        }
        all.into_iter().next()
    }

    // --- the visitor ----------------------------------------------------------------------

    fn is_held(&mut self, g: &Expr, s: &Sets) -> bool {
        s.held.iter().any(|l| match l {
            Held::Any => true,
            Held::Lock(l) => self.fulfils(g, l) != Some(false),
        })
    }

    /// `reportUnheldLocks`: a use of `member`, guarded by `guards`, at the expression `at`.
    fn access(&mut self, at: u32, name: &str, member: &Member, guards: &Guards, c: &C, q: Q, s: &mut Sets, out: &mut Sink) {
        for text in &guards.values {
            let g = match self.guard(text, c, member, q.clone()) {
                Look::Found(g) if self.unsupported(&g) == Some(None) => g,
                Look::Missing => continue,
                _ => {
                    s.open.clear();
                    continue;
                }
            };
            let mut released = true;
            let mut open = std::mem::take(&mut s.open);
            open.retain(|l| match self.fulfils(&g, l) {
                Some(false) => true,
                known => {
                    released &= known != Some(true);
                    false
                }
            });
            s.open = open;
            if !released {
                self.report(at, UNSAFE_RELEASE.to_string(), out);
            }
            if !self.is_held(&g, s) {
                if let Some(t) = self.guard_text(&g) {
                    self.report(at, format!("Access to `{name}` should be guarded by `{t}`"), out);
                }
            }
        }
    }

    /// The property whose accessor a `field` is in.
    fn field_word(&mut self, n: u32) -> Option<(At, Via)> {
        let tree = self.f.tree;
        let at = (self.cur, tree.parent_of(tree.ancestor(n, &[K::PropertyAccessor])?)?);
        let v = self.var(at);
        let known = !v.odd && !self.is_actual(at) && (v.private || self.accessed_field(at, &v)) && !self.companion_of_interface(at, &v) && !self.shares_field(at, &v) && !self.is_lost_in_entry(at);
        Some((at, if known { Via::Field } else { Via::Unknown }))
    }

    fn visit_name(&mut self, n: u32, s: &mut Sets, out: &mut Sink) {
        if !self.may_be_guarded(n) {
            return;
        }
        let whole = self.whole(n);
        let (at, via) = match self.named(n) {
            Named::Var(at) if self.same_module(at.0) && !self.may_be_cast(n, at) => {
                let v = self.var(at);
                (at, self.via_in(at, &v, self.is_written(whole)))
            }
            Named::FieldWord => match self.field_word(n) {
                Some(x) => x,
                None => return s.open.clear(),
            },
            // lint may report it, and with it that a lock is open: it does that once.
            _ => return s.open.clear(),
        };
        if via == Via::Unknown {
            s.open.clear();
        }
        let v = self.var(at);
        let guards = Self::var_guards(&v, via);
        if guards.values.is_empty() {
            return;
        }
        let (class, member) = match via {
            Via::Get => (self.owner_class(at.0, v.owner), Member::Method(Method::Get(at))),
            Via::Set => (self.owner_class(at.0, v.owner), Member::Method(Method::Set(at))),
            _ => (self.field_class(at, &v), Member::Field(at)),
        };
        let Some(class) = class else { return };
        let q = match self.qualified(n) {
            Some((_, r)) if !(v.ext && via != Via::Field) => self.trim(r),
            _ => Q::None,
        };
        self.access(whole, &v.name.clone(), &member, &guards, &class, q, s, out);
    }

    /// The guards of the function or getter `m`, used at `at` behind `q`.
    fn use_method(&mut self, at: u32, m: &Method, q: Q, s: &mut Sets, out: &mut Sink) {
        let (name, guards, ext, owner, file, fixed) = match m {
            Method::Fun(at) => {
                let fun = self.fun(*at);
                (fun.name.clone(), fun.guards.clone(), fun.ext, fun.owner, at.0, fun.jvm_static)
            }
            Method::Get(at) => {
                let v = self.var(*at);
                (v.name.clone(), v.get.guards.clone(), v.ext, v.owner, at.0, v.jvm_static)
            }
            _ => return,
        };
        let Some(class) = self.owner_class(file, owner) else { return };
        // Which of a companion object's static function's two methods it is matters only to
        // `this`.
        if fixed && guards.values.iter().any(|g| g.ends_with("this")) {
            return;
        }
        let q = if ext { Q::None } else { q };
        self.access(at, &name, &Member::Method(m.clone()), &guards, &class, q, s, out);
    }

    /// The parameters' default values, then the body, of a member function or an accessor.
    fn walk_function(&mut self, m: u32, s: &mut Sets, out: &mut Sink) {
        let tree = self.f.tree;
        for c in tree.children(m) {
            match tree.k(c) {
                K::ValueParameterList => {
                    for p in tree.children(c) {
                        self.visit_expressions(p, s, out);
                    }
                }
                k if psi::is_expression(k) => self.visit(c, s, out),
                _ => {}
            }
        }
    }

    /// The expressions among a node's children: not its name, type or modifiers.
    fn visit_expressions(&mut self, n: u32, s: &mut Sets, out: &mut Sink) {
        let tree = self.f.tree;
        for c in tree.children(n) {
            if psi::is_expression(tree.k(c)) || tree.k(c) == K::PropertyDelegate {
                self.visit(c, s, out);
            }
        }
    }

    /// A lambda or function lint does not know the call of: nothing is held in it.
    fn visit_lambda(&mut self, n: u32, out: &mut Sink) {
        self.visit_body(n, &mut Sets::default(), out);
    }

    /// The body of a lambda or an anonymous function.
    fn visit_body(&mut self, n: u32, s: &mut Sets, out: &mut Sink) {
        let tree = self.f.tree;
        let body = match tree.k(n) {
            K::Lambda => match tree.child(n, K::FunctionLiteral) {
                Some(l) => tree.child(l, K::Block),
                None => tree.child(n, K::Block),
            },
            _ => tree.children(n).find(|&c| psi::is_expression(tree.k(c))),
        };
        if let Some(b) = body {
            self.visit(b, s, out);
        }
    }

    fn visit(&mut self, n: u32, s: &mut Sets, out: &mut Sink) {
        let tree = self.f.tree;
        match tree.k(n) {
            K::AnnotationEntry
            | K::Annotation
            | K::ModifierList
            | K::TypeReference
            | K::TypeArgumentList
            | K::TypeParameterList
            | K::TypeConstraintList
            | K::LabelQualifier
            | K::ValueArgumentName
            | K::OperationRef
            | K::TypeAlias
            | K::Name => {}
            K::NameRef => self.visit_name(n, s, out),
            K::Call => self.visit_call(n, s, out),
            K::Lambda | K::Fun => self.visit_lambda(n, out),
            K::Try => self.visit_try(n, s, out),
            K::DoWhile => {
                // `UDoWhileExpression.accept` has the condition first.
                let kids: Vec<u32> = tree.children(n).collect();
                for k in [true, false] {
                    for &c in kids.iter().filter(|&&c| (tree.k(c) == K::Condition) == k) {
                        self.visit(c, s, out);
                    }
                }
            }
            K::CallableRef => {
                let last = tree.last_child(n);
                if let Some(q) = tree.first_child(n).filter(|&q| Some(q) != last) {
                    self.visit(q, &mut Sets::default(), out);
                }
            }
            K::ObjectLiteral => {
                let Some(d) = tree.child(n, K::ObjectDeclaration) else { return };
                // The arguments are the literal's and its constructor's.
                self.visit_super_arguments(d, s, out);
                self.visit_class(d, s, out);
            }
            K::Class | K::ObjectDeclaration => {
                if !is_lost(self.f, n) {
                    self.visit_class(n, s, out);
                }
            }
            // UAST has a branch's guard only in the source.
            K::WhenGuard => {}
            _ => {
                for c in tree.children(n) {
                    self.visit(c, s, out);
                }
            }
        }
    }

    fn visit_super_arguments(&mut self, class: u32, s: &mut Sets, out: &mut Sink) {
        let tree = self.f.tree;
        let entries = tree.child(class, K::SuperTypeList).into_iter().flat_map(|l| tree.children(l)).filter(|&e| tree.k(e) == K::SuperTypeCallEntry);
        for e in entries {
            for a in psi::value_args(self.f, e) {
                self.visit(a, s, out);
            }
        }
    }

    /// A class in a method: its fields, constructors, methods, then classes. The methods with a use
    /// of something guarded are walked on their own too: lint reports twice.
    fn visit_class(&mut self, class: u32, s: &mut Sets, out: &mut Sink) {
        let f = self.f;
        let tree = f.tree;
        let members: Vec<u32> = psi::members(f, class).collect();
        let params: Vec<u32> = tree.child(class, K::PrimaryConstructor).into_iter().flat_map(|pc| psi::value_params(f, pc)).collect();
        // A property's default value is its field's initializer and the constructor's.
        for &p in params.iter().filter(|&&p| has_val_or_var(f, p)) {
            self.visit_expressions(p, s, out);
        }
        for &m in members.iter().filter(|&&m| tree.k(m) == K::Property) {
            self.visit_expressions(m, s, out);
        }
        for p in params {
            self.visit_expressions(p, s, out);
        }
        self.visit_super_arguments(class, s, out);
        for &m in &members {
            match tree.k(m) {
                K::ClassInitializer => {
                    for c in tree.children(m) {
                        self.visit(c, s, out);
                    }
                }
                K::SecondaryConstructor => {
                    for c in tree.children(m) {
                        match tree.k(c) {
                            K::ConstructorDelegationCall => {
                                for a in psi::value_args(f, c) {
                                    self.visit(a, s, out);
                                }
                            }
                            K::Block => self.visit(c, s, out),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        for &m in &members {
            match tree.k(m) {
                K::Property => {
                    let v = self.var((self.cur, m));
                    for a in [&v.get, &v.set].into_iter().filter(|a| !a.synthetic).filter_map(|a| a.node) {
                        self.walk_function(a, s, out);
                    }
                }
                K::Fun => self.walk_function(m, s, out),
                _ => {}
            }
        }
        for &m in members.iter().filter(|&&m| matches!(tree.k(m), K::Class | K::ObjectDeclaration)) {
            self.visit(m, s, out);
        }
    }

    // --- calls ----------------------------------------------------------------------------

    /// The name a call may be written with an import's alias for, as well as the written one.
    fn may_call(&self, call: u32, names: &[&str]) -> bool {
        let Some(written) = self.f.tree.first_child(call).filter(|&c| self.f.tree.k(c) == K::NameRef).map(|c| name_of(self.f, c)) else { return false };
        names.contains(&written) || self.cx.sem.fs.imports.iter().any(|i| i.aliased && &*i.name == written && names.iter().any(|n| i.path.rsplit('.').next() == Some(n)))
    }

    /// The name of the function a call calls, whatever name an import gives it; as written when
    /// it is not resolved.
    fn called_name(&mut self, call: u32) -> Box<str> {
        match self.for_callees(call, |_, s| Some(s.name.clone())) {
            Some(name) => name,
            None => self.f.tree.first_child(call).filter(|&c| self.f.tree.k(c) == K::NameRef).map_or("", |c| name_of(self.f, c)).into(),
        }
    }

    /// The arguments of a call in source order, the trailing lambda last: their expressions.
    fn arguments(&self, call: u32) -> Vec<u32> {
        let f = self.f;
        let trailing = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument).filter_map(|l| f.tree.first_child(l));
        psi::value_args(f, call).filter_map(|a| psi::arg_expression(f, a)).chain(trailing).map(|a| self.unannotated(a)).collect()
    }

    /// The expression behind its annotations, which UAST has no element for.
    fn unannotated(&self, mut e: u32) -> u32 {
        while self.f.tree.k(e) == K::Annotated {
            match self.f.tree.last_child(e) {
                Some(x) => e = x,
                None => break,
            }
        }
        e
    }

    /// Whether an argument is a lambda or an anonymous function itself, without a label or
    /// parentheses.
    fn is_lambda(&self, e: u32) -> bool {
        matches!(self.f.tree.k(e), K::Lambda | K::Fun)
    }

    fn is_immediate(&mut self, call: u32) -> Option<bool> {
        let owners: &[&str] = match &*self.called_name(call) {
            "ifPresent" | "ifPresentOrElse" | "filter" | "map" | "flatMap" | "or" | "orElseGet" | "orElseThrow" => &["java.util.Optional"],
            "tryFind" | "any" | "all" | "indexOf" => &["com.google.common.collect.Iterables"],
            "replaceAll" => &["java.util.List", "java.util.Map", "kotlin.collections.MutableList", "kotlin.collections.MutableMap"],
            "forEach" => &["java.lang.Iterable", "java.util.Map", "kotlin.collections.Iterable", "kotlin.collections.Map"],
            "forEachRemaining" => &["java.util.Iterator", "kotlin.collections.Iterator"],
            "computeIfAbsent" | "computeIfPresent" | "merge" => &["java.util.Map", "kotlin.collections.Map"],
            _ => return Some(false),
        };
        let exact = matches!(owners[0], "java.util.Optional" | "com.google.common.collect.Iterables");
        // Of `Iterable.forEach` and Kotlin's either may be left when the elements are not known.
        let known = self.qualified(call).is_none_or(|(_, r)| is_known(&self.cx.sem.type_of(r)));
        self.for_callees(call, |g, s| {
            if !s.member && s.decl.is_none() && !exact {
                return known.then_some(false);
            }
            if exact {
                return Some(&*s.owner == owners[0]);
            }
            let mut known = Some(false);
            for o in owners {
                match g.is_a(&s.owner, o) {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => known = None,
                }
            }
            known
        })
    }

    /// What holds for every function a call can mean. Nothing does when one does not take the
    /// arguments, or when it is not known that the project's own `synchronized` or `withLock` does:
    /// then the call can be of another one further out.
    fn for_callees<X: PartialEq>(&mut self, call: u32, mut ask: impl FnMut(&mut Self, &Sig) -> Option<X>) -> Option<X> {
        let callees = self.callees(call)?;
        let mut out: Option<X> = None;
        for c in callees.iter() {
            let fits = self.fits(call, &c.sig);
            if fits == Some(false) || fits.is_none() && c.sig.decl.is_some() && matches!(&*c.sig.name, "synchronized" | "withLock") {
                return None;
            }
            let x = ask(self, &c.sig)?;
            if out.as_ref().is_some_and(|o| *o != x) {
                return None;
            }
            out = Some(x);
        }
        out
    }

    /// Whether a call is of one of the methods `names` of a `Lock` or a `Semaphore`.
    fn is_lock_method(&mut self, call: u32, lock: &[&str], semaphore: &[&str]) -> Option<bool> {
        let name = self.called_name(call);
        let class = if lock.contains(&&*name) {
            LOCK
        } else if semaphore.contains(&&*name) {
            SEMAPHORE
        } else {
            return Some(false);
        };
        self.for_callees(call, |g, s| if s.member && s.kind == SigKind::Fun { g.is_a(&s.owner, class) } else { Some(false) })
    }

    fn callee(&mut self, call: u32) -> Callee {
        let f = self.f;
        let library = |s: &Sig, package: &str| s.decl.is_none() && !s.member && &*s.owner == package;
        if self.may_call(call, &["synchronized"]) {
            match self.for_callees(call, |_, s| Some(library(s, "kotlin") && &*s.name == "synchronized")) {
                Some(true) => return Callee::Synchronized,
                Some(false) => {}
                None => return Callee::Unknown,
            }
        }
        match self.is_lock_method(call, &["lock", "tryLock", "lockInterruptibly"], &["acquire", "tryAcquire", "acquireUninterruptibly"]) {
            Some(true) => return Callee::Lock,
            Some(false) => {}
            None => return Callee::Unknown,
        }
        if self.may_call(call, &["withLock"]) {
            match self.for_callees(call, |_, s| Some(library(s, "kotlin.concurrent") && &*s.name == "withLock")) {
                Some(true) => return Callee::WithLock,
                Some(false) => {}
                None => return Callee::Unknown,
            }
        }
        match self.is_immediate(call) {
            Some(true) => return Callee::Immediate,
            Some(false) => {}
            None => return Callee::Unknown,
        }
        if !self.arguments(call).iter().any(|&a| self.is_lambda(a)) {
            return Callee::Plain;
        }
        // A constructor, or an interface's of one method.
        if let Some(c) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) {
            if self.qualified(call).is_none() && matches!(self.cx.sem.resolve_value(c, f.text(c)), Val::Classifier(_)) && self.cx.callees_rc(call).is_err() {
                return Callee::Plain;
            }
        }
        let kinds = self.for_callees(call, |_, s| {
            let inline = s.kind == SigKind::Fun && s.flags & flag::INLINE != 0;
            Some(inline.then(|| s.params.iter().map(|p| p.flags & (param_flags::NOINLINE | param_flags::CROSSINLINE)).collect::<Vec<u8>>()))
        });
        match kinds {
            Some(Some(params)) => Callee::Inline(params),
            // lint takes what is declared in an inline function for inline too.
            Some(None) if self.is_in_inline(call) => Callee::Unknown,
            Some(None) => Callee::Plain,
            None => Callee::Unknown,
        }
    }

    fn is_in_inline(&self, mut n: u32) -> bool {
        while let Some(x) = self.f.tree.ancestor(n, &[K::Fun]) {
            if self.f.has_modifier(x, Soft::Inline) {
                return true;
            }
            n = x;
        }
        false
    }

    fn visit_call(&mut self, call: u32, s: &mut Sets, out: &mut Sink) {
        let f = self.f;
        let tree = f.tree;
        let recv = self.qualified(call).map(|(_, r)| r);
        if let Some(at) = self.guarded_callee(call) {
            // What is before the parentheses is the receiver of an `invoke`.
            let q = match recv {
                _ if self.fun(at).name == "invoke" && tree.first_child(call).is_some_and(|c| name_of(f, c) != "invoke") => Q::Unsure,
                Some(r) => self.trim(r),
                None => Q::None,
            };
            self.use_method(self.whole(call), &Method::Fun(at), q, s, out);
        } else if tree.first_child(call).is_some_and(|c| self.may_be_guarded(c)) {
            s.open.clear();
        }
        let args = self.arguments(call);
        match self.callee(call) {
            Callee::Synchronized => return self.visit_synchronized(call, &args, s, out),
            Callee::WithLock => {
                let lock = self.receiver_lock(call, true, out);
                match args.iter().find(|&&a| self.is_lambda(a)) {
                    Some(&l) => {
                        let mut inside = Sets { held: s.held.clone(), open: Vec::new() };
                        hold(&mut inside, lock);
                        self.visit_body(l, &mut inside, out);
                    }
                    None => self.report(self.whole(call), "No 'withLock' block could be found".to_string(), out),
                }
                return;
            }
            Callee::Lock => match self.receiver_lock(call, true, out) {
                Look::Found(l) => {
                    s.held.push(Held::Lock(l.clone()));
                    s.open.push(l);
                }
                Look::Missing => {}
                Look::Unknown => {
                    s.held.push(Held::Any);
                    s.open.clear();
                }
            },
            Callee::Immediate => {
                // Its receiver is walked a second time: in a chain that doubles with each call, so
                // one with nothing guarded in it is left out.
                if let Some(r) = recv {
                    let next = self.used.partition_point(|&u| u < r);
                    if self.used.get(next).is_some_and(|&u| u < tree.end[r as usize]) {
                        self.visit(r, s, out);
                    }
                }
                for a in args {
                    let a = if tree.k(a) == K::Labeled { tree.last_child(a).unwrap_or(a) } else { a };
                    match tree.k(a) {
                        K::Lambda | K::Fun => self.visit_body(a, s, out),
                        K::CallableRef => {
                            let q = tree.first_child(a).filter(|&q| Some(q) != tree.last_child(a));
                            if let Some(q) = q {
                                self.visit(q, s, out);
                            }
                            if let Some(Member::Method(m)) = self.referenced(a) {
                                let q = q.map_or(Q::None, |q| self.trim(q));
                                self.use_method(a, &m, q, s, out);
                            }
                        }
                        _ => self.visit(a, s, out),
                    }
                }
                return;
            }
            Callee::Inline(params) => {
                let mut all = true;
                let lambdas: Vec<(usize, u32)> = args.iter().copied().enumerate().filter(|&(_, a)| self.is_lambda(a)).collect();
                for (i, a) in lambdas {
                    match params.get(i) {
                        None => {
                            all = false;
                            break;
                        }
                        Some(0) => self.visit_body(a, s, out),
                        Some(_) => self.visit_lambda(a, out),
                    }
                }
                // The other arguments are not looked at.
                if all {
                    return;
                }
            }
            Callee::Plain => {}
            Callee::Unknown => {
                // It may be inline, and then its lambdas run with what is held and its other
                // arguments are not looked at; or it may lock something.
                s.open.clear();
                if self.may_call(call, &["lock", "tryLock", "lockInterruptibly", "acquire", "tryAcquire", "acquireUninterruptibly"]) {
                    s.held.push(Held::Any);
                }
                if !self.may_call(call, &["synchronized", "withLock"]) {
                    let lambdas: Vec<u32> = args.into_iter().filter(|&a| self.is_lambda(a)).collect();
                    for a in lambdas {
                        let before = s.held.clone();
                        self.visit_body(a, s, out);
                        s.open.clear();
                        // What it unlocks is still held if it runs later.
                        for l in before {
                            if !s.held.contains(&l) {
                                s.held.push(l);
                            }
                        }
                    }
                }
                return;
            }
        }
        for a in args {
            self.visit(a, s, out);
        }
    }

    fn visit_synchronized(&mut self, call: u32, args: &[u32], s: &mut Sets, out: &mut Sink) {
        let f = self.f;
        let tree = f.tree;
        let named = |a: u32| tree.child(a, K::ValueArgumentName).is_some_and(|n| f.text_str(n).trim_matches('`') == "lock");
        let on = psi::value_args(f, call).find(|&a| named(a)).or_else(|| psi::value_args(f, call).next().filter(|&a| !psi::is_named_arg(f, a)));
        let on = on.and_then(|a| psi::arg_expression(f, a)).map(|e| self.unannotated(e)).map(|e| if tree.k(e) == K::Labeled { tree.last_child(e).unwrap_or(e) } else { e });
        let lock = match on.map(|e| (e, tree.k(e))) {
            None => Look::Unknown,
            // Where the `this` is from is not kept.
            Some((e, K::This)) => self.this_class(e).and_then(|c| self.type_class(c)).map_or(Look::Unknown, |c| Look::Found(Expr { kind: Kind::This(c), q: Q::None })),
            Some((e, K::NameRef | K::DotQualified | K::SafeQualified)) => {
                let found = self.lock(e);
                if let Look::Found(l) = &found {
                    if self.lock_is_final(l) == Some(false) {
                        self.report(self.whole(call), format!("Variables being locked on should be final, but {} is not", f.text_str(e)), out);
                    }
                }
                found
            }
            Some((e, K::Call)) => self.lock(e),
            Some((_, K::ArrayAccess | K::CallableRef | K::Super | K::Annotated)) => Look::Unknown,
            Some(_) => Look::Missing,
        };
        match args.iter().find(|&&a| self.is_lambda(a)) {
            Some(&l) => {
                let mut inside = Sets { held: s.held.clone(), open: Vec::new() };
                hold(&mut inside, lock);
                self.visit_body(l, &mut inside, out);
            }
            None => self.report(self.whole(call), "No sync code block could be found".to_string(), out),
        }
    }

    /// `visitTryExpression`: what the `finally` unlocks is held in the `try`, and not after it.
    fn visit_try(&mut self, n: u32, s: &mut Sets, out: &mut Sink) {
        let tree = self.f.tree;
        let kids: Vec<u32> = tree.children(n).collect();
        let finally = kids.iter().copied().find(|&c| tree.k(c) == K::Finally);
        let mut unlocked: Vec<Expr> = Vec::new();
        let mut unknown = false;
        if let Some(fin) = finally {
            for c in tree.descendants(fin).filter(|&c| tree.k(c) == K::Call) {
                match self.is_lock_method(c, &["unlock"], &["release"]) {
                    Some(true) => match self.receiver_lock(c, true, out) {
                        Look::Found(l) => unlocked.push(l),
                        Look::Missing => {}
                        Look::Unknown => unknown = true,
                    },
                    Some(false) => {}
                    None => unknown = true,
                }
            }
            for c in tree.children(fin) {
                self.visit(c, s, out);
            }
        }
        s.held.extend(unlocked.iter().cloned().map(Held::Lock));
        let mut open = std::mem::take(&mut s.open);
        open.retain(|l| !unknown && unlocked.iter().all(|u| self.same_lock(l, u) == Some(false)));
        s.open = open;
        if unknown {
            s.held.push(Held::Any);
        }
        for &c in kids.iter().filter(|&&c| tree.k(c) == K::Catch) {
            for b in tree.children(c).filter(|&b| tree.k(b) == K::Block) {
                self.visit(b, s, out);
            }
        }
        for &c in kids.iter().filter(|&&c| tree.k(c) == K::Block) {
            self.visit(c, s, out);
        }
        // A `try` in it can have taken locks from before it: it is not where it was put.
        if let Some(i) = s.held.iter().rposition(|l| matches!(l, Held::Any)).filter(|_| unknown) {
            s.held.remove(i);
        }
        let mut held = std::mem::take(&mut s.held);
        held.retain(|l| match l {
            Held::Any => true,
            Held::Lock(l) => unlocked.iter().all(|u| self.same_lock(l, u) != Some(true)),
        });
        s.held = held;
    }
}

fn hold(s: &mut Sets, lock: Look<Expr>) {
    match lock {
        Look::Found(l) => s.held.push(Held::Lock(l)),
        Look::Missing => {}
        Look::Unknown => s.held.push(Held::Any),
    }
}
