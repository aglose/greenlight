//! lint's `ThreadDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ThreadDetector.kt` (32.6, read from
//! bytecode).
//! Issues:
//! - WrongThread: Wrong Thread (kotlin-semantic)
//!
//! A check of the second pass (`types`): a call, in a method whose thread is known, to a method
//! or constructor whose thread is known and is not compatible. lint reads both threads the same
//! way (`getThreadsFromMethod`): the thread annotations written on the method itself (by their
//! resolved names: `androidx.annotation`, `android.support.annotation` or `android.annotation`,
//! ending in `Thread`; a meta-annotation or a same-named class of another package is not one);
//! if it has none, nothing for a static method (top-level, `@JvmStatic`), else the same for the
//! method it overrides; then the annotations of its class and of that class's superclasses
//! (not its interfaces, not its outer classes). Every thread of the caller must be compatible
//! with one of the callee's: equal, `@UiThread` with `@MainThread`, or a callee that is
//! `@AnyThread`.
//!
//! The method a call is in is the nearest function, accessor, constructor or `init` block; a
//! lambda, a local or anonymous function or an object literal in between hides it (lint asks a
//! lambda's parameter instead: left to lint here), and a property initializer has none.
//! lint reports at the call with its receiver (`l.w()` from `l`).
//!
//! What it leaves to lint: operator, index and infix calls, `super.f()`, calls in lambdas and
//! object literals, methods of local classes and enum entries, a method that overrides several,
//! callable references, and calls the resolver cannot name.

use super::types::{Callee, Typed};
use crate::classpath::Ann;
use crate::rules::prelude::*;
use crate::sem::stub::{flag, DeclKind, NONE};
use crate::sem::{Cls, Sig, SigKind};
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static WRONG_THREAD: RuleMeta = RuleMeta {
    id: "WrongThread",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&WRONG_THREAD];

pub static UNPORTED: &[(&str, &str)] = &[];

/// The thread annotations under every name lint reads (`AndroidxName` old and new, and the
/// platform's, which lint maps to them).
const ANNOTATIONS: &[&str] = &[
    "androidx.annotation.UiThread",
    "androidx.annotation.MainThread",
    "androidx.annotation.WorkerThread",
    "androidx.annotation.BinderThread",
    "androidx.annotation.AnyThread",
    "android.support.annotation.UiThread",
    "android.support.annotation.MainThread",
    "android.support.annotation.WorkerThread",
    "android.support.annotation.BinderThread",
    "android.support.annotation.AnyThread",
    "android.annotation.UiThread",
    "android.annotation.MainThread",
    "android.annotation.WorkerThread",
    "android.annotation.BinderThread",
    "android.annotation.AnyThread",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Thread {
    Ui,
    Main,
    Worker,
    Binder,
    Any,
}

impl Thread {
    fn describe(self) -> &'static str {
        match self {
            Thread::Ui => "UI",
            Thread::Main => "main",
            Thread::Worker => "worker",
            Thread::Binder => "binder",
            Thread::Any => "any",
        }
    }
}

/// What lint's `addThreadAnnotations` makes of an annotation: `Ok(None)` for one that is not a
/// thread annotation, `Err` for one it takes but this port does not know.
fn thread_of(fq: &str) -> Result<Option<Thread>, ()> {
    if !fq.ends_with("Thread") {
        return Ok(None);
    }
    let Some(simple) = fq
        .strip_prefix("androidx.annotation.")
        .or_else(|| fq.strip_prefix("android.support.annotation."))
        .or_else(|| fq.strip_prefix("android.annotation."))
    else {
        return Ok(None);
    };
    match simple {
        "UiThread" => Ok(Some(Thread::Ui)),
        "MainThread" => Ok(Some(Thread::Main)),
        "WorkerThread" => Ok(Some(Thread::Worker)),
        "BinderThread" => Ok(Some(Thread::Binder)),
        "AnyThread" => Ok(Some(Thread::Any)),
        _ => Err(()),
    }
}

/// The threads a list of annotations names, in their order. `None`: one is not known, or a
/// library declaration names several (the order of a class file's annotations is not the one
/// lint lists).
fn threads_in(anns: &[Arc<Ann>], library: bool) -> Option<Vec<Thread>> {
    let mut out = Vec::new();
    for a in anns {
        if let Some(t) = thread_of(&a.fq).ok()? {
            out.push(t);
        }
    }
    if library && out.len() > 1 {
        return None;
    }
    Some(out)
}

