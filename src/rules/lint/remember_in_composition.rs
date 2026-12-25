//! androidx Compose runtime lint's `RememberInCompositionDetector`.
//!
//! Source: https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime-lint/src/main/java/androidx/compose/runtime/lint/RememberInCompositionDetector.kt
//! Issues:
//! - RememberInComposition: Calling a @RememberInComposition annotated declaration inside
//!   composition without using `remember` (kotlin-semantic)
//!
//! Two shapes, each reported at its name when it runs in composition
//! (`composable::in_composition`; lint's `isNotRemembered` without keys is the same question,
//! as a `remember` lambda's parameter is not `@Composable`):
//!
//! - a call (a constructor's too, and `super.f()`) whose declaration carries
//!   `androidx.compose.runtime.annotation.RememberInComposition` itself, or, for a function that
//!   overrides, on one of the functions it overrides directly (`findSuperMethods()`: `Leaf.make`
//!   overriding an unannotated `Mid.make` that overrides an annotated `Base.make` is not
//!   reported). Only the method's own annotations count: not its class's, file's or package's.
//!   A candidate that is `@Deprecated(level = HIDDEN)` is not one the call can mean. A library
//!   constructor with a value-class parameter is left alone: on the JVM it is a private
//!   constructor (what lint reads, unannotated) and an annotated public one with a marker
//!   parameter (`TextFieldState("x")` is not reported);
//! - a read of a property whose getter, or the getter of any property it overrides (all of
//!   them, not only the direct one), is annotated (`@get:RememberInComposition`, or on `get()`),
//!   on a value, `this`, an implicit receiver, or a project object or companion (`Obj.prop`,
//!   `Holder.prop`). lint reads the property in a compound assignment (`a.x += 1`), in `a.x++`
//!   and in `++x`, but not as the target of `a.x = …` nor in `++a.x`.
//!
//! What UAST makes a variable of its own is not in composition to lint: the left operand of an
//! elvis (`a.x ?: 0`) and a destructuring declaration's initializer.
//!
//! lint does not re-report what was suppressed under the issues this one replaced:
//! `UnrememberedAnimatable` for an `Animatable(…)` call and `UnrememberedMutableInteractionSource`
//! for `MutableInteractionSource()`. Here such a call is left alone where an annotation around
//! it names the old issue, or a `noinspection` comment that lint reads for an element around it
//! does.
//!
//! Not ported (nothing is reported, so these are lint's alone):
//! - the getter of a property declared in a library: the accessors' annotations of compiled
//!   properties are not read (none of androidx's 1.13.0 libraries annotates one);
//! - a call of an `invoke` operator on a value (`box()`), a property read on a library object or
//!   companion, and a top-level property whose name means more than one declaration;
//! - a property read on a receiver whose type is a type parameter (`t.count`), on `super`, on a
//!   typealias of an object, or package-qualified (`test.pkg.prop`); calls the resolver does not
//!   decide (`num(1)` between `Int` and `Long` overloads, calls with errors, an inner class's
//!   constructor, an override in an object expression).
//!
//! A type's name is no read, even where a property of the same name is in scope (`val t: Token`
//! with a top-level `val Token`); a private property is overridden by none.

use super::composable::in_composition;
use super::types::Typed;
use crate::classpath as cp;
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::Ty;
use crate::sem::{Cls, Sig, SigKind};
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static REMEMBER_IN_COMPOSITION: RuleMeta = RuleMeta {
    id: "RememberInComposition",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&REMEMBER_IN_COMPOSITION];

pub static UNPORTED: &[(&str, &str)] = &[];

const ANN: &str = "androidx.compose.runtime.annotation.RememberInComposition";
const ANNS: &[&str] = &[ANN];
const MESSAGE: &str = "Calling a @RememberInComposition annotated declaration inside composition without using `remember`";

#[derive(Default)]
pub struct Check;

