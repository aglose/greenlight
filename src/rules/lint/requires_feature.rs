//! lint's `RequiresFeatureDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/RequiresFeatureDetector.kt`.
//! Issues:
//! - RequiresFeature: Requires Feature (kotlin-semantic)

use super::deprecated_since_api::qualified_call_offset;
use super::file_ends_with::eval_const_string;
use super::types::{Info, Origin as AnnOrigin, Typed};
use crate::classpath::AnnValue;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::stub::NONE;
use crate::sem::ty::{self, Ty};
use crate::sem::{Cls, SigKind};

pub const IMPLEMENTED: bool = true;

pub static REQUIRES_FEATURE: RuleMeta = RuleMeta {
    id: "RequiresFeature",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &["ResourceType"],
};

pub static ISSUES: &[&RuleMeta] = &[&REQUIRES_FEATURE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const ANNS: &[&str] = &["androidx.annotation.RequiresFeature", "android.support.annotation.RequiresFeature"];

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
        &[ANNS]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        if !cx.any_may_be_annotated(ANNS) || cx.is_test_source() {
            return;
        }
        let f = cx.f;
        let Some(name_b) = psi::callee_name(f, call) else { return };
        let Ok(callee_name) = std::str::from_utf8(name_b) else { return };
        let callee_name = callee_name.trim_matches('`');
        if !cx.may_be_annotated(callee_name, ANNS) {
            return;
        }
        let Ok(callees) = cx.callees(call) else { return };
        if callees.is_empty() {
            return;
        }
        let mut req: Option<(String, String, String)> = None;
        for callee in &callees {
            if callee.sig.kind != SigKind::Fun {
                return;
            }
            let Some(ctx) = cx.context(callee) else { return };
            let Some(infos) = cx.relevant(&ctx, ANNS) else { return };
            let Some(info) = infos.iter().find(|i| {
                matches!(
                    i.origin,
                    AnnOrigin::Method | AnnOrigin::Class | AnnOrigin::OuterClass | AnnOrigin::Package | AnnOrigin::File
                )
            }) else {
                return;
            };
            let Some((feature_name, enforcement)) = parse_requires_feature(cx, callee, info) else { return };
            if req.is_none() {
                req = Some((callee.sig.name.to_string(), feature_name, enforcement));
            }
        }
        let Some((method_name, feature_name, enforcement)) = req else { return };
        let checker = EnforcementChecker::new(&feature_name, &enforcement);
        if checker.is_within_name_check_conditional(cx, call, None, 0) || checker.is_preceded_by_feature_check(cx, call) {
            return;
        }
        out.report(
            &REQUIRES_FEATURE,
            call,
            qualified_call_offset(f, call),
            format!("`{method_name}` should only be called if the feature `{feature_name}` is present; to check call `{enforcement}`"),
        );
    }
}

struct NameLookup<'a> {
    params: &'a [crate::sem::SParam],
    args: &'a [u32],
}

fn parse_requires_feature(cx: &mut Typed, callee: &super::types::Callee, info: &Info) -> Option<(String, String)> {
    let name_val = info
        .ann
        .value("name")
        .or_else(|| info.ann.values.first().filter(|(k, _)| k.is_empty()).map(|(_, v)| v))?;
    let enf_val = info
        .ann
        .value("enforcement")
        .or_else(|| info.ann.values.get(1).filter(|(k, _)| k.is_empty()).map(|(_, v)| v))?;
    let name = eval_ann_string(cx, callee, name_val)?;
    let enforcement = eval_ann_string(cx, callee, enf_val)?;
    Some((name, enforcement))
}

fn eval_ann_string(cx: &mut Typed, callee: &super::types::Callee, val: &AnnValue) -> Option<String> {
    match val {
        AnnValue::Str(s) => Some(s.to_string()),
        AnnValue::Ref(r) => resolve_const_fq_field(cx, r),
        AnnValue::Expr(expr) => resolve_ann_expr_const(cx, callee, expr),
        _ => None,
    }
}

