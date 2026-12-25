//! androidx Compose runtime lint's `FrequentlyChangingValueDetector`.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint/FrequentlyChangingValueDetector.kt
//! (with `methodOrSuperMethodsHaveAnnotation` and `getterOrSuperDeclarationsHaveAnnotation` of
//! `RememberInCompositionDetector.kt`).
//! Issues:
//! - FrequentlyChangingValue: Reading a value annotated with @FrequentlyChangingValue inside
//!   composition (kotlin-semantic)
//!
//! Two uses, in composition (`composable::in_composition`), each at its name:
//!
//! - a call of a function annotated `androidx.compose.runtime.annotation.FrequentlyChangingValue`
//!   itself, or overriding (directly: `findSuperMethods`) a function so annotated. `s()` that
//!   calls an `invoke` counts; an operator written as one (`s[0]`, `s + s`) does not;
//! - a read of a Kotlin property whose getter is so annotated (`@get:…`, or on its `get`
//!   accessor), or whose overridden properties' getters are, at any depth. An assignment `x = …`
//!   writes and is not a read; `x += …` and `x++` are, and so is `++x`, but not `++s.x`. A callable
//!   reference (`s::x`) is neither.
//!
//! The old issue's id, `FrequentlyChangedStateReadInComposition`, suppresses it too.
//!
//! Not ported (silent): a Java getter read as a property (`x.name` for `getName()`), a member
//! of a local or anonymous class of the file, a property of a local or anonymous object used
//! by its name inside it; and whatever the resolver does not know (in the fixtures: a call of
//! `TooltipScope.obtainAnchorBounds()` on the implicit receiver of a `TooltipScope.` extension).

use super::composable::{in_composition, may_be_in_composition};
use super::types::Typed;
use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::flag;
use crate::sem::ty::Ty;
use crate::sem::{Sig, SigKind};
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static FREQUENTLY_CHANGING_VALUE: RuleMeta = RuleMeta {
    id: "FrequentlyChangingValue",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &["FrequentlyChangedStateReadInComposition"],
};

pub static ISSUES: &[&RuleMeta] = &[&FREQUENTLY_CHANGING_VALUE];

pub static UNPORTED: &[(&str, &str)] = &[];

const FCV: &str = "androidx.compose.runtime.annotation.FrequentlyChangingValue";
const NAMES: &[&str] = &[FCV];
const MESSAGE: &str = "Reading a value annotated with @FrequentlyChangingValue inside composition";

#[derive(Default)]
pub struct Check;

/// Whether a declaration named as `text` is written here may carry the annotation: under its
/// own name, or the one an import's alias stands for (and `invoke`, for a call of a value).
fn may_be(cx: &mut Typed, text: &[u8], invoke: bool) -> bool {
    let Ok(name) = std::str::from_utf8(text) else { return false };
    let name = name.trim_matches('`');
    if cx.may_be_annotated(name, NAMES) || (invoke && cx.may_be_annotated("invoke", NAMES)) {
        return true;
    }
    let fs = cx.sem.fs;
    for imp in fs.imports.iter().filter(|i| i.aliased && &*i.name == name) {
        let last = imp.path.rsplit('.').next().unwrap_or(&imp.path);
        if cx.may_be_annotated(last, NAMES) {
            return true;
        }
    }
    false
}

fn has(anns: &[Arc<crate::classpath::Ann>]) -> bool {
    anns.iter().any(|a| &*a.fq == FCV)
}

/// A function: annotated itself, or one it directly overrides is. `None`: not known.
fn fun_annotated(cx: &mut Typed, sig: &Sig) -> Option<bool> {
    if sig.kind != SigKind::Fun {
        return Some(false);
    }
    if has(&cx.own_method_anns(sig)?) {
        return Some(true);
    }
    for s in cx.direct_overridden(sig)? {
        if has(&cx.own_method_anns(&s)?) {
            return Some(true);
        }
    }
    Some(false)
}

/// The properties a read can mean. `Chain`: the member read, then those it overrides; `Any`:
/// top-level or extension properties, which the answer must hold for all of.
enum Props {
    Chain(Vec<Arc<Sig>>),
    Any(Vec<Arc<Sig>>),
}

