//! lint's `ObjectAnimatorDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ObjectAnimatorDetector.kt`.
//! Issues:
//! - AnimatorKeep: Missing @Keep for Animated Properties (kotlin-semantic + xml-cross)
//! - ObjectAnimatorBinding: Incorrect ObjectAnimator Property (kotlin-semantic)
//!
//! Checks `ObjectAnimator.ofInt`/`ofArgb`/`ofFloat`/`ofMultiInt`/`ofMultiFloat`/`ofObject` and
//! `ObjectAnimator.ofPropertyValuesHolder(..., PropertyValuesHolder.of*(...))` calls to ensure:
//! - the target class has a non-static 1-parameter setter `set<Prop>` matching the expected type
//!   (`ObjectAnimatorBinding`), and
//! - project source setters (including Kotlin `var` property setters) are annotated with `@Keep`
//!   (or `@set:Keep` on `var`, or `@Keep` on an enclosing declaration) (`AnimatorKeep`).
//! Also cross-references `<MotionLayout>` custom views with `<CustomAttribute>` in `<MotionScene>`
//! XML files (`AnimatorKeep`).

use super::keep_rule::{has_annotation, ACCESS_METHOD};
use super::types::Typed;
use super::unsafe_filename::eval_string_const;
use crate::kotlin::{KtFile, KtWorkspace, K, T};
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::stub::{flag, DeclId, DeclKind};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, Local, SigKind};
use std::collections::HashSet;

pub const IMPLEMENTED: bool = true;