/// The declaration's own name for a name written in the file: an import's alias is undone.
fn declared_name<'a>(imports: &[crate::rules::android::Import<'a>], written: &'a [u8]) -> &'a [u8] {
    imports.iter().find(|i| !i.star && i.alias == Some(written)).map_or(written, |i| i.last())
}

/// Whether a call's declaration, or one it directly overrides, is annotated (`Some(None)`: it is
/// `@Deprecated(level = HIDDEN)`, which no call means); `None`: not known.
fn call_annotated(cx: &mut Typed, sig: &Sig) -> Option<Option<bool>> {
    if !matches!(sig.kind, SigKind::Fun | SigKind::Ctor) {
        return Some(Some(false));
    }
    // A library constructor with a parameter of a value class is, on the JVM, a private
    // constructor and a public one with a marker parameter; only the latter is annotated, and
    // lint reads the former.
    if sig.kind == SigKind::Ctor && sig.decl.is_none() {
        for p in &sig.params {
            match &p.ty {
                Ty::Class { fq, .. } => match cx.sem.class(fq) {
                    Some(Cls::Lib(c)) if c.flags & cp::class_flags::VALUE == 0 => {}
                    Some(Cls::Proj(_)) => {}
                    _ => return None,
                },
                Ty::Param { .. } => {}
                Ty::Unknown => return None,
            }
        }
    }
    let anns = cx.direct_super_method_anns(sig)?;
    let hidden = anns.iter().any(|a| {
        &*a.fq == "kotlin.Deprecated"
            && a.values.iter().any(|(k, v)| {
                &**k == "level"
                    && match v {
                        cp::AnnValue::Enum(_, name) => &**name == "HIDDEN",
                        cp::AnnValue::Expr(text) => text.ends_with("HIDDEN"),
                        _ => false,
                    }
            })
    });
    if hidden {
        return Some(None);
    }
    Some(Some(anns.iter().any(|a| &*a.fq == ANN)))
}

/// Whether a property's getter, or that of a property it overrides, is certainly annotated.
fn getter_annotated(cx: &mut Typed, sig: &Sig) -> bool {
    let Some(id) = sig.decl else { return false };
    if cx.src_getter_anns(id).is_some_and(|anns| anns.iter().any(|a| &*a.fq == ANN)) {
        return true;
    }
    if !sig.member || cx.sem.w.decl(id).flags & flag::OVERRIDE == 0 {
        return false;
    }
    let me = cx.sem.self_type(&sig.owner);
    let (members, _) = cx.sem.members(&me, &sig.name);
    members.iter().any(|m| {
        m.sig.kind == SigKind::Prop
            && m.sig.owner != sig.owner
            // A private property is overridden by none.
            && m.sig.flags & flag::PRIVATE == 0
            && m.sig.recv.is_none()
            && m.sig.decl.is_some_and(|d| cx.src_getter_anns(d).is_some_and(|anns| anns.iter().any(|a| &*a.fq == ANN)))
    })
}

