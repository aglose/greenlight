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
use crate::sem::flow::{compiler_suppressed, scope_annotations};
use crate::sem::infer::Cand;
use crate::sem::stub::{flag, DeclId, DeclKind, DepLevel, Piece, NONE};
use crate::sem::ty::Ty;
use crate::sem::{name_str, Cls, Sem, SigKind, Written};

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
    Warn(String),
    /// Anything else: deprecated at another level, or what it is cannot be told.
    Unknown,
}

const JAVA: &str = "Deprecated in Java";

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
fn proj_dep(cx: &mut Sem, id: DeclId) -> Dep {
    let w = cx.w;
    let d = w.decl(id);
    let Some(dep) = d.dep.as_deref() else { return Dep::No };
    if d.flags & (flag::EXPECT | flag::ACTUAL) != 0 || dep.level != DepLevel::Warning {
        return Dep::Unknown;
    }
    let Some(pieces) = dep.msg.as_deref() else { return Dep::Unknown };
    let top = d.parent == NONE;
    let ctx = cx.decl_ctx(id, false);
    match cx.resolve_text(&dep.ann, &ctx) {
        Ty::Class { fq, .. } if &*fq == "kotlin.Deprecated" => {}
        _ => return Dep::Unknown,
    }
    // A constant named in a member's annotation may be a member of the classes around.
    if !top && pieces.iter().any(|p| matches!(p, Piece::Ref(_))) {
        return Dep::Unknown;
    }
    let mut out = String::new();
    if !pieces_text(cx, id.0, pieces, &mut out, 0) {
        return Dep::Unknown;
    }
    Dep::Warn(out)
}

/// Appends the value of a string constant written in file `fi` of the project.
fn pieces_text(cx: &Sem, fi: u32, pieces: &[Piece], out: &mut String, depth: u32) -> bool {
    for p in pieces {
        match p {
            Piece::Lit(s) => out.push_str(s),
            Piece::Ref(name) => {
                if depth > 8 {
                    return false;
                }
                let Some((cfi, value)) = top_const(cx, fi, name) else { return false };
                if !pieces_text(cx, cfi, &value, out, depth + 1) {
                    return false;
                }
            }
        }
    }
    true
}

/// The top-level `const val` a simple name in file `fi` means: one imported by that name, else
/// one of the file's package. Its file and value as written.
fn top_const(cx: &Sem, fi: u32, name: &str) -> Option<(u32, Vec<Piece>)> {
    let fs = &cx.w.files[fi as usize];
    let found = match fs.imports.iter().find(|i| !i.star && &*i.name == name) {
        Some(imp) => {
            let (pkg, last) = imp.path.rsplit_once('.').unwrap_or(("", &imp.path));
            cx.w.top_level(pkg, last)
        }
        None => cx.w.top_level(&fs.package, name),
    };
    let [id] = found else { return None };
    let d = cx.w.decl(*id);
    if d.kind != DeclKind::Prop || d.flags & flag::CONST == 0 {
        return None;
    }
    Some((id.0, d.const_str.as_deref()?.to_vec()))
}

/// A classifier's own deprecation.
fn class_dep(cx: &mut Sem, fq: &str) -> Dep {
    match cx.class(fq) {
        Some(Cls::Proj(id)) => proj_dep(cx, id),
        Some(Cls::Lib(l)) => {
            let flagged = l.flags & cp::class_flags::DEPRECATED != 0;
            match l.origin {
                cp::Origin::Java if flagged => Dep::Warn(JAVA.into()),
                cp::Origin::Java => Dep::No,
                _ if flagged => Dep::Unknown,
                cp::Origin::Builtin => Dep::Unknown,
                _ => Dep::No,
            }
        }
        None => Dep::Unknown,
    }
}