/// The getter of the property read, or one it overrides, annotated. `None`: not known.
fn prop_annotated(cx: &mut Typed, props: Props) -> Option<bool> {
    match props {
        Props::Chain(chain) => {
            let (first, rest) = chain.split_first()?;
            if has(&cx.prop_getter_anns(first)?) {
                return Some(true);
            }
            for s in rest {
                if s.flags & flag::PRIVATE != 0 || s.owner == first.owner {
                    continue;
                }
                if has(&cx.prop_getter_anns(s)?) {
                    return Some(true);
                }
            }
            Some(false)
        }
        Props::Any(all) => {
            let mut out = None;
            for s in &all {
                let x = has(&cx.prop_getter_anns(s)?);
                match out {
                    None => out = Some(x),
                    Some(o) if o == x => {}
                    Some(_) => return None,
                }
            }
            out
        }
    }
}

/// The member properties of `owner` named `name`, the one of `owner` first. `None`: not known.
fn chain_of(cx: &mut Typed, first: &Arc<Sig>) -> Option<Vec<Arc<Sig>>> {
    if !first.member || first.recv.is_some() {
        return Some(vec![first.clone()]);
    }
    let me = cx.sem.self_type(&first.owner);
    let (mems, complete) = cx.sem.members(&me, &first.name);
    if !complete {
        return None;
    }
    let mut out = vec![first.clone()];
    out.extend(mems.into_iter().filter(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0 && !Arc::ptr_eq(&m.sig, first) && m.sig.owner != first.owner).map(|m| m.sig));
    Some(out)
}

impl Check {
    fn call(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(callee) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else { return };
        let text = f.text(callee);
        let annotated = if let Some(recv) = cx.sem.call_receiver(call).filter(|&r| tree.k(r) == K::Super) {
            if !may_be(cx, text, false) {
                return;
            }
            let Some(class) = tree.ancestor(call, &[K::Class, K::ObjectDeclaration]) else { return };
            let Some(supers) = cx.super_callees(recv, call, class) else { return };
            !supers.is_empty() && supers.iter().all(|s| fun_annotated(cx, s) == Some(true))
        } else if may_be(cx, text, true) && cx.for_all_callees(call, |cx, c| fun_annotated(cx, &c.sig)) == Some(true) {
            true
        } else {
            // Local function (`fun localAnn()`), or method on local anonymous object / local class
            // (`o.q()`, `LocalC().q()`) carrying `@FrequentlyChangingValue`.
            local_call_annotated(cx, call, text)
        };
        if !annotated {
            return;
        }
        if in_composition(cx, call) != Some(true) {
            return;
        }
        out.report(&FREQUENTLY_CHANGING_VALUE, call, f.span(callee).0, MESSAGE);
    }