/// Whether a finding about `node` may be suppressed under the removed issue `id`: an annotation
/// around it that names `id` (`@Suppress`, `@SuppressLint`, the file's), or a `noinspection`
/// comment naming it that governs an element around it. A superset of what lint suppresses:
/// here that only silences.
fn maybe_suppressed(f: &KtFile, node: u32, id: &[u8]) -> bool {
    let src = f.src;
    let has = |text: &[u8]| text.windows(id.len()).any(|w| w == id);
    if !has(src) {
        return false;
    }
    let tree = f.tree;
    // lint reads a `noinspection` directive in a comment an element around the node starts
    // with, or on the nearest line above the element's that is not blank (anywhere on it).
    let directive = |line: &[u8]| has(line) && line.windows(12).any(|w| w == b"noinspection");
    if src.windows(12).any(|w| w == b"noinspection") {
        let mut n = Some(node);
        while let Some(x) = n {
            for start in [f.span(x).0, crate::rules::psi::psi_start(f, x)] {
                let start = (start as usize).min(src.len());
                let line_start = src[..start].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
                let line_end = src[start..].iter().position(|&b| b == b'\n').map_or(src.len(), |i| start + i);
                // An element that is itself a comment (one bound to a declaration).
                if (src[start..].starts_with(b"//") || src[start..].starts_with(b"/*")) && directive(&src[start..line_end]) {
                    return true;
                }
                let mut end = line_start;
                while end > 0 {
                    let above_start = src[..end - 1].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
                    let above = &src[above_start..end - 1];
                    if !above.iter().all(|b| b.is_ascii_whitespace()) {
                        if directive(above) {
                            return true;
                        }
                        break;
                    }
                    end = above_start;
                }
            }
            n = tree.parent_of(x);
        }
    }
    if tree.child(0, K::FileAnnotationList).is_some_and(|l| has(f.text(l))) {
        return true;
    }
    let mut n = Some(node);
    while let Some(x) = n {
        if f.annotations(x).any(|a| has(f.text(a))) {
            return true;
        }
        if tree.k(x) == K::Annotated && tree.children(x).any(|a| tree.k(a) == K::AnnotationEntry && has(f.text(a))) {
            return true;
        }
        n = tree.parent_of(x);
    }
    false
}

/// Whether lint leaves a reference alone as a write: the target of a plain assignment
/// (`x = …`; a compound one, `x += …`, and `x++` read the property to lint), and a qualified
/// operand of a prefix `++`/`--` (`++a.x`; `++x` is read).
fn is_written(f: &KtFile, e: u32, qualified: bool) -> bool {
    let tree = f.tree;
    let Some(p) = tree.parent_of(e) else { return false };
    match tree.k(p) {
        K::Binary => tree.first_child(p) == Some(e) && f.op_kind(p) == T::Eq,
        K::Prefix => qualified && matches!(f.op_text(p), b"++" | b"--"),
        _ => false,
    }
}

/// Whether a node is in what UAST makes a variable of its own: the left operand of an elvis
/// (`a ?: b` is `val tmp = a; if (tmp != null) tmp else b`), or a destructuring declaration's
/// initializer. That variable is the declaration lint's walk up stops at, outside composition.
fn in_synthetic_variable(f: &KtFile, node: u32) -> bool {
    let tree = f.tree;
    let mut cur = node;
    while let Some(p) = tree.parent_of(cur) {
        match tree.k(p) {
            K::Binary if f.op_kind(p) == T::Elvis && tree.first_child(p) == Some(cur) => return true,
            K::DestructuringDeclaration => return true,
            _ => {}
        }
        cur = p;
    }
    false
}

/// The object a qualifier names, for a property read on it (`Registry.x`, `Holder.x` of a
/// companion, or a typealias to one): a project object, or a project class's companion.
fn object_of(cx: &mut Typed, fq: &str) -> Option<Box<str>> {
    let mut cur = fq.to_string();
    for _ in 0..8 {
        let Cls::Proj(id) = cx.sem.class(&cur)? else { return None };
        let w = cx.sem.w;
        let d = w.decl(id);
        match d.kind {
            DeclKind::Object | DeclKind::Companion => return Some(d.fq.clone()),
            DeclKind::Class | DeclKind::Interface | DeclKind::EnumClass => {
                return d.children.iter().map(|&c| w.decl((id.0, c))).find(|c| c.kind == DeclKind::Companion).map(|c| c.fq.clone());
            }
            DeclKind::TypeAlias => {
                let crate::sem::stub::Hint::Text(target) = &d.ret else { return None };
                let target = target.to_string();
                let ctx = cx.sem.decl_ctx(id, false);
                let Ty::Class { fq: next, .. } = cx.sem.resolve_text(&target, &ctx) else { return None };
                cur = next.to_string();
            }
            _ => return None,
        }
    }
    None
}