/// lint's `isCompatibleThread(String, String)`.
fn compatible(caller: Thread, callee: Thread) -> bool {
    caller == callee
        || callee == Thread::Any
        || matches!((caller, callee), (Thread::Ui, Thread::Main) | (Thread::Main, Thread::Ui))
}

/// lint's `describeThreads`: `a, b or c` (`and` for the context).
fn describe(threads: &[Thread], or: bool) -> String {
    let mut s = String::new();
    for (i, t) in threads.iter().enumerate() {
        if i > 0 {
            s.push_str(if i < threads.len() - 1 {
                ", "
            } else if or {
                " or "
            } else {
                " and "
            });
        }
        s.push_str(t.describe());
    }
    s
}

fn is_jvm_static(anns: &[Arc<Ann>]) -> bool {
    anns.iter().any(|a| &*a.fq == "kotlin.jvm.JvmStatic")
}

/// The superclass chain from `class` on (lint's `cls = cls.superClass`): the threads the first
/// annotated one names, `Some(None)` for none.
fn class_chain_threads(cx: &mut Typed, class: &str) -> Option<Option<Vec<Thread>>> {
    let mut cls: Box<str> = class.into();
    for _ in 0..64 {
        let library = !matches!(cx.sem.class(&cls)?, Cls::Proj(_));
        let anns = cx.class_annotations(&cls)?;
        let threads = threads_in(&anns, library)?;
        if !threads.is_empty() {
            return Some(Some(threads));
        }
        match cx.superclass(&cls)? {
            Some(sup) => cls = sup,
            None => return Some(None),
        }
    }
    None
}

/// The method part of lint's `getThreadsFromMethod`: the threads the method or the first of
/// the methods it overrides in turn names, or `Some(None)` where that chain ends without one.
/// `None`: lint stops with no thread (a static method), or it is not known here.
fn method_threads(cx: &mut Typed, sig: &Arc<Sig>) -> Option<Option<Vec<Thread>>> {
    let mut m = sig.clone();
    for _ in 0..64 {
        let anns = cx.own_method_anns(&m)?;
        let threads = threads_in(&anns, m.decl.is_none())?;
        if !threads.is_empty() {
            return Some(Some(threads));
        }
        if !m.member || m.flags & flag::STATIC != 0 || (m.decl.is_some() && is_jvm_static(&anns)) {
            return None;
        }
        if m.kind != SigKind::Fun {
            return Some(None);
        }
        // `getSuperMethod`: of several, lint takes one; which is not known here.
        let supers = cx.direct_overridden(&m)?;
        match supers.as_slice() {
            [] => return Some(None),
            [one] => m = one.clone(),
            _ => return None,
        }
    }
    None
}

/// lint's `getThreadsFromMethod`: `Some(None)` where lint finds no thread, `None` where it stops
/// without one or this port cannot tell (both silent).
fn threads_of_method(cx: &mut Typed, sig: &Arc<Sig>) -> Option<Option<Vec<Thread>>> {
    match method_threads(cx, sig)? {
        Some(t) => Some(Some(t)),
        None => class_chain_threads(cx, &sig.owner),
    }
}

/// The method a call is evaluated in, as lint's `getThreadContext` finds it.
enum Site {
    /// A named function (member or top-level), its declaration.
    Fun(u32),
    /// The getter of a property of a class: the property, and the class.
    Getter(u32, u32),
    /// A constructor (an `init` block runs in the primary one): the class, and the
    /// constructor's declaration if it has one.
    Ctor(u32, Option<u32>),
}

/// The declaration a class-like node of this file is, if it is a named one in the stub.
fn class_decl(cx: &Typed, class: u32) -> Option<u32> {
    let tree = cx.f.tree;
    if !matches!(tree.k(class), K::Class | K::ObjectDeclaration) {
        return None;
    }
    let fs = cx.sem.fs;
    fs.decls
        .iter()
        .position(|d| d.node == class && d.kind.is_classifier() && d.kind != DeclKind::TypeAlias)
        .map(|i| i as u32)
}

