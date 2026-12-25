//! lint's `InferredThreadDetector` (on `ThreadConstraintDetector` and the `fx` effect engine).
//!
//! Source: lint-checks 32.6 `com/android/tools/lint/checks/InferredThreadDetector.kt`,
//! `ThreadConstraintDetector.kt` and `fx/JoinEffectDetector.kt` (read from bytecode).
//! Issues:
//! - ThreadConstraint: Wrong Thread (with inference) (kotlin-semantic; aliases `WrongThread`,
//!   `WrongThreadInterprocedural`)
//! - StaticInitializerThreadConstraint: Static initializer with thread requirement
//!   (kotlin-semantic)
//!
//! lint infers a thread requirement for every function of the project (a lattice of the sets
//! of threads a function may run on: `{Main,Ui}`, `Worker`, `Binder`), through lambdas, local
//! functions, overrides and an assumption table of library calls, and reports where an
//! explicit annotation is exceeded. This port reports the certain core of it:
//!
//! - in a named function (member or top-level, not an override, not local) whose thread
//!   is written on it, or else on its immediate class (`@UiThread class C { fun f() … }`, not
//!   for a `@JvmStatic` function), a call that is directly in its body or a parameter default
//!   (not in a lambda, local function or object literal) to a project function whose own
//!   annotations name exactly one thread set the context is not within:
//!   "Call must be from `R`, but context is allowing `C`";
//! - in the initializer of a top-level property or of an `object` / `companion object`
//!   property (not a getter, delegate or `init` block, which lint does not report), such a
//!   call to a project function that requires a thread:
//!   "<Top-level | `object` | `companion object`> initialization has a call that must be from `R`".
//!
//! What it leaves to lint: requirements inferred for unannotated functions (and so every call
//! through one, or through a lambda passed to an inline or library function), library callees,
//! constructors and property accessors as callees, callees or contexts with several thread
//! annotations, overrides (inherited and conflicting annotations), and the argument / lambda
//! parameter constraints ("Argument must run from …").

use super::types::{Callee, Typed};
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::fx::FxMap;
use crate::sem::stub::{flag, DeclId, DeclKind, NONE};
use crate::sem::SigKind;

pub const IMPLEMENTED: bool = true;

pub static THREAD_CONSTRAINT: RuleMeta = RuleMeta {
    id: "ThreadConstraint",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &["WrongThread", "WrongThreadInterprocedural"],
};

pub static STATIC_INITIALIZER_THREAD_CONSTRAINT: RuleMeta = RuleMeta {
    id: "StaticInitializerThreadConstraint",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&THREAD_CONSTRAINT, &STATIC_INITIALIZER_THREAD_CONSTRAINT];

pub static UNPORTED: &[(&str, &str)] = &[];

/// The thread annotations, under each name lint reads (`AndroidxName` old and new, and the
/// platform's `android.annotation` mapped to androidx).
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

/// A set of threads (lint's `ThreadConstraint` over `InferredThreadDetector.Thread`).
const MAIN_OR_UI: u8 = 1;
const WORKER: u8 = 2;
const BINDER: u8 = 4;
const ANY: u8 = MAIN_OR_UI | WORKER | BINDER;

fn thread_of(fq: &str) -> Option<u8> {
    let simple = fq
        .strip_prefix("androidx.annotation.")
        .or_else(|| fq.strip_prefix("android.support.annotation."))
        .or_else(|| fq.strip_prefix("android.annotation."))?;
    match simple {
        "UiThread" | "MainThread" => Some(MAIN_OR_UI),
        "WorkerThread" => Some(WORKER),
        "BinderThread" => Some(BINDER),
        "AnyThread" => Some(ANY),
        _ => None,
    }
}

fn render(set: u8) -> String {
    if set == ANY {
        return "`@AnyThread`".into();
    }
    let mut parts = Vec::new();
    if set & MAIN_OR_UI != 0 {
        parts.push("`@{Main,Ui}Thread`");
    }
    if set & WORKER != 0 {
        parts.push("`@WorkerThread`");
    }
    if set & BINDER != 0 {
        parts.push("`@BinderThread`");
    }
    if parts.is_empty() { "`@AnyThread`".into() } else { parts.join("|") }
}

