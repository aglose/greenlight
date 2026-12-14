//! Androidx annotation-experimental lint: the checks that ship inside the library's AAR
//! (`ExperimentalIssueRegistry`, annotation-experimental 1.5.1).
//!
//! Source: androidx `annotation/annotation-experimental-lint` (`AnnotationRetentionDetector`,
//! `ExperimentalDetector`).
//! Issues: ExperimentalAnnotationRetention, WrongRequiresOptIn, UnsafeOptInUsageError,
//! UnsafeOptInUsageWarning.
//!
//! `AnnotationRetentionDetector` visits every annotation. On one that names an opt-in marker
//! meta-annotation (`kotlin.RequiresOptIn`, `androidx.annotation.RequiresOptIn`,
//! `androidx.annotation.experimental.Experimental`; `kotlin.Experimental` is gone from the Kotlin
//! 2 standard library, so nothing resolves to it) it checks the annotated declaration's
//! `kotlin.annotation.Retention`: Kotlin source must say `BINARY` (the default is `RUNTIME`). On
//! `androidx.annotation.RequiresOptIn` in Kotlin it also reports WrongRequiresOptIn. Both at the
//! annotated declaration's name. Java sources are not parsed by greenlight; this is the Kotlin half.
//!
//! `ExperimentalDetector` (`UnsafeOptInUsageError`, `UnsafeOptInUsageWarning`) runs in the
//! semantic pass (`sem_file`) on Kotlin usages of declarations marked with an opt-in annotation
//! meta-annotated with `androidx.annotation.RequiresOptIn` or
//! `androidx.annotation.experimental.Experimental` (`kotlin.RequiresOptIn` markers are skipped in
//! Kotlin, matching `ExperimentalDetector`).

use super::types::{Callee, Context, Typed};
use crate::classpath::{self as cp, Ann, AnnValue};
use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::stub::{flag, DeclId, DeclKind};
use crate::sem::ty::{self, subst};
use crate::sem::{Cls, Sig, SigKind};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const IMPLEMENTED: bool = true;

pub static RETENTION: RuleMeta = RuleMeta {
    id: "ExperimentalAnnotationRetention",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static WRONG_REQUIRES_OPT_IN: RuleMeta = RuleMeta {
    id: "WrongRequiresOptIn",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static UNSAFE_OPT_IN_ERROR: RuleMeta = RuleMeta {
    id: "UnsafeOptInUsageError",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static UNSAFE_OPT_IN_WARNING: RuleMeta = RuleMeta {
    id: "UnsafeOptInUsageWarning",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &RETENTION,
    &WRONG_REQUIRES_OPT_IN,
    &UNSAFE_OPT_IN_ERROR,
    &UNSAFE_OPT_IN_WARNING,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const KOTLIN_REQUIRES_OPT_IN: &str = "kotlin.RequiresOptIn";
const JAVA_REQUIRES_OPT_IN: &str = "androidx.annotation.RequiresOptIn";
const JAVA_EXPERIMENTAL: &str = "androidx.annotation.experimental.Experimental";
const JAVA_OPT_IN: &str = "androidx.annotation.OptIn";
const JAVA_USE_EXPERIMENTAL: &str = "androidx.annotation.experimental.UseExperimental";
const RETENTION_FQ: &str = "kotlin.annotation.Retention";
const ANNOTATION_RETENTION: &str = "kotlin.annotation.AnnotationRetention";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::AnnotationEntry]
    }

    /// `AnnotationChecker.visitAnnotation`: each annotation by itself, so a declaration with two
    /// marker meta-annotations is reported twice, as lint does. Here the usual names; an
    /// annotation used under an import alias is found by `kt_file`.
    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if matches!(last_name(f, n), Some(b"RequiresOptIn" | b"Experimental")) {
            visit_annotation(f, n, out);
        }
    }

    fn wants_kt_file(&self) -> bool {
        true
    }

    /// `import kotlin.RequiresOptIn as Marker`: lint goes by what the annotation resolves to, so
    /// `@Marker` counts. Only a file with such an import (next to none) is walked here.
    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        for i in imports(f) {
            let Some(alias) = i.alias else { continue };
            let alias = unquote(alias);
            if i.star || matches!(alias, b"RequiresOptIn" | b"Experimental") || ![KOTLIN_REQUIRES_OPT_IN, JAVA_REQUIRES_OPT_IN, JAVA_EXPERIMENTAL].iter().any(|fq| fq.as_bytes() == i.path) {
                continue;
            }
            for n in 0..f.tree.len() {
                // `@Marker` itself, not `@a.Marker`.
                if f.tree.k(n) == K::AnnotationEntry && last_name(f, n) == Some(alias) && f.text(f.tree.child(n, K::TypeReference).unwrap_or(n)) == alias {
                    visit_annotation(f, n, out);
                }
            }
        }
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn wanted_annotations(&self) -> &'static [&'static [&'static str]] {
        &[&[JAVA_REQUIRES_OPT_IN, JAVA_EXPERIMENTAL]]
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        check_experimental_usages(cx, out);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        // `isExperimentalityAccepted` / `report`: a marker named in the `opt-in` option of either
        // issue in `lint.xml` (its value contains the marker's name) is accepted project-wide.
        for fact in p.own(USAGE) {
            let marker = p.str(fact.b);
            let opted_in = ["UnsafeOptInUsageError", "UnsafeOptInUsageWarning"].iter().any(|id| p.lint_option(fact.file, id, "opt-in").is_some_and(|v| v.contains(marker)));
            if opted_in {
                continue;
            }
            let issue = if fact.n == WARNING_LEVEL { &UNSAFE_OPT_IN_WARNING } else { &UNSAFE_OPT_IN_ERROR };
            out.report(issue, fact, p.str(fact.a).to_string());
        }
        let facts = p.own(FINDING);
        if facts.is_empty() {
            return;
        }
        for fact in facts {
            let pkg = p.s(fact.b);
            let shadowed = p.s(fact.c).split(|&b| b == b',').filter(|n| !n.is_empty()).any(|name| {
                p.declares(name) && p.core(core::CLASS).iter().any(|c| is_member_of(p.s(c.a), pkg, name))
            });
            if shadowed {
                continue;
            }
            if fact.n == WRONG {
                out.report(&WRONG_REQUIRES_OPT_IN, fact, "Experimental annotation should use kotlin.RequiresOptIn");
            } else {
                let actual = p.str(fact.a);
                out.report(&RETENTION, fact, format!("Experimental annotation has {} retention, should use `BINARY`", format_retention(actual)));
            }
        }
    }
}

