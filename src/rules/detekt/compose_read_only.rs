//! What compose-rules' typed checks ask the Analysis API (compose-rules 0.6.10, the detekt
//! flavour: `Composables.analysis.kt`, `KtCallExpressions.analysis.kt`,
//! `KtSimpleNameExpressions.analysis.kt`, `KtDotQualifiedExpressions.analysis.kt`,
//! `KtLambdaExpressions.analysis.kt`, `KtProperties.analysis.kt`, `KtExpressions.analysis.kt`),
//! answered by greenlight's resolver for `InvalidReadOnlyComposable`, `MissingReadOnlyComposable`,
//! `UnnecessaryComposable` and `VarsWithoutStateBacking`.
//!
//! Every question has three answers (`Tri`): yes, no, and `None` for "cannot tell", on which the
//! rules stay silent. The original wraps each question in `runCatching { … }.getOrDefault(false)`
//! and reads a call it cannot resolve as "no"; here that is unknown, never "no".
//!
//! Annotations are read as the symbols carry them: an annotation entry counts when its class
//! resolves to `androidx.compose.runtime.Composable` (or `ReadOnlyComposable`); an entry that does
//! not resolve makes the answer unknown, unless another entry already says yes. A library
//! function's annotations are its class file's (both have binary retention). A property's
//! `@get:Composable` is not read (whether the Analysis API puts it on the getter is not
//! established): unknown.

use crate::classpath as cp;
use crate::rules::detekt::compose_common;
use crate::rules::lint::types::callees_of;
use crate::rules::prelude::*;
use crate::sem::fx::FxMap;
use crate::sem::infer::{ArgPos, Val};
use crate::sem::stub::{flag, DeclId};
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, Level, Local, Sem, Sig, SigKind};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) const COMPOSABLE: &str = "androidx.compose.runtime.Composable";
pub(crate) const READ_ONLY: &str = "androidx.compose.runtime.ReadOnlyComposable";
const COMPOSITION_LOCAL: &str = "androidx.compose.runtime.CompositionLocal";

pub(crate) type Tri = Option<bool>;

/// `a || b` over three values.
pub(crate) fn or(a: Tri, b: Tri) -> Tri {
    match (a, b) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// What holds for every candidate: equal answers, or unknown.
fn agree(acc: &mut Option<Tri>, x: Tri) {
    *acc = Some(match *acc {
        None => x,
        Some(prev) if prev == x => x,
        Some(_) => None,
    });
}

/// Whether a declaration is `@Composable` and whether it is `@ReadOnlyComposable`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Marks {
    pub composable: Tri,
    pub read_only: Tri,
}

const UNKNOWN: Marks = Marks { composable: None, read_only: None };
const PLAIN: Marks = Marks { composable: Some(false), read_only: Some(false) };

fn marks_of(names: &[Option<String>]) -> Marks {
    let has = |fq: &str| {
        if names.iter().any(|n| n.as_deref() == Some(fq)) {
            Some(true)
        } else if names.iter().any(Option::is_none) {
            None
        } else {
            Some(false)
        }
    };
    Marks { composable: has(COMPOSABLE), read_only: has(READ_ONLY) }
}

fn merge(acc: &mut Option<Marks>, m: Marks) {
    *acc = Some(match *acc {
        None => m,
        Some(p) => Marks { composable: if p.composable == m.composable { m.composable } else { None }, read_only: if p.read_only == m.read_only { m.read_only } else { None } },
    });
}

/// The use-site target of an annotation entry (`get` in `@get:Composable`), if one is written.
fn entry_target<'a>(f: &KtFile<'a>, entry: u32) -> Option<&'a str> {
    let holder = match f.tree.parent_of(entry) {
        Some(p) if f.tree.k(p) == K::Annotation => p,
        _ => entry,
    };
    let text = f.text_str(holder);
    let t = text.strip_prefix('@')?;
    let end = t.find(|c: char| !c.is_ascii_alphabetic())?;
    (end > 0 && t[end..].trim_start().starts_with(':')).then(|| &t[..end])
}

/// The getter of a property node: its accessor that starts with `get`.
pub(crate) fn getter_of(f: &KtFile, prop: u32) -> Option<u32> {
    f.tree.children(prop).find(|&c| f.tree.k(c) == K::PropertyAccessor && is_getter(f, c))
}

/// Whether an accessor is a getter (`get`, with or without a body).
pub(crate) fn is_getter(f: &KtFile, accessor: u32) -> bool {
    let r = f.tok_range(accessor);
    let from = f.tree.child(accessor, K::ModifierList).map_or(r.start, |m| f.tok_range(m).end);
    r.contains(&from) && f.tok_text(from) == b"get"
}

/// The qualified name of an annotation entry of this file's class, `None` if it does not resolve.
fn entry_fq(cx: &mut Sem, entry: u32) -> Option<String> {
    let tref = cx.f.tree.child(entry, K::TypeReference)?;
    let t = cx.type_of_ref(tref);
    ty::fq_of(&t).map(str::to_string)
}

/// The annotations of a declaration of this file as its symbol has them (`getter`: those of a
/// property's getter). `text`: an entry written `@Composable` counts whatever it resolves to, as
/// `hasComposableAnnotationText` does in `isComposable()`.
pub(crate) fn node_marks(cx: &mut Sem, node: u32, getter: bool, text: bool) -> Marks {
    let f = cx.f;
    // A getter's symbol has its own annotations and its property's `@get:` ones.
    let (accessor, prop) = match f.tree.k(node) {
        K::PropertyAccessor => (Some(node), f.tree.parent_of(node).filter(|&p| f.tree.k(p) == K::Property && is_getter(f, node))),
        _ if getter => (getter_of(f, node), Some(node)),
        _ => (None, None),
    };
    let mut entries: Vec<u32> = Vec::new();
    match accessor {
        Some(a) => entries.extend(compose_common::annotation_entries(f, a)),
        None if prop.is_none() => entries.extend(compose_common::annotation_entries(f, node)),
        None => {}
    }
    let own = entries.len();
    if let Some(p) = prop {
        entries.extend(compose_common::annotation_entries(f, p).filter(|&e| entry_target(f, e) == Some("get")));
    }
    let mut names = Vec::with_capacity(entries.len());
    for (i, e) in entries.into_iter().enumerate() {
        // A use-site target on a function's own annotation: not read.
        if i < own && accessor.is_none() && entry_target(f, e).is_some() {
            return UNKNOWN;
        }
        names.push(entry_fq(cx, e));
    }
    let mut m = marks_of(&names);
    // `hasComposableAnnotationText`: the declaration's own entries (an accessor's, not its
    // property's).
    let text_owner = accessor.unwrap_or(node);
    if text && (accessor.is_some() || prop.is_none()) && compose_common::is_composable(f, text_owner) {
        m.composable = Some(true);
    }
    m
}