pub static ANIMATOR_KEEP: RuleMeta = RuleMeta {
    id: "AnimatorKeep",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static OBJECT_ANIMATOR_BINDING: RuleMeta = RuleMeta {
    id: "ObjectAnimatorBinding",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&ANIMATOR_KEEP, &OBJECT_ANIMATOR_BINDING];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const OBJECT_ANIMATOR: &str = "android.animation.ObjectAnimator";
const PROPERTY_VALUES_HOLDER: &str = "android.animation.PropertyValuesHolder";
const KEEP_ANNS: &[&str] = &["androidx.annotation.Keep", "android.support.annotation.Keep"];
const JVM_STATIC_ANNS: &[&str] = &["kotlin.jvm.JvmStatic"];

const KEEP_MSG: &str = "This method is accessed from an ObjectAnimator so it should be annotated with `@Keep` to ensure that it is not discarded or renamed in release builds";

const MOTION_LAYOUT_OLD: &str = "android.support.constraint.motion.MotionLayout";
const MOTION_LAYOUT_NEW: &str = "androidx.constraintlayout.motion.widget.MotionLayout";

const KEEP_FACT: u16 = 1;
const SCENE_REF: u16 = 2;
const CUSTOM_ATTR: u16 = 3;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout, XmlKind::Xml]
    }

    fn elements(&self) -> &'static [&'static str] {
        &[MOTION_LAYOUT_OLD, MOTION_LAYOUT_NEW, "CustomAttribute"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if f.kind == XmlKind::Layout {
            let Some(desc_attr) = f.attr_uri(e, AUTO_URI, b"layoutDescription") else {
                return;
            };
            let desc = f.value(desc_attr);
            if desc.is_empty() {
                return;
            }
            let scene = match desc.iter().position(|&b| b == b'/') {
                Some(idx) => &desc[idx + 1..],
                None => &desc[..],
            };
            if scene.is_empty() {
                return;
            }
            for child in f.children(e) {
                let tag = f.name(child);
                if !tag.contains(&b'.') {
                    continue;
                }
                let Some(id_attr) = f.attr_uri(child, ANDROID_URI, b"id") else {
                    continue;
                };
                let id_val = f.value(id_attr);
                let id = strip_id_prefix(&id_val);
                if !id.is_empty() {
                    out.fact(SCENE_REF, child, f.elem(child).start, scene, id, tag, 0);
                }
            }
        } else if f.kind == XmlKind::Xml {
            let Some(attr_node) = f.attr_uri(e, AUTO_URI, b"attributeName") else {
                return;
            };
            let attr_name = f.value(attr_node);
            if attr_name.is_empty() {
                return;
            }
            let Some(parent) = f.parent(e) else {
                return;
            };
            let parent_id = f.attr_uri(parent, ANDROID_URI, b"id").map(|a| f.value(a)).unwrap_or_default();
            let id = strip_id_prefix(&parent_id);
            let base = file_base_name(f.path.as_bytes());
            let (line, col) = f.value_line_col(attr_node);
            let packed = ((line as u64) << 32) | (col as u64);
            out.fact(CUSTOM_ATTR, e, attr_node.value_start, base, id, &attr_name, packed);
        }
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        if cx.is_test_source() {
            return;
        }
        let f = cx.f;
        let Some(name) = psi::callee_name(f, call) else {
            return;
        };
        if !matches!(
            name,
            b"ofInt" | b"ofArgb" | b"ofFloat" | b"ofMultiInt" | b"ofMultiFloat" | b"ofObject" | b"ofPropertyValuesHolder"
        ) {
            return;
        }
        let Ok(callees) = cx.callees(call) else {
            return;
        };
        if callees.is_empty() || !callees.iter().all(|c| c.sig.kind == SigKind::Fun && &*c.sig.owner == OBJECT_ANIMATOR) {
            return;
        }
        let args: Vec<u32> = psi::value_args(f, call).filter_map(|a| psi::arg_expression(f, a)).collect();
        if args.len() < 2 {
            return;
        }
        let target_ty = cx.sem.type_of(args[0]);
        let Some(target_fq) = ty::fq_of(&target_ty).map(str::to_string) else {
            return;
        };
        if !target_fq.contains('.') {
            return;
        }

        if name == b"ofPropertyValuesHolder" {
            for &holder_arg in &args[1..] {
                let Some(holder_call) = find_holder_construction(cx, holder_arg) else {
                    return;
                };
                let h_args: Vec<u32> = psi::value_args(cx.f, holder_call)
                    .filter_map(|a| psi::arg_expression(cx.f, a))
                    .collect();
                if h_args.len() < 2 {
                    continue;
                }
                let Some(expected) = get_expected_type(cx, holder_call, 1) else {
                    return;
                };
                check_property(cx, h_args[0], &target_fq, &expected, out);
            }
        } else {
            let Some(expected) = get_expected_type(cx, call, 2) else {
                return;
            };
            check_property(cx, args[1], &target_fq, &expected, out);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let mut warned: HashSet<(u32, u32)> = HashSet::new();
        for fact in p.own_lint_order(KEEP_FACT) {
            if !warned.insert((fact.file, fact.off)) {
                continue;
            }
            if out.suppressed_at(&ANIMATOR_KEEP, fact) {
                continue;
            }
            out.report_at(&ANIMATOR_KEEP, fact.file, fact.line, fact.col, KEEP_MSG);
        }

        let attrs = p.own_lint_order(CUSTOM_ATTR);
        let scenes = p.own(SCENE_REF);
        if attrs.is_empty() || scenes.is_empty() {
            return;
        }
        for attr in attrs {
            let scene_name = p.s(attr.a);
            let parent_id = p.s(attr.b);
            let attr_name = p.s(attr.c);
            let attr_str = String::from_utf8_lossy(attr_name);
            let setter_name = make_setter_name(&attr_str);
            for sr in scenes {
                if p.module(sr.file) != p.module(attr.file) {
                    continue;
                }
                if p.s(sr.a) != scene_name || p.s(sr.b) != parent_id {
                    continue;
                }
                let view_class = p.str(sr.c);
                if has_unkept_xml_setter(p, view_class, &setter_name, &attr_str) {
                    if !out.suppressed_at(&ANIMATOR_KEEP, attr) {
                        let line = (attr.n >> 32) as u32;
                        let col = (attr.n & 0xffff_ffff) as u32;
                        let msg = format!(
                            "This attribute references a method or property in custom view {view_class} which is not annotated with `@Keep`; it should be annotated with `@Keep` to ensure that it is not discarded or renamed in release builds"
                        );
                        out.report_at(&ANIMATOR_KEEP, attr.file, line, col, msg);
                    }
                }
            }
        }
    }
}

fn strip_id_prefix(s: &[u8]) -> &[u8] {
    if let Some(rest) = s.strip_prefix(b"@+id/") {
        rest
    } else if let Some(rest) = s.strip_prefix(b"@id/") {
        rest
    } else if let Some(rest) = s.strip_prefix(b"@android:id/") {
        rest
    } else {
        s
    }
}

fn file_base_name(path: &[u8]) -> &[u8] {
    let name = match path.iter().rposition(|&b| b == b'/') {
        Some(i) => &path[i + 1..],
        None => path,
    };
    match name.iter().rposition(|&b| b == b'.') {
        Some(i) => &name[..i],
        None => name,
    }
}

fn make_setter_name(prop: &str) -> String {
    let mut chars = prop.chars();
    match chars.next() {
        None => "set".to_string(),
        Some(c) => {
            let mut s = String::with_capacity(3 + prop.len());
            s.push_str("set");
            for uc in c.to_uppercase() {
                s.push(uc);
            }
            s.push_str(chars.as_str());
            s
        }
    }
}

fn find_holder_construction(cx: &mut Typed, expr: u32) -> Option<u32> {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = psi::deparenthesize(f, expr);
    for _ in 0..8 {
        match tree.k(cur) {
            K::Call => {
                return is_holder_construction_method(cx, cur).then_some(cur);
            }
            K::DotQualified => {
                let sel = tree.last_child(cur)?;
                if tree.k(sel) == K::Call && is_holder_construction_method(cx, sel) {
                    return Some(sel);
                }
                return None;
            }
            K::NameRef => {
                let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(cur, f.text(cur)) else {
                    return None;
                };
                cur = find_last_local_assignment(f, decl, cur)?;
                cur = psi::deparenthesize(f, cur);
            }
            _ => return None,
        }
    }
    None
}

fn find_last_local_assignment(f: &KtFile, var_decl: u32, before_node: u32) -> Option<u32> {
    let tree = f.tree;
    let name = f.name(var_decl)?;
    let block = psi::strict_parent(f, before_node, K::Block)?;
    let mut last = if tree.k(var_decl) == K::Property {
        psi::initializer(f, var_decl)
    } else {
        None
    };
    for n in block..before_node {
        if tree.k(n) == K::Binary && f.op_kind(n) == T::Eq {
            if let (Some(lhs), Some(rhs)) = (tree.first_child(n), tree.last_child(n)) {
                let dlhs = psi::deparenthesize(f, lhs);
                if tree.k(dlhs) == K::NameRef && f.text(dlhs) == name {
                    last = Some(rhs);
                }
            }
        }
    }
    last
}

fn is_holder_construction_method(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let Some(name) = psi::callee_name(f, call) else {
        return false;
    };
    if !name.starts_with(b"of") || name == b"ofKeyframe" {
        return false;
    }
    cx.for_all_callees(call, |_, c| Some(c.sig.kind == SigKind::Fun && &*c.sig.owner == PROPERTY_VALUES_HOLDER))
        == Some(true)
}

fn get_expected_type(cx: &mut Typed, call: u32, eval_idx: usize) -> Option<String> {
    let f = cx.f;
    let name = psi::callee_name(f, call)?;
    match name {
        b"ofInt" | b"ofArgb" => Some("int".to_string()),
        b"ofFloat" => Some("float".to_string()),
        b"ofMultiInt" => Some("int[]".to_string()),
        b"ofMultiFloat" => Some("float[]".to_string()),
        b"ofKeyframe" => Some("android.animation.Keyframe".to_string()),
        b"ofObject" => {
            let eval_arg = psi::value_args(f, call).nth(eval_idx).and_then(|a| psi::arg_expression(f, a))?;
            let ty = cx.sem.type_of(eval_arg);
            match ty::fq_of(&ty)? {
                "android.animation.FloatEvaluator" => Some("float".to_string()),
                "android.animation.FloatArrayEvaluator" => Some("float[]".to_string()),
                "android.animation.IntEvaluator" | "android.animation.ArgbEvaluator" => Some("int".to_string()),
                "android.animation.IntArrayEvaluator" => Some("int[]".to_string()),
                "android.animation.PointFEvaluator" => Some("android.graphics.PointF".to_string()),
                _ => None,
            }
        }
        _ => None,
    }
}

struct SetterCand {
    param_count: usize,
    param_ty: Option<Ty>,
    is_static: bool,
    is_prop: bool,
    decl: Option<DeclId>,
}

fn own_members_by_name(cx: &mut Typed, owner_fq: &str, name: &str) -> Vec<std::sync::Arc<crate::sem::Sig>> {
    let self_ty = cx.sem.self_type(owner_fq);
    let (mems, _) = cx.sem.members(&self_ty, name);
    mems.into_iter()
        .filter(|m| &*m.sig.owner == owner_fq)
        .map(|m| m.sig)
        .collect()
}

fn collect_setters_on_class(cx: &mut Typed, owner_fq: &str, setter_name: &str, env: &ty::Env) -> Vec<SetterCand> {
    let mut out = Vec::new();
    let Some(c) = cx.sem.class(owner_fq) else {
        return out;
    };
    let own = own_members_by_name(cx, owner_fq, setter_name);
    for s in own {
        if s.kind == SigKind::Fun {
            let pty = s.params.first().map(|p| ty::subst(&p.ty, env));
            out.push(SetterCand {
                param_count: s.params.len(),
                param_ty: pty,
                is_static: s.flags & flag::STATIC != 0,
                is_prop: false,
                decl: s.decl,
            });
        }
    }
    if let Some(rest) = setter_name.strip_prefix("set") {
        let mut prop_names = Vec::new();
        if let Some(first) = rest.chars().next() {
            let mut lower = String::with_capacity(rest.len());
            for lc in first.to_lowercase() {
                lower.push(lc);
            }
            lower.push_str(&rest[first.len_utf8()..]);
            prop_names.push(lower);
            if first.is_ascii_uppercase() {
                prop_names.push(format!("is{rest}"));
            }
        }
        for pname in &prop_names {
            for s in own_members_by_name(cx, owner_fq, pname) {
                if s.kind == SigKind::Prop && s.flags & flag::VAR != 0 {
                    out.push(SetterCand {
                        param_count: 1,
                        param_ty: Some(ty::subst(&s.ret, env)),
                        is_static: s.flags & flag::STATIC != 0,
                        is_prop: true,
                        decl: s.decl,
                    });
                }
            }
        }
        // Check companion object of `Cls::Proj` for `@JvmStatic` setters on the outer class.
        if let Cls::Proj(cid) = &c {
            let comp_fq = {
                let fsd = &cx.sem.w.files[cid.0 as usize];
                fsd.decls[cid.1 as usize]
                    .children
                    .iter()
                    .find(|&&k| fsd.decls[k as usize].kind == DeclKind::Companion)
                    .map(|&k| fsd.decls[k as usize].fq.to_string())
            };
            if let Some(cfq) = comp_fq {
                for s in own_members_by_name(cx, &cfq, setter_name) {
                    if s.kind == SigKind::Fun {
                        if let Some(id) = s.decl {
                            if decl_has_annotation_targets(cx, id, &[None], JVM_STATIC_ANNS) {
                                out.push(SetterCand {
                                    param_count: s.params.len(),
                                    param_ty: s.params.first().map(|p| ty::subst(&p.ty, env)),
                                    is_static: true,
                                    is_prop: false,
                                    decl: Some(id),
                                });
                            }
                        }
                    }
                }
                for pname in &prop_names {
                    for s in own_members_by_name(cx, &cfq, pname) {
                        if s.kind == SigKind::Prop && s.flags & flag::VAR != 0 {
                            if let Some(id) = s.decl {
                                if decl_has_annotation_targets(cx, id, &[None, Some("set")], JVM_STATIC_ANNS) {
                                    out.push(SetterCand {
                                        param_count: 1,
                                        param_ty: Some(ty::subst(&s.ret, env)),
                                        is_static: true,
                                        is_prop: true,
                                        decl: Some(id),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn check_property(cx: &mut Typed, prop_expr: u32, target_fq: &str, expected_type: &str, out: &mut Sink) {
    let Some(prop_name) = eval_string_const(cx, prop_expr, 0) else {
        return;
    };
    let setter_name = make_setter_name(&prop_name);
    let lin = cx.sem.lin(target_fq);
    let mut best: Option<SetterCand> = None;
    let mut match_type = false;

    'outer: for item in &lin.items {
        let Some(sfq) = ty::fq_of(item).map(str::to_string) else {
            continue;
        };
        let env = match item {
            Ty::Class { args, .. } if !args.is_empty() => {
                if let Some(c) = cx.sem.class(&sfq) {
                    cx.sem
                        .class_tparams(&c)
                        .into_iter()
                        .map(std::sync::Arc::from)
                        .zip(args.iter().map(|a| a.ty.clone()))
                        .collect()
                } else {
                    ty::Env::new()
                }
            }
            _ => ty::Env::new(),
        };
        for cand in collect_setters_on_class(cx, &sfq, &setter_name, &env) {
            if cand.param_count == 1 {
                if best.is_none() {
                    let is_match = cand.param_ty.as_ref().and_then(canonical_java_type).as_deref() == Some(expected_type);
                    best = Some(cand);
                    if is_match {
                        match_type = true;
                        break 'outer;
                    }
                } else if cand.param_ty.as_ref().and_then(canonical_java_type).as_deref() == Some(expected_type) {
                    best = Some(cand);
                    match_type = true;
                    break 'outer;
                }
            } else if best.is_none() {
                best = Some(cand);
            }
        }
    }

    let f = cx.f;
    let off = f.span(prop_expr).0;
    let Some(best) = best else {
        if lin.complete && !cx.sem.w.is_ambiguous(target_fq) {
            out.report(
                &OBJECT_ANIMATOR_BINDING,
                prop_expr,
                off,
                format!("Could not find property setter method `{setter_name}` on `{target_fq}`"),
            );
        }
        return;
    };

    if !match_type {
        if best.param_count == 1 && best.param_ty.as_ref().and_then(canonical_java_type).is_none() {
            return;
        }
        out.report(
            &OBJECT_ANIMATOR_BINDING,
            prop_expr,
            off,
            format!("The setter for this property does not match the expected signature (`public void {setter_name}({expected_type} arg`)"),
        );
        return;
    }

    if best.is_static {
        out.report(
            &OBJECT_ANIMATOR_BINDING,
            prop_expr,
            off,
            format!("The setter for this property ({target_fq}.{setter_name}) should not be static"),
        );
        return;
    }

    let Some(decl_id) = best.decl else {
        // Compiled library method (`PsiCompiledElement`): lint does not report AnimatorKeep.
        return;
    };

    if is_kept_decl(cx, decl_id, best.is_prop) {
        return;
    }

    // lint asks for `@UsesReflectionToAccessMethod` instead where it is there (`ReflectionAnnotation`).
    if has_annotation(cx, ACCESS_METHOD) {
        return;
    }

    // Only report AnimatorKeep when the setter is in the current compilation unit (lint's
    // visitMethodCall uses the call file's JavaContext for getRangeLocation, so cross-file
    // setters produce invalid offsets in lint).
    if cx.sem.w.files[decl_id.0 as usize].file != cx.sem.fs.file {
        return;
    }
    let setter_node = cx.sem.w.decl(decl_id).node;
    let name_off = f.name_node(setter_node).map_or_else(|| f.span(setter_node).0, |n| f.span(n).0);
    out.fact(KEEP_FACT, setter_node, name_off, b"", b"", b"", 0);
}

fn is_kept_decl(cx: &mut Typed, decl_id: DeclId, is_prop: bool) -> bool {
    let targets: &[Option<&str>] = if is_prop { &[Some("set")] } else { &[None] };
    if decl_has_annotation_targets(cx, decl_id, targets, KEEP_ANNS) {
        return true;
    }
    let mut parent = cx.sem.w.decl(decl_id).parent;
    while parent != crate::sem::stub::NONE {
        let pid = (decl_id.0, parent);
        if decl_has_annotation_targets(cx, pid, &[None], KEEP_ANNS) {
            return true;
        }
        parent = cx.sem.w.decl(pid).parent;
    }
    false
}

fn decl_has_annotation_targets(cx: &mut Typed, id: DeclId, targets: &[Option<&str>], fqs: &[&str]) -> bool {
    let decl_node = cx.sem.w.decl(id).node;
    let entries: Vec<(Option<String>, String)> = if cx.sem.w.files[id.0 as usize].file == cx.sem.fs.file {
        if decl_node >= cx.f.tree.len() {
            return false;
        }
        collect_ann_entries(cx.f, decl_node)
    } else {
        let src = &cx.sem.w.files[id.0 as usize].src;
        if !src.contains(&b'@') {
            return false;
        }
        let mut ws = KtWorkspace::default();
        ws.parse(src);
        let kf = KtFile::new("", src, &ws.lexed, &ws.tree);
        if decl_node >= kf.tree.len() {
            return false;
        }
        collect_ann_entries(&kf, decl_node)
    };
    if entries.is_empty() {
        return false;
    }
    let ctx = cx.sem.decl_ctx(id, false);
    for (target, name) in entries {
        if !targets.contains(&target.as_deref()) {
            continue;
        }
        let t = cx.sem.resolve_text(&name, &ctx);
        if ty::fq_of(&t).is_some_and(|fq| fqs.contains(&fq)) {
            return true;
        }
    }
    false
}

fn collect_ann_entries(f: &KtFile, decl: u32) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    for entry in f.annotations(decl) {
        let holder = match f.tree.parent_of(entry) {
            Some(p) if f.tree.k(p) == K::Annotation => p,
            _ => entry,
        };
        let text = f.text_str(holder);
        let target = text.strip_prefix('@').and_then(|t| {
            let end = t.find(|c: char| !c.is_ascii_alphabetic())?;
            (end > 0 && t[end..].trim_start().starts_with(':')).then(|| t[..end].to_string())
        });
        let name = f
            .tree
            .child(entry, K::TypeReference)
            .map(|t| f.text_str(t))
            .unwrap_or("")
            .split('<')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        out.push((target, name));
    }
    out
}

fn canonical_java_type(t: &Ty) -> Option<String> {
    let Ty::Class { fq, args, null, .. } = t else {
        return None;
    };
    if args.is_empty() {
        let s = match (&**fq, *null) {
            ("kotlin.Int", Null::NotNull) => "int",
            ("kotlin.Int", _) => "java.lang.Integer",
            ("kotlin.Float", Null::NotNull) => "float",
            ("kotlin.Float", _) => "java.lang.Float",
            ("kotlin.Boolean", Null::NotNull) => "boolean",
            ("kotlin.Boolean", _) => "java.lang.Boolean",
            ("kotlin.Long", Null::NotNull) => "long",
            ("kotlin.Long", _) => "java.lang.Long",
            ("kotlin.Double", Null::NotNull) => "double",
            ("kotlin.Double", _) => "java.lang.Double",
            ("kotlin.Byte", Null::NotNull) => "byte",
            ("kotlin.Byte", _) => "java.lang.Byte",
            ("kotlin.Short", Null::NotNull) => "short",
            ("kotlin.Short", _) => "java.lang.Short",
            ("kotlin.Char", Null::NotNull) => "char",
            ("kotlin.Char", _) => "java.lang.Character",
            ("kotlin.IntArray", _) => "int[]",
            ("kotlin.FloatArray", _) => "float[]",
            ("kotlin.BooleanArray", _) => "boolean[]",
            ("kotlin.LongArray", _) => "long[]",
            ("kotlin.DoubleArray", _) => "double[]",
            ("kotlin.ByteArray", _) => "byte[]",
            ("kotlin.ShortArray", _) => "short[]",
            ("kotlin.CharArray", _) => "char[]",
            ("kotlin.String", _) => "java.lang.String",
            ("kotlin.CharSequence", _) => "java.lang.CharSequence",
            ("kotlin.Any", _) => "java.lang.Object",
            (other, _) => other,
        };
        return Some(s.to_string());
    }
    if &**fq == "kotlin.Array" && args.len() == 1 {
        return canonical_java_type(&args[0].ty).map(|inner| format!("{inner}[]"));
    }
    Some(fq.to_string())
}

fn has_unkept_xml_setter(p: &Project, view_class: &str, setter_name: &str, prop_name: &str) -> bool {
    let Some(class_fact) = p.core(core::CLASS).iter().find(|f| p.str(f.a) == view_class) else {
        return false;
    };
    let class_node = class_fact.node;
    let file_id = class_fact.file;
    p.read_files(&[file_id], |_, src| {
        let Some(src) = src else {
            return false;
        };
        let mut ws = KtWorkspace::default();
        ws.parse(src);
        let kf = KtFile::new(p.path(file_id), src, &ws.lexed, &ws.tree);
        let tree = kf.tree;
        if class_node >= tree.len() {
            return false;
        }
        if has_keep_annotation(&kf, class_node, false) {
            return false;
        }
        let Some(body) = tree.child(class_node, K::ClassBody) else {
            return false;
        };
        for member in tree.children(body) {
            match tree.k(member) {
                K::Fun => {
                    if kf.name(member).map(|n| std::str::from_utf8(n).ok().map(|s| s.trim_matches('`'))) == Some(Some(setter_name))
                        && psi::value_params(&kf, member).count() == 1
                    {
                        return !has_keep_annotation(&kf, member, false);
                    }
                }
                K::Property if kf.own_token(member, T::Var).is_some() => {
                    if kf.name(member).map(|n| std::str::from_utf8(n).ok().map(|s| s.trim_matches('`'))) == Some(Some(prop_name)) {
                        return !has_keep_annotation(&kf, member, true);
                    }
                }
                _ => {}
            }
        }
        false
    })
    .into_iter()
    .next()
    .unwrap_or(false)
}

fn has_keep_annotation(f: &KtFile, decl: u32, set_target_only: bool) -> bool {
    let has_keep_import = crate::rules::android::has_import(f, "androidx.annotation.Keep")
        || crate::rules::android::has_import(f, "android.support.annotation.Keep");
    for entry in f.annotations(decl) {
        let holder = match f.tree.parent_of(entry) {
            Some(p) if f.tree.k(p) == K::Annotation => p,
            _ => entry,
        };
        let text = f.text_str(holder);
        let target = text.strip_prefix('@').and_then(|t| {
            let end = t.find(|c: char| !c.is_ascii_alphabetic())?;
            (end > 0 && t[end..].trim_start().starts_with(':')).then(|| &t[..end])
        });
        if set_target_only {
            if target != Some("set") {
                continue;
            }
        } else if target.is_some() {
            continue;
        }
        let ty_text = f.tree.child(entry, K::TypeReference).map(|t| f.text_str(t).trim()).unwrap_or("");
        if matches!(ty_text, "androidx.annotation.Keep" | "android.support.annotation.Keep")
            || (ty_text == "Keep" && has_keep_import)
        {
            return true;
        }
    }
    false
}