/// The annotation's checks. The names resolved without an explicit import (`RequiresOptIn`,
/// `Retention`, `AnnotationRetention`) are the standard library's unless the file's own package
/// declares a class of that name in another file, which only the project tells: each finding
/// waits in a fact, with those names, for `finish`.
fn visit_annotation(f: &KtFile, n: u32, out: &mut Sink) {
    let mut names: Vec<u8> = Vec::new();
    let Some(which) = marker_kind(f, n, &mut names) else { return };
    let Some((decl, name_at)) = annotated(f, n) else { return };
    let pkg = package_name(f);
    if which == JAVA_REQUIRES_OPT_IN {
        out.fact(FINDING, decl, name_at, b"", pkg, &names, WRONG);
    }
    // `validateAnnotationRetention`, Kotlin branch.
    let Some(actual) = retention(f, decl, &mut names) else { return };
    if actual != "BINARY" {
        out.fact(FINDING, decl, name_at, actual.as_bytes(), pkg, &names, RETAINED);
    }
}

/// The last name of an annotation entry's type (`RequiresOptIn` in `@kotlin.RequiresOptIn`),
/// without backticks.
fn last_name<'a>(f: &KtFile<'a>, entry: u32) -> Option<&'a [u8]> {
    let ut = f.tree.child(f.tree.child(entry, K::TypeReference)?, K::UserType)?;
    Some(unquote(f.text(f.tree.child(ut, K::NameRef)?)))
}

/// A finding, waiting for `finish`: `a` the retention found (for ExperimentalAnnotationRetention),
/// `b` the file's package, `c` the names resolved without an explicit import, comma-separated;
/// `n` which issue.
const FINDING: u16 = 1;
const WRONG: u64 = 0;
const RETAINED: u64 = 1;

/// An opt-in usage the semantic pass found unaccepted: `a` the message, `b` the marker's name,
/// `n` its level. `finish` reports it unless `lint.xml` opts in to the marker.
const USAGE: u16 = 2;
const ERROR_LEVEL: u64 = 0;
const WARNING_LEVEL: u64 = 1;

/// Whether `fq` is the top-level `pkg.name` (`name` in the default package).
fn is_member_of(fq: &[u8], pkg: &[u8], name: &[u8]) -> bool {
    if pkg.is_empty() {
        return fq == name;
    }
    fq.len() == pkg.len() + 1 + name.len() && fq.starts_with(pkg) && fq[pkg.len()] == b'.' && fq.ends_with(name)
}

/// Note `name` (a simple name resolved without an explicit import) for `finish`.
fn note(f: &KtFile, name: &[u8], names: &mut Vec<u8>) {
    if imported(f, name).is_none() {
        if !names.is_empty() {
            names.push(b',');
        }
        names.extend_from_slice(name);
    }
}

/// `formatRetention` with Kotlin's default, `RUNTIME`.
fn format_retention(r: &str) -> String {
    if r == "RUNTIME" {
        "default (`RUNTIME`)".to_string()
    } else {
        format!("`{r}`")
    }
}

/// Which of the marker meta-annotations an annotation entry names, if any: `UAnnotation.qualifiedName`,
/// by the file's imports (an alias included) or written out in full.
fn marker_kind(f: &KtFile, entry: u32, names: &mut Vec<u8>) -> Option<&'static str> {
    let ty = f.tree.child(entry, K::TypeReference)?;
    let ut = f.tree.child(ty, K::UserType)?;
    if f.tree.child(ut, K::UserType).is_some() {
        let mut buf = Vec::new();
        qualified_text(f, ut, &mut buf);
        return [KOTLIN_REQUIRES_OPT_IN, JAVA_REQUIRES_OPT_IN, JAVA_EXPERIMENTAL].into_iter().find(|fq| fq.as_bytes() == buf.as_slice());
    }
    let name = unquote(f.text(f.tree.child(ut, K::NameRef)?));
    let kind = [KOTLIN_REQUIRES_OPT_IN, JAVA_REQUIRES_OPT_IN, JAVA_EXPERIMENTAL].into_iter().find(|fq| refers_to_type(f, name, fq))?;
    note(f, name, names);
    Some(kind)
}

/// The annotated declaration of an annotation entry and where lint's `getNameLocation` puts it:
/// the declaration's name. Only declarations whose name location is their name are taken; the
/// marker meta-annotations apply to annotation classes only, and the compiler rejects them
/// elsewhere (constructors, accessors, local functions, lambdas, type aliases: lint's locations
/// for those vary and are not modelled).
fn annotated(f: &KtFile, entry: u32) -> Option<(u32, u32)> {
    let mut list = f.tree.parent_of(entry)?;
    if f.tree.k(list) == K::Annotation {
        list = f.tree.parent_of(list)?;
    }
    if f.tree.k(list) != K::ModifierList {
        return None;
    }
    let decl = f.tree.parent_of(list)?;
    let ok = match f.tree.k(decl) {
        K::Class | K::Property | K::EnumEntry => true,
        K::ObjectDeclaration => !is_companion(f, decl),
        K::Fun => f.tree.parent_of(decl).map_or(false, |p| matches!(f.tree.k(p), K::File | K::ClassBody)),
        K::ValueParameter => {
            // A function's parameter (not a constructor's, not a lambda's).
            let owner = f.tree.parent_of(decl).and_then(|l| f.tree.parent_of(l));
            owner.map_or(false, |o| f.tree.k(o) == K::Fun && f.tree.parent_of(o).map_or(false, |p| matches!(f.tree.k(p), K::File | K::ClassBody)))
        }
        _ => false,
    };
    if !ok {
        return None;
    }
    let name = f.name_node(decl)?;
    Some((decl, f.span(name).0))
}