/// The annotations of one project file's declarations, as written (for the files other than the
/// one analysed: their trees are not at hand, so they are parsed again, once).
#[derive(Default)]
struct FileAnns {
    /// By the declaration's index in the file's stub: its entries (target, type as written), and
    /// for a property its getter's.
    decls: FxMap<u32, (Vec<(Option<Box<str>>, Box<str>)>, Vec<Box<str>>, bool)>,
}

/// What the rules keep between files: other files' annotations, and the names of the project's
/// functions.
#[derive(Default)]
pub(crate) struct Cache {
    files: Mutex<FxMap<u32, Arc<FileAnns>>>,
    fun_names: OnceLock<HashSet<Box<str>>>,
}

impl Cache {
    fn file(&self, cx: &Sem, fi: u32) -> Arc<FileAnns> {
        if let Some(a) = self.files.lock().unwrap_or_else(|e| e.into_inner()).get(&fi) {
            return a.clone();
        }
        let fs = &cx.w.files[fi as usize];
        let mut out = FileAnns::default();
        if fs.src.contains(&b'@') {
            cx.w.with_file(fi, cx.fs.file, cx.f, |f| {
                for (i, d) in fs.decls.iter().enumerate() {
                    if d.node >= f.tree.len() {
                        continue;
                    }
                    let text = |e: u32| -> Box<str> { f.tree.child(e, K::TypeReference).map(|t| f.text_str(t)).unwrap_or("").split('<').next().unwrap_or("").trim().into() };
                    let own: Vec<_> = compose_common::annotation_entries(f, d.node).map(|e| (entry_target(f, e).map(Into::into), text(e))).collect();
                    let getter = getter_of(f, d.node);
                    let g: Vec<_> = getter.map(|g| compose_common::annotation_entries(f, g).map(text).collect()).unwrap_or_default();
                    let g_text = getter.is_some_and(|g| compose_common::is_composable(f, g));
                    if !own.is_empty() || !g.is_empty() {
                        out.decls.insert(i as u32, (own, g, g_text));
                    }
                }
            });
        }
        let a = Arc::new(out);
        self.files.lock().unwrap_or_else(|e| e.into_inner()).insert(fi, a.clone());
        a
    }

    /// The names of every function the project declares (top-level, members), and of the local
    /// functions of this file.
    fn project_fun(&self, cx: &Sem, name: &str) -> bool {
        let names = self.fun_names.get_or_init(|| {
            let mut s = HashSet::new();
            for file in &cx.w.files {
                for d in &file.decls {
                    if d.kind == crate::sem::stub::DeclKind::Fun {
                        s.insert(d.name.clone());
                    }
                }
            }
            s
        });
        if names.contains(name) {
            return true;
        }
        let f = cx.f;
        (0..f.tree.len()).any(|n| f.tree.k(n) == K::Fun && f.name(n).map(crate::sem::name_b) == Some(name.as_bytes()))
    }
}

/// The marks of a project declaration (`getter`: of a property's getter).
fn decl_marks(cx: &mut Sem, cache: &Cache, id: DeclId, getter: bool, text: bool) -> Marks {
    let fs_file = cx.w.files[id.0 as usize].file;
    let node = cx.w.decl(id).node;
    if fs_file == cx.fs.file {
        return node_marks(cx, node, getter, text);
    }
    let anns = cache.file(cx, id.0);
    let Some((own, g, g_text)) = anns.decls.get(&id.1) else { return PLAIN };
    let ctx = cx.decl_ctx(id, false);
    let mut names = Vec::new();
    if getter {
        for t in g.iter().chain(own.iter().filter(|(t, _)| t.as_deref() == Some("get")).map(|(_, t)| t)) {
            let r = cx.resolve_text(t, &ctx);
            names.push(ty::fq_of(&r).map(str::to_string));
        }
    } else {
        for (target, t) in own {
            if target.is_some() {
                return UNKNOWN;
            }
            let r = cx.resolve_text(t, &ctx);
            names.push(ty::fq_of(&r).map(str::to_string));
        }
    }
    let mut m = marks_of(&names);
    if text && getter && *g_text {
        m.composable = Some(true);
    }
    m
}

/// `lint::types`' `lib_index`: the member of a library class (or package) a signature is.
fn lib_index(members: &[cp::Callable], sig: &Sig) -> Option<usize> {
    let mut found = None;
    for (i, m) in members.iter().enumerate() {
        let kind = match m.kind {
            cp::CallableKind::Fun => SigKind::Fun,
            cp::CallableKind::Ctor => SigKind::Ctor,
            cp::CallableKind::Prop | cp::CallableKind::JavaField => SigKind::Prop,
        };
        if kind != sig.kind || (kind != SigKind::Ctor && (m.name != sig.name || m.ret != sig.ret)) || m.receiver != sig.recv || m.params.len() != sig.params.len() {
            continue;
        }
        if !m.params.iter().zip(&sig.params).all(|(p, s)| p.ty == s.ty && p.vararg == s.vararg) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(i);
    }
    found
}