/// The deprecation every constructor of a class has, where they all have the same one: what a
/// call of one of them certainly has, whichever it is.
fn ctors_dep(cx: &mut Sem, fq: &str) -> Dep {
    let deps: Vec<Dep> = match cx.class(fq) {
        Some(Cls::Proj(id)) => {
            let fs = &cx.w.files[id.0 as usize];
            let ctors: Vec<DeclId> = fs.decls[id.1 as usize].children.iter().filter(|&&c| fs.decls[c as usize].kind == DeclKind::Ctor).map(|&c| (id.0, c)).collect();
            if ctors.is_empty() {
                // The constructor a class without one has.
                return Dep::No;
            }
            ctors.into_iter().map(|c| proj_dep(cx, c)).collect()
        }
        Some(Cls::Lib(l)) => {
            let java = l.origin == cp::Origin::Java;
            l.members
                .iter()
                .filter(|m| m.kind == cp::CallableKind::Ctor)
                .map(|m| match (java, m.flags & cp::callable_flags::DEPRECATED != 0) {
                    (true, true) => Dep::Warn(JAVA.into()),
                    (_, false) => Dep::No,
                    (false, true) => Dep::Unknown,
                })
                .collect()
        }
        None => return Dep::Unknown,
    };
    match deps.split_first() {
        Some((d, rest)) if rest.iter().all(|o| o == d) => d.clone(),
        _ => Dep::Unknown,
    }
}

/// A call candidate's deprecation as the compiler reports it at the callee.
fn cand_dep(cx: &mut Sem, c: &Cand) -> Dep {
    let s = &c.sig;
    if s.flags & flag::FN_INVOKE != 0 {
        return Dep::Unknown;
    }
    match s.kind {
        SigKind::Prop => Dep::Unknown,
        SigKind::Ctor => {
            // The class's own deprecation is reported first, as the compiler does.
            match class_dep(cx, &s.owner) {
                Dep::No => {}
                other => return other,
            }
            match s.decl {
                Some(id) => proj_dep(cx, id),
                None => match cx.class(&s.owner) {
                    // The constructor a class without one has.
                    Some(Cls::Proj(_)) => Dep::No,
                    Some(Cls::Lib(l)) if l.origin == cp::Origin::Java => lib_flag(s.flags),
                    _ => Dep::Unknown,
                },
            }
        }
        SigKind::Fun => {
            if let Some(id) = s.decl {
                return proj_dep(cx, id);
            }
            if !s.member {
                // A library's top-level function, or a local one.
                return if s.owner.is_empty() || s.flags & flag::DEPRECATED != 0 { Dep::Unknown } else { Dep::No };
            }
            match cx.class(&s.owner) {
                Some(Cls::Lib(l)) if l.origin == cp::Origin::Java => {
                    if s.flags & flag::STATIC == 0 && mapped_java(&l.fq) {
                        return Dep::Unknown;
                    }
                    lib_flag(s.flags)
                }
                Some(Cls::Lib(l)) if l.origin == cp::Origin::Kotlin && s.flags & flag::DEPRECATED == 0 => Dep::No,
                // Kotlin's deprecations are not read; a member the project's class has without a
                // declaration (`copy`, `values`) is not either.
                _ => Dep::Unknown,
            }
        }
    }
}