/// The retention the declaration's first `kotlin.annotation.Retention` names (`getAllAnnotations`:
/// `@[…]` and use-site targets included), `RUNTIME` without one; `None` where only resolving
/// the argument would tell.
fn retention(f: &KtFile, decl: u32, names: &mut Vec<u8>) -> Option<&'static str> {
    let Some(entry) = f.annotations(decl).find(|&a| names_retention(f, a, names)) else { return Some("RUNTIME") };
    let Some(args) = f.tree.child(entry, K::ValueArgumentList) else { return Some("RUNTIME") };
    // `findAttributeValue("value")`: the argument named `value`, else the first positional one;
    // none, the parameter's default (`RUNTIME`).
    let mut arg = None;
    for a in f.tree.children(args) {
        if f.tree.k(a) != K::ValueArgument {
            continue;
        }
        match f.tree.child(a, K::ValueArgumentName) {
            Some(n) if f.text(n) == b"value" => {
                arg = Some(a);
                break;
            }
            Some(_) => {}
            None => {
                if arg.is_none() {
                    arg = Some(a);
                }
            }
        }
    }
    let Some(e) = arg.and_then(|a| arg_expression(f, a)) else { return Some("RUNTIME") };
    match f.tree.k(e) {
        // `AnnotationRetention.X`, `kotlin.annotation.AnnotationRetention.X`: the enum has three
        // entries; any other name resolves to nothing, and lint falls back to the default.
        K::DotQualified => {
            let (recv, sel) = qualified_parts(f, e)?;
            if f.tree.k(sel) != K::NameRef {
                return None;
            }
            let is_enum = match f.tree.k(recv) {
                K::NameRef => {
                    let name = unquote(f.text(recv));
                    note(f, name, names);
                    refers_to_type(f, name, ANNOTATION_RETENTION)
                }
                K::DotQualified => {
                    let mut buf = Vec::new();
                    qualified_text(f, recv, &mut buf) && buf == ANNOTATION_RETENTION.as_bytes()
                }
                _ => false,
            };
            if !is_enum {
                return None;
            }
            Some(entry_name(unquote(f.text(sel))).unwrap_or("RUNTIME"))
        }
        // `BINARY` imported from the enum (by name or `*`). Anything else the name may resolve to
        // (a field of that name, or nothing) only the compiler knows.
        K::NameRef => {
            let name = unquote(f.text(e));
            let entry = entry_name(name)?;
            let fq = format!("{ANNOTATION_RETENTION}.{entry}");
            refers_to(f, name, &fq).then_some(entry)
        }
        _ => None,
    }
}

fn entry_name(name: &[u8]) -> Option<&'static str> {
    match name {
        b"SOURCE" => Some("SOURCE"),
        b"BINARY" => Some("BINARY"),
        b"RUNTIME" => Some("RUNTIME"),
        _ => None,
    }
}

/// Whether an annotation entry is `kotlin.annotation.Retention` (by name, alias or in full).
fn names_retention(f: &KtFile, entry: u32, names: &mut Vec<u8>) -> bool {
    let Some(ut) = f.tree.child(entry, K::TypeReference).and_then(|t| f.tree.child(t, K::UserType)) else { return false };
    if f.tree.child(ut, K::UserType).is_some() {
        let mut buf = Vec::new();
        return qualified_text(f, ut, &mut buf) && buf == RETENTION_FQ.as_bytes();
    }
    let Some(n) = f.tree.child(ut, K::NameRef) else { return false };
    let name = unquote(f.text(n));
    if !refers_to_type(f, name, RETENTION_FQ) {
        return false;
    }
    note(f, name, names);
    true
}

/// The dotted name a nested `UserType` or `DotQualified` of plain names spells, without
/// backticks or white space; false if it is anything else.
fn qualified_text(f: &KtFile, n: u32, buf: &mut Vec<u8>) -> bool {
    match f.tree.k(n) {
        K::NameRef => {
            buf.extend_from_slice(unquote(f.text(n)));
            true
        }
        K::UserType | K::DotQualified => {
            let mut first = true;
            for c in f.tree.children(n) {
                if !matches!(f.tree.k(c), K::NameRef | K::UserType | K::DotQualified) {
                    return false;
                }
                if !first {
                    buf.push(b'.');
                }
                first = false;
                if !qualified_text(f, c, buf) {
                    return false;
                }
            }
            !first
        }
        _ => false,
    }
}