/// The marks of a library declaration: its method's annotations (a property's getter's).
fn lib_marks(cx: &mut Sem, sig: &Sig) -> Marks {
    if sig.member {
        if cx.w.classifier(&sig.owner).is_some() || cx.w.is_ambiguous(&sig.owner) {
            return UNKNOWN;
        }
        match cx.class(&sig.owner) {
            Some(Cls::Lib(l)) if l.origin == cp::Origin::Builtin => return PLAIN,
            Some(Cls::Lib(_)) => {}
            _ => return UNKNOWN,
        }
        let cpth = &cx.w.cp;
        let Some(class) = cpth.class(&sig.owner) else { return UNKNOWN };
        let Some(i) = lib_index(&class.members, sig) else { return UNKNOWN };
        let Some(anns) = cpth.class_anns(&sig.owner) else { return UNKNOWN };
        match anns.members.get(i) {
            Some(Some(m)) => marks_of(&m.anns.iter().map(|a| Some(a.fq.to_string())).collect::<Vec<_>>()),
            _ => UNKNOWN,
        }
    } else {
        if sig.owner.is_empty() {
            return UNKNOWN;
        }
        let cpth = &cx.w.cp;
        let Some(i) = lib_index(&cpth.callables(&sig.owner, &sig.name), sig) else { return UNKNOWN };
        match cpth.callable_anns(&sig.owner, &sig.name).get(i) {
            Some(Some(t)) => marks_of(&t.member.anns.iter().map(|a| Some(a.fq.to_string())).collect::<Vec<_>>()),
            _ => UNKNOWN,
        }
    }
}

/// The marks of a resolved function or property (`text`: as `isComposable()` reads a project
/// getter, its text counting).
fn sig_marks(cx: &mut Sem, cache: &Cache, sig: &Sig, text: bool) -> Marks {
    if sig.kind == SigKind::Ctor {
        return PLAIN;
    }
    if sig.flags & flag::FN_INVOKE != 0 {
        return UNKNOWN;
    }
    // `block.invoke()` written out: `invoke` of the function type is not annotated, and its
    // callee (`invoke`) has no composable type, whatever `block`'s type (measured).
    if sig.member && ty::is_fn_class(&sig.owner) {
        return PLAIN;
    }
    match sig.decl {
        Some(id) => decl_marks(cx, cache, id, sig.kind == SigKind::Prop, text),
        None => lib_marks(cx, sig),
    }
}

/// Whether a type reference of this file is annotated `@Composable` as its type is
/// (`KaType.hasComposableAnnotation()`): its own annotations when it is written as a function
/// type; a class type that is no function type cannot be; anything else (an alias) is unknown.
pub(crate) fn type_ref_composable(cx: &mut Sem, tref: u32) -> Tri {
    let f = cx.f;
    let holder = f.tree.child(tref, K::NullableType).unwrap_or(tref);
    let mut ans = Some(false);
    if let Some(mods) = f.tree.child(holder, K::ModifierList) {
        let entries: Vec<u32> = f.tree.children(mods).filter(|&a| f.tree.k(a) == K::AnnotationEntry).collect();
        for e in entries {
            match entry_fq(cx, e) {
                Some(fq) if fq == COMPOSABLE => return Some(true),
                Some(_) => {}
                None => ans = None,
            }
        }
    }
    let written_fn = f.tree.descendants(holder).any(|d| f.tree.k(d) == K::FunctionType) && f.tree.children(holder).any(|c| f.tree.k(c) == K::FunctionType || (f.tree.k(c) == K::Parenthesized));
    if written_fn {
        return ans;
    }
    let t = cx.type_of_ref(tref);
    match &t {
        Ty::Class { fq, .. } if !ty::is_fn_class(fq) => ans,
        Ty::Param { .. } => ans,
        _ => None,
    }
}

/// The value `name()` calls when it is a function-typed value: whether its type is composable
/// (`calleeExpression.expressionType.hasComposableAnnotation()`), for a parameter or local
/// variable of this file with a written type.
fn invoke_composable(cx: &mut Sem, call: u32) -> Tri {
    let f = cx.f;
    if cx.call_receiver(call).is_some() {
        return None;
    }
    let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
    match cx.resolve_value(callee, f.text(callee)) {
        Val::Local(Local::Var(node)) if matches!(f.tree.k(node), K::ValueParameter | K::Property) => match f.tree.child(node, K::TypeReference) {
            Some(tref) => type_ref_composable(cx, tref),
            // A local variable whose type is its initializer's: a lambda's, or an anonymous
            // function's without annotations.
            None => {
                if f.tree.k(node) != K::Property || f.tree.child(node, K::PropertyDelegate).is_some() {
                    return None;
                }
                let init = initializer(f, node)?;
                let d = deparenthesize(f, init);
                match f.tree.k(d) {
                    K::Lambda => lambda_is_composable(cx, d),
                    K::Fun if d == init && f.tree.child(d, K::ModifierList).is_none() => Some(false),
                    _ => None,
                }
            }
        },
        _ => None,
    }
}

/// The local functions an unqualified call means (`None`: not that, or not known).
fn local_funs(cx: &mut Sem, call: u32) -> Option<Vec<u32>> {
    let f = cx.f;
    if cx.call_receiver(call).is_some() {
        return None;
    }
    let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
    let name = f.text(callee).to_vec();
    let mut cur = cx.cursor(call);
    match cx.next_level(&mut cur, &name)? {
        Level::Locals(ls) => {
            let funs: Vec<u32> = ls.iter().filter_map(|l| if let Local::Fun(n) = l { Some(*n) } else { None }).collect();
            (!funs.is_empty() && funs.len() == ls.len()).then_some(funs)
        }
        _ => None,
    }
}

/// `isComposableCall()` and `isReadOnlyComposableCall()` of a call: what its resolved function
/// is annotated with; a function-typed value called is composable by its type and never
/// read-only.
pub(crate) fn call_marks(cx: &mut Sem, cache: &Cache, call: u32) -> Marks {
    let Ok(callees) = callees_of(cx, call) else { return UNKNOWN };
    if callees.is_empty() {
        return UNKNOWN;
    }
    let mut acc: Option<Marks> = None;
    for c in &callees {
        let m = if c.sig.flags & flag::FN_INVOKE != 0 {
            Marks { composable: invoke_composable(cx, call), read_only: Some(false) }
        } else if c.sig.decl.is_none() && c.sig.owner.is_empty() {
            match local_funs(cx, call) {
                Some(funs) if funs.len() == 1 => node_marks(cx, funs[0], false, false),
                _ => UNKNOWN,
            }
        } else {
            sig_marks(cx, cache, &c.sig, false)
        };
        merge(&mut acc, m);
    }
    acc.unwrap_or(UNKNOWN)
}

