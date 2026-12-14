//! lint's `DeprecatedSinceApiDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/DeprecatedSinceApiDetector.kt`.
//! Issues:
//! - DeprecatedSinceApi: Using a method deprecated in earlier SDK (kotlin-semantic)

use super::types::{Callee, Info, Origin as AnnOrigin, Typed};
use crate::classpath::{self as cp, Ann, AnnValue};
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::stub::{DeclId, FileStub, NONE};
use crate::sem::ty::{self, Env};
use crate::sem::SigKind;

pub const IMPLEMENTED: bool = true;

pub static DEPRECATED_SINCE_API: RuleMeta = RuleMeta {
    id: "DeprecatedSinceApi",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&DEPRECATED_SINCE_API];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const ANN: &[&str] = &["androidx.annotation.DeprecatedSinceApi"];

#[derive(Default)]
pub struct Check {
    min_sdk: u32,
    min_sdk_known: bool,
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.min_sdk = cfg.min_sdk.max(1);
        self.min_sdk_known = cfg.min_sdk_known;
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::Fun, K::CallableRef]
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[ANN]
    }

    fn sem_node(&self, cx: &mut Typed, node: u32, out: &mut Sink) {
        if !cx.any_may_be_annotated(ANN) || cx.is_test_source() {
            return;
        }
        let f = cx.f;
        match f.tree.k(node) {
            K::Call => check_call(cx, node, self.min_sdk, self.min_sdk_known, out),
            K::Fun => check_override(cx, node, self.min_sdk, self.min_sdk_known, out),
            K::CallableRef => check_callable_ref(cx, node, self.min_sdk, self.min_sdk_known, out),
            _ => {}
        }
    }
}

pub(super) fn effective_min_sdk(cx: &Typed, min_sdk: u32, min_sdk_known: bool) -> Option<u32> {
    if let Some(m) = cx.manifest_info().and_then(|m| m.min_sdk) {
        return Some(m.max(1));
    }
    if min_sdk_known {
        return Some(min_sdk.max(1));
    }
    if !cx.gradle() {
        return Some(min_sdk.max(1));
    }
    None
}

pub(super) fn qualified_call_offset(f: &KtFile, call: u32) -> u32 {
    let mut at = call;
    while let Some(p) = f.tree.parent_of(at) {
        if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.last_child(p) == Some(at) {
            at = p;
        } else {
            break;
        }
    }
    f.span(at).0
}

fn check_call(cx: &mut Typed, call: u32, cfg_min_sdk: u32, min_sdk_known: bool, out: &mut Sink) {
    let f = cx.f;
    let Some(callee_node) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return };
    let name = f.text_str(callee_node).trim_matches('`');
    if !cx.may_be_annotated(name, ANN) {
        let alias_may = cx
            .imported(name.as_bytes())
            .and_then(|p| p.rsplit(|&b| b == b'.').next())
            .and_then(|r| std::str::from_utf8(r).ok())
            .is_some_and(|r| r != name && cx.may_be_annotated(r, ANN));
        // Annotated library classes already include all their own and nested members in `lib.names`,
        // and annotated project files include all their declarations in `project.names`. Check a
        // static class qualifier (`Outer.Inner()`) by text alone without resolving value receivers.
        let static_qual_may = !alias_may
            && cx.any_upper_may_be_annotated(ANN)
            && cx.sem.call_receiver(call).is_some_and(|r| {
                let tail = match f.tree.k(r) {
                    K::NameRef => Some(r),
                    K::DotQualified => f.tree.last_child(r).filter(|&c| f.tree.k(c) == K::NameRef),
                    _ => None,
                };
                tail.is_some_and(|t| cx.may_be_annotated(f.text_str(t).trim_matches('`'), ANN))
            });
        if !alias_may && !static_qual_may {
            return;
        }
    }
    let Some(min_sdk) = effective_min_sdk(cx, cfg_min_sdk, min_sdk_known) else { return };
    let Ok(callees) = cx.callees(call) else { return };
    if callees.is_empty() {
        return;
    }
    let mut best: Option<(u32, &'static str, String)> = None;
    for callee in &callees {
        let Some(hit) = inspect_callee_deprecation(cx, callee, min_sdk) else {
            return;
        };
        if best.is_none() {
            best = Some(hit);
        }
    }
    if let Some((api, kind, message)) = best {
        report_at(out, call, qualified_call_offset(f, call), api, kind, &message);
    }
}

fn inspect_callee_deprecation(cx: &mut Typed, callee: &Callee, min_sdk: u32) -> Option<(u32, &'static str, String)> {
    let ctx = cx.context(callee)?;
    let infos = cx.relevant(&ctx, ANN)?;
    let info = pick_deprecated_info(&infos, &[AnnOrigin::Method, AnnOrigin::Class, AnnOrigin::OuterClass])?;
    let kind = match info.origin {
        AnnOrigin::Method => "method",
        AnnOrigin::Class | AnnOrigin::OuterClass => "class",
        _ => "element",
    };
    parse_deprecated_ann(&info.ann, min_sdk, kind)
}