impl Check {
    fn call(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(callee) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else { return };
        let written = f.text(callee);
        let Ok(written_str) = std::str::from_utf8(written) else { return };
        // The name as written first; an import's alias only if that is not in reach.
        if !cx.may_be_annotated(written_str.trim_matches('`'), ANNS) {
            let declared = declared_name(cx.imports(), written);
            if declared == written || !std::str::from_utf8(declared).is_ok_and(|d| cx.may_be_annotated(d.trim_matches('`'), ANNS)) {
                return;
            }
        }
        let sigs: Vec<Arc<Sig>> = match cx.sem.call_receiver(call) {
            // `super.make()`: the function of a supertype.
            Some(recv) if tree.k(recv) == K::Super => {
                let Some(class) = tree.ancestor(call, &[K::Class, K::ObjectDeclaration]) else { return };
                let Some(supers) = cx.super_callees(recv, call, class) else { return };
                supers
            }
            // `object : A { override fun f() = 3 }.f()`: resolve `f` on the anonymous object's supertypes.
            Some(recv) if tree.k(deparenthesize(f, recv)) == K::ObjectLiteral => {
                let obj = deparenthesize(f, recv);
                let Some(decl) = tree.child(obj, K::ObjectDeclaration) else { return };
                let (supers, complete) = cx.sem.node_supers(decl);
                if !complete || supers.is_empty() {
                    return;
                }
                let mut found = Vec::new();
                for s in &supers {
                    if !matches!(s, Ty::Class { .. }) {
                        return;
                    }
                    let (mems, c) = cx.sem.members(s, written_str.trim_matches('`'));
                    if !c {
                        return;
                    }
                    for m in mems {
                        if m.sig.kind == SigKind::Fun && m.sig.recv.is_none() {
                            found.push(m.sig);
                        }
                    }
                }
                found
            }
            _ => {
                let Ok(callees) = cx.callees(call) else { return };
                callees.into_iter().map(|c| c.sig).collect()
            }
        };
        // `box()` calling `invoke` on a value: whether it resolves differs between runs with and
        // without the library cache, so it is left alone.
        if sigs.iter().any(|s| &*s.name == "invoke") && written != b"invoke" {
            return;
        }
        let mut meant = 0;
        for sig in &sigs {
            match call_annotated(cx, sig) {
                Some(Some(true)) => meant += 1,
                Some(None) => {}
                _ => return,
            }
        }
        if meant == 0 {
            return;
        }
        // The calls the old issues were about, where those are suppressed.
        let owner_simple = |s: &Sig| s.owner.rsplit('.').next().unwrap_or(&s.owner).to_string();
        let name = std::str::from_utf8(declared_name(cx.imports(), written)).unwrap_or("").trim_matches('`');
        if (name == "Animatable" || written == b"Animatable" || sigs.iter().any(|s| s.kind == SigKind::Ctor && owner_simple(s) == "Animatable"))
            && maybe_suppressed(f, call, b"UnrememberedAnimatable")
        {
            return;
        }
        if (name == "MutableInteractionSource" || written == b"MutableInteractionSource") && maybe_suppressed(f, call, b"UnrememberedMutableInteractionSource") {
            return;
        }
        if in_synthetic_variable(f, call) || in_composition(cx, call) != Some(true) {
            return;
        }
        out.report(&REMEMBER_IN_COMPOSITION, call, f.span(callee).0, MESSAGE);
    }