fn resolve_ann_expr_const(cx: &mut Typed, callee: &super::types::Callee, expr: &str) -> Option<String> {
    let expr = expr.trim();
    let decl_fs = callee
        .sig
        .decl
        .and_then(|id| cx.sem.w.files.get(id.0 as usize))
        .unwrap_or(cx.sem.fs);
    if let Some((owner_raw, field_raw)) = expr.rsplit_once('.') {
        let field = field_raw.trim().trim_matches('`');
        let owner = owner_raw.trim().trim_matches('`');
        let owner_fq = resolve_class_in_stub(cx, decl_fs, owner)?;
        return lookup_class_const_str(cx, &owner_fq, field);
    }
    let name = expr.trim_matches('`');
    for imp in &decl_fs.imports {
        if !imp.star && &*imp.name == name {
            if let Some((owner_fq, field)) = imp.path.rsplit_once('.') {
                if let Some(s) = lookup_class_const_str(cx, owner_fq, field) {
                    return Some(s);
                }
            }
        }
    }
    None
}

fn resolve_const_fq_field(cx: &mut Typed, fq_field: &str) -> Option<String> {
    let (owner_fq, field) = fq_field.trim().rsplit_once('.')?;
    lookup_class_const_str(cx, owner_fq, field)
}

fn resolve_class_in_stub(cx: &mut Typed, fs: &crate::sem::stub::FileStub, written: &str) -> Option<String> {
    if written.contains('.') {
        if cx.sem.class(written).is_some() {
            return Some(written.to_string());
        }
        if let Some((head, tail)) = written.split_once('.') {
            if let Some(head_fq) = resolve_class_in_stub(cx, fs, head) {
                let nested = format!("{head_fq}.{tail}");
                if cx.sem.class(&nested).is_some() {
                    return Some(nested);
                }
            }
        }
        return None;
    }
    for imp in &fs.imports {
        if !imp.star && &*imp.name == written {
            return Some(imp.path.to_string());
        }
    }
    if !fs.package.is_empty() {
        let same_pkg = format!("{}.{written}", fs.package);
        if cx.sem.class(&same_pkg).is_some() {
            return Some(same_pkg);
        }
    }
    for imp in &fs.imports {
        if imp.star {
            let cand = format!("{}.{written}", imp.path);
            if cx.sem.class(&cand).is_some() {
                return Some(cand);
            }
        }
    }
    for pkg in DEFAULT_IMPORTS {
        let cand = format!("{pkg}.{written}");
        if cx.sem.class(&cand).is_some() {
            return Some(cand);
        }
    }
    None
}

fn lookup_class_const_str(cx: &mut Typed, owner_fq: &str, field: &str) -> Option<String> {
    if let Some(anns) = cx.sem.w.cp.class_anns(owner_fq) {
        for m in anns.members.iter().flatten() {
            if &*m.name == field {
                if let Some(crate::classpath::Const::Str(s)) = &m.constant {
                    return Some(s.to_string());
                }
            }
        }
    }
    if let Some(Cls::Proj(cid)) = cx.sem.class(owner_fq) {
        let fs = &cx.sem.w.files[cid.0 as usize];
        let cdecl = &fs.decls[cid.1 as usize];
        for &child in &cdecl.children {
            let d = &fs.decls[child as usize];
            if &*d.name == field && (d.flags & crate::sem::stub::flag::CONST) != 0 && d.node != NONE && fs.file == cx.sem.fs.file {
                if let Some(init) = psi::initializer(cx.f, d.node) {
                    return eval_const_string(cx, init, 0);
                }
            }
        }
    }
    None
}

struct EnforcementChecker<'a> {
    feature_name: &'a str,
    class_name: Option<&'a str>,
    method_name: &'a str,
}

impl<'a> EnforcementChecker<'a> {
    fn new(feature_name: &'a str, enforcement: &'a str) -> Self {
        let end = enforcement.find('(').unwrap_or(enforcement.len());
        let sep = enforcement
            .find('#')
            .or_else(|| enforcement[..end].rfind('.'));
        match sep {
            Some(idx) => Self {
                feature_name,
                class_name: Some(&enforcement[..idx]),
                method_name: &enforcement[idx + 1..end],
            },
            None => Self {
                feature_name,
                class_name: None,
                method_name: &enforcement[..end],
            },
        }
    }