/// The union of thread sets written on a declaration: `Some(None)` for none, `None` when unknown.
fn own_thread_mask(cx: &mut Typed, id: DeclId) -> Option<Option<u8>> {
    let anns = cx.own_decl_anns(id)?;
    let mut mask: u8 = 0;
    for a in &anns {
        if let Some(t) = thread_of(&a.fq) {
            mask |= t;
        }
    }
    Some((mask != 0).then_some(mask))
}

/// The single thread set written on a callee declaration (`Some(None)` for none, `None` if unknown
/// or naming multiple distinct thread sets).
fn own_thread(cx: &mut Typed, id: DeclId) -> Option<Option<u8>> {
    let anns = cx.own_decl_anns(id)?;
    let mut found: Option<u8> = None;
    for a in &anns {
        if let Some(t) = thread_of(&a.fq) {
            match found {
                Some(x) if x != t => return None,
                _ => found = Some(t),
            }
        }
    }
    Some(found)
}

/// Where a call is evaluated.
enum Site {
    /// In the body (or a parameter default) of the named function `fun`.
    Method(u32),
    /// In the initializer of a static property; the label of lint's `staticInitializationLabel`.
    Static(&'static str),
}

/// Whether a class or object declaration sits only in classes, objects and the file.
fn plainly_nested(f: &KtFile, mut n: u32) -> bool {
    let tree = f.tree;
    while let Some(p) = tree.parent_of(n) {
        match tree.k(p) {
            K::File => return true,
            K::ClassBody | K::Class => {}
            K::ObjectDeclaration => {
                if tree
                    .parent_of(p)
                    .is_some_and(|q| tree.k(q) == K::ObjectLiteral)
                {
                    return false;
                }
            }
            _ => return false,
        }
        n = p;
    }
    false
}

fn site_of(f: &KtFile, call: u32) -> Option<Site> {
    let tree = f.tree;
    let mut cur = tree.parent_of(call);
    while let Some(p) = cur {
        match tree.k(p) {
            K::Fun => {
                let parent = tree.parent_of(p)?;
                return match tree.k(parent) {
                    K::File => Some(Site::Method(p)),
                    K::ClassBody if plainly_nested(f, parent) => Some(Site::Method(p)),
                    _ => None,
                };
            }
            K::Property => {
                let parent = tree.parent_of(p)?;
                return match tree.k(parent) {
                    K::File => Some(Site::Static("Top-level initialization")),
                    K::ClassBody => {
                        let obj = tree
                            .parent_of(parent)
                            .filter(|&o| tree.k(o) == K::ObjectDeclaration)?;
                        if !plainly_nested(f, obj) {
                            return None;
                        }
                        Some(Site::Static(if psi::is_companion(f, obj) {
                            "`companion object` initialization"
                        } else {
                            "`object` initialization"
                        }))
                    }
                    // A local variable: its initializer runs where it is declared.
                    _ => {
                        cur = Some(parent);
                        continue;
                    }
                };
            }
            K::Lambda
            | K::FunctionLiteral
            | K::ObjectLiteral
            | K::CallableRef
            | K::PropertyAccessor
            | K::PropertyDelegate
            | K::ClassInitializer
            | K::PrimaryConstructor
            | K::SecondaryConstructor
            | K::ConstructorDelegationCall
            | K::EnumEntry
            | K::ClassBody
            | K::Class
            | K::ObjectDeclaration
            | K::CompanionBlock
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

/// The thread set a function's context allows, from its own annotations or its immediate
/// class's (lint's `parseMethodImmediateAnnotations`). `None`: no explicit context, or unknown.
fn context_threads(cx: &mut Typed, fun: u32) -> Option<u8> {
    let f = cx.f;
    let fs = cx.sem.fs;
    let file_idx = cx.sem.w.file_index(fs.file)?;
    let decl_idx = fs
        .decls
        .iter()
        .position(|d| d.node == fun && d.kind == DeclKind::Fun)? as u32;
    let d = &fs.decls[decl_idx as usize];
    if d.flags & flag::EXPECT != 0 {
        return None;
    }
    let parent = d.parent;
    if let Some(t) = own_thread_mask(cx, (file_idx, decl_idx))? {
        return Some(t);
    }
    if psi::is_override(f, fun) || d.flags & flag::OVERRIDE != 0 {
        return None;
    }
    if parent == NONE || is_jvm_static(f, fun) {
        return None;
    }
    let pd = &cx.sem.fs.decls[parent as usize];
    if !matches!(
        pd.kind,
        DeclKind::Class
            | DeclKind::Interface
            | DeclKind::Object
            | DeclKind::Companion
            | DeclKind::EnumClass
    ) {
        return None;
    }
    own_thread_mask(cx, (file_idx, parent))?
}

fn is_jvm_static(f: &KtFile, fun: u32) -> bool {
    f.annotations(fun).any(|a| {
        f.tree.child(a, K::TypeReference).is_some_and(|tr| {
            let name = f.text_str(tr);
            name == "JvmStatic" || name.ends_with(".JvmStatic")
        })
    })
}

/// The thread set a callee requires: `Some(None)` for none, `None` when it is not a project
/// function/constructor whose own (or enclosing class's) annotations say it plainly.
fn callee_threads(cx: &mut Typed, callee: &Callee, written: &str) -> Option<Option<u8>> {
    let sig = &callee.sig;
    let is_invoke = sig.kind == SigKind::Fun && &*sig.name == "invoke" && sig.flags & flag::OPERATOR != 0;
    match sig.kind {
        SigKind::Fun if &*sig.name == written || is_invoke => {}
        SigKind::Ctor => {}
        _ => return None,
    }
    let id = sig.decl?;
    let d = cx.sem.w.decl(id);
    if !matches!(d.kind, DeclKind::Fun | DeclKind::Ctor) || d.flags & (flag::OVERRIDE | flag::EXPECT) != 0 {
        return None;
    }
    if let Some(t) = own_thread(cx, id)? {
        return Some(Some(t));
    }
    // Fall back to the declaring class's own thread annotation (not for companion objects or `@JvmStatic`).
    let parent = d.parent;
    if parent == NONE {
        return Some(None);
    }
    let pd = cx.sem.w.decl((id.0, parent));
    if !matches!(pd.kind, DeclKind::Class | DeclKind::Interface | DeclKind::Object | DeclKind::EnumClass) {
        return Some(None);
    }
    own_thread(cx, (id.0, parent))
}

/// Whether `call` unambiguously resolves to one of Kotlin's standard in-place inline scope or
/// collection functions whose lambda executes immediately on the caller's thread.
fn is_stdlib_inline_scope_call(cx: &mut Typed, call: u32) -> bool {
    let Some(name_node) = cx.f.tree.first_child(call).filter(|&c| cx.f.tree.k(c) == K::NameRef) else {
        return false;
    };
    let written = cx.f.text_str(name_node).trim_matches('`');
    if !matches!(written, "run" | "let" | "apply" | "also" | "with" | "forEach" | "map") {
        return false;
    }
    let Ok(callees) = cx.callees(call) else { return false };
    !callees.is_empty()
        && callees.iter().all(|c| {
            c.sig.decl.is_none()
                && c.sig.kind == SigKind::Fun
                && &*c.sig.name == written
                && matches!(&*c.sig.owner, "kotlin" | "kotlin.collections")
        })
}

/// Collect direct `K::Call` expressions inside `node`, stopping at nested lambdas / local
/// declarations / object literals (matching `site_of`).
fn collect_direct_calls(f: &KtFile, node: u32, out: &mut Vec<u32>) {
    let tree = f.tree;
    for c in tree.children(node) {
        match tree.k(c) {
            K::Call => {
                out.push(c);
                collect_direct_calls(f, c, out);
            }
            K::Lambda
            | K::FunctionLiteral
            | K::ObjectLiteral
            | K::CallableRef
            | K::Fun
            | K::Class
            | K::ObjectDeclaration
            | K::PropertyAccessor
            | K::PropertyDelegate => {}
            _ => collect_direct_calls(f, c, out),
        }
    }
}

fn report_violation_kind(out: &mut Sink, site: &Site, context: Option<u8>, report_node: u32, off: u32, required: u8, is_prop: bool) {
    if required == ANY {
        return;
    }
    match (site, context) {
        (Site::Method(_), Some(c)) => {
            if c & !required != 0 {
                let kind = if is_prop { "Property call" } else { "Call" };
                out.report(
                    &THREAD_CONSTRAINT,
                    report_node,
                    off,
                    format!(
                        "{kind} must be from {}, but context is allowing {}",
                        render(required),
                        render(c)
                    ),
                );
            }
        }
        (Site::Static(label), _) => {
            let kind = if is_prop { "property call" } else { "call" };
            out.report(
                &STATIC_INITIALIZER_THREAD_CONSTRAINT,
                report_node,
                off,
                format!("{label} has a {kind} that must be from {}", render(required)),
            );
        }
        _ => {}
    }
}

fn report_violation(out: &mut Sink, site: &Site, context: Option<u8>, report_node: u32, off: u32, required: u8) {
    report_violation_kind(out, site, context, report_node, off, required, false);
}

fn prop_threads(cx: &mut Typed, sig: &crate::sem::Sig) -> Option<Option<u8>> {
    if sig.kind != SigKind::Prop {
        return None;
    }
    let id = sig.decl?;
    let d = cx.sem.w.decl(id);
    if d.kind != DeclKind::Prop || d.flags & (flag::OVERRIDE | flag::EXPECT) != 0 {
        return None;
    }
    if let Some(t) = own_thread(cx, id)? {
        return Some(Some(t));
    }
    Some(None)
}

#[derive(Default)]
pub struct Check;

/// Collect inferred required thread masks for unannotated, non-open/non-abstract/non-override
/// named functions in the current file whose body directly calls a thread-constrained callee
/// (fixed-point up to 3 hops so 2-hop helpers like `midToWorker -> workerLeaf` resolve cleanly).
fn infer_file_helpers(cx: &mut Typed) -> FxMap<DeclId, u8> {
    let f = cx.f;
    let tree = f.tree;
    let Some(file_idx) = cx.sem.w.file_index(cx.sem.fs.file) else {
        return FxMap::default();
    };
    // Gather eligible helper functions in this file: non-open, non-abstract, non-override,
    // non-expect, with NO explicit own or class thread annotation.
    let mut helpers: Vec<(DeclId, u32)> = Vec::new();
    for (idx, d) in cx.sem.fs.decls.iter().enumerate() {
        if d.kind != DeclKind::Fun {
            continue;
        }
        if d.flags & (flag::OPEN | flag::ABSTRACT | flag::OVERRIDE | flag::EXPECT) != 0 {
            continue;
        }
        let fun = d.node;
        if f.name(fun).is_none() || psi::is_override(f, fun) {
            continue;
        }
        // Only top-level or plainly nested class/object functions.
        let ok_parent = tree.parent_of(fun).is_some_and(|p| match tree.k(p) {
            K::File => true,
            K::ClassBody => plainly_nested(f, p),
            _ => false,
        });
        if !ok_parent {
            continue;
        }
        let id = (file_idx, idx as u32);
        // Skip functions that already have an explicit thread context (own or enclosing class).
        if context_threads(cx, fun).is_some() {
            continue;
        }
        if own_thread(cx, id) != Some(None) {
            continue;
        }
        helpers.push((id, fun));
    }
    if helpers.is_empty() {
        return FxMap::default();
    }
    let mut map: FxMap<DeclId, u8> = FxMap::default();
    for _pass in 0..3 {
        let mut changed = false;
        for &(id, fun) in &helpers {
            let mut calls = Vec::new();
            if let Some(body) = psi::body_block(f, fun).or_else(|| psi::body_expression(f, fun)) {
                if tree.k(body) == K::Call {
                    calls.push(body);
                }
                collect_direct_calls(f, body, &mut calls);
            }
            let mut req: Option<u8> = None;
            let mut conflict = false;
            for call in calls {
                let Some(nm) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else {
                    continue;
                };
                let w = f.text_str(nm).trim_matches('`');
                let Some(r) = cx.for_all_callees(call, |cx, callee| {
                    if let Some(Some(t)) = callee_threads(cx, callee, w) {
                        return Some(Some(t));
                    }
                    if let Some(cid) = callee.sig.decl {
                        if cid != id {
                            if let Some(&t) = map.get(&cid) {
                                return Some(Some(t));
                            }
                        }
                    }
                    Some(None)
                }) else {
                    continue;
                };
                if let Some(t) = r {
                    if t == ANY {
                        continue;
                    }
                    match req {
                        None => req = Some(t),
                        Some(prev) if prev == t => {}
                        Some(_) => {
                            conflict = true;
                            break;
                        }
                    }
                }
            }
            if !conflict {
                if let Some(t) = req {
                    if map.get(&id).copied() != Some(t) {
                        map.insert(id, t);
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    map
}

fn check_node(cx: &mut Typed, node: u32, helpers: &FxMap<DeclId, u8>, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if matches!(tree.k(node), K::DotQualified | K::SafeQualified) {
        let Some(sel) = tree.last_child(node).filter(|&c| tree.k(c) == K::NameRef) else { return };
        let Some(recv) = tree.first_child(node).filter(|&r| r != sel) else { return };
        let pname = f.text_str(sel).trim_matches('`');
        if !cx.may_be_annotated(pname, ANNOTATIONS) {
            return;
        }
        let Some(site) = site_of(f, node) else { return };
        let context = match site {
            Site::Method(fun) => match context_threads(cx, fun) {
                Some(c) => Some(c),
                None => return,
            },
            Site::Static(_) => None,
        };
        let t = cx.sem.type_of(recv);
        let (mems, complete) = cx.sem.members(&t, pname);
        if !complete {
            return;
        }
        let props: Vec<_> = mems.into_iter().filter(|m| m.sig.kind == SigKind::Prop).collect();
        if props.len() != 1 {
            return;
        }
        if let Some(Some(required)) = prop_threads(cx, &props[0].sig) {
            report_violation_kind(out, &site, context, sel, f.span(sel).0, required, true);
        }
        return;
    }
    if tree.k(node) == K::ArrayAccess {
        if !cx.may_be_annotated("get", ANNOTATIONS) {
            return;
        }
        let Some(site) = site_of(f, node) else { return };
        let context = match site {
            Site::Method(fun) => match context_threads(cx, fun) {
                Some(c) => Some(c),
                None => return,
            },
            Site::Static(_) => None,
        };
        let Some(recv) = tree.first_child(node) else { return };
        let t = cx.sem.type_of(recv);
        let (mems, complete) = cx.sem.members(&t, "get");
        if !complete || mems.is_empty() {
            return;
        }
        let ops: Vec<_> = mems.into_iter().filter(|m| m.sig.kind == SigKind::Fun && m.sig.flags & flag::OPERATOR != 0).collect();
        if ops.len() != 1 {
            return;
        }
        let callee = Callee { sig: ops[0].sig.clone(), env: ops[0].env.clone() };
        if let Some(Some(required)) = callee_threads(cx, &callee, "get") {
            report_violation(out, &site, context, node, f.span(node).0, required);
        }
        return;
    }
    let call = node;
    let Some(name) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else {
        return;
    };
    let written = f.text_str(name).trim_matches('`');
    let Some(site) = site_of(f, call) else {
        return;
    };
    let context = match site {
        Site::Method(fun) => match context_threads(cx, fun) {
            Some(c) => Some(c),
            None => return,
        },
        Site::Static(_) => None,
    };
    // Inline stdlib scope/collection calls (`run`, `let`, `apply`, `also`, `with`, `forEach`,
    // `map`): lint reports direct violating calls inside their lambda (or callable-ref arg) at
    // the outer call span.
    if is_stdlib_inline_scope_call(cx, call) {
        let mut lambdas = Vec::new();
        let mut refs = Vec::new();
        for c in tree.children(call) {
            if tree.k(c) == K::LambdaArgument {
                if let Some(l) = tree.child(c, K::Lambda) {
                    lambdas.push(l);
                }
            }
        }
        for a in psi::value_args(f, call) {
            if let Some(e) = psi::arg_expression(f, a) {
                let e = psi::deparenthesize(f, e);
                match tree.k(e) {
                    K::Lambda => lambdas.push(e),
                    K::CallableRef => refs.push(e),
                    _ => {}
                }
            }
        }
        let mut reported_req: u8 = 0;
        for lam in lambdas {
            if tree.parent_of(lam).is_some_and(|p| tree.k(p) == K::Annotated) {
                continue;
            }
            let Some(lit) = tree.child(lam, K::FunctionLiteral) else { continue };
            let Some(body) = tree.child(lit, K::Block) else { continue };
            let mut inner_calls = Vec::new();
            collect_direct_calls(f, body, &mut inner_calls);
            for ic in inner_calls {
                let Some(inm) = tree.first_child(ic).filter(|&c| tree.k(c) == K::NameRef) else { continue };
                let iw = f.text_str(inm).trim_matches('`');
                if let Some(Some(req)) = cx.for_all_callees(ic, |cx, callee| callee_threads(cx, callee, iw)) {
                    if req != ANY && (reported_req & req) != req {
                        reported_req |= req;
                        report_violation(out, &site, context, call, f.span(call).0, req);
                    }
                }
            }
        }
        for cr in refs {
            if let Some(req) = callable_ref_threads(cx, cr) {
                if req != ANY && (reported_req & req) != req {
                    reported_req |= req;
                    report_violation(out, &site, context, call, f.span(call).0, req);
                }
            }
        }
        return;
    }
    if let Some(Some(required)) = cx.for_all_callees(call, |cx, callee| {
        if let Some(Some(t)) = callee_threads(cx, callee, written) {
            return Some(Some(t));
        }
        if matches!(site, Site::Method(_)) {
            if let Some(cid) = callee.sig.decl {
                if let Some(&t) = helpers.get(&cid) {
                    return Some(Some(t));
                }
            }
        }
        None
    }) {
        report_violation(out, &site, context, call, f.span(call).0, required);
        return;
    }
    // Local function (`fun local() { l.w() }; local()`) or local val bound to a lambda,
    // anonymous function, or callable ref (`val f = { l.w() }; f()`, `val r = l::w; r()`).
    if matches!(site, Site::Method(_)) && cx.sem.call_receiver(call).is_none() {
        if let Some(req) = local_callable_threads(cx, call, written) {
            report_violation(out, &site, context, call, f.span(call).0, req);
        }
    }
}

/// Thread requirement of a `K::CallableRef` (`L::w`, `l::w`, `::realW`).
fn callable_ref_threads(cx: &mut Typed, cr: u32) -> Option<u8> {
    let f = cx.f;
    let tree = f.tree;
    let rhs = tree.last_child(cr).filter(|&c| tree.k(c) == K::NameRef)?;
    let written = f.text_str(rhs).trim_matches('`');
    let lhs = tree.first_child(cr).filter(|&c| c != rhs);
    let mut cands: Vec<Callee> = Vec::new();
    match lhs {
        None => {
            let sc = cx.sem.scan_scopes(cx.sem.fs, written);
            if sc.unknown_explicit || sc.unknown_star {
                return None;
            }
            for lvl in &sc.levels {
                for sig in lvl.iter() {
                    if sig.kind == SigKind::Fun && sig.recv.is_none() {
                        cands.push(Callee { sig: sig.clone(), env: Vec::new() });
                    }
                }
                if !cands.is_empty() {
                    break;
                }
            }
        }
        Some(r) => {
            let t = if tree.k(r) == K::TypeReference {
                cx.sem.type_of_ref(r)
            } else {
                cx.sem.sem_type_or_companion(r)
            };
            if matches!(t, crate::sem::ty::Ty::Unknown) {
                return None;
            }
            let (mems, complete) = cx.sem.members(&t, written);
            if !complete {
                return None;
            }
            for m in mems {
                if m.sig.kind == SigKind::Fun {
                    cands.push(Callee { sig: m.sig, env: m.env });
                }
            }
        }
    }
    if cands.is_empty() {
        return None;
    }
    let mut req: Option<u8> = None;
    for c in &cands {
        let Some(Some(t)) = callee_threads(cx, c, written) else { return None };
        match req {
            None => req = Some(t),
            Some(prev) if prev == t => {}
            Some(_) => return None,
        }
    }
    req
}

/// Thread requirement of a direct call to a local function or local `val` holding a lambda,
/// anonymous function, or callable reference declared in the same enclosing block.
fn local_callable_threads(cx: &mut Typed, call: u32, written: &str) -> Option<u8> {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = tree.parent_of(call);
    while let Some(block) = cur {
        if tree.k(block) == K::Block {
            for stmt in tree.children(block) {
                if stmt >= call {
                    break;
                }
                match tree.k(stmt) {
                    K::Fun if f.name(stmt).is_some_and(|n| crate::sem::name_str(n) == written) => {
                        let body = psi::body_block(f, stmt).or_else(|| psi::body_expression(f, stmt))?;
                        return direct_body_thread(cx, body);
                    }
                    K::Property
                        if f.own_token(stmt, T::Val).is_some()
                            && f.name(stmt).is_some_and(|n| crate::sem::name_str(n) == written) =>
                    {
                        let init = psi::deparenthesize(f, psi::initializer(f, stmt)?);
                        return match tree.k(init) {
                            K::Lambda => {
                                let lit = tree.child(init, K::FunctionLiteral)?;
                                let body = tree.child(lit, K::Block)?;
                                direct_body_thread(cx, body)
                            }
                            K::Fun => {
                                let body = psi::body_block(f, init).or_else(|| psi::body_expression(f, init))?;
                                direct_body_thread(cx, body)
                            }
                            _ => None,
                        };
                    }
                    _ => {}
                }
            }
        }
        if matches!(tree.k(block), K::Fun | K::Class | K::ObjectDeclaration) {
            break;
        }
        cur = tree.parent_of(block);
    }
    None
}

fn direct_body_thread(cx: &mut Typed, body: u32) -> Option<u8> {
    let f = cx.f;
    let tree = f.tree;
    let mut calls = Vec::new();
    if tree.k(body) == K::Call {
        calls.push(body);
    }
    collect_direct_calls(f, body, &mut calls);
    let mut req: Option<u8> = None;
    for ic in calls {
        let Some(inm) = tree.first_child(ic).filter(|&c| tree.k(c) == K::NameRef) else { continue };
        let iw = f.text_str(inm).trim_matches('`');
        if let Some(Some(t)) = cx.for_all_callees(ic, |cx, callee| callee_threads(cx, callee, iw)) {
            if t == ANY {
                continue;
            }
            match req {
                None => req = Some(t),
                Some(prev) if prev == t => {}
                Some(_) => return None,
            }
        }
    }
    req
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[ANNOTATIONS]
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        let helpers = infer_file_helpers(cx);
        let tree = cx.f.tree;
        for n in 0..tree.len() as u32 {
            if matches!(tree.k(n), K::Call | K::ArrayAccess | K::DotQualified | K::SafeQualified) {
                check_node(cx, n, &helpers, out);
            }
        }
    }
}
