//! detekt `Deprecation` (potential-bugs).
//!
//! detekt source: detekt-rules-potential-bugs/src/main/kotlin/dev/detekt/rules/potentialbugs/Deprecation.kt
//! Default options: {}
//!
//! A rule of the second pass. detekt asks the compiler for the diagnostics of every element and
//! reports the first `DEPRECATION` (the warning; `DEPRECATION_ERROR` and hidden declarations are
//! not it) as `<element text> is deprecated with message "<message>"`, at the element the
//! compiler put it on. greenlight reports two kinds of element, and only where it is certain:
//!
//! - a call `f(…)` / `r.f(…)` / `C(…)`, at its callee, when every candidate the resolver keeps is
//!   deprecated with the same message: a project function or constructor whose `@Deprecated`
//!   (resolved to `kotlin.Deprecated`, at level `WARNING`) has a message the stub could read, a
//!   Java method or constructor of the libraries (`Deprecated in Java`). A constructor call
//!   reports its class's deprecation first, and the constructor's own where the class has none.
//!   An explicit override is not deprecated by what it overrides; an inherited member is.
//! - a type reference, at its start, when the classifier it names as written (a typealias not
//!   expanded) is deprecated: a project class or typealias, or a Java class of the libraries. In
//!   a supertype call (`: C()`) the compiler reports the constructor called at the same place
//!   too (a deprecated Java class whose constructors are all deprecated comes out twice): it is
//!   reported where every constructor of the class agrees.
//!
//! What stays silent (each needs its own oracle cases first): Kotlin libraries' deprecations
//! (their level, message and `DeprecatedSinceKotlin` are not read from the class files),
//! properties and fields, class and object qualifiers, callable references and `::class`, enum
//! entries, operators, `invoke`, delegates, infix calls, the members of local classes (the
//! compiler reports no local function), constructor calls through a typealias, supertype calls whose constructors differ,
//! and `@java.lang.Deprecated` on Kotlin declarations. Where the compiler's warning is suppressed
//! (`@Suppress("DEPRECATION")`) there is none to report; where it may be (a constant argument,
//! `kotlin.Suppress` under an import alias or a typealias) nothing is reported either. A
//! `vararg` parameter's own type is not reported, as the compiler does not.

use crate::classpath as cp;
use crate::rules::prelude::*;
use crate::sem::flow::{for_each_scope_annotation, names_warning};
use crate::sem::fx::FxMap;
use crate::sem::infer::{Cand, Val};
use crate::sem::stub::{flag, DeclId, DeclKind, DepLevel, Piece, World, NONE};
use crate::sem::ty::{parse_type, TExpr, Ty};
use crate::sem::{name_str, Cls, Sem, Sig, SigKind, Written};
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "Deprecation",
    origin: Origin::Detekt,
    set: "potential-bugs",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &["DEPRECATION"],
};

#[derive(Default)]
pub struct Rule;

/// What a declaration's deprecation means for a use of it.
#[derive(Clone, Debug, PartialEq)]
enum Dep {
    /// Not deprecated.
    No,
    /// Deprecated at level `WARNING`, with this message.
    Warn(Rc<str>),
    /// Anything else: deprecated at another level, or what it is cannot be told.
    Unknown,
}

const JAVA: &str = "Deprecated in Java";

/// What a type written at a place names (`Sem::written_classifier_at`), as the rule reads it.
#[derive(Clone)]
enum Named {
    Class(Rc<str>),
    ProjAlias(DeclId),
    /// A library's typealias, a type parameter, or nothing that can be told.
    Other,
}

/// What the rule works out in one file, kept for the rest of it: the same names are written,
/// and the same declarations used, over and over.
struct Memo {
    java: Rc<str>,
    /// The places that see the same classes and type parameters around (`Sem::node_ctx`), by
    /// what decides those: the classes and declarations with type parameters around.
    scopes: FxMap<Box<[u64]>, u32>,
    key: Vec<u64>,
    /// What a type names, by its scope and then `T` and its text, or `S` and its names.
    named: FxMap<Box<[u8]>, Named>,
    buf: Vec<u8>,
    proj: FxMap<DeclId, Dep>,
    class: FxMap<Box<str>, Dep>,
    ctors: FxMap<Box<str>, Dep>,
    /// Whether an annotation entry suppresses the warning, or may (`suppressed`).
    sup: FxMap<u32, bool>,
}

impl Memo {
    fn new() -> Memo {
        Memo { java: JAVA.into(), scopes: FxMap::default(), key: Vec::new(), named: FxMap::default(), buf: Vec::new(), proj: FxMap::default(), class: FxMap::default(), ctors: FxMap::default(), sup: FxMap::default() }
    }

