//! lint's `IteratorDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/IteratorDetector.kt`.
//! Issues:
//! - BrokenIterator: Broken Iterator (kotlin-semantic)

use super::deprecated_since_api::{effective_min_sdk, qualified_call_offset};
use super::types::Typed;
use crate::rules::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::{ty, Local};

pub const IMPLEMENTED: bool = true;

pub static BROKEN_ITERATOR: RuleMeta = RuleMeta {
    id: "BrokenIterator",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&BROKEN_ITERATOR];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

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
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        if cx.is_test_source() {
            return;
        }
        let f = cx.f;
        let Some(callee_node) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else { return };
        let method = f.text_str(callee_node);
        if !matches!(method, "add" | "spliterator" | "stream" | "parallelStream") {
            return;
        }
        let Some(raw_recv) = cx.sem.call_receiver(call) else { return };
        let recv = psi::deparenthesize(f, raw_recv);
        if f.tree.k(recv) != K::NameRef {
            return;
        }
        let Some(min_sdk) = effective_min_sdk(cx, self.min_sdk, self.min_sdk_known) else { return };
        if min_sdk >= 26 {
            return;
        }

        if method == "add" {
            let Some(is_iter_add) = cx.for_all_callees(call, |_cx, callee| {
                let simple = callee.sig.owner.rsplit('.').next().unwrap_or(&callee.sig.owner);
                Some(simple.ends_with("Iterator"))
            }) else {
                return;
            };
            if !is_iter_add {
                return;
            }
        } else {
            // `spliterator`/`stream`/`parallelStream` are Java 8 `java.util.Collection` methods
            // omitted from `collections.kotlin_builtins` (`MutableCollection`/`MutableSet`).
            match cx.callees(call) {
                Ok(cs) if !cs.is_empty() => {
                    let valid = cs.iter().all(|c| {
                        c.sig.params.is_empty()
                            && matches!(
                                &*c.sig.owner,
                                "java.util.Collection"
                                    | "java.util.Set"
                                    | "java.util.List"
                                    | "kotlin.collections.Collection"
                                    | "kotlin.collections.MutableCollection"
                                    | "kotlin.collections.Set"
                                    | "kotlin.collections.MutableSet"
                                    | "kotlin.collections.List"
                                    | "kotlin.collections.MutableList"
                            )
                    });
                    if !valid {
                        return;
                    }
                }
                _ => {
                    if psi::value_args(f, call).next().is_some() || f.tree.child(call, K::LambdaArgument).is_some() {
                        return;
                    }
                    let recv_ty = cx.sem.type_of(recv);
                    let is_col = matches!(cx.sem.as_super(&recv_ty, "kotlin.collections.Collection"), Ok(Some(_)))
                        || matches!(cx.sem.as_super(&recv_ty, "java.util.Collection"), Ok(Some(_)));
                    if !is_col {
                        return;
                    }
                }
            }
        }

        let Val::Local(Local::Var(var_decl)) = cx.sem.resolve_value(recv, f.text(recv)) else { return };
        let Some(last_rhs) = find_last_assignment(f, var_decl, f.text(recv), call) else { return };
        let assigned = psi::deparenthesize(f, last_rhs);
        let Some((map_expr, _sel)) = qualified_parts_any(f, assigned) else { return };
        let Some(raw_fq) = eval_concrete_fq(cx, psi::deparenthesize(f, map_expr), 0) else { return };

        match raw_fq.as_str() {
            "java.util.LinkedHashMap" | "kotlin.collections.LinkedHashMap" if method != "add" => {
                // Skip `c.spliterator().characteristics()` (that is the suggested workaround).
                let parent = f.tree.parent_of(call);
                if let Some(q) = parent.filter(|&p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)) {
                    if let Some(outer) = f.tree.parent_of(q).filter(|&p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified)) {
                        if let Some(outer_sel) = f.tree.last_child(outer).filter(|&c| f.tree.k(c) == K::Call) {
                            if psi::callee_name(f, outer_sel) == Some(b"characteristics") {
                                return;
                            }
                        }
                    }
                }
                let src = f.text_str(recv);
                let workaround = if method == "spliterator" {
                    format!("Use `java.util.Spliterators.spliterator({src}, {src}.spliterator().characteristics())`")
                } else {
                    "Use `java.util.stream.StreamSupport.stream(spliterator, false)`".to_string()
                };
                out.report(
                    &BROKEN_ITERATOR,
                    call,
                    qualified_call_offset(f, call),
                    format!("`LinkedHashMap#{method}` was broken in API 24 and 25. Workaround: {workaround}"),
                );
            }
            "java.util.Vector" if method == "add" => {
                out.report(
                    &BROKEN_ITERATOR,
                    call,
                    qualified_call_offset(f, call),
                    "`Vector#listIterator` was broken in API 24 and 25; it can return `hasNext()=false` before the last element. Consider switching to `ArrayList` with synchronization if you need it.",
                );
            }
            _ => {}
        }
    }
}