fn unquote(t: &[u8]) -> &[u8] {
    if t.len() >= 2 && t[0] == b'`' {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

// --- ExperimentalDetector (UnsafeOptInUsageError / UnsafeOptInUsageWarning) -------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum OptInLevel {
    Error,
    Warning,
}

#[derive(Clone)]
struct MarkerInfo {
    fq: String,
    /// The opt-in annotation that makes it a marker (`RequiresOptIn` or `Experimental`): lint
    /// visits only the nearest marker of each.
    meta: &'static str,
    level: OptInLevel,
    message: String,
}

struct OptInChecker {
    markers: HashMap<String, Option<MarkerInfo>>,
    class_markers: HashMap<String, Vec<MarkerInfo>>,
    /// (usage_node, marker_fq) already reported (mirrors `ExperimentalDetector.visitedUsages`).
    visited: HashSet<(u32, String)>,
}

impl OptInChecker {
    fn new() -> Self {
        Self {
            markers: HashMap::new(),
            class_markers: HashMap::new(),
            visited: HashSet::new(),
        }
    }

    fn marker_info(&mut self, cx: &mut Typed, ann_fq: &str) -> Option<MarkerInfo> {
        if let Some(cached) = self.markers.get(ann_fq) {
            return cached.clone();
        }
        let info = compute_marker_info(cx, ann_fq);
        self.markers.insert(ann_fq.to_string(), info.clone());
        info
    }

    /// Opt-in markers directly on `fq`, its outer classes, and its package (matching
    /// `isExperimentalityRequired` on a class or member owner).
    fn class_and_enclosing_markers(&mut self, cx: &mut Typed, fq: &str) -> Vec<MarkerInfo> {
        if let Some(cached) = self.class_markers.get(fq) {
            return cached.clone();
        }
        let mut out = Vec::new();
        let mut cur = fq.to_string();
        for _ in 0..12 {
            for ann in own_class_annotations(cx, &cur) {
                if let Some(m) = self.marker_info(cx, &ann.fq) {
                    push_unique_marker(&mut out, m);
                }
            }
            match outer_class_fq(cx, &cur) {
                Some(outer) => cur = outer,
                None => break,
            }
        }
        let pkg = package_of_class(cx, &cur);
        for ann in cx.sem.w.cp.package_anns(&pkg).iter() {
            if let Some(m) = self.marker_info(cx, &ann.fq) {
                push_unique_marker(&mut out, m);
            }
        }
        self.class_markers.insert(fq.to_string(), out.clone());
        out
    }

    fn report_if_unaccepted(&mut self, cx: &mut Typed, usage_node: u32, off: u32, markers: &[MarkerInfo], out: &mut Sink) {
        for m in markers {
            if !self.visited.insert((usage_node, m.fq.clone())) {
                continue;
            }
            if is_opt_in_accepted(cx, usage_node, &m.fq) {
                continue;
            }
            // Judged in `finish`, where `lint.xml`'s `opt-in` option is known.
            let level = match m.level {
                OptInLevel::Error => ERROR_LEVEL,
                OptInLevel::Warning => WARNING_LEVEL,
            };
            out.fact(USAGE, usage_node, off, m.message.as_bytes(), m.fq.as_bytes(), b"", level);
        }
    }
}

fn push_unique_marker(out: &mut Vec<MarkerInfo>, m: MarkerInfo) {
    if !out.iter().any(|x| x.fq == m.fq) {
        out.push(m);
    }
}

fn default_opt_in_message(marker_fq: &str) -> String {
    format!(
        "This declaration is opt-in and its usage should be marked with `@{marker_fq}` or `@OptIn(markerClass = {marker_fq}.class)`"
    )
}

fn trim_indent(s: &str) -> String {
    let lines: Vec<&str> = s.lines().collect();
    if lines.len() <= 1 {
        return s.to_string();
    }
    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut trimmed: Vec<&str> = lines
        .iter()
        .map(|l| if l.len() >= min_indent { &l[min_indent..] } else { l.trim() })
        .collect();
    if trimmed.first().is_some_and(|l| l.is_empty()) {
        trimmed.remove(0);
    }
    if trimmed.last().is_some_and(|l| l.is_empty()) {
        trimmed.pop();
    }
    trimmed.join("\n")
}

/// Inspects an annotation class `ann_fq` to see if it is meta-annotated with
/// `androidx.annotation.RequiresOptIn` or `androidx.annotation.experimental.Experimental`.
fn compute_marker_info(cx: &mut Typed, ann_fq: &str) -> Option<MarkerInfo> {
    if ann_fq.starts_with("java.") || ann_fq.starts_with("kotlin.") || ann_fq.starts_with("android.") {
        return None;
    }
    let cls = cx.sem.class(ann_fq)?;
    let is_ann = match &cls {
        Cls::Proj(id) => cx.sem.w.decl(*id).kind == DeclKind::AnnotationClass,
        Cls::Lib(l) => l.kind == cp::ClassKind::AnnotationClass,
    };
    if !is_ann {
        return None;
    }
    let metas = own_class_annotations(cx, ann_fq);
    for meta in metas {
        if meta.fq.as_ref() != JAVA_REQUIRES_OPT_IN && meta.fq.as_ref() != JAVA_EXPERIMENTAL {
            continue;
        }
        let level_val = meta.values.iter().find(|(k, _)| &**k == "level").or_else(|| meta.values.iter().find(|(k, _)| &**k == "value")).map(|(_, v)| v);
        let level = match level_val {
            Some(AnnValue::Enum(_, entry)) if entry.as_ref() == "WARNING" => OptInLevel::Warning,
            Some(AnnValue::Expr(e)) if e.ends_with("WARNING") => OptInLevel::Warning,
            _ => OptInLevel::Error,
        };
        let msg_val = meta.values.iter().find(|(k, _)| &**k == "message").map(|(_, v)| v);
        let message = match msg_val {
            Some(AnnValue::Str(s)) if !s.trim().is_empty() => trim_indent(s),
            _ => default_opt_in_message(ann_fq),
        };
        let meta = if meta.fq.as_ref() == JAVA_REQUIRES_OPT_IN { JAVA_REQUIRES_OPT_IN } else { JAVA_EXPERIMENTAL };
        return Some(MarkerInfo { fq: ann_fq.to_string(), meta, level, message });
    }
    None
}

/// Direct annotations on class `fq` (project source or library).
fn own_class_annotations(cx: &mut Typed, fq: &str) -> Vec<Arc<Ann>> {
    match cx.sem.class(fq) {
        Some(Cls::Proj(id)) => cx.written_anns(id, |cx| decl_resolved_anns(cx, id)).to_vec(),
        Some(Cls::Lib(l)) => {
            if l.origin == cp::Origin::Builtin {
                return Vec::new();
            }
            cx.sem
                .w
                .cp
                .class_anns(fq)
                .map(|c| c.anns.iter().map(|a| Arc::new(a.clone())).collect())
                .unwrap_or_default()
        }
        None => Vec::new(),
    }
}

/// Resolves the annotations written directly on a project declaration `id` (without use-site target).
fn decl_resolved_anns(cx: &mut Typed, id: DeclId) -> Vec<Arc<Ann>> {
    let fs = &cx.sem.w.files[id.0 as usize];
    let decl_node = fs.decls[id.1 as usize].node;
    if !fs.src.contains(&b'@') {
        return Vec::new();
    }
    let ctx = cx.sem.decl_ctx(id, false);
    let mut out = Vec::new();
    let mut collect = |f: &KtFile, sem: &mut crate::sem::Sem| {
        if decl_node >= f.tree.len() {
            return;
        }
        for entry in f.annotations(decl_node) {
            if let Some(ann) = resolve_annotation_entry(f, entry, sem, &ctx) {
                out.push(Arc::new(ann));
            }
        }
    };
    if fs.file == cx.sem.fs.file {
        let f = cx.f;
        collect(f, cx.sem);
    } else {
        let mut ws = crate::kotlin::KtWorkspace::default();
        ws.parse(&fs.src);
        let other = KtFile::new("", &fs.src, &ws.lexed, &ws.tree);
        collect(&other, cx.sem);
    }
    out
}

fn resolve_annotation_entry(f: &KtFile, entry: u32, sem: &mut crate::sem::Sem, ctx: &crate::sem::Ctx) -> Option<Ann> {
    let tree = f.tree;
    let holder = match tree.parent_of(entry) {
        Some(p) if tree.k(p) == K::Annotation => p,
        _ => entry,
    };
    let text = f.text_str(holder);
    let has_target = text.strip_prefix('@').is_some_and(|t| {
        t.find(|c: char| !c.is_ascii_alphabetic()).is_some_and(|end| end > 0 && t[end..].trim_start().starts_with(':'))
    });
    if has_target {
        return None;
    }
    let tr = tree.child(entry, K::TypeReference)?;
    let raw_name = f.text_str(tr).split('<').next().unwrap_or("").trim();
    let t = sem.resolve_text(raw_name, ctx);
    let fq = ty::fq_of(&t)?;
    let mut values = Vec::new();
    if let Some(list) = tree.child(entry, K::ValueArgumentList) {
        for (i, a) in tree.children(list).filter(|&c| tree.k(c) == K::ValueArgument).enumerate() {
            let k: Box<str> = tree
                .child(a, K::ValueArgumentName)
                .map(|n| f.text_str(n).trim_matches('`').into())
                .unwrap_or_else(|| if i == 0 { "value".into() } else { format!("#{i}").into() });
            let v = match arg_expression(f, a) {
                Some(e) => {
                    let e = deparenthesize(f, e);
                    if tree.k(e) == K::StringTemplate {
                        match plain_string(f, e) {
                            Some(s) if !s.contains(&b'\\') => AnnValue::Str(String::from_utf8_lossy(s).into()),
                            _ => AnnValue::Expr(f.text_str(e).into()),
                        }
                    } else {
                        AnnValue::Expr(f.text_str(e).into())
                    }
                }
                None => AnnValue::Expr("".into()),
            };
            values.push((k, v));
        }
    }
    Some(Ann { fq: fq.into(), values, source: cp::AnnSource::Visible })
}

fn outer_class_fq(cx: &mut Typed, fq: &str) -> Option<String> {
    match cx.sem.class(fq)? {
        Cls::Proj(id) => {
            let fs = &cx.sem.w.files[id.0 as usize];
            let parent = fs.decls[id.1 as usize].parent;
            (parent != crate::sem::stub::NONE).then(|| fs.decls[parent as usize].fq.to_string())
        }
        Cls::Lib(_) => {
            let (before, last) = fq.rsplit_once('.')?;
            cx.sem
                .w
                .cp
                .class(before)
                .filter(|outer| outer.nested.iter().any(|n| &**n == last))
                .map(|_| before.to_string())
        }
    }
}

fn package_of_class(cx: &mut Typed, top_fq: &str) -> String {
    match cx.sem.class(top_fq) {
        Some(Cls::Proj(id)) => cx.sem.w.files[id.0 as usize].package.to_string(),
        _ => top_fq.rsplit_once('.').map_or("", |(p, _)| p).to_string(),
    }
}

/// Whether `usage_node` is inside an element (or file) that opts in to `marker_fq` via `@marker_fq`
/// itself, `@androidx.annotation.OptIn`, or `@androidx.annotation.experimental.UseExperimental`.
fn is_opt_in_accepted(cx: &mut Typed, usage_node: u32, marker_fq: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let mut cur = Some(usage_node);
    while let Some(n) = cur {
        let mut entries: Vec<u32> = Vec::new();
        match tree.k(n) {
            K::File => {
                if let Some(list) = tree.child(n, K::FileAnnotationList) {
                    entries.extend(tree.descendants(list).filter(|&d| tree.k(d) == K::AnnotationEntry));
                }
            }
            K::Annotated => {
                for c in tree.children(n) {
                    match tree.k(c) {
                        K::AnnotationEntry => entries.push(c),
                        K::Annotation => {
                            entries.extend(tree.children(c).filter(|&d| tree.k(d) == K::AnnotationEntry));
                        }
                        _ => {}
                    }
                }
            }
            _ => {
                entries.extend(f.annotations(n));
            }
        }
        for entry in entries {
            if annotation_accepts_marker(cx, entry, marker_fq) {
                return true;
            }
        }
        cur = tree.parent_of(n);
    }
    false
}

fn annotation_accepts_marker(cx: &mut Typed, entry: u32, marker_fq: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(tr) = tree.child(entry, K::TypeReference) else { return false };
    let ann_ty = cx.sem.type_of_ref(tr);
    let Some(ann_fq) = ty::fq_of(&ann_ty) else { return false };
    if ann_fq == marker_fq {
        return true;
    }
    if ann_fq != JAVA_OPT_IN && ann_fq != JAVA_USE_EXPERIMENTAL {
        return false;
    }
    let Some(list) = tree.child(entry, K::ValueArgumentList) else { return false };
    for a in tree.children(list).filter(|&c| tree.k(c) == K::ValueArgument) {
        if let Some(name) = tree.child(a, K::ValueArgumentName) {
            if f.text_str(name).trim_matches('`') != "markerClass" {
                continue;
            }
        }
        let Some(expr) = arg_expression(f, a) else { continue };
        if expr_mentions_marker_class(cx, entry, expr, marker_fq) {
            return true;
        }
    }
    false
}

fn expr_mentions_marker_class(cx: &mut Typed, at: u32, expr: u32, marker_fq: &str) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, expr);
    match tree.k(e) {
        K::ClassLiteral => {
            let Some(lhs) = tree.first_child(e) else { return false };
            let text = f.text_str(lhs).trim();
            let ctx = cx.sem.node_ctx(at);
            let t = cx.sem.resolve_text(text, &ctx);
            ty::fq_of(&t) == Some(marker_fq)
        }
        K::CollectionLiteral => tree.children(e).any(|c| expr_mentions_marker_class(cx, at, c, marker_fq)),
        K::Call => {
            // `arrayOf(Marker::class, ...)`
            value_args(f, e)
                .filter_map(|a| arg_expression(f, a))
                .any(|sub| expr_mentions_marker_class(cx, at, sub, marker_fq))
        }
        _ => false,
    }
}