fn inspect_callee_method(cx: &mut Typed, callee: &Callee, min_sdk: u32) -> Option<(u32, &'static str, String)> {
    let ctx = cx.context(callee)?;
    let infos = cx.relevant(&ctx, ANN)?;
    let info = pick_deprecated_info(&infos, &[AnnOrigin::Method])?;
    parse_deprecated_ann(&info.ann, min_sdk, "method")
}

fn check_override(cx: &mut Typed, fun: u32, cfg_min_sdk: u32, min_sdk_known: bool, out: &mut Sink) {
    let f = cx.f;
    if !psi::is_override(f, fun) {
        return;
    }
    let Some(name_node) = f.name_node(fun) else { return };
    let name = f.text_str(name_node).trim_matches('`');
    if !cx.may_be_annotated(name, ANN) {
        return;
    }
    let Some(min_sdk) = effective_min_sdk(cx, cfg_min_sdk, min_sdk_known) else { return };
    let Some(overridden) = cx.direct_overridden_of_fun(fun) else { return };
    for sig in overridden {
        let callee = Callee { sig, env: Env::new() };
        let Some(ctx) = cx.context(&callee) else { continue };
        let Some(infos) = cx.relevant(&ctx, ANN) else { continue };
        if let Some(info) = pick_deprecated_info(&infos, &[AnnOrigin::Method]) {
            if let Some((api, kind, msg)) = parse_deprecated_ann(&info.ann, min_sdk, "method") {
                let off = f.name_node(fun).map_or_else(|| f.span(fun).0, |n| f.span(n).0);
                report_at(out, fun, off, api, kind, &msg);
                return;
            }
        }
    }
}

fn check_callable_ref(cx: &mut Typed, cref: u32, cfg_min_sdk: u32, min_sdk_known: bool, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(member_node) = tree.last_child(cref).filter(|&c| tree.k(c) == K::NameRef) else { return };
    let member_name = f.text_str(member_node).trim_matches('`');
    if !cx.may_be_annotated(member_name, ANN) {
        return;
    }
    let Some(min_sdk) = effective_min_sdk(cx, cfg_min_sdk, min_sdk_known) else { return };
    let first = tree.first_child(cref);
    let has_recv = first.is_some() && first != Some(member_node);
    if has_recv {
        let recv = first.unwrap();
        let recv_ty = match tree.k(recv) {
            K::NameRef | K::DotQualified => match cx.sem.qualifier(recv) {
                super::super::super::sem::infer::Qual::Class(c) => ty::cls(&c),
                super::super::super::sem::infer::Qual::Value => cx.sem.type_of(recv),
                _ => return,
            },
            _ => cx.sem.type_of(recv),
        };
        let (mems, complete) = cx.sem.members(&recv_ty, member_name);
        if !complete || mems.is_empty() {
            return;
        }
        // Only check when candidate method resolution is unambiguous on annotation.
        let mut hit: Option<(u32, String)> = None;
        for mem in mems {
            if mem.sig.kind != SigKind::Fun {
                continue;
            }
            let callee = Callee { sig: mem.sig, env: mem.env };
            let Some((api, _, msg)) = inspect_callee_method(cx, &callee, min_sdk) else {
                return;
            };
            hit = Some((api, msg));
        }
        if let Some((api, msg)) = hit {
            report_at(out, cref, f.span(cref).0, api, "method", &msg);
        }
    } else {
        let scopes = cx.sem.scan_scopes(cx.sem.fs, member_name);
        let mut found = None;
        for level in &scopes.levels {
            let mut hit = None;
            let mut multi = false;
            for sig in level.iter() {
                if sig.kind == SigKind::Fun {
                    if hit.is_some() {
                        multi = true;
                        break;
                    }
                    hit = Some(sig.clone());
                }
            }
            if multi {
                return;
            }
            if let Some(sig) = hit {
                found = Some(sig);
                break;
            }
        }
        let Some(sig) = found else { return };
        let callee = Callee { sig, env: Env::new() };
        if let Some((api, _, msg)) = inspect_callee_method(cx, &callee, min_sdk) {
            report_at(out, cref, f.span(cref).0, api, "method", &msg);
        }
    }
}