fn lib_flag(flags: u32) -> Dep {
    if flags & flag::DEPRECATED != 0 {
        Dep::Warn(JAVA.into())
    } else {
        Dep::No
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

/// Whether the compiler's `DEPRECATION` warning at a node is, or may be, suppressed. Besides
/// `@Suppress("DEPRECATION")` as `compiler_suppressed` reads it, the compiler takes a constant
/// (`@Suppress(SUP)`, `@Suppress(pkg.SUP)`), an escape in the string, and `kotlin.Suppress`
/// under another name (an import alias, a typealias): where an annotation around says so, or
/// may, the rule stays silent.
fn suppressed(cx: &mut Sem, node: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if compiler_suppressed(f, node, "DEPRECATION") {
        return true;
    }
    for a in scope_annotations(f, node) {
        let Some(args) = tree.child(a, K::ValueArgumentList) else { continue };
        let literal = tree.children(args).all(|v| {
            tree.k(v) == K::ValueArgument && tree.children(v).filter(|&e| tree.k(e) != K::ValueArgumentName).all(|e| plain_strings(f, e))
        });
        if f.annotation_name(a) == b"Suppress" {
            if !literal {
                return true;
            }
            continue;
        }
        // Another name: whether it means `kotlin.Suppress` is what it resolves to.
        let Some(ty) = tree.child(a, K::TypeReference) else { return true };
        match cx.written_classifier(ty) {
            Some(Written::Class(fq)) if fq != "kotlin.Suppress" => continue,
            _ => {}
        }
        let names = tree.descendants(args).any(|s| {
            tree.k(s) == K::LiteralStringEntry && {
                let t = f.text(s);
                t == b"warnings" || t.eq_ignore_ascii_case(b"DEPRECATION")
            }
        });
        if !literal || names {
            return true;
        }
    }
    false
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
    fn call(&self, cx: &mut Sem, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return };
        let name = name_str(f.text(callee)).to_string();
        let Ok(cands) = cx.call_cands_rc(call) else { return };
        if cands.is_empty() {
            return;
        }
        let qualified = cx.call_receiver(call).is_some();
        let mut msg: Option<String> = None;
        for c in cands.iter() {
            // The callee must name the declaration itself: not an `invoke`, a typealias or a
            // name another import brings.
            let named = match c.sig.kind {
                SigKind::Fun => &*c.sig.name == name || (!c.sig.member && c.sig.decl.is_some() && !qualified && imported_as(cx, &format!("{}.{}", c.sig.owner, c.sig.name), &name)),
                SigKind::Ctor => {
                    if simple(&c.sig.owner) == name {
                        qualified || cx.written_classifier_at(call, &name) == Some(Written::Class(c.sig.owner.to_string()))
                    } else {
                        !qualified && imported_as(cx, &c.sig.owner, &name)
                    }
                }
                SigKind::Prop => false,
            };
            if !named {
                return;
            }
            let Dep::Warn(m) = cand_dep(cx, c) else { return };
            match &msg {
                Some(prev) if *prev != m => return,
                _ => msg = Some(m),
            }
        }
        let Some(m) = msg else { return };
        if suppressed(cx, callee) {
            return;
        }
        out.node(f, callee, format!("{} is deprecated with message \"{m}\"", f.text_str(callee)));
    }

    fn type_ref(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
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
        let mut found: Vec<String> = Vec::new();
        match cx.written_classifier(n) {
            Some(Written::Class(fq)) => {
                let class = class_dep(cx, &fq);
                match parent {
                    // `: C(…)`: the class at the type, and the constructor called at the call,
                    // which starts at the same place.
                    Some(K::SuperTypeCallEntry) => {
                        let ctor = ctors_dep(cx, &fq);
                        if class == Dep::Unknown || ctor == Dep::Unknown {
                            return;
                        }
                        found.extend([class, ctor].into_iter().filter_map(|d| if let Dep::Warn(m) = d { Some(m) } else { None }));
                    }
                    Some(K::AnnotationEntry) if ctors_dep(cx, &fq) != Dep::No => return,
                    _ => {
                        if let Dep::Warn(m) = class {
                            found.push(m);
                        }
                    }
                }
            }
            Some(Written::ProjAlias(id)) if !matches!(parent, Some(K::SuperTypeCallEntry | K::AnnotationEntry)) => {
                if let Dep::Warn(m) = proj_dep(cx, id) {
                    found.push(m);
                }
            }
            _ => return,
        }
        if found.is_empty() || suppressed(cx, n) {
            return;
        }
        for m in found {
            out.node(f, n, format!("{} is deprecated with message \"{m}\"", f.text_str(n)));
        }
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::TypeReference]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        match cx.f.tree.k(n) {
            K::Call => self.call(cx, n, out),
            K::TypeReference => self.type_ref(cx, n, out),
            _ => {}
        }
    }
}
