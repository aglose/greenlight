//! detekt `IgnoredReturnValue` (potential-bugs).
//!
//! detekt source: detekt-rules-potential-bugs/src/main/kotlin/dev/detekt/rules/potentialbugs/IgnoredReturnValue.kt
//! Default options: {restrictToConfig: true, returnValueAnnotations: [CheckResult, *.CheckResult,
//! CheckReturnValue, *.CheckReturnValue], ignoreReturnValueAnnotations: [CanIgnoreReturnValue,
//! *.CanIgnoreReturnValue], returnValueTypes: [kotlin.Function*, kotlin.sequences.Sequence,
//! kotlinx.coroutines.flow.*Flow, java.util.stream.*Stream], ignoreFunctionCall: []}
//!
//! A rule of the second pass. A call of a function whose result is neither `Unit` nor `Nothing`,
//! whose value is not used, that has none of `ignoreReturnValueAnnotations` (on the function or
//! the class declaring it), and, with `restrictToConfig`, whose result type is one of
//! `returnValueTypes` or that has one of `returnValueAnnotations`: "The call f is returning a
//! value that is ignored."
//!
//! Where it is certain here:
//!
//! - **The callee**: one candidate, a function (not a constructor, not a property's `invoke`),
//!   with its result type known for this call.
//! - **Its annotations**: a function declared in this file (its own and its class's annotation
//!   entries, the annotation's name resolved, or as written where it does not resolve, as the
//!   compiler's error type has it); or a function of `kotlin.*` or `kotlinx.coroutines.*`, which
//!   carry none of the default annotations, while `ignoreReturnValueAnnotations` is the default.
//!   A function declared in another file or library is left alone: an ignoring annotation the
//!   stubs do not hold could be on it.
//! - **That the value is not used**: a statement of a block that is not its last; the last of a
//!   function's block body, an `init` block, an accessor's or a constructor's body, a loop's
//!   body, a `finally`; the last of an `if`, `when` or `try` branch whose own value is not used;
//!   and, as detekt has it, the result of a lambda given to the standard library's `with`, `run`
//!   or `let` (its last statement, or a `return@with`) where that call's value is not used;
//!   and the last statement of a lambda given where a function returning `Unit` is expected
//!   (`forEach { … }`, `apply { … }`).
//!   Elsewhere (the last statement of any other lambda, …) nothing is reported.
//! - `ignoreFunctionCall`: a call whose name any entry names is left alone.

use crate::rules::detekt::forbidden_import::Glob;
use crate::rules::prelude::*;
use crate::sem::infer::Exp;
use crate::sem::ty::{self, Ty};
use crate::sem::{Sem, SigKind};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "IgnoredReturnValue",
    origin: Origin::Detekt,
    set: "potential-bugs",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const DEFAULT_RETURN_ANNOTATIONS: &[&str] = &["CheckResult", "*.CheckResult", "CheckReturnValue", "*.CheckReturnValue"];
const DEFAULT_IGNORE_ANNOTATIONS: &[&str] = &["CanIgnoreReturnValue", "*.CanIgnoreReturnValue"];
const DEFAULT_TYPES: &[&str] = &["kotlin.Function*", "kotlin.sequences.Sequence", "kotlinx.coroutines.flow.*Flow", "java.util.stream.*Stream"];

pub struct Rule {
    restrict_to_config: bool,
    return_annotations: Vec<Glob>,
    ignore_annotations: Vec<Glob>,
    /// `ignoreReturnValueAnnotations` is detekt's default: the standard library and coroutines
    /// carry none of it.
    default_ignore: bool,
    /// `returnValueTypes` is detekt's default (`DEFAULT_TYPES`).
    default_types: bool,
    types: Vec<Glob>,
    /// The function names `ignoreFunctionCall` mentions.
    ignored_names: Vec<String>,
}

impl Default for Rule {
    fn default() -> Self {
        let globs = |ps: &[&str]| ps.iter().filter_map(|p| Glob::new(p)).collect();
        Rule {
            restrict_to_config: true,
            return_annotations: globs(DEFAULT_RETURN_ANNOTATIONS),
            ignore_annotations: globs(DEFAULT_IGNORE_ANNOTATIONS),
            default_ignore: true,
            default_types: true,
            types: globs(DEFAULT_TYPES),
            ignored_names: Vec::new(),
        }
    }
}

/// The expression whose value is the call's (`a.f()` for `f()`), and what holds it.
fn holder(f: &KtFile, e: u32) -> Option<(u32, u32)> {
    let mut prev = e;
    let mut curr = f.tree.parent_of(prev)?;
    while matches!(f.tree.k(curr), K::DotQualified | K::SafeQualified) && f.tree.last_child(curr) == Some(prev) {
        prev = curr;
        curr = f.tree.parent_of(curr)?;
    }
    Some((prev, curr))
}