/// Fast pre-check: whether any library or project file could possibly define or reference an
/// `@androidx.annotation.RequiresOptIn` / `@androidx.annotation.experimental.Experimental` marker.
fn any_possible_experimental_markers(cx: &mut Typed) -> bool {
    let lib = cx.sem.w.cp.annotated_names(&[JAVA_REQUIRES_OPT_IN, JAVA_EXPERIMENTAL]);
    if !lib.complete || !lib.names.is_empty() {
        return true;
    }
    cx.sem.w.files.iter().any(|f| {
        cp::contains(&f.src, b"RequiresOptIn") || cp::contains(&f.src, b"Experimental")
    })
}

fn check_experimental_usages(cx: &mut Typed, out: &mut Sink) {
    if !any_possible_experimental_markers(cx) {
        return;
    }
    let f = cx.f;
    let tree = f.tree;
    let mut checker = OptInChecker::new();

    for n in 0..tree.len() {
        match tree.k(n) {
            K::Call => check_call_opt_in(cx, &mut checker, n, out),
            K::SuperTypeCallEntry => check_supertype_ctor_opt_in(cx, &mut checker, n, out),
            K::TypeReference => check_type_ref_opt_in(cx, &mut checker, n, out),
            K::Property => check_inferred_property_opt_in(cx, &mut checker, n, out),
            K::NameRef => check_field_ref_opt_in(cx, &mut checker, n, out),
            K::Binary => check_assignment_opt_in(cx, &mut checker, n, out),
            K::Fun => check_override_opt_in(cx, &mut checker, n, out),
            K::Lambda => check_sam_lambda_opt_in(cx, &mut checker, n, out),
            _ => {}
        }
    }
}

