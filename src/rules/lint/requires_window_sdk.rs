//! lint's `RequiresWindowSdkDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/RequiresWindowSdkDetector.kt`.
//! Issues:
//! - RequiresWindowSdk: API requires a WindowSdkExtensions.extensionVersion check (kotlin-semantic)

use super::types::{Callee, Typed};
use crate::classpath::AnnValue;
use crate::rules::prelude::*;
use crate::sem::SigKind;

pub const IMPLEMENTED: bool = true;

pub static REQUIRES_WINDOW_SDK: RuleMeta = RuleMeta {
    id: "RequiresWindowSdk",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&REQUIRES_WINDOW_SDK];

pub static UNPORTED: &[(&str, &str)] = &[];

const ANN: &str = "androidx.window.RequiresWindowSdkExtension";
const ANNOTATIONS: &[&str] = &[ANN];

#[derive(Default)]
pub struct Check;

fn strip_parens(f: &KtFile, mut e: u32) -> u32 {
    while f.tree.k(e) == K::Parenthesized {
        if let Some(inner) = f.tree.first_child(e) {
            e = inner;
        } else {
            break;
        }
    }
    e
}

fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim().replace('_', "");
    s.parse::<i64>().ok()
}

fn version_from_ann(ann: &crate::classpath::Ann) -> Option<i64> {
    match ann.value("version").or_else(|| ann.value("#0")) {
        Some(AnnValue::Int(v)) => Some(*v),
        Some(AnnValue::Expr(s)) => parse_int(s),
        _ => None,
    }
}

/// Extract the version from a source-level `@RequiresWindowSdkExtension(version = N)` annotation.
fn version_from_src_ann(f: &KtFile, node: u32) -> Option<i64> {
    let mut best: Option<i64> = None;
    for ann in f.annotations(node) {
        let Ok(name) = std::str::from_utf8(f.annotation_name(ann)) else { continue };
        let simple = name.rsplit('.').next().unwrap_or(name);
        if simple != "RequiresWindowSdkExtension" {
            continue;
        }
        let Some(args) = f.tree.child(ann, K::ValueArgumentList) else { continue };
        for arg in f.tree.children(args) {
            if f.tree.k(arg) != K::ValueArgument {
                continue;
            }
            let text = f.text_str(arg).trim();
            let rhs = if let Some((_, r)) = text.split_once('=') { r.trim() } else { text };
            if let Some(v) = parse_int(rhs) {
                best = Some(best.map_or(v, |b| b.max(v)));
            }
        }
    }
    best
}

/// Extract guaranteed minimum extension version from an `if` condition like
/// `WindowSdkExtensions.getInstance().extensionVersion >= N` (or `>`, `<=`, `<`, `==`).
fn version_from_condition(f: &KtFile, cond: u32) -> Option<i64> {
    let c = strip_parens(f, cond);
    if f.tree.k(c) != K::Binary {
        return None;
    }
    let kids: Vec<u32> = f.tree.children(c).collect();
    if kids.len() != 3 {
        return None;
    }
    let lhs = kids[0];
    let op = f.text_str(kids[1]).trim();
    let rhs = kids[2];

    if op == "&&" {
        let a = version_from_condition(f, lhs);
        let b = version_from_condition(f, rhs);
        return match (a, b) {
            (Some(x), Some(y)) => Some(x.max(y)),
            (Some(x), None) | (None, Some(x)) => Some(x),
            (None, None) => None,
        };
    }

    let is_ext_ver = |n: u32| -> bool {
        let t = f.text_str(n);
        t.contains("extensionVersion") && t.contains("WindowSdkExtensions")
    };

    if is_ext_ver(lhs) {
        let v = parse_int(f.text_str(rhs))?;
        return match op {
            ">=" | "==" => Some(v),
            ">" => Some(v + 1),
            _ => None,
        };
    }
    if is_ext_ver(rhs) {
        let v = parse_int(f.text_str(lhs))?;
        return match op {
            "<=" | "==" => Some(v),
            "<" => Some(v + 1),
            _ => None,
        };
    }
    None
}

/// Highest Window SDK extension version guaranteed at `node` by enclosing `if` checks or
/// `@RequiresWindowSdkExtension` annotations.
fn enclosing_version(f: &KtFile, node: u32) -> i64 {
    let tree = f.tree;
    let mut best = 0i64;
    let mut prev = node;
    let mut cur = tree.parent_of(node);
    while let Some(p) = cur {
        match tree.k(p) {
            K::If => {
                // Only applies if `node` is inside the `Then` branch.
                if tree.child(p, K::Then) == Some(prev) {
                    if let Some(cond) = tree.child(p, K::Condition).and_then(|c| tree.first_child(c)) {
                        if let Some(v) = version_from_condition(f, cond) {
                            best = best.max(v);
                        }
                    }
                }
            }
            K::Fun | K::Class | K::ObjectDeclaration | K::Property => {
                if let Some(v) = version_from_src_ann(f, p) {
                    best = best.max(v);
                }
            }
            _ => {}
        }
        prev = p;
        cur = tree.parent_of(p);
    }
    best
}

fn check_callee(cx: &mut Typed, callee: &Callee, current: i64) -> Option<Option<String>> {
    if !matches!(callee.sig.kind, SigKind::Fun | SigKind::Ctor) {
        return Some(None);
    }
    let ctx = cx.context(callee)?;
    let Some(infos) = cx.relevant(&ctx, ANNOTATIONS) else { return None };
    let mut req: Option<i64> = None;
    for info in &infos {
        if info.fq() == ANN {
            if let Some(v) = version_from_ann(&info.ann) {
                req = Some(req.map_or(v, |r| r.max(v)));
            }
        }
    }
    let Some(req) = req else {
        return Some(None);
    };
    if current >= req {
        return Some(None);
    }
    let owner: &str = &callee.sig.owner;
    let target = if owner.is_empty() {
        callee.sig.name.to_string()
    } else {
        format!("{owner}#{}", callee.sig.name)
    };
    let msg = if current > 0 {
        format!("Call requires window SDK extension level {req} (current is {current}): `{target}`")
    } else {
        format!("Call requires window SDK extension level {req}: `{target}`")
    };
    Some(Some(msg))
}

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
        if !cx.any_may_be_annotated(ANNOTATIONS) {
            return;
        }
        let f = cx.f;
        let tree = f.tree;
        let Some(callee_node) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else {
            return;
        };
        let written = f.text_str(callee_node).trim_matches('`');
        if !cx.may_be_annotated(written, ANNOTATIONS) {
            return;
        }
        let current = enclosing_version(f, call);
        let Some(Some(msg)) = cx.for_all_callees(call, |cx, callee| check_callee(cx, callee, current)) else {
            return;
        };
        // Lint reports on the full dot-qualified call (`api.needV2()`) when present.
        let site = match tree.parent_of(call) {
            Some(p) if tree.k(p) == K::DotQualified && tree.last_child(p) == Some(call) => p,
            _ => call,
        };
        out.report(&REQUIRES_WINDOW_SDK, site, f.span(site).0, msg);
    }
}