/// The function a lambda is given to, when it is its only lambda argument.
fn lambda_call(f: &KtFile, lambda: u32) -> Option<u32> {
    let p = f.tree.parent_of(lambda)?;
    match f.tree.k(p) {
        K::LambdaArgument => f.tree.parent_of(p).filter(|&c| f.tree.k(c) == K::Call),
        K::ValueArgument => f.tree.parent_of(p).and_then(|l| f.tree.parent_of(l)).filter(|&c| f.tree.k(c) == K::Call),
        _ => None,
    }
}

/// Whether the value of `e` (a call, or what holds one) is certainly not used: a statement of a
/// block that is not its last, the last of a block body (a function's, an accessor's, an `init`,
/// a loop's, a `finally`), the last of a lambda given where every candidate expects a function
/// returning `Unit` itself, a branch of an `if`/`when`/`try` that is itself unused. `scopes`:
/// detekt's own case too, the last of the lambda of an unused `with`/`run`/`let` (and
/// `return@with`). `false` also where it is not known.
pub(crate) fn value_unused(cx: &mut Sem, e: u32, scopes: bool) -> bool {
    unused_at(cx, e, 0, scopes)
}

fn unused_at(cx: &mut Sem, e: u32, depth: u32, scopes: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if depth > 16 {
        return false;
    }
    let Some((stmt, curr)) = holder(f, e) else { return false };
    match tree.k(curr) {
        K::Block => {
            if tree.last_child(curr) != Some(stmt) {
                return true;
            }
            let Some(owner) = tree.parent_of(curr) else { return false };
            match tree.k(owner) {
                K::Fun | K::ClassInitializer | K::PropertyAccessor | K::SecondaryConstructor | K::Finally => true,
                K::Body => tree.parent_of(owner).is_some_and(|l| matches!(tree.k(l), K::For | K::While | K::DoWhile)),
                K::Then | K::Else | K::Catch => tree.parent_of(owner).is_some_and(|x| unused_at(cx, x, depth + 1, scopes)),
                K::Try => unused_at(cx, owner, depth + 1, scopes),
                K::WhenEntry => tree.parent_of(owner).is_some_and(|w| unused_at(cx, w, depth + 1, scopes)),
                K::FunctionLiteral => tree.parent_of(owner).is_some_and(|l| unit_lambda(cx, l) || (scopes && scope_result_unused(cx, l, depth, scopes))),
                _ => false,
            }
        }
        K::Then | K::Else => tree.parent_of(curr).is_some_and(|x| unused_at(cx, x, depth + 1, scopes)),
        K::WhenEntry => tree.parent_of(curr).is_some_and(|w| unused_at(cx, w, depth + 1, scopes)),
        // `return@with f()`: the result of the lambda the label names.
        K::Return => {
            let Some(label) = tree.child(curr, K::LabelQualifier) else { return false };
            let label = &f.text(label)[1..];
            let mut p = tree.parent_of(curr);
            while let Some(x) = p {
                if tree.k(x) == K::Lambda {
                    if let Some(call) = lambda_call(f, x) {
                        if callee_name(f, call) == Some(label) {
                            return scopes && scope_result_unused(cx, x, depth, scopes);
                        }
                    }
                    return false;
                }
                p = tree.parent_of(x);
            }
            false
        }
        _ => false,
    }
}

/// detekt counts a lambda's result as unused when the lambda is given to `kotlin.with`,
/// `kotlin.run` or `kotlin.let` and that call's value is not used.
fn scope_result_unused(cx: &mut Sem, lambda: u32, depth: u32, scopes: bool) -> bool {
    let f = cx.f;
    let Some(call) = lambda_call(f, lambda) else { return false };
    if !matches!(callee_name(f, call), Some(b"with" | b"run" | b"let")) {
        return false;
    }
    let Ok(cands) = cx.call_cands(call) else { return false };
    if cands.is_empty() || !cands.iter().all(|c| c.sig.kind == SigKind::Fun && !c.sig.member && &*c.sig.owner == "kotlin") {
        return false;
    }
    unused_at(cx, call, depth + 1, scopes)
}

impl Rule {
    fn any(globs: &[Glob], fq: &str) -> bool {
        globs.iter().any(|g| g.matches(fq))
    }
}