    fn name_ref(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(parent) = tree.parent_of(n) else { return };
        let selector = match tree.k(parent) {
            K::DotQualified | K::SafeQualified if tree.last_child(parent) == Some(n) && tree.first_child(parent) != Some(n) => true,
            K::Call | K::CallableRef | K::ValueArgumentName | K::ImportDirective | K::PackageDirective => return,
            _ => false,
        };
        if !may_be(cx, f.text(n), false) && !selector {
            return;
        }
        // An assignment's target is written, not read.
        let target = if selector { parent } else { n };
        if let Some(b) = tree.parent_of(target) {
            if tree.k(b) == K::Binary && tree.first_child(b) == Some(target) && f.op_kind(b) == T::Eq {
                return;
            }
        }
        // lint does not see `++s.x` / `--s.x` (parenthesized or not) as a read of `x`, though it
        // does `++x`, `s.x++` and `s.x += 1`.
        if selector {
            let mut up = tree.parent_of(target);
            while let Some(u) = up.filter(|&u| tree.k(u) == K::Parenthesized) {
                up = tree.parent_of(u);
            }
            if up.is_some_and(|u| tree.k(u) == K::Prefix && matches!(f.op_kind(u), T::PlusPlus | T::MinusMinus)) {
                return;
            }
        }
        let props = if selector {
            let Some(recv) = tree.first_child(parent) else { return };
            let name_str = std::str::from_utf8(f.text(n)).unwrap_or("").trim_matches('`');
            if tree.k(recv) == K::Super {
                let Some(sigs) = super_props(cx, recv, name_str) else { return };
                Props::Chain(sigs)
            } else if let Ok(sigs) = cx.sem.selector_props(recv, n) {
                if !sigs.is_empty() {
                    if sigs.iter().all(|s| s.member && s.recv.is_none()) {
                        Props::Chain(sigs)
                    } else {
                        Props::Any(sigs)
                    }
                } else if let Some(sigs) = fallback_selector_props(cx, recv, name_str) {
                    Props::Chain(sigs)
                } else if local_member_prop_annotated(cx, recv, f.text(n)) {
                    if in_composition(cx, n) == Some(true) {
                        out.report(&FREQUENTLY_CHANGING_VALUE, n, f.span(n).0, MESSAGE);
                    }
                    return;
                } else {
                    return;
                }
            } else if let Some(sigs) = fallback_selector_props(cx, recv, name_str) {
                Props::Chain(sigs)
            } else if local_member_prop_annotated(cx, recv, f.text(n)) {
                if in_composition(cx, n) == Some(true) {
                    out.report(&FREQUENTLY_CHANGING_VALUE, n, f.span(n).0, MESSAGE);
                }
                return;
            } else {
                return;
            }
        } else {
            match cx.sem.resolve_value(n, f.text(n)) {
                Val::Member(m) if m.sig.kind == SigKind::Prop => {
                    let Some(chain) = chain_of(cx, &m.sig) else { return };
                    Props::Chain(chain)
                }
                Val::Top(sigs) if !sigs.is_empty() && sigs.iter().all(|s| s.kind == SigKind::Prop) => Props::Any(sigs),
                _ => return,
            }
        };
        if prop_annotated(cx, props) != Some(true) {
            return;
        }
        if in_composition(cx, n) != Some(true) {
            return;
        }
        out.report(&FREQUENTLY_CHANGING_VALUE, n, f.span(n).0, MESSAGE);
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::NameRef]
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[NAMES]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        if !may_be_in_composition(cx.f, n) {
            return;
        }
        match cx.f.tree.k(n) {
            K::Call => self.call(cx, n, out),
            K::NameRef => self.name_ref(cx, n, out),
            _ => {}
        }
    }
}

/// Resolve `super.prop` or `super<T>.prop` property chain.
fn super_props(cx: &mut Typed, super_node: u32, name: &str) -> Option<Vec<Arc<Sig>>> {
    let f = cx.f;
    let tree = f.tree;
    if let Some(tr) = tree.child(super_node, K::TypeReference) {
        let t = cx.sem.type_of_ref(tr);
        return props_from_types(cx, &[t], name);
    }
    let class = tree.ancestor(super_node, &[K::Class, K::ObjectDeclaration])?;
    let (supers, complete) = cx.sem.node_supers(class);
    if !complete {
        return None;
    }
    props_from_types(cx, &supers, name)
}

/// Fallback selector property resolution for `t.prop` (bounded type parameter `T : Base`) and
/// `this@Outer.prop` (labeled enclosing class receiver).
fn fallback_selector_props(cx: &mut Typed, recv: u32, name: &str) -> Option<Vec<Arc<Sig>>> {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(recv) == K::This {
        if let Some(lbl) = tree.child(recv, K::LabelQualifier) {
            let label = f.text(lbl).strip_prefix(b"@").unwrap_or(f.text(lbl));
            let mut cur = tree.parent_of(recv);
            while let Some(a) = cur {
                if matches!(tree.k(a), K::Class | K::ObjectDeclaration) && f.name(a) == Some(label) {
                    if let Some(id) = cx.sem.decl_of_node(a) {
                        let fq = cx.sem.w.decl((cx.sem.w.file_index(cx.sem.fs.file)?, id)).fq.clone();
                        let t = cx.sem.self_type(&fq);
                        return props_from_types(cx, &[t], name);
                    }
                }
                cur = tree.parent_of(a);
            }
        }
    }
    if let Ty::Param { name: tp_name, .. } = cx.sem.type_of(recv) {
        let bounds = cx.sem.type_param_bounds(recv, &tp_name)?;
        return props_from_types(cx, &bounds, name);
    }
    None
}

fn props_from_types(cx: &mut Typed, types: &[Ty], name: &str) -> Option<Vec<Arc<Sig>>> {
    let mut best: Option<Vec<Arc<Sig>>> = None;
    for t in types {
        if !matches!(t, Ty::Class { .. }) {
            return None;
        }
        let (mems, complete) = cx.sem.members(t, name);
        if !complete {
            return None;
        }
        let chain: Vec<Arc<Sig>> = mems
            .into_iter()
            .filter(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0)
            .map(|m| m.sig)
            .collect();
        if !chain.is_empty() {
            match &best {
                None => best = Some(chain),
                Some(_) => return None,
            }
        }
    }
    best
}