    /// The scope of node `n`: what `Sem::node_ctx` reads, walking out from it as it does. Two
    /// places with the same one see the same classes and type parameters.
    fn scope(&mut self, f: &KtFile, n: u32) -> u32 {
        let tree = f.tree;
        self.key.clear();
        let (mut p, mut from, mut in_args) = (Some(n), n, false);
        while let Some(a) = p {
            let k = tree.k(a);
            if matches!(k, K::Fun | K::Class | K::Property | K::TypeAlias | K::ObjectDeclaration) {
                if tree.child(a, K::TypeParameterList).is_some() {
                    self.key.push((a as u64) << 1);
                }
                let header = a != n && (matches!(tree.k(from), K::TypeParameterList | K::TypeConstraintList | K::ModifierList) || (tree.k(from) == K::SuperTypeList && !in_args));
                if matches!(k, K::Class | K::ObjectDeclaration) && !header {
                    self.key.push((a as u64) << 1 | 1);
                }
            }
            if matches!(k, K::ValueArgumentList | K::LambdaArgument) {
                in_args = true;
            }
            from = a;
            p = tree.parent_of(a);
        }
        if let Some(&id) = self.scopes.get(&self.key[..]) {
            return id;
        }
        let id = self.scopes.len() as u32;
        self.scopes.insert(self.key.as_slice().into(), id);
        id
    }
}

/// What a type written as `text` at node `at` names: `Sem::written_classifier_at`, kept by
/// scope and text, and by scope and names.
fn written_at(cx: &mut Sem, m: &mut Memo, at: u32, text: &str) -> Named {
    let scope = m.scope(cx.f, at);
    m.buf.clear();
    m.buf.extend_from_slice(&scope.to_le_bytes());
    m.buf.push(b'T');
    m.buf.extend_from_slice(text.as_bytes());
    if let Some(r) = m.named.get(&m.buf[..]) {
        return r.clone();
    }
    let by_text: Box<[u8]> = m.buf.as_slice().into();
    let r = match parse_type(text) {
        TExpr::User { segs, .. } => {
            m.buf.truncate(4);
            m.buf.push(b'S');
            for s in &segs {
                m.buf.extend_from_slice(s.as_bytes());
                m.buf.push(0);
            }
            match m.named.get(&m.buf[..]) {
                Some(r) => r.clone(),
                None => {
                    let names: Vec<&str> = segs.iter().map(String::as_str).collect();
                    let r = match cx.written_names_at(at, &names) {
                        Some(Written::Class(fq)) => Named::Class(fq.into()),
                        Some(Written::ProjAlias(id)) => Named::ProjAlias(id),
                        Some(Written::LibAlias(_)) | None => Named::Other,
                    };
                    m.named.insert(m.buf.as_slice().into(), r.clone());
                    r
                }
            }
        }
        _ => Named::Other,
    };
    m.named.insert(by_text, r.clone());
    r
}

/// What a `TypeReference` node's own user type names: `Sem::written_classifier`.
fn written(cx: &mut Sem, m: &mut Memo, type_ref: u32) -> Named {
    if cx.local_classifier_may_mean(type_ref) {
        return Named::Other;
    }
    let text = cx.f.text_str(type_ref);
    written_at(cx, m, type_ref, text)
}

/// Java classes the compiler maps to Kotlin's own: their members are seen through the Kotlin
/// class, which leaves some out.
fn mapped_java(fq: &str) -> bool {
    matches!(
        fq,
        "java.lang.Object"
            | "java.lang.String"
            | "java.lang.CharSequence"
            | "java.lang.Throwable"
            | "java.lang.Number"
            | "java.lang.Comparable"
            | "java.lang.Enum"
            | "java.lang.Iterable"
            | "java.lang.Cloneable"
            | "java.lang.annotation.Annotation"
            | "java.lang.Boolean"
            | "java.lang.Byte"
            | "java.lang.Short"
            | "java.lang.Integer"
            | "java.lang.Long"
            | "java.lang.Float"
            | "java.lang.Double"
            | "java.lang.Character"
            | "java.util.Collection"
            | "java.util.List"
            | "java.util.Set"
            | "java.util.Map"
            | "java.util.Map.Entry"
            | "java.util.Iterator"
            | "java.util.ListIterator"
    )
}

/// A project declaration's own deprecation.
fn proj_dep(cx: &mut Sem, m: &mut Memo, id: DeclId) -> Dep {
    let w = cx.w;
    let Some(dep) = w.files[id.0 as usize].dep(id.1) else { return Dep::No };
    if let Some(d) = m.proj.get(&id) {
        return d.clone();
    }
    let d = w.decl(id);
    let r = 'r: {
        if d.flags & (flag::EXPECT | flag::ACTUAL) != 0 || dep.level != DepLevel::Warning {
            break 'r Dep::Unknown;
        }
        let Some(pieces) = dep.msg.as_deref() else { break 'r Dep::Unknown };
        let top = d.parent == NONE;
        let ctx = cx.decl_ctx(id, false);
        match cx.resolve_text(&dep.ann, &ctx) {
            Ty::Class { fq, .. } if &*fq == "kotlin.Deprecated" => {}
            _ => break 'r Dep::Unknown,
        }
        // A constant named in a member's annotation may be a member of the classes around.
        if !top && pieces.iter().any(|p| matches!(p, Piece::Ref(_))) {
            break 'r Dep::Unknown;
        }
        let mut out = String::new();
        if !pieces_text(w, id.0, pieces, &mut out, 0) {
            break 'r Dep::Unknown;
        }
        Dep::Warn(out.into())
    };
    m.proj.insert(id, r.clone());
    r
}