/// What a simple name refers to, for the questions asked of property reads.
pub(crate) enum NameTarget {
    /// Nothing that is a property: a function, a parameter, a class, a package.
    Other,
    /// A local variable (a `KtProperty`, but no `KaPropertySymbol`).
    LocalVar(u32),
    /// Properties of a local or anonymous class of this file.
    NodeProp(u32),
    /// Properties (all it can mean).
    Props(Vec<Arc<Sig>>),
    Unknown,
}

/// What a `K::NameRef` refers to as a property read.
pub(crate) fn name_target(cx: &mut Sem, nr: u32) -> NameTarget {
    let f = cx.f;
    let Some(p) = f.tree.parent_of(nr) else { return NameTarget::Unknown };
    match f.tree.k(p) {
        K::UserType | K::ValueArgumentName | K::TypeReference | K::ImportDirective | K::PackageDirective | K::LabelQualifier => return NameTarget::Other,
        K::CallableRef => return NameTarget::Unknown,
        K::Call if f.tree.first_child(p) == Some(nr) => {
            // A call's callee: a function, or a value called through `invoke`.
            let Ok(callees) = callees_of(cx, p) else { return NameTarget::Unknown };
            if callees.is_empty() {
                return NameTarget::Unknown;
            }
            if callees.iter().all(|c| c.sig.flags & flag::FN_INVOKE == 0 && matches!(c.sig.kind, SigKind::Fun | SigKind::Ctor)) {
                // A call through `invoke` of a property gets candidates that are `invoke` too:
                // only a callee that names the function itself is certain.
                if callees.iter().all(|c| &*c.sig.name == crate::sem::name_str(f.text(nr)) || c.sig.kind == SigKind::Ctor) {
                    return NameTarget::Other;
                }
                return NameTarget::Unknown;
            }
            if cx.call_receiver(p).is_none() {
                if let Val::Local(Local::Var(node)) = cx.resolve_value(nr, f.text(nr)) {
                    if f.tree.k(node) != K::Property {
                        return NameTarget::Other;
                    }
                }
            }
            return NameTarget::Unknown;
        }
        K::DotQualified | K::SafeQualified if f.tree.last_child(p) == Some(nr) && f.tree.first_child(p) != Some(nr) => {
            let recv = f.tree.first_child(p).unwrap_or(nr);
            return match cx.selector_props(recv, nr) {
                Ok(sigs) if sigs.is_empty() => NameTarget::Other,
                Ok(sigs) => NameTarget::Props(sigs),
                Err(_) => match cx.java_getter(recv, nr) {
                    Ok(Some(_)) => NameTarget::Other,
                    _ => NameTarget::Unknown,
                },
            };
        }
        _ => {}
    }
    match cx.resolve_value(nr, f.text(nr)) {
        Val::Local(Local::Var(node)) => {
            if f.tree.k(node) == K::Property {
                NameTarget::LocalVar(node)
            } else {
                NameTarget::Other
            }
        }
        Val::Local(_) => NameTarget::Other,
        Val::Member(m) if m.sig.kind == SigKind::Prop => NameTarget::Props(vec![m.sig]),
        Val::NodeMember(node) if f.tree.k(node) == K::Property => NameTarget::NodeProp(node),
        Val::Top(sigs) if !sigs.is_empty() && sigs.iter().all(|s| s.kind == SigKind::Prop) => NameTarget::Props(sigs),
        Val::Classifier(_) | Val::EnumEntry(_) | Val::Package(_) => NameTarget::Other,
        _ => NameTarget::Unknown,
    }
}

/// `isComposablePropertyRead()` and `isReadOnlyComposablePropertyRead()`: the marks of the
/// getter of the property a name reads (the composable one also by the getter's text, for a
/// property of the project).
pub(crate) fn property_read_marks(cx: &mut Sem, cache: &Cache, target: &NameTarget) -> Marks {
    match target {
        NameTarget::Other | NameTarget::LocalVar(_) => PLAIN,
        NameTarget::Unknown => UNKNOWN,
        NameTarget::NodeProp(node) => node_marks(cx, *node, true, true),
        NameTarget::Props(sigs) => {
            let mut acc = None;
            for s in sigs {
                let m = sig_marks(cx, cache, s, true);
                merge(&mut acc, m);
            }
            acc.unwrap_or(UNKNOWN)
        }
    }
}

/// `isPropertyReadWithExecutableAccess()`: a property of the project with a getter body or a
/// delegate.
pub(crate) fn executable_access(cx: &mut Sem, target: &NameTarget) -> Tri {
    match target {
        NameTarget::Other | NameTarget::LocalVar(_) => Some(false),
        NameTarget::Unknown => None,
        NameTarget::NodeProp(node) => {
            let f = cx.f;
            Some(f.tree.child(*node, K::PropertyDelegate).is_some() || getter_of(f, *node).is_some_and(|g| crate::sem::stub::is_getter(f, g)))
        }
        NameTarget::Props(sigs) => {
            let mut acc = None;
            for s in sigs {
                let x = match s.decl {
                    Some(id) => Some(cx.w.decl(id).flags & (flag::GETTER | flag::DELEGATED) != 0),
                    None => Some(false),
                };
                agree(&mut acc, x);
            }
            acc.flatten()
        }
    }
}

/// The expression a property node delegates to.
pub(crate) fn delegate_expr(f: &KtFile, prop: u32) -> Option<u32> {
    let d = f.tree.child(prop, K::PropertyDelegate)?;
    f.tree.children(d).find(|&c| is_expression(f.tree.k(c)))
}