fn method_markers(cx: &mut Typed, checker: &mut OptInChecker, sig: &Sig, inherited: bool) -> Vec<MarkerInfo> {
    let mut out = Vec::new();
    let anns = if inherited {
        cx.inherited_method_anns(sig).unwrap_or_default()
    } else {
        cx.own_method_anns(sig).unwrap_or_default()
    };
    for a in anns {
        if let Some(m) = checker.marker_info(cx, &a.fq) {
            push_unique_marker(&mut out, m);
        }
    }
    if sig.member {
        for m in checker.class_and_enclosing_markers(cx, &sig.owner) {
            push_unique_marker(&mut out, m);
        }
    } else {
        for a in cx.sem.w.cp.package_anns(&sig.owner).iter() {
            if let Some(m) = checker.marker_info(cx, &a.fq) {
                push_unique_marker(&mut out, m);
            }
        }
    }
    out
}

/// Of the markers a declaration `required` (`isExperimentalityRequired`), those lint reports
/// for a reference to it: `AnnotationHandler` visits, per opt-in annotation, only the nearest
/// marker in `getMemberAnnotations` order (`context`), so a marker on an overridden method hides
/// its class's. Empty where that order is not known.
fn nearest_required(cx: &mut Typed, checker: &mut OptInChecker, context: Option<&Context>, required: Vec<MarkerInfo>) -> Vec<MarkerInfo> {
    if required.is_empty() {
        return required;
    }
    let Some(context) = context else { return Vec::new() };
    let mut nearest: Vec<MarkerInfo> = Vec::new();
    let mut ambiguous: Vec<&'static str> = Vec::new();
    for (_, plain, anns) in context.groups() {
        // A Kotlin file's annotations are matched by name alone, never through their own.
        if plain {
            continue;
        }
        let mut here: Vec<(MarkerInfo, bool)> = Vec::new();
        for (a, inherited) in anns {
            if let Some(m) = checker.marker_info(cx, &a.fq) {
                here.push((m, *inherited));
            }
        }
        for (i, (m, inherited)) in here.iter().enumerate() {
            if nearest.iter().any(|x| x.meta == m.meta) || ambiguous.contains(&m.meta) {
                continue;
            }
            // Markers inherited from different supertypes at one level: lint's order among them
            // is not modelled.
            if *inherited && here[i + 1..].iter().any(|(o, oi)| *oi && o.meta == m.meta && o.fq != m.fq) {
                ambiguous.push(m.meta);
                continue;
            }
            nearest.push(m.clone());
        }
    }
    required.into_iter().filter(|m| nearest.iter().any(|x| x.fq == m.fq) && !ambiguous.contains(&m.meta)).collect()
}

/// The markers lint reports for a call of `callee`.
fn callee_markers(cx: &mut Typed, checker: &mut OptInChecker, callee: &Callee) -> Vec<MarkerInfo> {
    let required = method_markers(cx, checker, &callee.sig, false);
    if required.is_empty() {
        return required;
    }
    let context = cx.context(callee);
    nearest_required(cx, checker, context.as_deref(), required)
}

/// The markers lint reports for `call`: those of every declaration it can mean.
fn call_markers(cx: &mut Typed, checker: &mut OptInChecker, call: u32) -> Vec<MarkerInfo> {
    let Ok(callees) = cx.callees(call) else { return Vec::new() };
    let Some((first, rest)) = callees.split_first() else { return Vec::new() };
    let first = callee_markers(cx, checker, first);
    if first.is_empty() || rest.is_empty() {
        return first;
    }
    let rest: Vec<Vec<MarkerInfo>> = rest.iter().map(|c| callee_markers(cx, checker, c)).collect();
    first.into_iter().filter(|m| rest.iter().all(|r| r.iter().any(|x| x.fq == m.fq))).collect()
}

fn check_call_opt_in(cx: &mut Typed, checker: &mut OptInChecker, call: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(callee_node) = f.tree.first_child(call) else { return };
    let markers = call_markers(cx, checker, call);
    if !markers.is_empty() {
        checker.report_if_unaccepted(cx, call, f.span(callee_node).0, &markers, out);
    }
}

fn check_supertype_ctor_opt_in(cx: &mut Typed, checker: &mut OptInChecker, entry: u32, out: &mut Sink) {
    let f = cx.f;
    let Some(tr) = f.tree.child(entry, K::TypeReference) else { return };
    let t = cx.sem.type_of_ref(tr);
    let Some(fq) = ty::fq_of(&t) else { return };
    let markers = checker.class_and_enclosing_markers(cx, fq);
    if !markers.is_empty() {
        // Use `entry` as the distinct usage key (separate from `tr` checked in `check_type_ref_opt_in`)
        // to match lint reporting both the supertype reference and super-constructor call at `tr`.
        checker.report_if_unaccepted(cx, entry, f.span(tr).0, &markers, out);
    }
}