fn qualified_parts_any(f: &KtFile, n: u32) -> Option<(u32, u32)> {
    if matches!(f.tree.k(n), K::DotQualified | K::SafeQualified) {
        let mut kids = f.tree.children(n);
        let l = kids.next()?;
        let r = kids.next()?;
        Some((l, r))
    } else {
        None
    }
}

fn eval_concrete_fq(cx: &mut Typed, expr: u32, depth: u8) -> Option<String> {
    if depth > 4 {
        return None;
    }
    let f = cx.f;
    let e = psi::deparenthesize(f, expr);
    let direct = cx.sem.type_of(e);
    if let Some(fq) = ty::fq_of(&direct) {
        if matches!(fq, "java.util.LinkedHashMap" | "kotlin.collections.LinkedHashMap" | "java.util.Vector") {
            return Some(fq.to_string());
        }
    }
    if f.tree.k(e) == K::NameRef {
        if let Val::Local(Local::Var(decl)) = cx.sem.resolve_value(e, f.text(e)) {
            if let Some(rhs) = find_last_assignment(f, decl, f.text(e), e) {
                if let Some(fq) = eval_concrete_fq(cx, rhs, depth + 1) {
                    return Some(fq);
                }
            }
        }
    }
    ty::fq_of(&direct).map(str::to_string)
}

/// Conservative linear scan for the last assignment to `var_decl` before `before_node`.
fn find_last_assignment(f: &KtFile, var_decl: u32, name: &[u8], before_node: u32) -> Option<u32> {
    let tree = f.tree;
    if tree.k(var_decl) != K::Property {
        return None;
    }
    let mut last = psi::initializer(f, var_decl);
    if f.own_token(var_decl, T::Val).is_some() {
        return last;
    }
    // Mutable local `var`: walk the enclosing block statements up to `before_node`.
    let scope = tree.parent_of(var_decl)?;
    let before_off = f.span(before_node).0;
    for stmt in psi::statements(f, scope) {
        let (s_off, _) = f.span(stmt);
        if s_off >= before_off {
            break;
        }
        if stmt == var_decl {
            continue;
        }
        // Check direct top-level assignment `x = expr`; bail if a control-flow node reassigns `x`.
        if tree.k(stmt) == K::Binary && f.op_kind(stmt) == T::Eq {
            if let (Some(lhs), Some(rhs)) = (tree.first_child(stmt), tree.last_child(stmt)) {
                let lhs = psi::deparenthesize(f, lhs);
                if tree.k(lhs) == K::NameRef && f.text(lhs) == name {
                    last = Some(rhs);
                    continue;
                }
            }
        }
        // Any other mention of an assignment to `name` in nested branches makes flow uncertain.
        if has_nested_assign(f, stmt, name) {
            return None;
        }
    }
    last
}

fn has_nested_assign(f: &KtFile, root: u32, name: &[u8]) -> bool {
    let tree = f.tree;
    for n in tree.descendants(root) {
        if tree.k(n) == K::Binary && f.op_kind(n) == T::Eq {
            if let Some(lhs) = tree.first_child(n) {
                let lhs = psi::deparenthesize(f, lhs);
                if tree.k(lhs) == K::NameRef && f.text(lhs) == name {
                    return true;
                }
            }
        }
    }
    false
}