/// Whether a type is one of `set` or a subtype of one.
fn type_in(cx: &mut Sem, t: &Ty, set: &[&str]) -> Tri {
    let Ty::Class { fq, .. } = t else { return None };
    if set.contains(&&**fq) {
        return Some(true);
    }
    if cx.class(fq).is_none() {
        return None;
    }
    let lin = cx.lin(fq);
    if lin.items.iter().any(|i| ty::fq_of(i).is_some_and(|q| set.contains(&q))) {
        return Some(true);
    }
    lin.complete.then_some(false)
}

/// `expressionType` of an expression is one of `set` or a subtype of one. What a smart cast
/// does to it is not followed by the original (a value of type `Any` checked to be a `State` is
/// not a state to it, measured), so the declared type decides, and only where the flow's type,
/// smart casts applied, agrees, or no smart cast can apply.
pub(crate) fn expr_type_in(cx: &mut Sem, e: u32, set: &[&str]) -> Tri {
    let t = cx.type_of(e);
    let declared = type_in(cx, &t, set)?;
    let ft = cx.flow_type(e).ty;
    if matches!(ft, Ty::Class { .. }) {
        return (type_in(cx, &ft, set)? == declared).then_some(declared);
    }
    let f = cx.f;
    let d = deparenthesize(f, e);
    let plain = match f.tree.k(d) {
        K::Call | K::StringTemplate | K::IntConst | K::FloatConst | K::BoolConst | K::CharConst | K::ObjectLiteral | K::Lambda => true,
        K::DotQualified | K::SafeQualified => f.tree.last_child(d).is_some_and(|s| f.tree.k(s) == K::Call),
        _ => false,
    };
    plain.then_some(declared)
}

pub(crate) const STATE_TYPES: &[&str] = &[
    "androidx.compose.runtime.State",
    "androidx.compose.runtime.MutableState",
    "androidx.compose.runtime.IntState",
    "androidx.compose.runtime.MutableIntState",
    "androidx.compose.runtime.LongState",
    "androidx.compose.runtime.MutableLongState",
    "androidx.compose.runtime.FloatState",
    "androidx.compose.runtime.MutableFloatState",
    "androidx.compose.runtime.DoubleState",
    "androidx.compose.runtime.MutableDoubleState",
];

/// `isDelegatedComposeStateRead()` (UnnecessaryComposable): a read (not the target of `=`) of a
/// property or local variable whose delegate's type is `State` or `MutableState` or a subtype.
pub(crate) fn delegated_state_read(cx: &mut Sem, nr: u32, target: &NameTarget) -> Tri {
    let f = cx.f;
    // `isPlainAssignmentLeftHandSide()`.
    let assigned = match f.tree.parent_of(nr) {
        Some(p) if f.tree.k(p) == K::DotQualified && f.tree.last_child(p) == Some(nr) && f.tree.first_child(p) != Some(nr) => p,
        _ => nr,
    };
    if let Some(b) = f.tree.parent_of(assigned) {
        if f.tree.k(b) == K::Binary && f.op_kind(b) == T::Eq && f.tree.first_child(b) == Some(assigned) {
            return Some(false);
        }
    }
    let node_state = |cx: &mut Sem, node: u32| -> Tri {
        match delegate_expr(cx.f, node) {
            None => Some(false),
            Some(d) => expr_type_in(cx, d, &STATE_TYPES[..2]),
        }
    };
    match target {
        NameTarget::Other => Some(false),
        NameTarget::Unknown => None,
        NameTarget::LocalVar(node) | NameTarget::NodeProp(node) => node_state(cx, *node),
        NameTarget::Props(sigs) => {
            let mut acc = None;
            for s in sigs {
                let x = match s.decl {
                    None => Some(false),
                    Some(id) if cx.w.decl(id).flags & flag::DELEGATED == 0 => Some(false),
                    Some(id) if cx.w.files[id.0 as usize].file == cx.fs.file => {
                        let node = cx.w.decl(id).node;
                        node_state(cx, node)
                    }
                    Some(_) => None,
                };
                agree(&mut acc, x);
            }
            acc.flatten()
        }
    }
}

/// The selector of `a.b` / `a?.b` when it is a simple name.
fn name_selector(f: &KtFile, q: u32) -> Option<(u32, u32)> {
    let (recv, sel) = qualified_parts(f, q)?;
    (f.tree.k(sel) == K::NameRef).then_some((recv, sel))
}

/// `isCompositionLocalCurrentRead()`: `x.current` where `x` is a `CompositionLocal`.
pub(crate) fn composition_local_read(cx: &mut Sem, q: u32) -> Tri {
    let f = cx.f;
    let Some((recv, sel)) = name_selector(f, q) else { return Some(false) };
    if crate::sem::name_b(f.text(sel)) != b"current" {
        return Some(false);
    }
    expr_type_in(cx, recv, &[COMPOSITION_LOCAL])
}

/// `isComposeStateValueRead()`: `x.value` (`intValue`, …) where `x` is the matching state type.
pub(crate) fn state_value_read(cx: &mut Sem, q: u32) -> Tri {
    let f = cx.f;
    let Some((recv, sel)) = name_selector(f, q) else { return Some(false) };
    let set: &[&str] = match crate::sem::name_b(f.text(sel)) {
        b"value" => &["androidx.compose.runtime.State", "androidx.compose.runtime.MutableState"],
        b"intValue" => &["androidx.compose.runtime.IntState", "androidx.compose.runtime.MutableIntState"],
        b"longValue" => &["androidx.compose.runtime.LongState", "androidx.compose.runtime.MutableLongState"],
        b"floatValue" => &["androidx.compose.runtime.FloatState", "androidx.compose.runtime.MutableFloatState"],
        b"doubleValue" => &["androidx.compose.runtime.DoubleState", "androidx.compose.runtime.MutableDoubleState"],
        _ => return Some(false),
    };
    expr_type_in(cx, recv, set)
}

/// `isComposable()` of a named (or anonymous) function or a getter: `@Composable` as written,
/// or an annotation that resolves to it.
pub(crate) fn decl_is_composable(cx: &mut Sem, n: u32) -> Tri {
    node_marks(cx, n, false, true).composable
}