pub(super) fn find_proj_decl_ann(cx: &Typed, id: DeclId, wanted: &[&str]) -> Option<Ann> {
    let fs = &cx.sem.w.files[id.0 as usize];
    let decl = &fs.decls[id.1 as usize];
    if decl.node == NONE {
        return None;
    }
    if fs.file == cx.sem.fs.file {
        return scan_node_anns(cx.f, fs, decl.node, wanted);
    }
    if !wanted.iter().any(|w| {
        let simple = w.rsplit('.').next().unwrap_or(w).as_bytes();
        cp::contains(&fs.src, simple)
    }) {
        return None;
    }
    cx.sem.w.with_file(id.0, cx.sem.fs.file, cx.f, |parsed| scan_node_anns(parsed, fs, decl.node, wanted))
}

pub(super) fn scan_node_anns(f: &KtFile, fs: &FileStub, decl_node: u32, wanted: &[&str]) -> Option<Ann> {
    for entry in f.annotations(decl_node) {
        let Some(fq) = resolve_ann_fq(f, fs, entry) else { continue };
        if !wanted.iter().any(|&w| w == fq) {
            continue;
        }
        let mut values = Vec::new();
        if let Some(arg_list) = f.tree.child(entry, K::ValueArgumentList) {
            for arg in f.tree.children(arg_list).filter(|&c| f.tree.k(c) == K::ValueArgument) {
                let name = f
                    .tree
                    .child(arg, K::ValueArgumentName)
                    .and_then(|n| f.tree.child(n, K::NameRef))
                    .map(|nr| f.text_str(nr).trim_matches('`').to_string())
                    .unwrap_or_default();
                if let Some(expr) = psi::arg_expression(f, arg) {
                    values.push((name.into_boxed_str(), parse_ann_expr(f, expr)));
                }
            }
        }
        return Some(Ann { fq: fq.into(), values, source: cp::AnnSource::Invisible });
    }
    None
}

fn resolve_ann_fq<'w>(f: &KtFile, fs: &FileStub, entry: u32) -> Option<String> {
    let Some(tr) = f.tree.child(entry, K::TypeReference) else { return None };
    let text = std::str::from_utf8(f.text(tr)).ok()?.trim().replace('`', "");
    if text.contains('.') {
        return Some(text);
    }
    for imp in &fs.imports {
        if !imp.star && &*imp.name == text {
            return Some(imp.path.to_string());
        }
    }
    if !fs.package.is_empty() {
        return Some(format!("{}.{text}", fs.package));
    }
    // Check star imports for `androidx.annotation.*`
    for imp in &fs.imports {
        if imp.star {
            return Some(format!("{}.{text}", imp.path));
        }
    }
    None
}

fn parse_ann_expr(f: &KtFile, expr: u32) -> AnnValue {
    let e = psi::deparenthesize(f, expr);
    match f.tree.k(e) {
        K::BoolConst => AnnValue::Bool(f.text_str(e) == "true"),
        K::IntConst => {
            let t = f.text_str(e).replace('_', "");
            let t = t.trim_end_matches(['L', 'l', 'u', 'U']);
            t.parse::<i64>().map(AnnValue::Int).unwrap_or_else(|_| AnnValue::Expr(f.text_str(e).into()))
        }
        K::StringTemplate => {
            if let Some(s) = psi::plain_string(f, e) {
                if let Ok(s) = std::str::from_utf8(s) {
                    return AnnValue::Str(s.into());
                }
            }
            AnnValue::Expr(f.text_str(e).into())
        }
        _ => AnnValue::Expr(f.text_str(e).into()),
    }
}

fn pick_deprecated_info<'a>(infos: &'a [Info], origins: &[AnnOrigin]) -> Option<&'a Info> {
    infos.iter().find(|i| origins.contains(&i.origin))
}

fn parse_deprecated_ann(ann: &Ann, min_sdk: u32, kind: &'static str) -> Option<(u32, &'static str, String)> {
    let api_val = ann.value("api").or_else(|| ann.values.first().filter(|(k, _)| k.is_empty()).map(|(_, v)| v))?;
    let AnnValue::Int(api) = api_val else { return None };
    if *api <= 0 || min_sdk < *api as u32 {
        return None;
    }
    let msg_val = ann.value("message").or_else(|| ann.values.get(1).filter(|(k, _)| k.is_empty()).map(|(_, v)| v));
    let message = match msg_val {
        Some(AnnValue::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    Some((*api as u32, kind, message))
}

fn capitalize_us(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return String::new() };
    let mut out = String::with_capacity(s.len());
    for c in first.to_uppercase() {
        out.push(c);
    }
    out.push_str(chars.as_str());
    out
}

fn report_at(out: &mut Sink, node: u32, off: u32, api: u32, kind: &str, message: &str) {
    let suffix = if message.trim().is_empty() {
        String::new()
    } else {
        format!("; {}", capitalize_us(message))
    };
    out.report(
        &DEPRECATED_SINCE_API,
        node,
        off,
        format!("This {kind} is deprecated as of API level {api}{suffix}"),
    );
}