fn check_type_ref_opt_in(cx: &mut Typed, checker: &mut OptInChecker, tr: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    // Skip `@Marker` annotations and nested type references inside annotations / imports.
    if let Some(p) = tree.parent_of(tr) {
        if matches!(tree.k(p), K::AnnotationEntry | K::ImportDirective | K::PackageDirective) {
            return;
        }
    }
    if tree.ancestor(tr, &[K::AnnotationEntry, K::ImportDirective, K::PackageDirective]).is_some() {
        return;
    }
    let t = cx.sem.type_of_ref(tr);
    let Some(fq) = ty::fq_of(&t) else { return };
    let markers = checker.class_and_enclosing_markers(cx, fq);
    if !markers.is_empty() {
        checker.report_if_unaccepted(cx, tr, f.span(tr).0, &markers, out);
    }
}

fn check_inferred_property_opt_in(cx: &mut Typed, checker: &mut OptInChecker, prop: u32, out: &mut Sink) {
    let f = cx.f;
    // If the property has a written type, `check_type_ref_opt_in` already reports on that type reference.
    if declared_type(f, prop).is_some() {
        return;
    }
    let Some(init) = initializer(f, prop) else { return };
    let Some(name_node) = f.name_node(prop) else { return };
    let t = cx.sem.type_of(init);
    let Some(fq) = ty::fq_of(&t) else { return };
    let markers = checker.class_and_enclosing_markers(cx, fq);
    if !markers.is_empty() {
        checker.report_if_unaccepted(cx, prop, f.span(name_node).0, &markers, out);
    }
}

/// The assignment `name_ref` is the target of (`x = v`, `r.x = v`), if any.
fn assigned_by(f: &KtFile, name_ref: u32) -> Option<u32> {
    let tree = f.tree;
    let mut target = name_ref;
    if let Some(q) = tree.parent_of(name_ref).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(name_ref)) {
        target = q;
    }
    let b = tree.parent_of(target).filter(|&b| tree.k(b) == K::Binary && tree.first_child(b) == Some(target))?;
    crate::sem::solve::is_assignment(f.op_kind(b)).then_some(b)
}

/// The markers lint reports for the name `name_ref` read as a value: a Java getter called
/// through Kotlin's synthetic property (`player.videoFormat`), or a Java field.
fn name_markers(cx: &mut Typed, checker: &mut OptInChecker, name_ref: u32) -> Vec<MarkerInfo> {
    let f = cx.f;
    let tree = f.tree;
    let parent_q = tree.parent_of(name_ref).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(name_ref));
    if parent_q.is_some() {
        if let Some(getter) = cx.getter(name_ref) {
            return callee_markers(cx, checker, &getter);
        }
    }
    // A Java field: (its class, its name).
    let field: Option<(Box<str>, Box<str>)> = if let Some(q) = parent_q {
        let Some((recv, _)) = qualified_parts(f, q) else { return Vec::new() };
        let prop_name = f.text_str(name_ref).trim_matches('`');
        match cx.sem.qualifier(recv) {
            // A static field through its class: `C.DATA_TYPE_MEDIA`.
            crate::sem::infer::Qual::Class(owner) => {
                let is_static_field = cx.sem.w.cp.class(&owner).is_some_and(|c| {
                    c.members.iter().any(|m| m.kind == cp::CallableKind::JavaField && &*m.name == prop_name && m.flags & cp::callable_flags::STATIC != 0)
                });
                if !is_static_field {
                    return Vec::new();
                }
                Some((owner, prop_name.into()))
            }
            crate::sem::infer::Qual::Value => {
                let recv_ty = cx.sem.type_of(recv);
                let (mems, complete) = cx.sem.members(&recv_ty, prop_name);
                if !complete || mems.len() != 1 || mems[0].sig.kind != SigKind::Prop {
                    return Vec::new();
                }
                let sig = &mems[0].sig;
                (sig.decl.is_none() && sig.member).then(|| (sig.owner.clone(), sig.name.clone()))
            }
            _ => return Vec::new(),
        }
    } else {
        match cx.sem.resolve_value(name_ref, f.text(name_ref)) {
            Val::Member(m) if m.sig.kind == SigKind::Prop && m.sig.decl.is_none() && m.sig.member => Some((m.sig.owner.clone(), m.sig.name.clone())),
            Val::Unknown(_) if assigned_by(f, name_ref).is_none() => {
                // A Java getter through an implicit receiver (`with(player) { videoFormat }`).
                return match cx.sem.implicit_java_accessor(name_ref, false) {
                    Some(c) => callee_markers(cx, checker, &Callee { sig: c.sig, env: c.env }),
                    None => Vec::new(),
                };
            }
            _ => None,
        }
    };
    // lint 9.6 (K2 UAST) reports no reference to a project Kotlin property, `@JvmField` or
    // private backing field included (lint 8.9 reported those two); only library Java fields.
    let Some((owner, name)) = field else { return Vec::new() };
    let Some(class) = cx.sem.w.cp.class(&owner) else { return Vec::new() };
    let Some(idx) = class.members.iter().position(|m| m.kind == cp::CallableKind::JavaField && m.name == name) else {
        return Vec::new();
    };
    let own: Vec<Arc<Ann>> = cx
        .sem
        .w
        .cp
        .class_anns(&owner)
        .and_then(|c| c.members.get(idx).cloned().flatten())
        .map(|anns| anns.anns.iter().map(|a| Arc::new(a.clone())).collect())
        .unwrap_or_default();
    let mut required = Vec::new();
    for a in &own {
        if let Some(m) = checker.marker_info(cx, &a.fq) {
            push_unique_marker(&mut required, m);
        }
    }
    for m in checker.class_and_enclosing_markers(cx, &owner) {
        push_unique_marker(&mut required, m);
    }
    if required.is_empty() {
        return required;
    }
    let context = cx.field_context(&owner, own);
    nearest_required(cx, checker, context.as_ref(), required)
}

fn check_field_ref_opt_in(cx: &mut Typed, checker: &mut OptInChecker, name_ref: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if let Some(p) = tree.parent_of(name_ref) {
        match tree.k(p) {
            K::Call if tree.first_child(p) == Some(name_ref) => return,
            K::UserType | K::ValueArgumentName | K::LabelQualifier | K::ImportDirective | K::PackageDirective | K::ClassLiteral => return,
            _ => {}
        }
    }
    if tree.ancestor(name_ref, &[K::AnnotationEntry, K::ImportDirective, K::PackageDirective, K::TypeReference]).is_some() {
        return;
    }
    let markers = if let Some(b) = assigned_by(f, name_ref) {
        // An assignment to a Java synthetic property calls its setter; a compound one (`+=`)
        // calls both accessors, which is left alone.
        if f.op_kind(b) != T::Eq {
            return;
        }
        let setter = match tree.parent_of(name_ref).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified)) {
            Some(q) => match qualified_parts(f, q) {
                Some((recv, _)) => cx.sem.java_setter(recv, name_ref).ok().flatten(),
                None => None,
            },
            None => cx.sem.implicit_java_accessor(name_ref, true),
        };
        match setter {
            Some(c) => callee_markers(cx, checker, &Callee { sig: c.sig, env: c.env }),
            None => return,
        }
    } else {
        name_markers(cx, checker, name_ref)
    };
    if !markers.is_empty() {
        checker.report_if_unaccepted(cx, name_ref, f.span(name_ref).0, &markers, out);
    }
}