    fn is_within_name_check_conditional(&self, cx: &mut Typed, start: u32, lookup: Option<&NameLookup>, depth: u8) -> bool {
        if depth > 4 {
            return false;
        }
        let tree = cx.f.tree;
        let mut child = start;
        let mut cur_opt = skip_parens_up(cx.f, start);
        while let Some(cur) = cur_opt {
            match tree.k(cur) {
                K::If => {
                    let cond = tree.child(cur, K::Condition).and_then(|c| tree.first_child(c));
                    let then_b = tree.child(cur, K::Then);
                    let else_b = tree.child(cur, K::Else);
                    if let Some(cond_expr) = cond {
                        if then_b == Some(child) {
                            if self.is_name_check_conditional(cx, cond_expr, true, Some(child), lookup, depth) == Some(true) {
                                return true;
                            }
                        } else if else_b == Some(child) {
                            if self.is_name_check_conditional(cx, cond_expr, false, Some(child), lookup, depth) == Some(true) {
                                return true;
                            }
                        }
                    }
                }
                K::Binary if matches!(cx.f.op_kind(cur), T::AndAnd | T::OrOr) => {
                    if self.is_anded_or_ored(cx, cur, child, lookup, depth) {
                        return true;
                    }
                }
                K::WhenEntry => {
                    for c in tree.children(cur) {
                        if tree.k(c) == K::WhenConditionExpr {
                            if let Some(e) = tree.first_child(c) {
                                if self.is_name_check_conditional(cx, e, true, Some(child), lookup, depth) == Some(true) {
                                    return true;
                                }
                            }
                        }
                    }
                }
                K::Call if tree.k(child) == K::LambdaArgument || tree.k(child) == K::ValueArgument => {
                    // Lambda passed to a helper function that wraps the feature check.
                    let args: Vec<u32> = psi::value_args(cx.f, cur)
                        .filter_map(|a| psi::arg_expression(cx.f, a))
                        .collect();
                    let lambda_node = if tree.k(child) == K::LambdaArgument {
                        tree.first_child(child)
                    } else {
                        psi::arg_expression(cx.f, child)
                    };
                    if let Some(lam) = lambda_node.filter(|&l| tree.k(l) == K::Lambda) {
                        if self.check_lambda_helper(cx, cur, lam, &args, depth) {
                            return true;
                        }
                    }
                }
                K::Fun | K::File => return false,
                _ => {}
            }
            child = cur;
            cur_opt = skip_parens_up(cx.f, cur);
        }
        false
    }

    fn check_lambda_helper(&self, cx: &mut Typed, outer_call: u32, lambda: u32, outer_args: &[u32], depth: u8) -> bool {
        let Ok(callees) = cx.callees(outer_call) else { return false };
        if callees.len() != 1 {
            return false;
        }
        let callee = &callees[0];
        let Some(id) = callee.sig.decl else { return false };
        let fs = &cx.sem.w.files[id.0 as usize];
        let decl = &fs.decls[id.1 as usize];
        if fs.file != cx.sem.fs.file || decl.node == NONE {
            return false;
        }
        let Some(mapped) = cx.arguments(outer_call, callee) else { return false };
        let Some(&(_, param_idx)) = mapped.iter().find(|(e, _)| *e == lambda) else { return false };
        let Some(param) = callee.sig.params.get(param_idx) else { return false };
        let param_name = param.name.as_bytes();
        // Find call inside helper body invoking `param_name`.
        let mut invoke_call = None;
        for n in cx.f.tree.descendants(decl.node) {
            if cx.f.tree.k(n) == K::Call && psi::callee_name(cx.f, n) == Some(param_name) {
                invoke_call = Some(n);
                break;
            }
        }
        let Some(ic) = invoke_call else { return false };
        let nl = NameLookup { params: &callee.sig.params, args: outer_args };
        self.is_within_name_check_conditional(cx, ic, Some(&nl), depth + 1)
    }

    fn is_anded_or_ored(&self, cx: &mut Typed, bin: u32, child: u32, lookup: Option<&NameLookup>, depth: u8) -> bool {
        let f = cx.f;
        let op = f.op_kind(bin);
        let Some(left) = f.tree.first_child(bin) else { return false };
        let Some(right) = f.tree.last_child(bin) else { return false };
        if right != child {
            return false;
        }
        match op {
            T::AndAnd => self.is_name_check_conditional(cx, left, true, Some(child), lookup, depth) == Some(true),
            T::OrOr => self.is_name_check_conditional(cx, left, false, Some(child), lookup, depth) == Some(true),
            _ => false,
        }
    }