/// A lambda given where a function returning `Unit` is expected (`forEach { … }`,
/// `apply { … }`): its last statement's value is dropped. Every candidate of the call must
/// declare that parameter's result as `Unit` itself (not a type parameter that may become it).
fn unit_lambda(cx: &mut Sem, lambda: u32) -> bool {
    let Exp::Arg(call, pos) = cx.expected(lambda) else { return false };
    let Ok(cands) = cx.call_cands(call) else { return false };
    !cands.is_empty()
        && cands.iter().all(|c| {
            Sem::param_at(&c.sig, &pos).is_some_and(|p| match &p.ty {
                Ty::Class { fq, args, .. } if fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines.SuspendFunction") => {
                    args.last().is_some_and(|a| ty::is_class(&a.ty, "kotlin.Unit"))
                }
                _ => false,
            })
        })
}

/// The class detekt matches `returnValueTypes` against: a suspend function type is
/// `kotlin.coroutines.SuspendFunctionN`, not `kotlin.FunctionN`.
fn class_name(t: &Ty) -> Option<String> {
    let Ty::Class { fq, suspend_fn, .. } = t else { return None };
    match fq.strip_prefix("kotlin.Function") {
        Some(n) if *suspend_fn => Some(format!("kotlin.coroutines.SuspendFunction{n}")),
        _ => Some(fq.to_string()),
    }
}

/// The qualified names of the annotations on a declaration: resolved, or as written.
fn annotations(cx: &mut Sem, decl: u32) -> Vec<String> {
    let f = cx.f;
    let Some(mods) = f.tree.child(decl, K::ModifierList) else { return Vec::new() };
    let entries: Vec<u32> = f.tree.children(mods).filter(|&c| f.tree.k(c) == K::AnnotationEntry).collect();
    let mut out = Vec::new();
    for a in entries {
        let Some(tr) = f.tree.child(a, K::TypeReference) else { continue };
        match cx.type_of_ref(tr) {
            Ty::Class { fq, .. } => out.push(fq.to_string()),
            _ => out.push(f.text_str(tr).chars().filter(|c| !c.is_whitespace() && *c != '`').collect()),
        }
    }
    out
}