/// `isReadOnlyComposable()`: an annotation that resolves to `@ReadOnlyComposable`.
pub(crate) fn decl_is_read_only(cx: &mut Sem, n: u32) -> Tri {
    node_marks(cx, n, false, false).read_only
}

/// The call a lambda is an argument of (`immediateLambdaArgumentCall`), and where.
pub(crate) fn lambda_call(f: &KtFile, lambda: u32) -> Option<(u32, Option<ArgPos>)> {
    let mut e = lambda;
    let mut p = f.tree.parent_of(e)?;
    while matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated) {
        e = p;
        p = f.tree.parent_of(e)?;
    }
    match f.tree.k(p) {
        K::LambdaArgument => {
            let call = f.tree.parent_of(p).filter(|&c| f.tree.k(c) == K::Call)?;
            Some((call, Some(ArgPos::Trailing)))
        }
        K::ValueArgument => {
            let list = f.tree.parent_of(p)?;
            let call = f.tree.parent_of(list).filter(|&c| f.tree.k(c) == K::Call)?;
            if f.own_token(p, T::Mul).is_some() {
                return Some((call, None));
            }
            if let Some(n) = f.tree.child(p, K::ValueArgumentName) {
                return Some((call, Some(ArgPos::Named(crate::sem::name_str(f.text(n)).into()))));
            }
            let mut i = 0;
            for a in f.tree.children(list) {
                if a == p {
                    break;
                }
                if f.tree.k(a) != K::ValueArgument {
                    continue;
                }
                if f.tree.child(a, K::ValueArgumentName).is_some() || f.own_token(a, T::Mul).is_some() {
                    return Some((call, None));
                }
                i += 1;
            }
            Some((call, Some(ArgPos::Index(i))))
        }
        _ => None,
    }
}

pub(crate) const EAGER_STDLIB: &[&str] = &[
    "kotlin.run",
    "kotlin.with",
    "kotlin.let",
    "kotlin.also",
    "kotlin.apply",
    "kotlin.takeIf",
    "kotlin.takeUnless",
    "kotlin.repeat",
    "kotlin.collections.forEach",
    "kotlin.collections.forEachIndexed",
    "kotlin.collections.map",
    "kotlin.collections.mapIndexed",
    "kotlin.collections.mapNotNull",
    "kotlin.collections.mapIndexedNotNull",
    "kotlin.collections.associate",
    "kotlin.collections.associateBy",
    "kotlin.collections.associateWith",
    "kotlin.collections.groupBy",
    "kotlin.collections.partition",
    "kotlin.collections.filter",
    "kotlin.collections.filterNot",
    "kotlin.collections.filterNotNull",
    "kotlin.collections.flatMap",
    "kotlin.collections.flatMapIndexed",
    "kotlin.collections.fold",
    "kotlin.collections.foldIndexed",
    "kotlin.collections.reduce",
    "kotlin.collections.reduceIndexed",
    "kotlin.collections.reduceOrNull",
    "kotlin.collections.reduceIndexedOrNull",
    "kotlin.collections.runningFold",
    "kotlin.collections.runningFoldIndexed",
    "kotlin.collections.runningReduce",
    "kotlin.collections.runningReduceIndexed",
    "kotlin.collections.onEach",
    "kotlin.collections.onEachIndexed",
    "kotlin.collections.any",
    "kotlin.collections.all",
    "kotlin.collections.none",
    "kotlin.collections.zip",
    "kotlin.collections.windowed",
    "kotlin.collections.chunked",
    "kotlin.collections.joinToString",
    "kotlin.collections.count",
    "kotlin.collections.sumOf",
    "kotlin.sequences.forEach",
    "kotlin.sequences.associate",
    "kotlin.sequences.associateBy",
    "kotlin.sequences.associateWith",
    "kotlin.sequences.groupBy",
    "kotlin.sequences.fold",
    "kotlin.sequences.reduce",
    "kotlin.sequences.reduceOrNull",
    "kotlin.sequences.any",
    "kotlin.sequences.all",
    "kotlin.sequences.none",
    "kotlin.sequences.count",
    "kotlin.sequences.sumOf",
];

/// `EagerComposeScopeFunctions` and `EagerBuilderScopeFunctions`, which with `EAGER_STDLIB` make
/// `EagerScopeFunctions`.
const EAGER_OTHER: &[&str] = &[
    "androidx.compose.ui.text.buildAnnotatedString",
    "androidx.compose.ui.text.withAnnotation",
    "androidx.compose.ui.text.withLink",
    "androidx.compose.ui.text.withStyle",
    "androidx.compose.ui.util.fastForEach",
    "androidx.compose.ui.util.fastForEachIndexed",
    "androidx.compose.ui.util.fastMap",
    "androidx.compose.ui.util.fastMapNotNull",
    "androidx.compose.ui.util.fastFilter",
    "androidx.compose.ui.util.fastFirstOrNull",
    "androidx.compose.ui.util.fastFold",
    "androidx.compose.ui.util.fastFlatMap",
    "androidx.compose.ui.util.fastAny",
    "androidx.compose.ui.util.fastAll",
    "androidx.compose.ui.util.fastSumBy",
    "androidx.compose.ui.util.fastMaxOfOrNull",
    "kotlin.text.buildString",
    "kotlin.collections.buildList",
    "kotlin.collections.buildSet",
    "kotlin.collections.buildMap",
];

/// `callableId.asSingleFqName()` of a resolved function: `package.name` for a top-level one
/// (an extension included), `package.Class.name` for a member; none for a local one.
fn callable_fq(sig: &Sig) -> Option<String> {
    if sig.owner.is_empty() || sig.flags & flag::FN_INVOKE != 0 {
        return None;
    }
    Some(format!("{}.{}", sig.owner, sig.name))
}