fn has_local_fcv_ann(cx: &mut Typed, decl: u32, getter_only: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let ctx = cx.sem.node_ctx(decl);
    let check_ann = |cx: &mut Typed, ann: u32| -> bool {
        let Some(tr) = tree.child(ann, K::TypeReference) else { return false };
        let name = f.text_str(tr).split('<').next().unwrap_or("").trim();
        matches!(cx.sem.resolve_text(name, &ctx), Ty::Class { ref fq, .. } if &**fq == FCV)
    };
    if !getter_only {
        if f.annotations(decl).any(|a| check_ann(cx, a)) {
            return true;
        }
        return false;
    }
    // Property getter annotation: `@get:FrequentlyChangingValue` on property, or `@FrequentlyChangingValue` on `get()`.
    for ann in f.annotations(decl) {
        let target_is_get = tree.parent_of(ann).is_some_and(|p| tree.k(p) == K::Annotation && f.text_str(p).starts_with("@get:"))
            || f.text_str(ann).starts_with("@get:");
        if target_is_get && check_ann(cx, ann) {
            return true;
        }
    }
    for acc in tree.children(decl).filter(|&c| tree.k(c) == K::PropertyAccessor) {
        let at = tree.child(acc, K::ModifierList).map_or(tree.tok_start[acc as usize], |l| tree.tok_end[l as usize]);
        if f.tok(at).soft() == Soft::Get && f.annotations(acc).any(|a| check_ann(cx, a)) {
            return true;
        }
    }
    false
}

/// Find a local `class` or anonymous `object` body for receiver `recv` (`o` or `LocalC()`).
fn local_body_of_recv(f: &KtFile, recv: u32) -> Option<u32> {
    let tree = f.tree;
    let recv = deparenthesize(f, recv);
    match tree.k(recv) {
        K::NameRef => {
            let name = f.text(recv);
            let mut cur = tree.parent_of(recv);
            while let Some(a) = cur {
                if tree.k(a) == K::Block {
                    for s in statements(f, a) {
                        if s >= recv {
                            break;
                        }
                        if tree.k(s) == K::Property && f.name(s) == Some(name) && declared_type(f, s).is_none() {
                            let init = deparenthesize(f, initializer(f, s)?);
                            if tree.k(init) == K::ObjectLiteral {
                                return tree.child(init, K::ObjectDeclaration).and_then(|d| tree.child(d, K::ClassBody));
                            }
                            return None;
                        }
                    }
                }
                cur = tree.parent_of(a);
            }
            None
        }
        K::Call => {
            let cname = callee_name(f, recv)?;
            let mut cur = tree.parent_of(recv);
            while let Some(a) = cur {
                if tree.k(a) == K::Block {
                    for s in statements(f, a) {
                        if s >= recv {
                            break;
                        }
                        if tree.k(s) == K::Class && f.name(s) == Some(cname) {
                            return tree.child(s, K::ClassBody);
                        }
                    }
                }
                cur = tree.parent_of(a);
            }
            None
        }
        _ => None,
    }
}

fn local_call_annotated(cx: &mut Typed, call: u32, name: &[u8]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if let Some(recv) = cx.sem.call_receiver(call) {
        if let Some(body) = local_body_of_recv(f, recv) {
            return tree
                .children(body)
                .any(|m| tree.k(m) == K::Fun && f.name(m) == Some(name) && has_local_fcv_ann(cx, m, false));
        }
        return false;
    }
    // Unqualified local function call (`localAnn()`).
    let mut cur = tree.parent_of(call);
    while let Some(a) = cur {
        if tree.k(a) == K::Block {
            for s in statements(f, a) {
                if s >= call {
                    break;
                }
                if tree.k(s) == K::Fun && f.name(s) == Some(name) {
                    return has_local_fcv_ann(cx, s, false);
                }
            }
        }
        cur = tree.parent_of(a);
    }
    false
}

fn local_member_prop_annotated(cx: &mut Typed, recv: u32, name: &[u8]) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(body) = local_body_of_recv(f, recv) else { return false };
    tree.children(body)
        .any(|m| tree.k(m) == K::Property && f.name(m) == Some(name) && has_local_fcv_ann(cx, m, true))
}