fn decl_of(cx: &Typed, node: u32, kind: DeclKind) -> Option<u32> {
    cx.sem.fs.decls.iter().position(|d| d.node == node && d.kind == kind).map(|i| i as u32)
}

/// The class around a member: its body's owner.
fn owner_class(f: &KtFile, member: u32) -> Option<u32> {
    let tree = f.tree;
    let body = tree.parent_of(member).filter(|&b| tree.k(b) == K::ClassBody)?;
    tree.parent_of(body)
}

/// An annotation entry's use-site target (`@get:Name` → `get`), as written.
fn use_site_target<'f>(f: &'f KtFile, entry: u32) -> Option<&'f str> {
    let tree = f.tree;
    let holder = match tree.parent_of(entry) {
        Some(p) if tree.k(p) == K::Annotation => p,
        _ => entry,
    };
    let t = f.text_str(holder).strip_prefix('@')?;
    let end = t.find(|c: char| !c.is_ascii_alphabetic())?;
    (end > 0 && t[end..].trim_start().starts_with(':')).then(|| &t[..end])
}

pub(super) fn is_getter(f: &KtFile, accessor: u32) -> bool {
    let tree = f.tree;
    let at = match tree.child(accessor, K::ModifierList) {
        Some(l) => tree.tok_end[l as usize],
        None => tree.tok_start[accessor as usize],
    };
    f.tok(at).soft() == crate::kotlin::Soft::Get
}

fn site_of(cx: &Typed, call: u32) -> Option<Site> {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = tree.parent_of(call);
    while let Some(p) = cur {
        match tree.k(p) {
            K::Fun => {
                let parent = tree.parent_of(p)?;
                return match tree.k(parent) {
                    K::File | K::ClassBody => decl_of(cx, p, DeclKind::Fun).map(Site::Fun),
                    // A local or anonymous function: a lambda to UAST.
                    _ => None,
                };
            }
            K::PropertyAccessor => {
                let prop = tree.parent_of(p).filter(|&q| tree.k(q) == K::Property)?;
                if !is_getter(f, p) {
                    return None;
                }
                let decl = decl_of(cx, prop, DeclKind::Prop)?;
                let d = &cx.sem.fs.decls[decl as usize];
                if d.parent == NONE || d.flags & (flag::OVERRIDE | flag::EXPECT) != 0 {
                    return None;
                }
                let class = owner_class(f, prop)?;
                return class_decl(cx, class).map(|c| Site::Getter(prop, c));
            }
            K::Property => {
                // A local variable's initializer runs where it is declared; a property's has no
                // method around it.
                if matches!(tree.parent_of(p).map(|q| tree.k(q)), Some(K::Block)) {
                    cur = tree.parent_of(p);
                    continue;
                }
                return None;
            }
            K::ClassInitializer => {
                let class = owner_class(f, p)?;
                let cd = class_decl(cx, class)?;
                let primary = tree.child(class, K::PrimaryConstructor).and_then(|pc| decl_of(cx, pc, DeclKind::Ctor));
                return Some(Site::Ctor(cd, primary));
            }
            K::SecondaryConstructor => {
                let class = owner_class(f, p)?;
                let cd = class_decl(cx, class)?;
                return decl_of(cx, p, DeclKind::Ctor).map(|c| Site::Ctor(cd, Some(c)));
            }
            K::Lambda
            | K::FunctionLiteral
            | K::ObjectLiteral
            | K::CallableRef
            | K::PropertyDelegate
            | K::PrimaryConstructor
            | K::ConstructorDelegationCall
            | K::EnumEntry
            | K::ClassBody
            | K::Class
            | K::ObjectDeclaration
            | K::SuperTypeList
            | K::AnnotationEntry
            | K::Annotation
            | K::Script
            | K::ScriptInitializer
            | K::File => return None,
            _ => {}
        }
        cur = tree.parent_of(p);
    }
    None
}

/// The class chain of a class declaration of this file, by its name.
fn decl_class_threads(cx: &mut Typed, class: u32) -> Option<Option<Vec<Thread>>> {
    let fq = cx.sem.fs.decls[class as usize].fq.clone();
    if fq.is_empty() {
        return None;
    }
    class_chain_threads(cx, &fq)
}