/// `isResolvedCallToAnyNamed(set)`.
pub(crate) fn call_named(cx: &mut Sem, call: u32, stdlib_only: bool) -> Tri {
    let Ok(callees) = callees_of(cx, call) else { return None };
    if callees.is_empty() {
        return None;
    }
    let mut acc = None;
    for c in &callees {
        let fq = callable_fq(&c.sig);
        let x = fq.is_some_and(|q| EAGER_STDLIB.contains(&q.as_str()) || (!stdlib_only && EAGER_OTHER.contains(&q.as_str())));
        agree(&mut acc, Some(x));
    }
    acc.flatten()
}

/// `isResolvedInlineArgument(lambda)`: the call's function is inline and the lambda's parameter
/// is neither `noinline` nor `crossinline`.
fn inline_argument(cx: &mut Sem, call: u32, pos: &Option<ArgPos>) -> Tri {
    let Ok(callees) = callees_of(cx, call) else { return None };
    if callees.is_empty() {
        return None;
    }
    let mut acc = None;
    for c in &callees {
        let x = if c.sig.flags & flag::FN_INVOKE != 0 || c.sig.kind != SigKind::Fun || c.sig.flags & flag::INLINE == 0 {
            Some(false)
        } else {
            match pos.as_ref().and_then(|p| Sem::param_at(&c.sig, p)) {
                Some(p) => Some(p.flags & (cp::param_flags::NOINLINE | cp::param_flags::CROSSINLINE) == 0),
                None => None,
            }
        };
        agree(&mut acc, x);
    }
    acc.flatten()
}

/// `isEagerScopeFunctionLambda()`: a lambda passed to a call of one of `EagerScopeFunctions`, or
/// inlined into the function it is passed to. A lambda that is no call's argument is not.
pub(crate) fn eager_lambda(cx: &mut Sem, lambda: u32) -> Tri {
    let Some((call, pos)) = lambda_call(cx.f, lambda) else { return Some(false) };
    let named = call_named(cx, call, false);
    if named == Some(true) {
        return Some(true);
    }
    or(named, inline_argument(cx, call, &pos))
}

/// `isEagerStdlibScopeFunctionLambda()`: a lambda passed to a call of one of
/// `EagerStdlibScopeFunctions`.
pub(crate) fn eager_stdlib_lambda(cx: &mut Sem, lambda: u32) -> Tri {
    match lambda_call(cx.f, lambda) {
        None => Some(false),
        Some((call, _)) => call_named(cx, call, true),
    }
}

/// Whether the parameter a lambda is passed to has a `@Composable` function type.
fn param_composable(cx: &mut Sem, call: u32, pos: &Option<ArgPos>) -> Tri {
    let f = cx.f;
    // Type arguments written out can make a parameter's type composable.
    if f.tree.child(call, K::TypeArgumentList).is_some_and(|l| f.text(l).contains(&b'@')) {
        return None;
    }
    let pos = pos.as_ref()?;
    let Ok(callees) = callees_of(cx, call) else { return None };
    if callees.is_empty() {
        return None;
    }
    let mut acc = None;
    for c in &callees {
        let x = (|| {
            if c.sig.flags & flag::FN_INVOKE != 0 {
                return None;
            }
            let p = Sem::param_at(&c.sig, pos)?;
            if p.flags & cp::param_flags::COMPOSABLE != 0 {
                return Some(true);
            }
            match c.sig.decl {
                // A library's: its metadata says.
                None if !c.sig.owner.is_empty() => Some(false),
                None => None,
                Some(id) => {
                    let d = cx.w.decl(id);
                    let text = d.params.iter().find(|q| q.name == p.name)?.ty.clone();
                    if text.contains('@') {
                        return None;
                    }
                    if text.contains("->") {
                        return Some(false);
                    }
                    let ctx = cx.decl_ctx(id, true);
                    let t = cx.resolve_text(&text, &ctx);
                    match &t {
                        Ty::Class { fq, .. } if !ty::is_fn_class(fq) => Some(false),
                        Ty::Param { .. } => Some(false),
                        _ => None,
                    }
                }
            }
        })();
        agree(&mut acc, x);
    }
    acc.flatten()
}

/// `KtLambdaExpression.isComposable()`: annotated `@Composable` as written (directly), or its
/// type or the type expected of it is a composable function type.
pub(crate) fn lambda_is_composable(cx: &mut Sem, lambda: u32) -> Tri {
    let f = cx.f;
    let parent = f.tree.parent_of(lambda);
    if let Some(p) = parent.filter(|&p| f.tree.k(p) == K::Annotated) {
        if f.tree.children(p).any(|e| f.tree.k(e) == K::AnnotationEntry && compose_common::annotation_callee_text(f, e) == b"Composable") {
            return Some(true);
        }
    }
    if let Some((call, pos)) = lambda_call(f, lambda) {
        return param_composable(cx, call, &pos);
    }
    let mut e = lambda;
    let mut p = parent?;
    while matches!(f.tree.k(p), K::Parenthesized | K::Labeled | K::Annotated) {
        if f.tree.k(p) == K::Annotated && f.tree.children(p).any(|a| f.tree.k(a) == K::AnnotationEntry) {
            // Another annotation on the lambda: what it does to its type is not read.
            if f.tree.children(p).filter(|&a| f.tree.k(a) == K::AnnotationEntry).any(|a| entry_fq(cx, a).is_none_or(|q| q == COMPOSABLE)) {
                return None;
            }
        }
        e = p;
        p = f.tree.parent_of(e)?;
    }
    match f.tree.k(p) {
        K::Property if initializer(f, p) == Some(e) => match crate::sem::stub::receiver_and_type(f, p).1 {
            Some(t) => type_ref_composable(cx, t),
            None => Some(false),
        },
        K::ValueParameter => match f.tree.child(p, K::TypeReference) {
            Some(t) => type_ref_composable(cx, t),
            None => None,
        },
        K::Fun if body_expression(f, p) == Some(e) => match return_type(f, p) {
            Some(t) => type_ref_composable(cx, t),
            None => Some(false),
        },
        _ => None,
    }
}