    fn is_name_check_conditional(
        &self,
        cx: &mut Typed,
        expr: u32,
        polarity: bool,
        excluding: Option<u32>,
        lookup: Option<&NameLookup>,
        depth: u8,
    ) -> Option<bool> {
        let f = cx.f;
        let tree = f.tree;
        let e = psi::deparenthesize(f, expr);
        match tree.k(e) {
            K::Binary if f.op_kind(e) == T::AndAnd && polarity => {
                let l = tree.first_child(e)?;
                let r = tree.last_child(e)?;
                if excluding != Some(l) && self.is_name_check_conditional(cx, l, true, excluding, lookup, depth) == Some(true) {
                    return Some(true);
                }
                if excluding != Some(r) && self.is_name_check_conditional(cx, r, true, excluding, lookup, depth) == Some(true) {
                    return Some(true);
                }
                None
            }
            K::Binary if f.op_kind(e) == T::OrOr && !polarity => {
                let l = tree.first_child(e)?;
                let r = tree.last_child(e)?;
                if excluding != Some(l) && self.is_name_check_conditional(cx, l, false, excluding, lookup, depth) == Some(true) {
                    return Some(true);
                }
                if excluding != Some(r) && self.is_name_check_conditional(cx, r, false, excluding, lookup, depth) == Some(true) {
                    return Some(true);
                }
                None
            }
            K::Prefix if f.op_kind(e) == T::Excl => {
                let op = tree.last_child(e)?;
                self.is_name_check_conditional(cx, op, !polarity, None, lookup, depth)
            }
            K::Call => self.is_valid_feature_check_call(cx, polarity, e, lookup, depth),
            K::DotQualified | K::SafeQualified => {
                let sel = tree.last_child(e)?;
                if tree.k(sel) == K::Call {
                    self.is_valid_feature_check_call(cx, polarity, sel, lookup, depth)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn is_valid_feature_check_call(
        &self,
        cx: &mut Typed,
        polarity: bool,
        call: u32,
        lookup: Option<&NameLookup>,
        depth: u8,
    ) -> Option<bool> {
        if depth > 4 {
            return None;
        }
        let Ok(callees) = cx.callees(call) else { return None };
        if callees.is_empty() {
            return None;
        }
        let callee = &callees[0];
        let sig = &callee.sig;
        if sig.name.as_ref() == self.method_name && polarity {
            if let Some(expected_cls) = self.class_name {
                let owner_ok = owner_matches_class(cx, &sig.owner, expected_cls);
                if !owner_ok {
                    return Some(false);
                }
            }
            for arg_node in psi::value_args(cx.f, call) {
                let Some(arg_expr) = psi::arg_expression(cx.f, arg_node) else { continue };
                let arg_ty = cx.sem.type_of(arg_expr);
                if !matches!(arg_ty, Ty::Unknown) && ty::fq_of(&arg_ty) != Some("kotlin.String") {
                    continue;
                }
                if let Some(s) = eval_const_string(cx, arg_expr, 0) {
                    if s == self.feature_name {
                        return Some(true);
                    }
                } else if let Some(nl) = lookup {
                    if let Some(s) = lookup_param_string(cx, nl, arg_expr) {
                        return Some(s == self.feature_name);
                    }
                }
            }
            return Some(false);
        }
        // Single-expression / single-return helper in the same file.
        let id = sig.decl?;
        let fs = &cx.sem.w.files[id.0 as usize];
        let decl = &fs.decls[id.1 as usize];
        if fs.file != cx.sem.fs.file || decl.node == NONE {
            return None;
        }
        let body_expr = single_body_expr(cx.f, decl.node)?;
        let args: Vec<u32> = psi::value_args(cx.f, call)
            .filter_map(|a| psi::arg_expression(cx.f, a))
            .collect();
        if args.is_empty() {
            if let Some(b) = self.is_name_check_conditional(cx, body_expr, polarity, None, None, depth + 1) {
                return Some(b);
            }
        } else if args.len() == 1 {
            let nl = NameLookup { params: &sig.params, args: &args };
            if let Some(b) = self.is_name_check_conditional(cx, body_expr, polarity, None, Some(&nl), depth + 1) {
                return Some(b);
            }
        }
        None
    }

    fn is_preceded_by_feature_check(&self, cx: &mut Typed, node: u32) -> bool {
        let f = cx.f;
        let tree = f.tree;
        let mut child = node;
        let mut cur_opt = tree.parent_of(node);
        while let Some(cur) = cur_opt {
            if tree.k(cur) == K::Block {
                let child_off = f.span(child).0;
                for stmt in psi::statements(f, cur) {
                    if f.span(stmt).0 >= child_off {
                        break;
                    }
                    if self.check_guard_if_stmt(cx, stmt) {
                        return true;
                    }
                }
            } else if matches!(tree.k(cur), K::Fun | K::Class | K::File) {
                return false;
            }
            child = cur;
            cur_opt = tree.parent_of(cur);
        }
        false
    }

    fn check_guard_if_stmt(&self, cx: &mut Typed, stmt: u32) -> bool {
        let f = cx.f;
        let tree = f.tree;
        if tree.k(stmt) != K::If {
            return false;
        }
        let Some(cond) = tree.child(stmt, K::Condition).and_then(|c| tree.first_child(c)) else {
            return false;
        };
        if let Some(then_b) = tree.child(stmt, K::Then) {
            if self.is_name_check_conditional(cx, cond, false, None, None, 0) == Some(true)
                && is_unconditional_return(f, then_b)
            {
                return true;
            }
        }
        if let Some(else_b) = tree.child(stmt, K::Else) {
            if self.is_name_check_conditional(cx, cond, true, None, None, 0) == Some(true)
                && is_unconditional_return(f, else_b)
            {
                return true;
            }
        }
        false
    }
}

fn owner_matches_class(cx: &mut Typed, owner: &str, expected: &str) -> bool {
    if owner.contains(expected) {
        return true;
    }
    if let Some(Cls::Lib(c)) = cx.sem.class(owner) {
        let lin = cx.sem.lin(&c.fq);
        return lin.items.iter().any(|t| ty::fq_of(t).is_some_and(|fq| fq.contains(expected)));
    }
    false
}

fn lookup_param_string(cx: &mut Typed, nl: &NameLookup, arg_expr: u32) -> Option<String> {
    let e = psi::deparenthesize(cx.f, arg_expr);
    if cx.f.tree.k(e) != K::NameRef {
        return None;
    }
    let name = cx.f.text_str(e).trim_matches('`');
    let idx = nl.params.iter().position(|p| &*p.name == name)?;
    let outer = *nl.args.get(idx)?;
    eval_const_string(cx, outer, 0)
}

fn single_body_expr(f: &KtFile, fun: u32) -> Option<u32> {
    if let Some(expr) = psi::body_expression(f, fun) {
        return Some(psi::deparenthesize(f, expr));
    }
    let block = psi::body_block(f, fun)?;
    let mut stmts = psi::statements(f, block);
    let only = stmts.next()?;
    if stmts.next().is_some() {
        return None;
    }
    if f.tree.k(only) == K::Return {
        return f.tree.last_child(only).map(|e| psi::deparenthesize(f, e));
    }
    Some(psi::deparenthesize(f, only))
}

fn is_unconditional_return(f: &KtFile, branch: u32) -> bool {
    let inner = f.tree.first_child(branch).unwrap_or(branch);
    let inner = psi::deparenthesize(f, inner);
    if f.tree.k(inner) == K::Return {
        return true;
    }
    if f.tree.k(inner) == K::Block {
        let mut stmts = psi::statements(f, inner);
        if let Some(first) = stmts.next() {
            return stmts.next().is_none() && f.tree.k(first) == K::Return;
        }
    }
    false
}

fn skip_parens_up(f: &KtFile, mut n: u32) -> Option<u32> {
    loop {
        let p = f.tree.parent_of(n)?;
        match f.tree.k(p) {
            K::Parenthesized | K::Then | K::Else => {
                if f.tree.k(p) == K::Parenthesized {
                    n = p;
                    continue;
                }
                return Some(p);
            }
            _ => return Some(p),
        }
    }
}