/// lint's `getThreadsFromMethod` for the method a call is in.
fn context_threads(cx: &mut Typed, site: &Site) -> Option<Option<Vec<Thread>>> {
    let file = cx.sem.w.file_index(cx.sem.fs.file)?;
    match *site {
        Site::Fun(decl) => {
            if cx.sem.fs.decls[decl as usize].flags & flag::EXPECT != 0 {
                return None;
            }
            let sig = cx.sem.proj_sig((file, decl));
            threads_of_method(cx, &sig)
        }
        Site::Getter(prop, class) => {
            let accessor = cx.f.tree.child(prop, K::PropertyAccessor);
            let mut anns: Vec<String> = Vec::new();
            for entry in cx.f.annotations(prop).collect::<Vec<_>>() {
                let target = use_site_target(cx.f, entry);
                let fq = cx.annotation_fq(entry)?;
                match target {
                    Some("get") => anns.push(fq),
                    // On the property itself: only `@JvmStatic` concerns its getter.
                    None if fq == "kotlin.jvm.JvmStatic" => return None,
                    _ => {}
                }
            }
            for a in accessor.into_iter().flat_map(|g| cx.f.annotations(g).collect::<Vec<_>>()) {
                if use_site_target(cx.f, a).is_some() {
                    return None;
                }
                anns.push(cx.annotation_fq(a)?);
            }
            let mut threads = Vec::new();
            for fq in &anns {
                if let Some(t) = thread_of(fq).ok()? {
                    threads.push(t);
                }
            }
            match threads.len() {
                0 => decl_class_threads(cx, class),
                1 => Some(Some(threads)),
                // Their order is that of the getter's light method: not known here.
                _ => None,
            }
        }
        Site::Ctor(class, ctor) => {
            if let Some(c) = ctor {
                let anns = cx.own_decl_anns((file, c))?;
                let threads = threads_in(&anns, false)?;
                if !threads.is_empty() {
                    return Some(Some(threads));
                }
            }
            decl_class_threads(cx, class)
        }
    }
}

/// The name lint gives a method in the message (`PsiMethod.getName()`; a constructor's is its
/// class's).
fn method_name(sig: &Sig) -> &str {
    if sig.kind == SigKind::Ctor {
        sig.owner.rsplit('.').next().unwrap_or(&sig.owner)
    } else {
        &sig.name
    }
}

/// The message for one declaration a call can mean: `Some(None)` when lint reports nothing,
/// `None` when that is not known.
fn check_callee(cx: &mut Typed, callee: &Callee, caller: &[Thread]) -> Option<Option<String>> {
    let sig = &callee.sig;
    match sig.kind {
        SigKind::Fun if sig.flags & flag::FN_INVOKE == 0 => {}
        SigKind::Ctor => {}
        _ => return Some(None),
    }
    // lint is told of a call only when its annotation handler finds a thread annotation
    // around the method.
    let ctx = cx.context(callee)?;
    if ctx.is_empty() || cx.relevant(&ctx, ANNOTATIONS)?.is_empty() {
        return Some(None);
    }
    let Some(required) = threads_of_method(cx, sig)? else {
        return Some(None);
    };
    if caller.iter().all(|&c| required.iter().any(|&r| compatible(c, r))) {
        return Some(None);
    }
    let name = method_name(sig);
    if name.starts_with("post") && &*sig.owner == "android.view.View" {
        return Some(None);
    }
    Some(Some(format!(
        "{} {name} must be called from the {} thread, currently inferred thread is {} thread",
        if sig.kind == SigKind::Ctor { "Constructor" } else { "Method" },
        describe(&required, true),
        describe(caller, false)
    )))
}

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[ANNOTATIONS]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(callee_node) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else {
            return;
        };
        let written = f.text_str(callee_node).trim_matches('`');
        if !cx.may_be_annotated(written, ANNOTATIONS) {
            return;
        }
        let Some(site) = site_of(cx, call) else {
            return;
        };
        let Some(Some(caller)) = context_threads(cx, &site) else {
            return;
        };
        let Some(Some(msg)) = cx.for_all_callees(call, |cx, callee| check_callee(cx, callee, &caller)) else {
            return;
        };
        // lint reports the call with its receiver: the qualified expression it selects.
        let at = tree
            .parent_of(call)
            .filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call))
            .unwrap_or(call);
        out.report(&WRONG_THREAD, at, f.span(at).0, msg);
    }
}
