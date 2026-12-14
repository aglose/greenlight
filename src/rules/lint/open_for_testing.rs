//! lint's `OpenForTestingDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/OpenForTestingDetector.kt`.
//! Issues:
//! - OpenForTesting: Open for testing (kotlin-semantic)
//!
//! A check of the second pass (`types`): flags subclassing a class annotated with
//! `@OpenForTesting` or overriding a method annotated with `@OpenForTesting` outside test
//! sources.

use super::types::{Callee, Origin as From, Typed};
use crate::rules::prelude::*;
use crate::sem::stub::{flag, DeclId, DeclKind, NONE};
use crate::sem::{ty, Cls};

pub const IMPLEMENTED: bool = true;

pub static OPEN_FOR_TESTING: RuleMeta = RuleMeta {
    id: "OpenForTesting",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&OPEN_FOR_TESTING];

pub static UNPORTED: &[(&str, &str)] = &[];

const ANN: &str = "androidx.annotation.OpenForTesting";
const ANNOTATIONS: &[&str] = &[ANN];

#[derive(Default)]
pub struct Check;

fn simple_name(fq: &str) -> &str {
    fq.rsplit('.').next().unwrap_or(fq)
}

fn class_is_open_for_testing(cx: &mut Typed, fq: &str) -> Option<bool> {
    match cx.sem.class(fq)? {
        Cls::Proj(id) => {
            let fs = &cx.sem.w.files[id.0 as usize];
            let decl = &fs.decls[id.1 as usize];
            if decl.kind == DeclKind::AnnotationClass || decl.node == NONE {
                return Some(false);
            }
            // Fast path for same-file class: inspect its own annotations directly (avoids
            // `relevant()` deduplicating `@OpenForTesting` when a member method also carries it).
            if fs.file == cx.sem.fs.file {
                for ann in cx.f.annotations(decl.node) {
                    if let Some(tr) = cx.f.tree.child(ann, K::TypeReference) {
                        let name = cx.f.text_str(tr).split('<').next().unwrap_or("").trim();
                        if name == "OpenForTesting" || name == ANN {
                            return Some(true);
                        }
                    }
                }
                return Some(false);
            }
            for &child_idx in &decl.children {
                if !matches!(fs.decls[child_idx as usize].kind, DeclKind::Ctor | DeclKind::Fun) {
                    continue;
                }
                let sig = cx.sem.proj_sig((id.0, child_idx));
                let callee = Callee { sig, env: Default::default() };
                let ctx = cx.context(&callee)?;
                let infos = cx.relevant(&ctx, ANNOTATIONS)?;
                if infos.iter().any(|i| i.origin == From::Class && !i.inherited && i.fq() == ANN) {
                    return Some(true);
                }
                if !infos.iter().any(|i| i.origin == From::Method && i.fq() == ANN) {
                    return Some(false);
                }
            }
            None
        }
        Cls::Lib(_) => {
            let ca = cx.sem.w.cp.class_anns(fq)?;
            Some(ca.anns.iter().any(|a| &*a.fq == ANN))
        }
    }
}

fn find_decl_by_node(cx: &Typed, node: u32) -> Option<DeclId> {
    let fi = cx.sem.w.files.iter().position(|fs| fs.file == cx.sem.fs.file)? as u32;
    let di = cx.sem.w.files[fi as usize].decls.iter().position(|d| d.node == node)? as u32;
    Some((fi, di))
}

fn check_supertype(cx: &mut Typed, entry: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(tr) = tree.descendants(entry).find(|&n| tree.k(n) == K::TypeReference) else { return };
    let t = cx.sem.type_of_ref(tr);
    let Some(fq) = ty::fq_of(&t) else { return };
    let simple = simple_name(fq);
    if !cx.may_be_annotated(simple, ANNOTATIONS) {
        return;
    }
    if class_is_open_for_testing(cx, fq) == Some(true) {
        out.report(
            &OPEN_FOR_TESTING,
            tr,
            f.span(tr).0,
            format!("{simple} should only be subclassed from tests"),
        );
    }
}

fn check_override_fun(cx: &mut Typed, fun: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(name_node) = tree.child(fun, K::Name) else { return };
    let name = f.text_str(name_node).trim_matches('`');
    if !cx.may_be_annotated(name, ANNOTATIONS) {
        return;
    }
    let Some(id) = find_decl_by_node(cx, fun) else { return };
    let decl = cx.sem.w.decl(id);
    if decl.flags & flag::OVERRIDE == 0 {
        return;
    }
    let sig = cx.sem.proj_sig(id);
    let callee = Callee { sig: sig.clone(), env: Default::default() };
    let Some(ctx) = cx.context(&callee) else { return };
    let Some(infos) = cx.relevant(&ctx, ANNOTATIONS) else { return };
    if !infos.iter().any(|i| i.origin == From::Method && i.inherited && i.fq() == ANN) {
        return;
    }
    // Find the immediate superclass/interface that declares the `@OpenForTesting` method for the message.
    let owner_simple = find_annotated_super_owner(cx, &sig.owner, name).unwrap_or_else(|| simple_name(&sig.owner).to_string());
    out.report(
        &OPEN_FOR_TESTING,
        name_node,
        f.span(name_node).0,
        format!("`{owner_simple}.{name}` should only be overridden from tests"),
    );
}

fn find_annotated_super_owner(cx: &mut Typed, sub_fq: &str, method_name: &str) -> Option<String> {
    let lin = cx.sem.lin(sub_fq);
    for item in lin.items.iter() {
        let Some(sup_fq) = ty::fq_of(item) else { continue };
        if sup_fq == sub_fq {
            continue;
        }
        match cx.sem.class(sup_fq) {
            Some(Cls::Proj(cid)) => {
                let fs = &cx.sem.w.files[cid.0 as usize];
                let cls = &fs.decls[cid.1 as usize];
                for &child in &cls.children {
                    let cd = &fs.decls[child as usize];
                    if cd.kind == DeclKind::Fun && &*cd.name == method_name {
                        let s = cx.sem.proj_sig((cid.0, child));
                        let c = Callee { sig: s, env: Default::default() };
                        if let Some(ctx) = cx.context(&c) {
                            if let Some(infos) = cx.relevant(&ctx, ANNOTATIONS) {
                                if infos.iter().any(|i| i.origin == From::Method && !i.inherited && i.fq() == ANN) {
                                    return Some(simple_name(sup_fq).to_string());
                                }
                            }
                        }
                    }
                }
            }
            Some(Cls::Lib(_)) => {
                if let Some(ca) = cx.sem.w.cp.class_anns(sup_fq) {
                    if let Some(cls) = cx.sem.w.cp.class(sup_fq) {
                        for (m, ma) in cls.members.iter().zip(ca.members.iter()) {
                            if &*m.name == method_name {
                                if ma.as_ref().is_some_and(|x| x.anns.iter().any(|a| &*a.fq == ANN)) {
                                    return Some(simple_name(sup_fq).to_string());
                                }
                            }
                        }
                    }
                }
            }
            None => {}
        }
    }
    None
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::SuperTypeCallEntry, K::SuperTypeEntry, K::Fun]
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[ANNOTATIONS]
    }

    fn sem_node(&self, cx: &mut Typed, node: u32, out: &mut Sink) {
        if !cx.any_may_be_annotated(ANNOTATIONS) || cx.is_test_source() {
            return;
        }
        match cx.f.tree.k(node) {
            K::SuperTypeCallEntry | K::SuperTypeEntry => check_supertype(cx, node, out),
            K::Fun => check_override_fun(cx, node, out),
            _ => {}
        }
    }
}