/// `AnnotationHandler.visitBinaryExpression`: an assignment whose value is a reference to a
/// marked declaration (a call, a Java getter or field) is reported again at its target
/// (`ASSIGNMENT_LHS`), local variables included.
fn check_assignment_opt_in(cx: &mut Typed, checker: &mut OptInChecker, b: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if !crate::sem::solve::is_assignment(f.op_kind(b)) {
        return;
    }
    let (Some(lhs), Some(rhs)) = (tree.first_child(b), tree.last_child(b)) else { return };
    if lhs == rhs {
        return;
    }
    let sel = match tree.k(rhs) {
        K::DotQualified | K::SafeQualified => match tree.last_child(rhs) {
            Some(s) => s,
            None => return,
        },
        _ => rhs,
    };
    let markers = match tree.k(sel) {
        K::Call => call_markers(cx, checker, sel),
        K::NameRef => name_markers(cx, checker, sel),
        _ => return,
    };
    if !markers.is_empty() {
        checker.report_if_unaccepted(cx, b, f.span(lhs).0, &markers, out);
    }
}

fn check_override_opt_in(cx: &mut Typed, checker: &mut OptInChecker, fun_node: u32, out: &mut Sink) {
    let f = cx.f;
    if !is_override(f, fun_node) {
        return;
    }
    let Some(name_node) = f.name_node(fun_node) else { return };
    let Some(supers) = cx.direct_overridden_of_fun(fun_node) else { return };
    let mut markers = Vec::new();
    for sup in supers {
        for m in method_markers(cx, checker, &sup, true) {
            push_unique_marker(&mut markers, m);
        }
    }
    if !markers.is_empty() {
        checker.report_if_unaccepted(cx, fun_node, f.span(name_node).0, &markers, out);
    }
}

fn sam_interface_for_lambda(cx: &mut Typed, lambda: u32) -> Option<String> {
    let f = cx.f;
    let tree = f.tree;
    let mut e = lambda;
    let mut p = tree.parent_of(e)?;
    while matches!(tree.k(p), K::Labeled | K::Parenthesized | K::Annotated) {
        e = p;
        p = tree.parent_of(p)?;
    }
    match tree.k(p) {
        K::LambdaArgument | K::ValueArgument => {
            let call = if tree.k(p) == K::LambdaArgument {
                tree.parent_of(p)?
            } else {
                tree.parent_of(tree.parent_of(p)?)?
            };
            if tree.k(call) != K::Call {
                return None;
            }
            let arg = if tree.k(p) == K::LambdaArgument {
                tree.first_child(p)?
            } else {
                arg_expression(f, p)?
            };
            let callees = cx.callees(call).ok()?;
            if callees.len() != 1 {
                return None;
            }
            let c = &callees[0];
            if c.sig.kind == SigKind::Ctor {
                Some(c.sig.owner.to_string())
            } else {
                let args = cx.arguments(call, c)?;
                let (_, idx) = args.iter().find(|(x, _)| *x == arg)?;
                let pt = subst(&c.sig.params.get(*idx)?.ty, &c.env);
                ty::fq_of(&pt).map(str::to_string)
            }
        }
        K::Property => {
            let tr = declared_type(f, p)?;
            if initializer(f, p) != Some(e) {
                return None;
            }
            let t = cx.sem.type_of_ref(tr);
            ty::fq_of(&t).map(str::to_string)
        }
        _ => None,
    }
}

fn check_sam_lambda_opt_in(cx: &mut Typed, checker: &mut OptInChecker, lambda: u32, out: &mut Sink) {
    let Some(fq) = sam_interface_for_lambda(cx, lambda) else { return };
    if fq.starts_with("kotlin.Function") || fq.starts_with("kotlin.coroutines.") {
        return;
    }
    let Some(sam) = single_abstract_method(cx, &fq) else { return };
    let markers = method_markers(cx, checker, &sam, true);
    if !markers.is_empty() {
        checker.report_if_unaccepted(cx, lambda, cx.f.span(lambda).0, &markers, out);
    }
}

fn single_abstract_method(cx: &mut Typed, iface_fq: &str) -> Option<Arc<Sig>> {
    match cx.sem.class(iface_fq)? {
        Cls::Proj(id) => {
            let d = cx.sem.w.decl(id);
            if d.kind != DeclKind::Interface {
                return None;
            }
            let fs = &cx.sem.w.files[id.0 as usize];
            let funs: Vec<u32> = d
                .children
                .iter()
                .copied()
                .filter(|&k| fs.decls[k as usize].kind == DeclKind::Fun)
                .collect();
            if funs.len() == 1 && d.flags & flag::FUN_INTERFACE != 0 {
                Some(cx.sem.proj_sig((id.0, funs[0])))
            } else {
                None
            }
        }
        Cls::Lib(l) => {
            if l.kind != cp::ClassKind::Interface {
                return None;
            }
            let mut abstract_funs = l.members.iter().filter(|m| {
                m.kind == cp::CallableKind::Fun
                    && m.flags & cp::callable_flags::ABSTRACT != 0
                    && m.flags & cp::callable_flags::STATIC == 0
                    && !matches!(&*m.name, "equals" | "hashCode" | "toString")
            });
            let (Some(one), None) = (abstract_funs.next(), abstract_funs.next()) else {
                return None;
            };
            let t = cx.sem.self_type(iface_fq);
            let (mems, _) = cx.sem.members(&t, &one.name);
            mems.into_iter().find(|m| m.sig.owner.as_ref() == iface_fq && m.sig.params.len() == one.params.len()).map(|m| m.sig)
        }
    }
}