/// Appends the value of a string constant written in file `fi` of the project.
fn pieces_text(w: &World, fi: u32, pieces: &[Piece], out: &mut String, depth: u32) -> bool {
    for p in pieces {
        match p {
            Piece::Lit(s) => out.push_str(s),
            Piece::Ref(name) => {
                if depth > 8 {
                    return false;
                }
                let Some((cfi, value)) = top_const(w, fi, name) else { return false };
                if !pieces_text(w, cfi, value, out, depth + 1) {
                    return false;
                }
            }
        }
    }
    true
}

/// The top-level `const val` a simple name in file `fi` means: one imported by that name, else
/// one of the file's package. Its file and value as written.
fn top_const<'w>(w: &'w World, fi: u32, name: &str) -> Option<(u32, &'w [Piece])> {
    let fs = &w.files[fi as usize];
    let found = match fs.imports.iter().find(|i| !i.star && &*i.name == name) {
        Some(imp) => {
            let (pkg, last) = imp.path.rsplit_once('.').unwrap_or(("", &imp.path));
            w.top_level(pkg, last)
        }
        None => w.top_level(&fs.package, name),
    };
    let [id] = found else { return None };
    let d = w.decl(*id);
    if d.kind != DeclKind::Prop || d.flags & flag::CONST == 0 {
        return None;
    }
    Some((id.0, w.files[id.0 as usize].const_str(id.1)?))
}

/// Extract a `WARNING`-level `@kotlin.Deprecated(message = ...)` from library annotations.
/// Returns `Dep::Unknown` if `@kotlin.DeprecatedSinceKotlin` sets `errorSince`/`hiddenSince`
/// (which Kotlin 2.x elevates above WARNING), or if level is not `WARNING`, or message is missing.
fn lib_kotlin_dep(anns: &[cp::Ann]) -> Dep {
    if let Some(since) = anns.iter().find(|a| &*a.fq == "kotlin.DeprecatedSinceKotlin") {
        let non_empty = |k: &str| matches!(since.value(k), Some(cp::AnnValue::Str(s)) if !s.is_empty());
        if non_empty("errorSince") || non_empty("hiddenSince") {
            return Dep::Unknown;
        }
    }
    let Some(dep) = anns.iter().find(|a| &*a.fq == "kotlin.Deprecated") else {
        return Dep::Unknown;
    };
    if let Some(level) = dep.value("level") {
        match level {
            cp::AnnValue::Enum(fq, entry) if &**fq == "kotlin.DeprecationLevel" && &**entry == "WARNING" => {}
            _ => return Dep::Unknown,
        }
    }
    match dep.value("message").or_else(|| dep.value("value")) {
        Some(cp::AnnValue::Str(msg)) => Dep::Warn(Rc::from(&**msg)),
        _ => Dep::Unknown,
    }
}

/// Match a library `Sig` unambiguously to a `cp::Callable` slice (class members or package top-levels).
fn match_lib_callable(sig: &crate::sem::Sig, list: &[cp::Callable]) -> Option<usize> {
    let want_kind = match sig.kind {
        SigKind::Fun => cp::CallableKind::Fun,
        SigKind::Ctor => cp::CallableKind::Ctor,
        SigKind::Prop => cp::CallableKind::Prop,
    };
    let mut found = None;
    for (i, c) in list.iter().enumerate() {
        if c.kind != want_kind || c.name != sig.name || c.params.len() != sig.params.len() || c.receiver != sig.recv {
            continue;
        }
        if !c.params.iter().zip(&sig.params).all(|(a, b)| a.ty == b.ty && a.vararg == b.vararg) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(i);
    }
    found
}

/// A classifier's own deprecation.
fn class_dep(cx: &mut Sem, m: &mut Memo, fq: &str) -> Dep {
    if let Some(d) = m.class.get(fq) {
        return d.clone();
    }
    let d = match cx.class(fq) {
        Some(Cls::Proj(id)) => proj_dep(cx, m, id),
        Some(Cls::Lib(l)) => {
            let flagged = l.flags & cp::class_flags::DEPRECATED != 0;
            match l.origin {
                cp::Origin::Java if flagged => Dep::Warn(m.java.clone()),
                cp::Origin::Java => Dep::No,
                cp::Origin::Kotlin if flagged => cx.w.cp.class_anns(&l.fq).map_or(Dep::Unknown, |ca| lib_kotlin_dep(&ca.anns)),
                _ if flagged => Dep::Unknown,
                cp::Origin::Builtin => Dep::Unknown,
                _ => Dep::No,
            }
        }
        None => Dep::Unknown,
    };
    m.class.insert(fq.into(), d.clone());
    d
}