/// `isBuiltInOrLibraryOperator()` of a binary expression that is no assignment and no identity
/// or `null` check: it calls no function (`&&`, `||`, `?:`), or one of a library that is not
/// composable, or a data class's generated `equals`.
pub(crate) fn builtin_or_library_operator(cx: &mut Sem, cache: &Cache, b: u32) -> Tri {
    let f = cx.f;
    let kids: Vec<u32> = f.tree.children(b).filter(|&c| f.tree.k(c) != K::OperationRef).collect();
    let (Some(&l), Some(&r)) = (kids.first(), kids.get(1)) else { return None };
    let names: &[&str] = match f.op_kind(b) {
        T::AndAnd | T::OrOr | T::Elvis => return Some(true),
        T::EqEq | T::ExclEq => return equals_is_library(cx, l),
        T::Plus => &["plus"],
        T::Minus => &["minus"],
        T::Mul => &["times"],
        T::Div => &["div"],
        T::Perc => &["rem"],
        T::Lt | T::Gt | T::LtEq | T::GtEq => &["compareTo"],
        T::Range => &["rangeTo"],
        T::RangeUntil => &["rangeUntil"],
        T::In | T::NotIn => &["contains"],
        T::Ident => {
            let op = f.tree.child(b, K::OperationRef).map(|o| f.text_str(o)).unwrap_or("");
            return (!cache.project_fun(cx, op.trim_matches('`'))).then_some(true);
        }
        _ => return None,
    };
    if names.iter().all(|n| !cache.project_fun(cx, n)) {
        // No function of the project has the operator's name: it is the library's.
        return Some(true);
    }
    // The project declares such a function: only an operation on the standard library's
    // primitives and strings, whose members it is, is known.
    let prim = |cx: &mut Sem, e: u32| {
        let t = cx.flow_type(e).ty;
        matches!(ty::fq_of(&t), Some("kotlin.Int" | "kotlin.Long" | "kotlin.Short" | "kotlin.Byte" | "kotlin.Double" | "kotlin.Float" | "kotlin.Char" | "kotlin.String"))
    };
    if !matches!(f.op_kind(b), T::In | T::NotIn) && prim(cx, l) && prim(cx, r) {
        return Some(true);
    }
    None
}

/// Whether `left == …` calls a library's `equals` (or a data class's generated one).
fn equals_is_library(cx: &mut Sem, left: u32) -> Tri {
    let t = cx.flow_type(left).ty;
    let Ty::Class { fq, .. } = &t else { return None };
    match cx.class(fq)? {
        Cls::Lib(_) => Some(true),
        Cls::Proj(_) => {
            let me = ty::with_null(t.clone(), cp::Null::NotNull);
            let (mems, complete) = cx.members(&me, "equals");
            if mems.iter().any(|m| m.sig.kind == SigKind::Fun && m.sig.params.len() == 1 && m.sig.decl.is_some()) {
                return Some(false);
            }
            complete.then_some(true)
        }
    }
}

/// `isLambdaLessLibraryCall()`: a call given no lambda, anonymous function or callable
/// reference, of a library function (not the `invoke` of a function type).
pub(crate) fn lambda_less_library_call(cx: &mut Sem, call: u32) -> Tri {
    let f = cx.f;
    if f.tree.child(call, K::LambdaArgument).is_some() {
        return Some(false);
    }
    for a in value_args(f, call) {
        if let Some(e) = arg_expression(f, a) {
            if matches!(f.tree.k(deparenthesize(f, e)), K::Lambda | K::Fun | K::CallableRef) {
                return Some(false);
            }
        }
    }
    let Ok(callees) = callees_of(cx, call) else { return None };
    if callees.is_empty() {
        return None;
    }
    let mut acc = None;
    for c in &callees {
        let s = &c.sig;
        let lib = if s.flags & flag::FN_INVOKE != 0 || s.decl.is_some() || s.owner.is_empty() {
            Some(false)
        } else if s.member || s.kind == SigKind::Ctor {
            if ty::is_fn_class(&s.owner) {
                Some(false)
            } else {
                match cx.class(&s.owner) {
                    Some(Cls::Lib(_)) if cx.w.classifier(&s.owner).is_none() && !cx.w.is_ambiguous(&s.owner) => Some(true),
                    Some(Cls::Proj(_)) => Some(false),
                    _ => None,
                }
            }
        } else {
            Some(true)
        };
        agree(&mut acc, lib);
    }
    acc.flatten()
}

/// `findFirstNonReadOnlyComposableCall` and friends stop at nested functions and accessors, and go
/// into a lambda only when it is eager: a walk's next step.
pub(crate) enum Step {
    Into,
    Skip,
    /// Into, but what is found there is not certain to be visited.
    Maybe,
}

/// What a walk of a body does at a lambda, a nested function or an accessor.
pub(crate) fn scope_step(cx: &mut Sem, n: u32) -> Option<Step> {
    match cx.f.tree.k(n) {
        K::Fun | K::PropertyAccessor => Some(Step::Skip),
        K::Lambda => Some(match eager_lambda(cx, n) {
            Some(true) => Step::Into,
            Some(false) => Step::Skip,
            None => Step::Maybe,
        }),
        _ => None,
    }
}

/// `KtNamedFunction.isContractDeclaration()` / the accessor's: an `override`, `open`, `abstract`,
/// `expect`, `actual` or `external` declaration, or one in an interface (the nearest class
/// around it).
pub(crate) fn is_contract_declaration(f: &KtFile, decl: u32, modifiers_of: u32) -> bool {
    if [Soft::Override, Soft::Open, Soft::Abstract, Soft::Expect, Soft::Actual, Soft::External].iter().any(|&m| f.has_modifier(modifiers_of, m)) {
        return true;
    }
    f.tree.ancestor(decl, &[K::Class, K::EnumEntry]).is_some_and(|c| f.tree.k(c) == K::Class && is_interface(f, c))
}

/// The body of a function or accessor, if it has one, and whether it is an empty block.
pub(crate) fn body_of(f: &KtFile, n: u32) -> Option<(u32, bool)> {
    let b = body_expression(f, n)?;
    Some((b, f.tree.k(b) == K::Block && f.tree.first_child(b).is_none()))
}