    fn reference(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(parent) = tree.parent_of(n) else { return };
        let selector = matches!(tree.k(parent), K::DotQualified | K::SafeQualified) && tree.last_child(parent) == Some(n) && tree.first_child(parent) != Some(n);
        match tree.k(parent) {
            // A type's name (`val t: Token`, `x is Token`, `listOf<Token>()`) is no read.
            K::Call | K::CallableRef | K::ValueArgumentName | K::UserType => return,
            _ => {}
        }
        let Ok(name) = std::str::from_utf8(f.text(n)) else { return };
        let name = name.trim_matches('`');
        if name.is_empty() || !cx.may_be_annotated(name, ANNS) {
            return;
        }
        if is_written(f, if selector { parent } else { n }, selector) {
            return;
        }
        let sig = if selector {
            let Some(recv) = tree.first_child(parent) else { return };
            if tree.k(recv) == K::Super {
                let types = if let Some(tr) = tree.child(recv, K::TypeReference) {
                    vec![cx.sem.type_of_ref(tr)]
                } else {
                    let Some(class) = tree.ancestor(recv, &[K::Class, K::ObjectDeclaration]) else { return };
                    let (supers, complete) = cx.sem.node_supers(class);
                    if !complete {
                        return;
                    }
                    supers
                };
                let Some(s) = prop_from_types(cx, &types, name) else { return };
                s
            } else {
                let t = match cx.sem.qualifier(recv) {
                    Qual::Value => cx.sem.type_of(recv),
                    Qual::Class(fq) => {
                        let Some(object) = object_of(cx, &fq) else { return };
                        cx.sem.self_type(&object)
                    }
                    Qual::Package(_) => {
                        let Ok(sigs) = cx.sem.selector_props(recv, n) else { return };
                        let mut props = sigs.into_iter().filter(|s| s.kind == SigKind::Prop && s.recv.is_none());
                        let (Some(only), None) = (props.next(), props.next()) else { return };
                        if !getter_annotated(cx, &only) || in_synthetic_variable(f, n) || in_composition(cx, n) != Some(true) {
                            return;
                        }
                        out.report(&REMEMBER_IN_COMPOSITION, n, f.span(n).0, MESSAGE);
                        return;
                    }
                    _ => return,
                };
                if let Ty::Param { name: tp_name, .. } = &t {
                    let Some(bounds) = cx.sem.type_param_bounds(recv, tp_name) else { return };
                    let Some(s) = prop_from_types(cx, &bounds, name) else { return };
                    s
                } else {
                    if !matches!(t, Ty::Class { .. }) {
                        return;
                    }
                    let (mems, complete) = cx.sem.members(&t, name);
                    if !complete {
                        return;
                    }
                    let mut props = mems.into_iter().filter(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0);
                    let Some(m) = props.next() else { return };
                    m.sig
                }
            }
        } else {
            match cx.sem.resolve_value(n, name.as_bytes()) {
                Val::Member(m) if m.sig.kind == SigKind::Prop => m.sig,
                Val::Top(sigs) if sigs.len() == 1 && sigs[0].kind == SigKind::Prop => sigs[0].clone(),
                _ => return,
            }
        };
        if !getter_annotated(cx, &sig) {
            return;
        }
        if in_synthetic_variable(f, n) || in_composition(cx, n) != Some(true) {
            return;
        }
        out.report(&REMEMBER_IN_COMPOSITION, n, f.span(n).0, MESSAGE);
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
        &[ANNS]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        match cx.f.tree.k(n) {
            K::Call => self.call(cx, n, out),
            K::NameRef => self.reference(cx, n, out),
            _ => {}
        }
    }
}

fn prop_from_types(cx: &mut Typed, types: &[Ty], name: &str) -> Option<Arc<Sig>> {
    let mut found: Option<Arc<Sig>> = None;
    for t in types {
        if !matches!(t, Ty::Class { .. }) {
            return None;
        }
        let (mems, complete) = cx.sem.members(t, name);
        if !complete {
            return None;
        }
        if let Some(m) = mems.into_iter().find(|m| m.sig.kind == SigKind::Prop && m.sig.recv.is_none() && m.sig.flags & flag::STATIC == 0) {
            match &found {
                None => found = Some(m.sig),
                Some(prev) if prev.owner == m.sig.owner && prev.name == m.sig.name => {}
                Some(_) => return None,
            }
        }
    }
    found
}