/// Fast syntactic pre-check for `Rule::unused`: rejects calls whose value is syntactically used
/// (unlabeled `return f()`, or an `if`/`when` branch whose enclosing expression is used) without
/// resolving any call or lambda.
fn may_be_unused(f: &KtFile, e: u32, depth: u32) -> bool {
    if depth > 16 {
        return false;
    }
    let tree = f.tree;
    let Some((stmt, curr)) = holder(f, e) else { return false };
    match tree.k(curr) {
        K::Block => {
            if tree.last_child(curr) != Some(stmt) {
                return true;
            }
            let Some(owner) = tree.parent_of(curr) else { return false };
            match tree.k(owner) {
                K::Fun | K::ClassInitializer | K::PropertyAccessor | K::SecondaryConstructor | K::Finally | K::FunctionLiteral => true,
                K::Body => tree.parent_of(owner).is_some_and(|l| matches!(tree.k(l), K::For | K::While | K::DoWhile)),
                K::Then | K::Else | K::Catch => tree.parent_of(owner).is_some_and(|x| may_be_unused(f, x, depth + 1)),
                K::Try => may_be_unused(f, owner, depth + 1),
                K::WhenEntry => tree.parent_of(owner).is_some_and(|w| may_be_unused(f, w, depth + 1)),
                _ => false,
            }
        }
        K::Then | K::Else => tree.parent_of(curr).is_some_and(|x| may_be_unused(f, x, depth + 1)),
        K::WhenEntry => tree.parent_of(curr).is_some_and(|w| may_be_unused(f, w, depth + 1)),
        K::Return => tree.child(curr, K::LabelQualifier).is_some(),
        _ => false,
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        let globs = |key: &str, default: &[&str]| cfg.list(key, default).iter().filter_map(|p| Glob::new(p)).collect::<Vec<_>>();
        self.restrict_to_config = cfg.bool("restrictToConfig", true);
        self.return_annotations = globs("returnValueAnnotations", DEFAULT_RETURN_ANNOTATIONS);
        self.ignore_annotations = globs("ignoreReturnValueAnnotations", DEFAULT_IGNORE_ANNOTATIONS);
        self.default_ignore = cfg.list("ignoreReturnValueAnnotations", DEFAULT_IGNORE_ANNOTATIONS).iter().map(String::as_str).eq(DEFAULT_IGNORE_ANNOTATIONS.iter().copied());
        let types_raw = cfg.list("returnValueTypes", DEFAULT_TYPES);
        self.default_types = types_raw.iter().map(String::as_str).eq(DEFAULT_TYPES.iter().copied());
        self.types = types_raw.iter().filter_map(|p| Glob::new(p)).collect();
        // `pkg.Class.name` or `pkg.Class.name(params)`: the name before any `(`.
        self.ignored_names = cfg
            .list("ignoreFunctionCall", &[])
            .iter()
            .map(|s| s.split('(').next().unwrap_or("").rsplit('.').next().unwrap_or("").trim().to_string())
            .collect();
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Sem, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let mut local_funs: crate::sem::fx::FxSet<&str> = crate::sem::fx::FxSet::default();
        let mut calls: Vec<u32> = Vec::new();
        for n in 0..tree.len() {
            match tree.k(n) {
                K::Fun => {
                    // A function with a block body and no declared return type always returns
                    // `Unit` (never reported); explicit `Unit`/`Nothing` return types likewise.
                    let may_return_value = match declared_type(f, n) {
                        Some(tr) => !matches!(f.text(tr), b"Unit" | b"Nothing" | b"kotlin.Unit" | b"kotlin.Nothing"),
                        None => tree.child(n, K::Block).is_none(),
                    };
                    if may_return_value {
                        if let Some(nm) = f.name(n) {
                            if let Ok(s) = std::str::from_utf8(crate::sem::name_b(nm)) {
                                local_funs.insert(s);
                            }
                        }
                    }
                }
                K::Call => calls.push(n),
                _ => {}
            }
        }
        if calls.is_empty() {
            return;
        }
        let stdlib = (self.default_ignore && cx.w.has_cp).then(|| cx.w.cp.stdlib_fun_names());
        let stdlib_set = stdlib.as_ref().map(|s| if self.restrict_to_config && self.default_types { &s.default_ret } else { &s.all });
        for call in calls {
            let Some(callee) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else { continue };
            if !may_be_unused(f, call, 0) {
                continue;
            }
            let name = f.text_str(callee).trim_matches('`');
            if self.ignored_names.iter().any(|n| n == name) {
                continue;
            }
            let may_be_candidate = local_funs.contains(name)
                || (!cx.w.has_cp && self.default_ignore && name == "invoke")
                || stdlib_set.is_some_and(|s| {
                    s.contains(name)
                        || cx.fs.imports.iter().any(|i| {
                            i.aliased
                                && &*i.name == name
                                && i.path.rsplit('.').next().is_some_and(|r| s.contains(r))
                        })
                });
            if !may_be_candidate {
                continue;
            }
            // Resolve callee before `unused` (which may resolve enclosing lambda calls) and reject
            // calls outside this file and kotlin/coroutines before computing `call_type`.
            let Ok(cands) = cx.call_cands_rc(call) else { continue };
            let [cand] = cands.as_slice() else { continue };
            if cand.sig.kind != SigKind::Fun || &*cand.sig.name != name {
                continue;
            }
            let in_file = cx.node_of_sig(&cand.sig);
            let in_stdlib = in_file.is_none()
                && cand.sig.decl.is_none()
                && self.default_ignore
                && (cand.sig.owner.starts_with("kotlin.") || &*cand.sig.owner == "kotlin" || cand.sig.owner.starts_with("kotlinx.coroutines."));
            if in_file.is_none() && !in_stdlib {
                continue;
            }
            // Fast reject on concrete return type before running `unused` or full `call_type`.
            match &cand.sig.ret {
                Ty::Class { fq, .. } if matches!(&**fq, "kotlin.Unit" | "kotlin.Nothing") => continue,
                Ty::Class { null, .. } if in_stdlib && self.restrict_to_config => {
                    if *null == ty::Null::Platform || !class_name(&cand.sig.ret).is_some_and(|c| Rule::any(&self.types, &c)) {
                        continue;
                    }
                }
                _ => {}
            }
            drop(cands);
            if !value_unused(cx, call, true) {
                continue;
            }
            let ret = cx.call_type(call);
            match &ret {
                Ty::Class { fq, .. } if matches!(&**fq, "kotlin.Unit" | "kotlin.Nothing") => continue,
                Ty::Class { .. } => {}
                _ => continue,
            }
            // The annotations of the function and of the class declaring it.
            let anns: Vec<String> = match in_file {
                Some(node) => {
                    let mut anns = annotations(cx, node);
                    let class = tree.parent_of(node).filter(|&b| tree.k(b) == K::ClassBody).and_then(|b| tree.parent_of(b));
                    if let Some(c) = class {
                        anns.extend(annotations(cx, c));
                    }
                    anns
                }
                None => Vec::new(),
            };
            if anns.iter().any(|a| Rule::any(&self.ignore_annotations, a)) {
                continue;
            }
            if self.restrict_to_config {
                // A flexible (Java) type is no class type to detekt's check.
                let typed = matches!(&ret, Ty::Class { null, .. } if *null != ty::Null::Platform) && class_name(&ret).is_some_and(|c| Rule::any(&self.types, &c));
                if !typed && !anns.iter().any(|a| Rule::any(&self.return_annotations, a)) {
                    continue;
                }
            }
            out.node(f, call, format!("The call {name} is returning a value that is ignored."));
        }
    }
}