/// The deprecation every constructor of a class has, where they all have the same one: what a
/// call of one of them certainly has, whichever it is.
fn ctors_dep(cx: &mut Sem, m: &mut Memo, fq: &str) -> Dep {
    if let Some(d) = m.ctors.get(fq) {
        return d.clone();
    }
    // The first constructor's, while the others agree.
    let agree = |all: &mut Option<Dep>, d: Dep| match all {
        None => {
            *all = Some(d);
            true
        }
        Some(first) if *first == d => true,
        Some(_) => false,
    };
    let mut all: Option<Dep> = None;
    let d = match cx.class(fq) {
        Some(Cls::Proj(id)) => {
            let w = cx.w;
            let fs = &w.files[id.0 as usize];
            let mut agreed = true;
            for &c in fs.decls[id.1 as usize].children.iter().filter(|&&c| fs.decls[c as usize].kind == DeclKind::Ctor) {
                let d = proj_dep(cx, m, (id.0, c));
                if !agree(&mut all, d) {
                    agreed = false;
                    break;
                }
            }
            match all {
                _ if !agreed => Dep::Unknown,
                Some(d) => d,
                // The constructor a class without one has.
                None => Dep::No,
            }
        }
        Some(Cls::Lib(l)) => {
            let java = l.origin == cp::Origin::Java;
            let ca = if !java && l.origin == cp::Origin::Kotlin { cx.w.cp.class_anns(&l.fq) } else { None };
            let agreed = l.members.iter().enumerate().filter(|(_, c)| c.kind == cp::CallableKind::Ctor).all(|(idx, c)| {
                let d = match (java, c.flags & cp::callable_flags::DEPRECATED != 0) {
                    (true, true) => Dep::Warn(m.java.clone()),
                    (_, false) => Dep::No,
                    (false, true) => ca.as_ref().and_then(|ca| ca.members.get(idx)).and_then(|o| o.as_ref()).map_or(Dep::Unknown, |ma| lib_kotlin_dep(&ma.anns)),
                };
                agree(&mut all, d)
            });
            match all {
                Some(d) if agreed => d,
                _ => Dep::Unknown,
            }
        }
        None => Dep::Unknown,
    };
    m.ctors.insert(fq.into(), d.clone());
    d
}

/// Whether a call candidate may be deprecated as the compiler reports it at the callee: false
/// where `cand_dep` is certainly not a message, without working out what it is.
fn may_be_deprecated(cx: &mut Sem, m: &mut Memo, c: &Cand) -> bool {
    let s = &c.sig;
    if s.flags & flag::FN_INVOKE != 0 {
        return false;
    }
    let own = match s.decl {
        Some(id) => cx.w.files[id.0 as usize].dep(id.1).is_some(),
        None => s.flags & flag::DEPRECATED != 0,
    };
    match s.kind {
        SigKind::Prop => false,
        SigKind::Fun => own,
        SigKind::Ctor => own || matches!(class_dep(cx, m, &s.owner), Dep::Warn(_)),
    }
}

/// A call candidate's deprecation as the compiler reports it at the callee, where it is
/// deprecated at level `WARNING` with a message that can be told: that message.
fn cand_dep(cx: &mut Sem, m: &mut Memo, c: &Cand) -> Option<Rc<str>> {
    let warn = |d: Dep| if let Dep::Warn(msg) = d { Some(msg) } else { None };
    let s = &c.sig;
    if s.flags & flag::FN_INVOKE != 0 {
        return None;
    }
    match s.kind {
        SigKind::Prop => None,
        SigKind::Ctor => {
            // The class's own deprecation is reported first, as the compiler does.
            match class_dep(cx, m, &s.owner) {
                Dep::No => {}
                other => return warn(other),
            }
            match s.decl {
                Some(id) => warn(proj_dep(cx, m, id)),
                // A library's constructor: Java's says so (the constructor a project class
                // without one has is not deprecated).
                None if s.flags & flag::DEPRECATED == 0 => None,
                None => match cx.class(&s.owner) {
                    Some(Cls::Lib(l)) if l.origin == cp::Origin::Java => Some(m.java.clone()),
                    Some(Cls::Lib(l)) if l.origin == cp::Origin::Kotlin => {
                        let idx = match_lib_callable(s, &l.members)?;
                        let ca = cx.w.cp.class_anns(&l.fq)?;
                        warn(lib_kotlin_dep(&ca.members.get(idx)?.as_ref()?.anns))
                    }
                    _ => None,
                },
            }
        }
        SigKind::Fun => {
            if let Some(id) = s.decl {
                return warn(proj_dep(cx, m, id));
            }
            if s.flags & flag::DEPRECATED == 0 {
                return None;
            }
            if !s.member {
                // Top-level library Kotlin function (e.g. `kotlin.text.capitalize`, `kotlin.collections.sumBy`).
                if s.owner.is_empty() {
                    return None;
                }
                let list = cx.w.cp.callables(&s.owner, &s.name);
                let idx = match_lib_callable(s, &list)?;
                let anns = cx.w.cp.callable_anns(&s.owner, &s.name);
                let top = anns.get(idx)?.as_ref()?;
                return warn(lib_kotlin_dep(&top.member.anns));
            }
            match cx.class(&s.owner) {
                Some(Cls::Lib(l)) if l.origin == cp::Origin::Java => {
                    if s.flags & flag::STATIC == 0 && mapped_java(&l.fq) {
                        return None;
                    }
                    Some(m.java.clone())
                }
                Some(Cls::Lib(l)) if l.origin == cp::Origin::Kotlin => {
                    let idx = match_lib_callable(s, &l.members)?;
                    let ca = cx.w.cp.class_anns(&l.fq)?;
                    warn(lib_kotlin_dep(&ca.members.get(idx)?.as_ref()?.anns))
                }
                _ => None,
            }
        }
    }
}

/// The simple name of a qualified one.
fn simple(fq: &str) -> &str {
    fq.rsplit('.').next().unwrap_or(fq)
}

/// Whether the file imports `path` under the name `name`.
fn imported_as(cx: &Sem, path: &str, name: &str) -> bool {
    cx.fs.imports.iter().any(|i| i.aliased && !i.star && &*i.name == name && &*i.path == path)
}

/// Whether the file imports `owner.member` under the name `name`.
fn imported_member_as(cx: &Sem, owner: &str, member: &str, name: &str) -> bool {
    cx.fs.imports.iter().any(|i| i.aliased && !i.star && &*i.name == name && i.path.strip_prefix(owner).and_then(|r| r.strip_prefix('.')) == Some(member))
}

/// Whether the compiler's `DEPRECATION` warning at a node is, or may be, suppressed. Besides
/// `@Suppress("DEPRECATION")` as `compiler_suppressed` reads it, the compiler takes a constant
/// (`@Suppress(SUP)`, `@Suppress(pkg.SUP)`), an escape in the string, and `kotlin.Suppress`
/// under another name (an import alias, a typealias): where an annotation around says so, or
/// may, the rule stays silent.
fn suppressed(cx: &mut Sem, m: &mut Memo, node: u32) -> bool {
    let f = cx.f;
    for_each_scope_annotation(f, node, |a| if suppresses(cx, m, a) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }).is_break()
}

/// Whether one annotation entry around suppresses the warning, or may.
fn suppresses(cx: &mut Sem, m: &mut Memo, a: u32) -> bool {
    if let Some(&v) = m.sup.get(&a) {
        return v;
    }
    let f = cx.f;
    let tree = f.tree;
    let v = 'v: {
        let Some(args) = tree.child(a, K::ValueArgumentList) else { break 'v false };
        if f.annotation_name(a) != b"Suppress" {
            // Another name: whether it means `kotlin.Suppress` is what it resolves to.
            let Some(ty) = tree.child(a, K::TypeReference) else { break 'v true };
            if let Named::Class(fq) = written(cx, m, ty) {
                if &*fq != "kotlin.Suppress" {
                    break 'v false;
                }
            }
        }
        let literal = tree.children(args).all(|v| {
            tree.k(v) == K::ValueArgument && tree.children(v).filter(|&e| tree.k(e) != K::ValueArgumentName).all(|e| plain_strings(f, e))
        });
        !literal || names_warning(f, args, "DEPRECATION")
    };
    m.sup.insert(a, v);
    v
}

/// Whether an expression is a string literal with no escape or template in it, or an array
/// literal of them.
fn plain_strings(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    match tree.k(e) {
        K::StringTemplate => tree.children(e).all(|c| tree.k(c) == K::LiteralStringEntry),
        K::CollectionLiteral => tree.children(e).all(|c| plain_strings(f, c)),
        _ => false,
    }
}

impl Rule {
    fn call(&self, cx: &mut Sem, m: &mut Memo, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return };
        let name = name_str(f.text(callee));
        // Only a call one of whose candidates may be deprecated is narrowed to those the
        // compiler may choose: the others are not reported whichever it chooses.
        let Some(Ok(cands)) = cx.call_cands_gated(call, |cx, fitting| fitting.iter().any(|c| may_be_deprecated(cx, m, c))) else { return };
        if cands.is_empty() {
            return;
        }
        // Every candidate deprecated, with the same message.
        let mut msg: Option<Rc<str>> = None;
        for c in cands.iter() {
            let Some(d) = cand_dep(cx, m, c) else { return };
            match &msg {
                Some(prev) if *prev != d => return,
                _ => msg = Some(d),
            }
        }
        // The callee must name the declaration itself (or an `operator fun invoke` call),
        // not a typealias or a name another import brings.
        let qualified = cx.call_receiver(call).is_some();
        for c in cands.iter() {
            let is_invoke = c.sig.kind == SigKind::Fun && &*c.sig.name == "invoke" && c.sig.flags & flag::OPERATOR != 0;
            let named = match c.sig.kind {
                SigKind::Fun => is_invoke || &*c.sig.name == name || (!c.sig.member && c.sig.decl.is_some() && !qualified && imported_member_as(cx, &c.sig.owner, &c.sig.name, name)),
                SigKind::Ctor => {
                    if simple(&c.sig.owner) == name {
                        qualified || matches!(written_at(cx, m, call, name), Named::Class(fq) if *fq == *c.sig.owner)
                    } else {
                        !qualified && imported_as(cx, &c.sig.owner, name)
                    }
                }
                SigKind::Prop => false,
            };
            if !named {
                return;
            }
        }
        let Some(msg) = msg else { return };
        if suppressed(cx, m, callee) {
            return;
        }
        out.node(f, callee, format!("{} is deprecated with message \"{msg}\"", f.text_str(callee)));
    }

    fn sig_dep(&self, cx: &mut Sem, m: &mut Memo, s: &Sig) -> Option<Rc<str>> {
        let warn = |d: Dep| if let Dep::Warn(msg) = d { Some(msg) } else { None };
        if let Some(id) = s.decl {
            return warn(proj_dep(cx, m, id));
        }
        if s.flags & flag::DEPRECATED == 0 {
            return None;
        }
        if !s.member {
            if s.owner.is_empty() {
                return None;
            }
            let list = cx.w.cp.callables(&s.owner, &s.name);
            let idx = match_lib_callable(s, &list)?;
            let anns = cx.w.cp.callable_anns(&s.owner, &s.name);
            let top = anns.get(idx)?.as_ref()?;
            return warn(lib_kotlin_dep(&top.member.anns));
        }
        match cx.class(&s.owner) {
            Some(Cls::Lib(l)) if l.origin == cp::Origin::Java => {
                if s.flags & flag::STATIC == 0 && mapped_java(&l.fq) {
                    return None;
                }
                Some(m.java.clone())
            }
            Some(Cls::Lib(l)) if l.origin == cp::Origin::Kotlin => {
                let idx = match_lib_callable(s, &l.members)?;
                let ca = cx.w.cp.class_anns(&l.fq)?;
                warn(lib_kotlin_dep(&ca.members.get(idx)?.as_ref()?.anns))
            }
            _ => None,
        }
    }

    fn enum_entry_dep(&self, cx: &mut Sem, m: &mut Memo, enum_fq: &str, entry: &str) -> Option<Rc<str>> {
        let Cls::Proj(id) = cx.class(enum_fq)? else { return None };
        let fs = &cx.w.files[id.0 as usize];
        let child = fs.decls[id.1 as usize]
            .children
            .iter()
            .copied()
            .find(|&c| fs.decls[c as usize].kind == DeclKind::EnumEntry && &*fs.decls[c as usize].name == entry)?;
        match proj_dep(cx, m, (id.0, child)) {
            Dep::Warn(msg) => Some(msg),
            _ => None,
        }
    }

    fn report_if_unsuppressed(&self, cx: &mut Sem, m: &mut Memo, node: u32, msg: Rc<str>, out: &mut Sink) {
        if suppressed(cx, m, node) {
            return;
        }
        let f = cx.f;
        out.node(f, node, format!("{} is deprecated with message \"{msg}\"", f.text_str(node)));
    }

    fn name_ref(&self, cx: &mut Sem, m: &mut Memo, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(p) = tree.parent_of(n) else { return };
        let pk = tree.k(p);
        // Skip non-expression contexts and callees/callable-ref RHS handled separately.
        if matches!(
            pk,
            K::ImportDirective
                | K::PackageDirective
                | K::UserType
                | K::TypeReference
                | K::ValueArgumentName
                | K::Labeled
                | K::LabelQualifier
                | K::AnnotationEntry
                | K::OperationRef
        ) {
            return;
        }
        if pk == K::Call && tree.first_child(p) == Some(n) {
            return;
        }
        if pk == K::CallableRef && tree.last_child(p) == Some(n) {
            return;
        }
        let written = name_str(f.text(n));
        // Qualified selector: `recv.name` / `recv?.name`.
        if matches!(pk, K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(n) {
            let Some(recv) = tree.first_child(p).filter(|&r| r != n) else { return };
            // Package or outer-class qualifier: `pkg.OldObject`, `Outer.OldNested`, `E.B`.
            let recv_val = if tree.k(recv) == K::NameRef {
                Some(cx.resolve_value(recv, f.text(recv)))
            } else {
                None
            };
            if let Some(Val::Classifier(fq)) = &recv_val {
                if let Some(msg) = self.enum_entry_dep(cx, m, fq, written) {
                    self.report_if_unsuppressed(cx, m, n, msg, out);
                    return;
                }
                let nested = format!("{fq}.{written}");
                if let Dep::Warn(msg) = class_dep(cx, m, &nested) {
                    self.report_if_unsuppressed(cx, m, n, msg, out);
                    return;
                }
            }
            if let Some(Val::Package(pkg)) = &recv_val {
                let full = if pkg.is_empty() { written.to_string() } else { format!("{pkg}.{written}") };
                if let Dep::Warn(msg) = class_dep(cx, m, &full) {
                    self.report_if_unsuppressed(cx, m, n, msg, out);
                    return;
                }
                let hits = cx.w.top_level(pkg, written);
                if hits.len() == 1 {
                    let id = hits[0];
                    if cx.w.decl(id).kind == DeclKind::Prop {
                        if let Dep::Warn(msg) = proj_dep(cx, m, id) {
                            self.report_if_unsuppressed(cx, m, n, msg, out);
                        }
                    }
                }
                return;
            }
            // Member property or extension property on receiver type.
            let t = cx.sem_type_or_companion(recv);
            if !matches!(t, Ty::Unknown) {
                let (mems, complete) = cx.members(&t, written);
                let props: Vec<_> = mems.into_iter().filter(|mem| mem.sig.kind == SigKind::Prop).collect();
                if complete && props.len() == 1 {
                    if let Some(msg) = self.sig_dep(cx, m, &props[0].sig) {
                        self.report_if_unsuppressed(cx, m, n, msg, out);
                    }
                    return;
                }
                if props.is_empty() {
                    if let Ok(Some(getter)) = cx.java_getter(recv, n) {
                        // A subclass override (e.g. `MyDate.getYear`) is not deprecated by what it overrides.
                        let (gmems, gcomplete) = cx.members(&t, &getter.sig.name);
                        let overridden_clean = !gcomplete
                            || gmems.iter().any(|mem| {
                                mem.sig.kind == SigKind::Fun
                                    && mem.sig.params.is_empty()
                                    && mem.sig.decl.is_some()
                                    && self.sig_dep(cx, m, &mem.sig).is_none()
                            });
                        if !overridden_clean {
                            if let Some(msg) = self.sig_dep(cx, m, &getter.sig) {
                                self.report_if_unsuppressed(cx, m, n, msg, out);
                            }
                        }
                        return;
                    }
                    // Extension property on receiver type.
                    let sc = cx.scan_scopes(cx.fs, written);
                    if !sc.unknown_explicit && !sc.unknown_star {
                        let exts: Vec<_> = sc.exts.iter().filter(|s| s.kind == SigKind::Prop).cloned().collect();
                        if exts.len() == 1 {
                            if let Some(msg) = self.sig_dep(cx, m, &exts[0]) {
                                self.report_if_unsuppressed(cx, m, n, msg, out);
                            }
                        }
                    }
                }
            }
            return;
        }
        // Unqualified name ref (including qualifier LHS like `OldClass.create()`, `OldObject`,
        // `OldClass::oldMember`, `ClsLit::class`, `oldVal`, `DEP_CONST`).
        match cx.resolve_value(n, f.text(n)) {
            Val::Classifier(fq) => {
                // Avoid double-reporting if parent is `DotQualified` whose selector is a
                // constructor call on this class (already reported at type/call) — wait:
                // `OldClass.create()` DOES report `OldClass` at col 5 in Kotlin!
                if let Dep::Warn(msg) = class_dep(cx, m, &fq) {
                    self.report_if_unsuppressed(cx, m, n, msg, out);
                }
            }
            Val::EnumEntry(fq) => {
                if let Some((enum_fq, entry)) = fq.rsplit_once('.') {
                    if let Some(msg) = self.enum_entry_dep(cx, m, enum_fq, entry) {
                        self.report_if_unsuppressed(cx, m, n, msg, out);
                    }
                }
            }
            Val::Member(mem) if mem.sig.kind == SigKind::Prop => {
                if let Some(msg) = self.sig_dep(cx, m, &mem.sig) {
                    self.report_if_unsuppressed(cx, m, n, msg, out);
                }
            }
            Val::Top(sigs) if !sigs.is_empty() => {
                let mut msg: Option<Rc<str>> = None;
                for s in &sigs {
                    if s.kind != SigKind::Prop {
                        return;
                    }
                    let Some(d) = self.sig_dep(cx, m, s) else { return };
                    match &msg {
                        Some(prev) if *prev != d => return,
                        _ => msg = Some(d),
                    }
                }
                if let Some(msg) = msg {
                    self.report_if_unsuppressed(cx, m, n, msg, out);
                }
            }
            _ => {}
        }
    }

    fn callable_ref(&self, cx: &mut Sem, m: &mut Memo, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(rhs) = tree.last_child(n).filter(|&c| tree.k(c) == K::NameRef) else { return };
        let written = name_str(f.text(rhs));
        let lhs = tree.first_child(n).filter(|&c| c != rhs);
        let mut sigs: Vec<Arc<Sig>> = Vec::new();
        match lhs {
            None => {
                let sc = cx.scan_scopes(cx.fs, written);
                if sc.unknown_explicit || sc.unknown_star {
                    return;
                }
                for lvl in &sc.levels {
                    for s in lvl.iter() {
                        if matches!(s.kind, SigKind::Fun | SigKind::Prop) && s.recv.is_none() {
                            sigs.push(s.clone());
                        }
                    }
                    if !sigs.is_empty() {
                        break;
                    }
                }
            }
            Some(r) => {
                let t = if tree.k(r) == K::TypeReference {
                    cx.type_of_ref(r)
                } else {
                    cx.sem_type_or_companion(r)
                };
                if matches!(t, Ty::Unknown) {
                    return;
                }
                let (mems, complete) = cx.members(&t, written);
                if !complete {
                    return;
                }
                for mem in mems {
                    if matches!(mem.sig.kind, SigKind::Fun | SigKind::Prop) {
                        sigs.push(mem.sig);
                    }
                }
            }
        }
        if sigs.is_empty() {
            return;
        }
        let mut msg: Option<Rc<str>> = None;
        for s in &sigs {
            let Some(d) = self.sig_dep(cx, m, s) else { return };
            match &msg {
                Some(prev) if *prev != d => return,
                _ => msg = Some(d),
            }
        }
        if let Some(msg) = msg {
            self.report_if_unsuppressed(cx, m, rhs, msg, out);
        }
    }

    fn binary(&self, cx: &mut Sem, m: &mut Memo, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let op_bytes = f.op_text(n);
        let (op_name, is_symbol) = match op_bytes {
            b"+" => ("plus", true),
            b"-" => ("minus", true),
            b"*" => ("times", true),
            b"/" => ("div", true),
            b"%" => ("rem", true),
            b".." => ("rangeTo", true),
            b"..<" => ("rangeUntil", true),
            _ if op_bytes.first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_' || *b == b'`') => {
                let Ok(s) = std::str::from_utf8(op_bytes) else { return };
                (s.trim_matches('`'), false)
            }
            _ => return,
        };
        let Some(lhs) = tree.first_child(n) else { return };
        let Some(op_node) = tree.child(n, K::OperationRef) else { return };
        let t = cx.type_of(lhs);
        if matches!(t, Ty::Unknown) {
            return;
        }
        let mut sigs: Vec<Arc<Sig>> = Vec::new();
        let (mems, complete) = cx.members(&t, op_name);
        if complete {
            for mem in mems {
                if mem.sig.kind == SigKind::Fun && mem.sig.params.len() == 1 && (!is_symbol || mem.sig.flags & flag::OPERATOR != 0) {
                    sigs.push(mem.sig);
                }
            }
        }
        if sigs.is_empty() && !is_symbol {
            let sc = cx.scan_scopes(cx.fs, op_name);
            if !sc.unknown_explicit && !sc.unknown_star {
                for s in sc.exts.iter() {
                    if s.kind == SigKind::Fun && s.params.len() == 1 {
                        sigs.push(s.clone());
                    }
                }
            }
        }
        if sigs.is_empty() {
            return;
        }
        let mut msg: Option<Rc<str>> = None;
        for s in &sigs {
            let Some(d) = self.sig_dep(cx, m, s) else { return };
            match &msg {
                Some(prev) if *prev != d => return,
                _ => msg = Some(d),
            }
        }
        if let Some(msg) = msg {
            self.report_if_unsuppressed(cx, m, op_node, msg, out);
        }
    }

    fn array_access(&self, cx: &mut Sem, m: &mut Memo, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(recv) = tree.first_child(n) else { return };
        let t = cx.type_of(recv);
        if matches!(t, Ty::Unknown) {
            return;
        }
        let (mems, complete) = cx.members(&t, "get");
        if !complete {
            return;
        }
        let ops: Vec<_> = mems.into_iter().filter(|mem| mem.sig.kind == SigKind::Fun && mem.sig.flags & flag::OPERATOR != 0).collect();
        if ops.is_empty() {
            return;
        }
        let mut msg: Option<Rc<str>> = None;
        for mem in &ops {
            let Some(d) = self.sig_dep(cx, m, &mem.sig) else { return };
            match &msg {
                Some(prev) if *prev != d => return,
                _ => msg = Some(d),
            }
        }
        if let Some(msg) = msg {
            self.report_if_unsuppressed(cx, m, n, msg, out);
        }
    }

    fn type_ref(&self, cx: &mut Sem, m: &mut Memo, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        // A user type, nullable or not: not a function type, nor one with annotations.
        let Some(first) = tree.first_child(n) else { return };
        let plain = match tree.k(first) {
            K::UserType => true,
            K::NullableType => tree.children(first).count() == 1 && tree.first_child(first).is_some_and(|u| tree.k(u) == K::UserType),
            _ => false,
        };
        if !plain {
            return;
        }
        // A `vararg` parameter's own type: the compiler reports nothing there (it does inside it).
        if tree.parent_of(n).is_some_and(|p| tree.k(p) == K::ValueParameter && f.has_modifier(p, Soft::Vararg)) {
            return;
        }
        let parent = tree.parent_of(n).map(|p| tree.k(p));
        let mut found: [Option<Rc<str>>; 2] = [None, None];
        match written(cx, m, n) {
            Named::Class(fq) => {
                let class = class_dep(cx, m, &fq);
                match parent {
                    // `: C(…)`: the class at the type, and the constructor called at the call,
                    // which starts at the same place.
                    Some(K::SuperTypeCallEntry) => {
                        let ctor = ctors_dep(cx, m, &fq);
                        if class == Dep::Unknown || ctor == Dep::Unknown {
                            return;
                        }
                        for (slot, d) in found.iter_mut().zip([class, ctor]) {
                            if let Dep::Warn(msg) = d {
                                *slot = Some(msg);
                            }
                        }
                    }
                    _ => {
                        let Dep::Warn(msg) = class else { return };
                        // An annotation's class: where its constructor may be deprecated too,
                        // what the compiler says there is not worked out.
                        if parent == Some(K::AnnotationEntry) && ctors_dep(cx, m, &fq) != Dep::No {
                            return;
                        }
                        found[0] = Some(msg);
                    }
                }
            }
            Named::ProjAlias(id) if !matches!(parent, Some(K::SuperTypeCallEntry | K::AnnotationEntry)) => {
                let Dep::Warn(msg) = proj_dep(cx, m, id) else { return };
                found[0] = Some(msg);
            }
            _ => return,
        }
        if found.iter().all(Option::is_none) || suppressed(cx, m, n) {
            return;
        }
        for msg in found.into_iter().flatten() {
            out.node(f, n, format!("{} is deprecated with message \"{msg}\"", f.text_str(n)));
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    // The calls, references, operators and type references of the file, in order, with what is
    // worked out kept for the rest of it.
    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let tree = cx.f.tree;
        let mut m = Memo::new();
        for n in 0..tree.len() as u32 {
            match tree.k(n) {
                K::Call => self.call(cx, &mut m, n, out),
                K::NameRef => self.name_ref(cx, &mut m, n, out),
                K::CallableRef => self.callable_ref(cx, &mut m, n, out),
                K::Binary => self.binary(cx, &mut m, n, out),
                K::ArrayAccess => self.array_access(cx, &mut m, n, out),
                K::TypeReference => self.type_ref(cx, &mut m, n, out),
                _ => {}
            }
        }
    }
}
