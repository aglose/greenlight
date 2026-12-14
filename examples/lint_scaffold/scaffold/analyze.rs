//! From parsed sources to the inventory: issues, registries, detectors and their callbacks.

use super::eval::{supertypes, Evaluator, Value};
use super::model::*;
use super::source::Inputs;
use super::text::{one_line, snake};
use greenlight::kotlin::{KtFile, Soft, K};
use greenlight::rules::psi;
use std::collections::{BTreeMap, BTreeSet};

/// Scan the sources.
pub fn analyze(inputs: &Inputs) -> Model {
    let mut ev = Evaluator::new(&inputs.kotlin);
    let mut diags: Vec<Diag> = Vec::new();

    for sf in &inputs.kotlin {
        if sf.ws.syntax_errors > 0 {
            diags.push(Diag {
                kind: DiagKind::Note,
                loc: Loc { file: sf.path.clone(), line: 1, col: 1 },
                subject: sf.path.clone(),
                message: format!("parsed with {} syntax error(s): what follows from this file may be incomplete", sf.ws.syntax_errors),
                text: String::new(),
                blocks: false,
            });
        }
    }
    for s in &inputs.skipped {
        diags.push(Diag {
            kind: DiagKind::Unsupported,
            loc: Loc { file: s.path.clone(), line: 1, col: 1 },
            subject: s.path.clone(),
            message: format!("{}: greenlight does not parse Java or Groovy; the file was not read (port it by hand, or leave the detector to Android Lint)", s.what),
            text: String::new(),
            blocks: false,
        });
    }

    // Every `val X = Issue.create(…)` in the sources.
    struct Decl {
        fi: usize,
        call: u32,
        prop: Option<u32>,
        /// First place a registry lists it: (registry sequence, position).
        registered_at: Option<(usize, usize)>,
        registered: Vec<Loc>,
    }
    let mut decls: Vec<Decl> = Vec::new();
    let mut by_prop: BTreeMap<(usize, u32), usize> = BTreeMap::new();
    let mut by_call: BTreeMap<(usize, u32), usize> = BTreeMap::new();
    for (fi, sf) in inputs.kotlin.iter().enumerate() {
        let f = sf.file();
        for n in 0..f.tree.len() {
            if f.tree.k(n) != K::Property || psi::is_local(&f, n) {
                continue;
            }
            let Some(init) = psi::initializer(&f, n) else { continue };
            if let Some(call) = issue_create_call(&ev, fi, init) {
                by_prop.insert((fi, n), decls.len());
                by_call.insert((fi, call), decls.len());
                decls.push(Decl { fi, call, prop: Some(n), registered_at: None, registered: Vec::new() });
            }
        }
    }

    // Registries.
    struct Reg {
        name: String,
        loc: Loc,
        entries: Vec<Result<usize, Unresolved>>,
    }
    let mut regs: Vec<Reg> = Vec::new();
    for (fi, sf) in inputs.kotlin.iter().enumerate() {
        let f = sf.file();
        for n in 0..f.tree.len() {
            if f.tree.k(n) != K::Class || !supertypes(&f, n).iter().any(|s| s.name == "IssueRegistry") {
                continue;
            }
            let name = f.name(n).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            let seq = regs.len();
            let mut reg = Reg { name: name.clone(), loc: ev.loc(fi, n), entries: Vec::new() };
            let issues_prop = f.tree.child(n, K::ClassBody).and_then(|b| f.tree.children(b).find(|&c| f.tree.k(c) == K::Property && f.name(c) == Some(b"issues")));
            match issues_prop {
                None => diags.push(note(&ev, fi, n, &name, "registry has no `issues` property in this class (it may be inherited or built elsewhere)")),
                Some(p) => match ev.property_expr(fi, p) {
                    Err(why) => diags.push(unresolved_diag(&name, ev.unres(fi, p, format!("registry `issues`: {why}")))),
                    Ok(e) => {
                        let e = psi::deparenthesize(&f, e);
                        let is_list = f.tree.k(e) == K::Call && psi::callee_name(&f, e).is_some_and(|c| matches!(c, b"listOf" | b"arrayListOf" | b"mutableListOf" | b"setOf" | b"arrayOf"));
                        if !is_list {
                            diags.push(unresolved_diag(&name, ev.unres(fi, e, "registry `issues` is not a plain `listOf(…)` of issues")));
                        } else {
                            for (pos, a) in psi::value_args(&f, e).enumerate() {
                                let Some(x) = psi::arg_expression(&f, a) else { continue };
                                let x = psi::deparenthesize(&f, x);
                                let entry_loc = ev.loc(fi, x);
                                let found: Result<usize, Unresolved> = if f.text(a).starts_with(b"*") || psi::is_named_arg(&f, a) {
                                    Err(ev.unres(fi, x, "registry entry is spread or named: not a plain reference"))
                                } else if let Some(call) = issue_create_call(&ev, fi, x) {
                                    Ok(*by_call.entry((fi, call)).or_insert_with(|| {
                                        decls.push(Decl { fi, call, prop: None, registered_at: None, registered: Vec::new() });
                                        decls.len() - 1
                                    }))
                                } else if let Some(segs) = ev.path(fi, x) {
                                    match ev.resolve_prop(fi, x, &segs) {
                                        Ok(key) => by_prop.get(&key).copied().ok_or_else(|| ev.unres(fi, x, "declared, but not as a literal `Issue.create(…)` call: its metadata is not read")),
                                        Err(why) => {
                                            let class = if segs.len() > 1 { Some(segs[segs.len() - 2].name.as_str()) } else { None };
                                            let java = class.and_then(|c| inputs.skipped.iter().find(|s| s.what == "Java source" && s.path.rsplit('/').next() == Some(&format!("{c}.java")))).map(|s| format!(" (`{}` is Java, which is not read)", s.path));
                                            Err(ev.unres(fi, x, format!("{why}{}", java.unwrap_or_default())))
                                        }
                                    }
                                } else {
                                    Err(ev.unres(fi, x, "registry entry is not a reference to an issue or an `Issue.create(…)` call"))
                                };
                                if let Ok(d) = &found {
                                    let d = *d;
                                    decls[d].registered.push(entry_loc);
                                    decls[d].registered_at.get_or_insert((seq, pos));
                                }
                                reg.entries.push(found);
                            }
                        }
                    }
                },
            }
            regs.push(reg);
        }
    }
    if regs.is_empty() {
        diags.push(Diag {
            kind: DiagKind::Note,
            loc: Loc { file: inputs.kotlin[0].path.clone(), line: 1, col: 1 },
            subject: "registry".into(),
            message: "no class extending `IssueRegistry` in the given sources: every `Issue.create` found is listed as not registered".into(),
            text: String::new(),
            blocks: false,
        });
    }

    // Issue order: as the registries list them, then the rest in source order.
    let mut order: Vec<usize> = (0..decls.len()).collect();
    order.sort_by_key(|&d| (decls[d].registered_at.unwrap_or((usize::MAX, 0)), decls[d].fi, decls[d].call));
    let mut new_index = vec![0usize; decls.len()];
    for (new, &old) in order.iter().enumerate() {
        new_index[old] = new;
    }

    let mut issues: Vec<IssueInfo> = Vec::new();
    for &d in &order {
        let decl = &decls[d];
        let mut info = read_issue(&mut ev, decl.fi, decl.call, decl.prop);
        info.registered = decl.registered.clone();
        issues.push(info);
    }
    let registries: Vec<RegistryInfo> = regs
        .into_iter()
        .map(|r| RegistryInfo { name: r.name, loc: r.loc, entries: r.entries.into_iter().map(|e| e.map(|d| new_index[d])).collect() })
        .collect();
    for r in &registries {
        for e in r.entries.iter().filter_map(|e| e.as_ref().err()) {
            diags.push(unresolved_diag(&r.name, e.clone()));
        }
    }

    // Detectors, in the order their first issue comes.
    let mut detectors: Vec<DetectorInfo> = Vec::new();
    let mut detector_of: BTreeMap<(String, usize, u32), usize> = BTreeMap::new();
    for (ii, issue) in issues.iter_mut().enumerate() {
        let Ok(imp) = &issue.implementation else { continue };
        let class = imp.class.clone();
        let key = match imp.class_target.clone() {
            Ok((cfi, cn)) => {
                if let Some(&di) = detector_of.get(&(class.clone(), cfi, cn)) {
                    detectors[di].issues.push(ii);
                    issue.detector = Some(di);
                    continue;
                }
                Some((cfi, cn))
            }
            Err(why) => {
                let java = inputs.skipped.iter().find(|s| s.what == "Java source" && s.path.rsplit('/').next() == Some(&format!("{class}.java"))).map(|s| format!(" (`{}` is Java, which is not read)", s.path));
                diags.push(Diag {
                    kind: DiagKind::Unsupported,
                    loc: issue.loc.clone(),
                    subject: issue_subject(issue),
                    message: format!("detector class: {why}{}; no Rust is written for this issue", java.unwrap_or_default()),
                    text: format!("Implementation({class}::class.java, …)"),
                    blocks: true,
                });
                None
            }
        };
        if let Some((cfi, cn)) = key {
            let mut det = read_detector(&mut ev, inputs, cfi, cn);
            det.issues.push(ii);
            let di = detectors.len();
            detector_of.insert((class, cfi, cn), di);
            issue.detector = Some(di);
            detectors.push(det);
        }
    }

    // Whether lint visits the manifest for an attribute detector, from its issues' scopes.
    for det in detectors.iter_mut() {
        if det.attribute.is_some() {
            let m = manifest_scope(&issues, det);
            if let Some(a) = det.attribute.as_mut() {
                a.manifest = m;
            }
        }
    }

    // Names: statics per detector, starter files across detectors.
    let mut used_files: BTreeSet<String> = BTreeSet::new();
    for det in detectors.iter_mut() {
        let mut used: BTreeSet<String> = BTreeSet::new();
        used.insert("ISSUES".into());
        used.insert(det.name.clone());
        for &ii in &det.issues {
            let base = issues[ii].static_name.clone();
            let mut name = base.clone();
            let mut k = 2;
            while !used.insert(name.clone()) {
                name = format!("{base}_{k}");
                k += 1;
            }
            issues[ii].static_name = name;
        }
        if !det.blocked() {
            let base = snake(&det.name);
            let mut file = format!("{base}.rs");
            let mut k = 2;
            while !used_files.insert(file.clone()) {
                file = format!("{base}_{k}.rs");
                k += 1;
            }
            det.rust_file = Some(file);
        }
    }
    // Issues without a detector keep distinct names too (not that anything uses them).

    // Diagnostics from fields and detectors.
    for issue in &issues {
        let subject = issue_subject(issue);
        let mut fails: Vec<(&'static str, &Unresolved)> = Vec::new();
        fn check<'u>(fails: &mut Vec<(&'static str, &'u Unresolved)>, name: &'static str, u: Option<&'u Unresolved>) {
            if let Some(u) = u {
                fails.push((name, u));
            }
        }
        check(&mut fails, "id", issue.id.as_ref().err());
        check(&mut fails, "briefDescription", issue.brief.as_ref().err());
        check(&mut fails, "explanation", issue.explanation.as_ref().err());
        check(&mut fails, "category", issue.category.as_ref().err());
        check(&mut fails, "priority", issue.priority.as_ref().err());
        check(&mut fails, "severity", issue.severity.as_ref().err());
        check(&mut fails, "enabledByDefault", issue.enabled_by_default.as_ref().err());
        check(&mut fails, "implementation", issue.implementation.as_ref().err());
        if let Ok(imp) = &issue.implementation {
            for s in &imp.scopes {
                check(&mut fails, "scope", s.as_ref().err());
            }
        }
        for (name, u) in fails {
            let mut u = u.clone();
            u.reason = format!("{name}: {}", u.reason);
            diags.push(unresolved_diag(&subject, u));
        }
        if let Ok(imp) = &issue.implementation {
            for s in &imp.scopes {
                match s {
                    Err(_) => {}
                    Ok(names) => {
                        for n in names.iter().filter(|n| !SCOPES_SCANNED.contains(&n.as_str())) {
                            diags.push(Diag {
                                kind: DiagKind::Note,
                                loc: issue.loc.clone(),
                                subject: subject.clone(),
                                message: format!("scope `Scope.{n}` is not one greenlight scans as such (class files, TOML and other files are out of scope)"),
                                text: String::new(),
                                blocks: false,
                            });
                        }
                    }
                }
            }
        }
        for (name, value) in &issue.defaulted {
            diags.push(Diag {
                kind: DiagKind::Note,
                loc: issue.loc.clone(),
                subject: subject.clone(),
                message: format!("argument `{name}` is not written in the source: lint's `Issue.create` overload defaults it to `{value}`, which the starter carries"),
                text: String::new(),
                blocks: false,
            });
        }
        for a in &issue.ignored_args {
            diags.push(Diag {
                kind: DiagKind::Note,
                loc: issue.loc.clone(),
                subject: subject.clone(),
                message: format!("argument `{a}` of `Issue.create` has no place in greenlight's `Issue` and is not carried"),
                text: String::new(),
                blocks: false,
            });
        }
    }
    let mut referenced_detector_names: BTreeSet<String> = BTreeSet::new();
    for det in &detectors {
        referenced_detector_names.insert(det.name.clone());
        diags.extend(det.diags.iter().cloned());
        if let Some(m) = &det.method {
            if let Err(u) = &m.names {
                diags.push(unresolved_diag(&det.name, Unresolved { reason: format!("getApplicableMethodNames: {}", u.reason), ..u.clone() }));
            }
        }
        if let Some(uast) = &det.uast {
            if let Err(u) = &uast.types {
                diags.push(unresolved_diag(&det.name, Unresolved { reason: format!("getApplicableUastTypes: {}", u.reason), ..u.clone() }));
            }
        }
        if let Some(a) = &det.attribute {
            if let Err(u) = &a.attributes {
                diags.push(unresolved_diag(&det.name, Unresolved { reason: format!("getApplicableAttributes: {}", u.reason), ..u.clone() }));
            }
            if let Err(u) = &a.manifest {
                diags.push(unresolved_diag(&det.name, Unresolved { reason: format!("manifest scope: {}", u.reason), ..u.clone() }));
            }
            // A manifest-only scope never reaches resource folders, so an `appliesTo` that is not read does not matter.
            if let (Some(Err(u)), false) = (&a.applies_to, a.manifest == Ok(ManifestScope::Only)) {
                diags.push(unresolved_diag(&det.name, Unresolved { reason: format!("appliesTo: {}", u.reason), ..u.clone() }));
            }
            if a.applies_to.is_none() && a.manifest != Ok(ManifestScope::Only) && det.base != Some(Base::Layout) {
                let why = match det.base {
                    Some(Base::ResourceXml) => "lint's `ResourceXmlDetector.appliesTo` accepts every resource folder type except `raw` (lint-api 32.5.3), and greenlight's default also takes `raw` files",
                    _ => "lint's `Detector.appliesTo` accepts every resource folder type (lint-api 32.5.3), and greenlight's default is every resource file but the manifest",
                };
                diags.push(Diag {
                    kind: DiagKind::Note,
                    loc: det.loc.clone(),
                    subject: det.name.clone(),
                    message: format!("`appliesTo` is not overridden: the starter relies on a default that is a guess to REVIEW: {why}"),
                    text: String::new(),
                    blocks: false,
                });
            }
        }
        for cb in &det.callbacks {
            match &cb.status {
                CallbackStatus::Handled => {}
                CallbackStatus::NotScaffolded(why) | CallbackStatus::Unsupported(why) => {
                    // Reported once, as a blocker; nothing more to add here.
                    let _ = why;
                }
            }
        }
    }
    // Detector classes nothing refers to.
    for (fi, sf) in inputs.kotlin.iter().enumerate() {
        let f = sf.file();
        for n in 0..f.tree.len() {
            if f.tree.k(n) != K::Class {
                continue;
            }
            let Some(name) = f.name(n).map(|b| String::from_utf8_lossy(b).into_owned()) else { continue };
            let is_detector = supertypes(&f, n).iter().any(|s| matches!(s.name.as_str(), "Detector" | "ResourceXmlDetector" | "LayoutDetector"));
            if is_detector && !referenced_detector_names.contains(&name) {
                diags.push(note(&ev, fi, n, &name, "detector class that no `Issue.create(…, Implementation(…))` in the given sources names: nothing is written for it"));
            }
        }
    }
    tidy(&mut diags);

    Model {
        kotlin_files: inputs.kotlin.iter().map(|s| s.path.clone()).collect(),
        skipped: inputs.skipped.iter().map(|s| (s.path.clone(), s.what)).collect(),
        registries,
        issues,
        detectors,
        diags,
    }
}

/// Whether a `Scope` constant, or one of lint's named sets, includes the manifest: `None` for one
/// the scaffold does not know. The sets are those of lint-api's `Scope.kt` (32.5.3, read from the jar).
fn includes_manifest(name: &str) -> Option<bool> {
    match name {
        "MANIFEST" | "MANIFEST_SCOPE" | "MANIFEST_AND_RESOURCE_SCOPE" | "ALL" => Some(true),
        "RESOURCE_FILE" | "BINARY_RESOURCE_FILE" | "RESOURCE_FOLDER" | "ALL_RESOURCE_FILES" | "JAVA_FILE" | "ALL_JAVA_FILES" | "CLASS_FILE" | "ALL_CLASS_FILES" | "PROGUARD_FILE" | "JAVA_LIBRARIES" | "GRADLE_FILE" | "PROPERTY_FILE" | "TOML_FILE" | "TEST_SOURCES" | "OTHER"
        | "RESOURCE_FILE_SCOPE" | "RESOURCE_FOLDER_SCOPE" | "ALL_RESOURCES_SCOPE" | "JAVA_FILE_SCOPE" | "CLASS_FILE_SCOPE" | "GRADLE_SCOPE" | "TOML_SCOPE" | "GRADLE_AND_TOML_SCOPE" | "OTHER_SCOPE" | "PROGUARD_SCOPE" | "PROPERTY_SCOPE" | "JAVA_AND_RESOURCE_FILES"
        | "CLASS_AND_ALL_RESOURCE_FILES" | "ALL_CLASSES_AND_LIBRARIES" | "JAVA_LIBRARY_SCOPE" | "BINARY_RESOURCE_FILE_SCOPE" => Some(false),
        _ => None,
    }
}

/// Whether lint visits the manifest for a detector: every issue's scopes (the main one and the
/// analysis scopes) are read; an unreadable scope, an unknown name, or issues that disagree make
/// it unresolved.
fn manifest_scope(issues: &[IssueInfo], det: &DetectorInfo) -> Field<ManifestScope> {
    let mut seen: Vec<(ManifestScope, &IssueInfo)> = Vec::new();
    for &ii in &det.issues {
        let issue = &issues[ii];
        let Ok(imp) = &issue.implementation else { continue };
        let at = |reason: String| Unresolved { loc: issue.loc.clone(), reason, text: format!("Implementation({}::class.java, …)", imp.class) };
        let mut names: Vec<&str> = Vec::new();
        for s in &imp.scopes {
            match s {
                Ok(list) => names.extend(list.iter().map(String::as_str)),
                Err(u) => return Err(Unresolved { reason: format!("a scope of `{}` is not read, so whether the manifest is visited is not known ({})", issue_subject(issue), u.reason), ..u.clone() }),
            }
        }
        if names.is_empty() {
            return Err(at("the `Implementation` names no scope, so whether the manifest is visited is not known".into()));
        }
        let mut any = false;
        for n in &names {
            match includes_manifest(n) {
                Some(b) => any |= b,
                None => return Err(at(format!("`Scope.{n}` is not a scope the scaffold knows, so whether it includes the manifest is not known"))),
            }
        }
        let m = if !any {
            ManifestScope::No
        } else if names.iter().all(|n| matches!(*n, "MANIFEST" | "MANIFEST_SCOPE")) {
            ManifestScope::Only
        } else {
            ManifestScope::Yes
        };
        seen.push((m, issue));
    }
    let Some(&(first, _)) = seen.first() else { return Ok(ManifestScope::No) };
    if let Some((other, issue)) = seen.iter().find(|(m, _)| *m != first) {
        return Err(Unresolved {
            loc: issue.loc.clone(),
            reason: format!("the issues of `{}` disagree about the manifest scope ({first:?} for `{}`, {other:?} for `{}`): one `applies_to` cannot serve both", det.name, issue_subject(seen[0].1), issue_subject(issue)),
            text: String::new(),
        });
    }
    Ok(first)
}

const SCOPES_SCANNED: &[&str] = &[
    "JAVA_FILE",
    "JAVA_FILE_SCOPE",
    "ALL_JAVA_FILES",
    "TEST_SOURCES",
    "RESOURCE_FILE",
    "RESOURCE_FILE_SCOPE",
    "ALL_RESOURCE_FILES",
    "ALL_RESOURCES_SCOPE",
    "MANIFEST",
    "MANIFEST_SCOPE",
    "MANIFEST_AND_RESOURCE_SCOPE",
    "JAVA_AND_RESOURCE_FILES",
    "GRADLE_FILE",
    "GRADLE_SCOPE",
];

fn issue_subject(i: &IssueInfo) -> String {
    match (&i.id, &i.declared_as) {
        (Ok(id), _) => id.clone(),
        (_, Some(d)) => d.clone(),
        _ => i.loc.to_string(),
    }
}

fn unresolved_diag(subject: &str, u: Unresolved) -> Diag {
    Diag { kind: DiagKind::Unresolved, loc: u.loc, subject: subject.to_string(), message: u.reason, text: u.text, blocks: false }
}

fn note(ev: &Evaluator, fi: usize, n: u32, subject: &str, message: &str) -> Diag {
    Diag { kind: DiagKind::Note, loc: ev.loc(fi, n), subject: subject.to_string(), message: message.to_string(), text: String::new(), blocks: false }
}

/// `Issue.create(…)`: the call node, if `e` is one.
fn issue_create_call(ev: &Evaluator, fi: usize, e: u32) -> Option<u32> {
    let f = ev.files[fi].file();
    let e = psi::deparenthesize(&f, e);
    if f.tree.k(e) != K::DotQualified {
        return None;
    }
    let (recv, sel) = psi::qualified_parts(&f, e)?;
    if f.tree.k(sel) != K::Call || psi::callee_name(&f, sel) != Some(b"create") {
        return None;
    }
    let segs = ev.path(fi, recv)?;
    (segs.last()?.name == "Issue").then_some(sel)
}

// --- Issues --------------------------------------------------------------------------------------

#[derive(Default)]
struct Slots {
    id: Option<u32>,
    brief: Option<u32>,
    explanation: Option<u32>,
    category: Option<u32>,
    priority: Option<u32>,
    severity: Option<u32>,
    enabled: Option<u32>,
    implementation: Option<u32>,
    /// A slot that two arguments claimed.
    conflicts: BTreeSet<&'static str>,
}

fn claim(slot: &mut Option<u32>, conflicts: &mut BTreeSet<&'static str>, name: &'static str, e: u32) {
    if slot.is_some() {
        conflicts.insert(name);
    }
    slot.get_or_insert(e);
}

fn read_issue(ev: &mut Evaluator, fi: usize, call: u32, prop: Option<u32>) -> IssueInfo {
    let files = ev.files;
    let f = files[fi].file();
    let mut slots = Slots::default();
    let mut ignored: Vec<String> = Vec::new();
    let mut leftover: Vec<u32> = Vec::new();
    for (pos, a) in psi::value_args(&f, call).enumerate() {
        let Some(e) = psi::arg_expression(&f, a) else { continue };
        if let Some(nm) = f.tree.child(a, K::ValueArgumentName) {
            let name = f.text_str(nm).to_string();
            let c = &mut slots.conflicts;
            match name.as_str() {
                "id" => claim(&mut slots.id, c, "id", e),
                "briefDescription" => claim(&mut slots.brief, c, "briefDescription", e),
                "explanation" => claim(&mut slots.explanation, c, "explanation", e),
                "category" => claim(&mut slots.category, c, "category", e),
                "priority" => claim(&mut slots.priority, c, "priority", e),
                "severity" => claim(&mut slots.severity, c, "severity", e),
                "enabledByDefault" => claim(&mut slots.enabled, c, "enabledByDefault", e),
                "implementation" => claim(&mut slots.implementation, c, "implementation", e),
                other => ignored.push(other.to_string()),
            }
            continue;
        }
        let c = &mut slots.conflicts;
        match pos {
            0 => claim(&mut slots.id, c, "id", e),
            1 => claim(&mut slots.brief, c, "briefDescription", e),
            2 => claim(&mut slots.explanation, c, "explanation", e),
            _ => match positional_shape(ev, fi, e) {
                Shape::Category => claim(&mut slots.category, c, "category", e),
                Shape::Severity => claim(&mut slots.severity, c, "severity", e),
                Shape::Priority => claim(&mut slots.priority, c, "priority", e),
                Shape::Enabled => claim(&mut slots.enabled, c, "enabledByDefault", e),
                Shape::Implementation => claim(&mut slots.implementation, c, "implementation", e),
                Shape::MoreInfo => ignored.push("moreInfo".into()),
                Shape::Unknown => leftover.push(e),
            },
        }
    }
    // The one argument of no recognisable shape is the implementation, if that is what is missing.
    if slots.implementation.is_none() && leftover.len() == 1 {
        slots.implementation = Some(leftover[0]);
        leftover.clear();
    }
    ignored.sort();
    ignored.dedup();

    // `Issue.create(id, briefDescription, explanation, implementation, …)` gives `category`,
    // `priority` and `severity` defaults; the older seven-argument overload has none. So a call
    // that names the four required arguments and leaves one of those out is the first overload,
    // and gets that overload's values: read from lint-api's bytecode (`Issue.Companion.create$default`)
    // in 31.13.0, 32.5.3 and 32.6.0-alpha06, which agree. A call with an argument of no
    // recognised shape is not read that way: which overload it is, is not known.
    let defaults_ok = slots.id.is_some() && slots.brief.is_some() && slots.explanation.is_some() && slots.implementation.is_some() && leftover.is_empty();
    let defaulted: Vec<(&'static str, &'static str)> = [
        ("category", "Category.CORRECTNESS", slots.category.is_none()),
        ("priority", "5", slots.priority.is_none()),
        ("severity", "Severity.WARNING", slots.severity.is_none()),
    ]
    .into_iter()
    .filter(|&(_, _, absent)| defaults_ok && absent)
    .map(|(name, value, _)| (name, value))
    .collect();
    let is_defaulted = |what: &str| defaulted.iter().any(|(n, _)| *n == what);

    let missing = |ev: &Evaluator, what: &str| ev.unres(fi, call, format!("argument `{what}` not found (named, or positional of a shape the scaffold recognises)"));
    let conflict = |ev: &Evaluator, what: &'static str| ev.unres(fi, call, format!("argument `{what}` is claimed by more than one argument"));

    let string_field = |ev: &mut Evaluator, slot: Option<u32>, what: &'static str| -> Field<String> {
        if slots.conflicts.contains(what) {
            return Err(conflict(ev, what));
        }
        let e = slot.ok_or_else(|| missing(ev, what))?;
        match ev.eval(fi, e)? {
            Value::Str(s) => Ok(s),
            _ => Err(ev.unres(fi, e, "not a string")),
        }
    };
    let id = string_field(ev, slots.id, "id").and_then(|s| if s.is_empty() { Err(ev.unres(fi, slots.id.unwrap_or(call), "empty id")) } else { Ok(s) });
    let brief = string_field(ev, slots.brief, "briefDescription");
    let explanation = string_field(ev, slots.explanation, "explanation");

    let category = (|| -> Field<Category> {
        if slots.conflicts.contains("category") {
            return Err(conflict(ev, "category"));
        }
        if slots.category.is_none() && is_defaulted("category") {
            return Ok(Category { lint: "CORRECTNESS".into(), rust: category_of("CORRECTNESS").unwrap_or("CORRECTNESS") });
        }
        let e = slots.category.ok_or_else(|| missing(ev, "category"))?;
        match ev.eval(fi, e)? {
            Value::Enum(t, n) if t == "Category" => category_of(&n).map(|rust| Category { lint: n.clone(), rust }).ok_or_else(|| ev.unres(fi, e, format!("`Category.{n}` has no greenlight equivalent"))),
            _ => Err(ev.unres(fi, e, "category is not a `Category.X` constant (a custom `Category.create(…)` is not read)")),
        }
    })();
    let priority = (|| -> Field<u8> {
        if slots.conflicts.contains("priority") {
            return Err(conflict(ev, "priority"));
        }
        if slots.priority.is_none() && is_defaulted("priority") {
            return Ok(5);
        }
        let e = slots.priority.ok_or_else(|| missing(ev, "priority"))?;
        match ev.eval(fi, e)? {
            Value::Int(i) if (1..=10).contains(&i) => Ok(i as u8),
            Value::Int(_) => Err(ev.unres(fi, e, "priority outside 1..=10")),
            _ => Err(ev.unres(fi, e, "priority is not an integer literal")),
        }
    })();
    let severity = (|| -> Field<Severity> {
        if slots.conflicts.contains("severity") {
            return Err(conflict(ev, "severity"));
        }
        if slots.severity.is_none() && is_defaulted("severity") {
            return Ok(Severity { lint: "WARNING".into(), rust: "Warning" });
        }
        let e = slots.severity.ok_or_else(|| missing(ev, "severity"))?;
        match ev.eval(fi, e)? {
            Value::Enum(t, n) if t == "Severity" => match n.as_str() {
                "FATAL" | "ERROR" => Ok(Severity { lint: n, rust: "Error" }),
                "WARNING" => Ok(Severity { lint: n, rust: "Warning" }),
                "INFORMATIONAL" => Ok(Severity { lint: n, rust: "Info" }),
                _ => Err(ev.unres(fi, e, format!("`Severity.{n}` has no greenlight equivalent"))),
            },
            _ => Err(ev.unres(fi, e, "severity is not a `Severity.X` constant")),
        }
    })();
    let enabled_by_default = (|| -> Field<bool> {
        if slots.conflicts.contains("enabledByDefault") {
            return Err(conflict(ev, "enabledByDefault"));
        }
        let Some(e) = slots.enabled else { return Ok(true) };
        match ev.eval(fi, e)? {
            Value::Bool(b) => Ok(b),
            _ => Err(ev.unres(fi, e, "enabledByDefault is not a boolean literal")),
        }
    })();
    let implementation = (|| -> Field<Implementation> {
        if slots.conflicts.contains("implementation") {
            return Err(conflict(ev, "implementation"));
        }
        let e = slots.implementation.ok_or_else(|| missing(ev, "implementation"))?;
        match ev.eval(fi, e)? {
            Value::Implementation(i) => Ok(i),
            _ => Err(ev.unres(fi, e, "implementation is not `Implementation(Name::class.java, scope…)`")),
        }
    })();
    for e in leftover {
        // An argument no slot took: say so rather than guess.
        let _ = e;
    }

    let declared_as = prop.map(|p| {
        let name = f.name(p).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        let owner = enclosing_class_name(&f, p);
        match owner {
            Some(o) => format!("{o}.{name}"),
            None => name,
        }
    });
    let static_name = {
        let from_prop = prop.and_then(|p| f.name(p)).map(|b| String::from_utf8_lossy(b).into_owned());
        rust_static_name(from_prop.as_deref(), id.as_deref().ok())
    };
    IssueInfo {
        loc: ev.loc(fi, prop.unwrap_or(call)),
        declared_as,
        static_name,
        id,
        brief,
        explanation,
        category,
        priority,
        severity,
        enabled_by_default,
        implementation,
        ignored_args: ignored,
        defaulted,
        registered: Vec::new(),
        detector: None,
    }
}

enum Shape {
    Category,
    Severity,
    Priority,
    Enabled,
    Implementation,
    MoreInfo,
    Unknown,
}

fn positional_shape(ev: &Evaluator, fi: usize, e: u32) -> Shape {
    let f = ev.files[fi].file();
    let e = psi::deparenthesize(&f, e);
    match f.tree.k(e) {
        K::IntConst => Shape::Priority,
        K::BoolConst => Shape::Enabled,
        K::StringTemplate => Shape::MoreInfo,
        K::Call if psi::callee_name(&f, e) == Some(b"Implementation") => Shape::Implementation,
        K::NameRef => match ev.imported_enum(fi, e) {
            Some((ref ty, _)) if ty == "Category" => Shape::Category,
            Some((ref ty, _)) if ty == "Severity" => Shape::Severity,
            _ => Shape::Unknown,
        },
        K::DotQualified => {
            if let Some(segs) = ev.path(fi, e) {
                if segs.len() >= 2 {
                    return match segs[segs.len() - 2].name.as_str() {
                        "Category" => Shape::Category,
                        "Severity" => Shape::Severity,
                        _ => Shape::Unknown,
                    };
                }
            }
            if let Some((recv, sel)) = psi::qualified_parts(&f, e) {
                if f.tree.k(sel) == K::Call && ev.path(fi, recv).is_some_and(|p| p.last().is_some_and(|s| s.name == "Category")) {
                    return Shape::Category;
                }
            }
            Shape::Unknown
        }
        _ => Shape::Unknown,
    }
}

fn category_of(lint: &str) -> Option<&'static str> {
    Some(match lint {
        "LINT" => "LINT",
        "CORRECTNESS" => "CORRECTNESS",
        "MESSAGES" => "MESSAGES",
        "SECURITY" => "SECURITY",
        "COMPLIANCE" => "COMPLIANCE",
        "PERFORMANCE" => "PERFORMANCE",
        "USABILITY" => "USABILITY",
        "TYPOGRAPHY" => "TYPOGRAPHY",
        "ICONS" => "ICONS",
        "PRODUCTIVITY" => "PRODUCTIVITY",
        "A11Y" | "ACCESSIBILITY" => "ACCESSIBILITY",
        "I18N" => "I18N",
        "RTL" => "RTL",
        "INTEROPERABILITY" => "INTEROPERABILITY",
        "TESTING" => "TESTING",
        "APP_SIZE" => "APP_SIZE",
        _ => return None,
    })
}

fn enclosing_class_name(f: &KtFile, n: u32) -> Option<String> {
    let mut cur = f.tree.parent_of(n);
    while let Some(c) = cur {
        if matches!(f.tree.k(c), K::Class | K::ObjectDeclaration) {
            if let Some(name) = f.name(c) {
                return Some(String::from_utf8_lossy(name).into_owned());
            }
            // A companion object: its owner.
        }
        cur = f.tree.parent_of(c);
    }
    None
}

/// `rawColor` and `RAW_COLOR` become `RAW_COLOR`; without a property, the id.
fn rust_static_name(prop: Option<&str>, id: Option<&str>) -> String {
    let base = prop.or(id).unwrap_or("ISSUE");
    let mut s = snake(base).to_uppercase();
    if s.is_empty() {
        s = "ISSUE".into();
    }
    if s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

// --- Detectors -----------------------------------------------------------------------------------

enum Cb {
    Handled,
    NotScaffolded(&'static str),
    Unsupported(&'static str),
}

fn classify(name: &str) -> Cb {
    match name {
        "getApplicableMethodNames" | "visitMethodCall" | "getApplicableUastTypes" | "createUastHandler" | "getApplicableAttributes" | "visitAttribute" | "appliesTo" | "checkDslPropertyAssignment" | "checkMethodCall" => Cb::Handled,
        "getApplicableConstructorTypes" | "visitConstructor" => Cb::NotScaffolded("greenlight::api::lint has `applicable_constructor_types` / `visit_constructor`; the scaffold does not translate constructor visits yet"),
        "getApplicableElements" | "visitElement" => Cb::NotScaffolded("greenlight::api::lint has `applicable_elements` / `visit_element`; the scaffold does not translate element visits yet"),
        "applicableSuperClasses" | "visitClass" => Cb::NotScaffolded("`applicableSuperClasses` is not in greenlight::api::lint: use `visit_class` and `cx.is_subtype_of` (port by hand)"),
        "afterCheckRootProject" | "afterCheckProject" | "beforeCheckRootProject" | "beforeCheckEachProject" | "afterCheckEachProject" | "beforeCheckProject" => Cb::NotScaffolded("project-wide callbacks map to `wants_project` / `after_check_project` facts in greenlight::api::lint, not one to one (port by hand)"),
        "getApplicableReferenceNames" | "visitReference" => Cb::Unsupported("reference visits are not in greenlight::api::lint"),
        "visitBuildScript" => Cb::Unsupported("Gradle `visitBuildScript` is not in greenlight::api::lint (only Kotlin `build.gradle.kts` dependency declarations via `check_dsl_property_assignment` and dependency-block calls via `check_method_call` are exposed)"),
        "checkClass" | "checkCall" | "checkInstruction" | "getApplicableAsmNodeTypes" | "getApplicableCallOwners" | "getApplicableCallNames" | "checkFolder" | "run" | "checkOtherFile" | "checkBinaryResource" | "checkTomlDocument" | "checkResourceFolder" => Cb::Unsupported("class-file, other-file, resource-folder and TOML scanners are not in greenlight::api::lint"),
        "beforeCheckFile" | "afterCheckFile" | "beforeCheckFileInProject" | "visitDocument" | "visitElementAfter" | "visitAttributeAfter" | "visitDocumentEnd" => Cb::Unsupported("scanner lifecycle callback with no counterpart in greenlight::api::lint"),
        _ => Cb::Unsupported("override of a callback the scaffold does not recognise"),
    }
}

fn fun_text(ev: &Evaluator, fi: usize, n: u32) -> String {
    let sf = &ev.files[fi];
    let f = sf.file();
    let (start, end) = f.span(n);
    let line_start = sf.src[..start as usize].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let lead = &sf.src[line_start..start as usize];
    let indent = if lead.iter().all(|b| *b == b' ' || *b == b'\t') { lead.len() } else { 0 };
    let text = String::from_utf8_lossy(&sf.src[start as usize..end as usize]).into_owned();
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        if i == 0 {
            out.push(l.to_string());
        } else {
            let strip = l.bytes().take(indent).take_while(|b| *b == b' ' || *b == b'\t').count();
            out.push(l[strip..].trim_end().to_string());
        }
    }
    out.join("\n")
}

fn fun_ref(ev: &Evaluator, fi: usize, n: u32) -> FunRef {
    FunRef { loc: ev.loc(fi, n), text: fun_text(ev, fi, n) }
}

/// The expression a function returns: its expression body, or the one `return` of its block.
fn returned_expr(ev: &Evaluator, fi: usize, fun: u32) -> Result<u32, Unresolved> {
    let f = ev.files[fi].file();
    match psi::body_expression(&f, fun) {
        Some(b) if f.tree.k(b) == K::Block => {
            let mut st = f.tree.children(b);
            if let (Some(r), None) = (st.next(), st.next()) {
                if f.tree.k(r) == K::Return {
                    if let Some(e) = f.tree.last_child(r).filter(|&c| psi::is_expression(f.tree.k(c))) {
                        return Ok(e);
                    }
                }
            }
            Err(ev.unres(fi, fun, "body is not a single `return` of a literal"))
        }
        Some(e) => Ok(e),
        None => Err(ev.unres(fi, fun, "function has no body")),
    }
}

fn str_list(ev: &mut Evaluator, fi: usize, e: u32) -> Field<Vec<String>> {
    match ev.eval(fi, e)? {
        Value::Null => Ok(Vec::new()),
        Value::List(items) => items
            .into_iter()
            .map(|v| match v {
                Value::Str(s) => Ok(s),
                _ => Err(ev.unres(fi, e, "list holds a value that is not a string")),
            })
            .collect(),
        _ => Err(ev.unres(fi, e, "not a list of string literals")),
    }
}

fn attr_list(ev: &mut Evaluator, fi: usize, e: u32) -> Field<AttrList> {
    // `XmlScannerConstants.ALL`, or `ALL` imported from it.
    let f = ev.files[fi].file();
    if let Some(segs) = ev.path(fi, e) {
        let all = match segs.as_slice() {
            [.., a, b] => a.name == "XmlScannerConstants" && b.name == "ALL",
            [a] => a.name == "ALL" && f.tree.child(0, K::ImportList).is_some_and(|l| f.tree.children(l).any(|i| f.text_str(i).contains("XmlScannerConstants.ALL") || f.text_str(i).contains("XmlScannerConstants.*"))),
            [] => false,
        };
        if all {
            return Ok(AttrList::All);
        }
    }
    str_list(ev, fi, e).map(AttrList::Names)
}

fn xml_kind(folder: &str) -> Option<&'static str> {
    Some(match folder {
        "LAYOUT" => "Layout",
        "DRAWABLE" => "Drawable",
        "VALUES" => "Values",
        "COLOR" => "Color",
        "MENU" => "Menu",
        "XML" => "Xml",
        "NAVIGATION" => "Navigation",
        "ANIM" => "Anim",
        "ANIMATOR" => "Animator",
        "TRANSITION" => "Transition",
        "FONT" => "Font",
        "RAW" => "Raw",
        "MIPMAP" => "Mipmap",
        "INTERPOLATOR" => "Interpolator",
        _ => return None,
    })
}

/// The `ResourceFolderType`s a boolean expression of the `folderType` parameter allows, for the
/// shapes `p == X`, `p in setOf(…)`, joined by `||`.
fn folder_kinds(ev: &mut Evaluator, fi: usize, e: u32, param: &str) -> Field<Vec<String>> {
    let f = ev.files[fi].file();
    let e = psi::deparenthesize(&f, e);
    if f.tree.k(e) != K::Binary {
        return Err(ev.unres(fi, e, "appliesTo is not a comparison of the folder type with constants"));
    }
    let mut kids = f.tree.children(e);
    let (Some(l), Some(_), Some(r)) = (kids.next(), kids.next(), kids.next()) else { return Err(ev.unres(fi, e, "malformed expression")) };
    let is_param = |ev: &Evaluator, n: u32| f.tree.k(n) == K::NameRef && ev.files[fi].file().text_str(n) == param;
    match f.op_text(e) {
        b"||" => {
            let mut a = folder_kinds(ev, fi, l, param)?;
            a.extend(folder_kinds(ev, fi, r, param)?);
            Ok(a)
        }
        b"==" => {
            let other = if is_param(ev, l) { r } else if is_param(ev, r) { l } else { return Err(ev.unres(fi, e, "comparison does not involve the folder type parameter")) };
            match ev.eval(fi, other)? {
                Value::Enum(t, n) if t == "ResourceFolderType" => Ok(vec![n]),
                _ => Err(ev.unres(fi, other, "not a `ResourceFolderType.X` constant")),
            }
        }
        b"in" if is_param(ev, l) => match ev.eval(fi, r)? {
            Value::List(items) => items
                .into_iter()
                .map(|v| match v {
                    Value::Enum(t, n) if t == "ResourceFolderType" => Ok(n),
                    _ => Err(ev.unres(fi, r, "set holds something other than `ResourceFolderType.X`")),
                })
                .collect(),
            _ => Err(ev.unres(fi, r, "not a set of `ResourceFolderType.X`")),
        },
        _ => Err(ev.unres(fi, e, "appliesTo uses an operator the scaffold does not read")),
    }
}

fn applies_to(ev: &mut Evaluator, fi: usize, fun: u32) -> Field<Vec<&'static str>> {
    let f = ev.files[fi].file();
    let params: Vec<u32> = psi::value_params(&f, fun).collect();
    if params.len() != 1 {
        return Err(ev.unres(fi, fun, "appliesTo does not take one parameter"));
    }
    let param = f.name(params[0]).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let e = returned_expr(ev, fi, fun)?;
    let names = folder_kinds(ev, fi, e, &param)?;
    let mut out: Vec<&'static str> = Vec::new();
    for n in names {
        let k = xml_kind(&n).ok_or_else(|| ev.unres(fi, e, format!("`ResourceFolderType.{n}` has no greenlight `XmlKind`")))?;
        if !out.contains(&k) {
            out.push(k);
        }
    }
    Ok(out)
}

fn block(blockers: &mut Vec<Diag>, ev: &Evaluator, fi: usize, subject: &str, node: u32, message: String) {
    let f = ev.files[fi].file();
    blockers.push(Diag { kind: DiagKind::Unsupported, loc: ev.loc(fi, node), subject: subject.to_string(), message, text: one_line(f.text_str(node), 100), blocks: true });
}

fn uast_type_of(name: &str) -> Option<UastKind> {
    let simple = name.strip_prefix("org.jetbrains.uast.").unwrap_or(name);
    Some(match simple {
        "UFile" => UastKind::File,
        "UImportStatement" => UastKind::Import,
        "UClass" => UastKind::Class,
        "UMethod" => UastKind::Method,
        "UField" | "ULocalVariable" => UastKind::Property,
        "UParameter" => UastKind::ValueParameter,
        "UAnnotation" => UastKind::Annotation,
        "UCallExpression" => UastKind::CallExpression,
        "USimpleNameReferenceExpression" => UastKind::ReferenceExpression,
        _ => return None,
    })
}

fn uast_visitor_kind(name: &str) -> Option<UastKind> {
    Some(match name {
        "visitFile" => UastKind::File,
        "visitImportStatement" => UastKind::Import,
        "visitClass" => UastKind::Class,
        "visitMethod" => UastKind::Method,
        "visitField" | "visitLocalVariable" => UastKind::Property,
        "visitParameter" => UastKind::ValueParameter,
        "visitAnnotation" => UastKind::Annotation,
        "visitCallExpression" => UastKind::CallExpression,
        "visitSimpleNameReferenceExpression" => UastKind::ReferenceExpression,
        _ => return None,
    })
}

/// Evaluate `getApplicableUastTypes()` into `UastKind`s. Unsupported UAST class literals block the
/// starter; unresolved constants become `Err(Unresolved)` so the starter holds a `compile_error!`.
fn read_uast_types(ev: &mut Evaluator, fi: usize, det_name: &str, fun: u32, blockers: &mut Vec<Diag>) -> Field<Vec<UastKind>> {
    let e = returned_expr(ev, fi, fun)?;
    match ev.eval(fi, e)? {
        Value::Null => Ok(Vec::new()),
        Value::List(items) => {
            let mut out = Vec::new();
            for v in items {
                match v {
                    Value::Class(cls, _) => {
                        let qualified = cls.starts_with("org.jetbrains.uast.");
                        if !qualified && ev.is_non_uast_type(fi, e, &cls) {
                            block(blockers, ev, fi, det_name, e, format!("`getApplicableUastTypes`: `{cls}` is not an `org.jetbrains.uast` type"));
                            continue;
                        }
                        match uast_type_of(&cls) {
                            Some(kind) => {
                                if !out.contains(&kind) {
                                    out.push(kind);
                                }
                            }
                            None => block(blockers, ev, fi, det_name, e, format!("`getApplicableUastTypes`: `{cls}` has no unambiguous counterpart in `greenlight::api::lint::Uast`")),
                        }
                    }
                    _ => return Err(ev.unres(fi, e, "list holds a value that is not a `UElement::class.java` class literal")),
                }
            }
            Ok(out)
        }
        _ => Err(ev.unres(fi, e, "not a list of `UElement::class.java` class literals")),
    }
}

/// Read an inline `object : UElementHandler() { override fun visit... }` returned by `createUastHandler`.
fn read_uast_handler(ev: &Evaluator, fi: usize, det_name: &str, fun: u32, blockers: &mut Vec<Diag>) -> Vec<UastVisitor> {
    let files = ev.files;
    let f = files[fi].file();
    if psi::value_params(&f, fun).count() != 1 {
        block(blockers, ev, fi, det_name, fun, "`createUastHandler` does not take (context)".into());
        return Vec::new();
    }
    let expr = match returned_expr(ev, fi, fun) {
        Ok(e) => psi::deparenthesize(&f, e),
        Err(_) => {
            block(blockers, ev, fi, det_name, fun, "`createUastHandler` does not return a single inline `object : UElementHandler() { … }` (port by hand)".into());
            return Vec::new();
        }
    };
    if f.tree.k(expr) != K::ObjectLiteral {
        block(blockers, ev, fi, det_name, expr, "`createUastHandler` does not return an inline `object : UElementHandler() { … }` (port by hand)".into());
        return Vec::new();
    }
    let Some(obj) = f.tree.child(expr, K::ObjectDeclaration) else {
        block(blockers, ev, fi, det_name, expr, "`createUastHandler` object literal is malformed".into());
        return Vec::new();
    };
    let supers = supertypes(&f, obj);
    let ok_super = supers.len() == 1 && supers[0].name == "UElementHandler" && supers[0].is_call && !supers[0].is_delegated;
    if !ok_super {
        block(blockers, ev, fi, det_name, expr, "`createUastHandler` object literal does not extend `UElementHandler()` alone (port by hand)".into());
        return Vec::new();
    }
    let Some(body) = f.tree.child(obj, K::ClassBody) else {
        block(blockers, ev, fi, det_name, expr, "`createUastHandler` has no body".into());
        return Vec::new();
    };
    let mut visitors: Vec<UastVisitor> = Vec::new();
    let mut seen_kinds: Vec<(UastKind, String)> = Vec::new();
    for m in f.tree.children(body) {
        if f.tree.k(m) != K::Fun || !f.has_modifier(m, Soft::Override) {
            continue;
        }
        let Some(vname) = f.name(m).map(|b| String::from_utf8_lossy(b).into_owned()) else { continue };
        let at = f.name_node(m).unwrap_or(m);
        let Some(kind) = uast_visitor_kind(&vname) else {
            block(blockers, ev, fi, det_name, at, format!("`createUastHandler`: `{vname}` has no unambiguous counterpart in `greenlight::api::lint`"));
            continue;
        };
        if psi::value_params(&f, m).count() != 1 {
            block(blockers, ev, fi, det_name, m, format!("`{vname}` does not take one UAST node parameter"));
            continue;
        }
        if let Some((_, prev)) = seen_kinds.iter().find(|(k, _)| *k == kind) {
            block(
                blockers,
                ev,
                fi,
                det_name,
                at,
                format!("`createUastHandler`: `{vname}` collides with `{prev}` (both map to `Detector::{}`)", kind.rust_hook()),
            );
            continue;
        }
        if matches!(vname.as_str(), "visitField" | "visitLocalVariable") {
            blockers.push(note(
                ev,
                fi,
                at,
                det_name,
                &format!("`{vname}` maps to `Detector::visit_property` (`Uast::Property`), which visits all Kotlin `val`/`var` properties (both member/top-level and local): check `psi::is_local` if needed"),
            ));
        }
        seen_kinds.push((kind, vname.clone()));
        visitors.push(UastVisitor { kind, kotlin_name: vname, fun: fun_ref(ev, fi, m) });
    }
    if visitors.is_empty() && !blockers.iter().any(|d| d.blocks) {
        block(blockers, ev, fi, det_name, expr, "`createUastHandler` overrides no `UElementHandler` visitor methods".into());
    }
    visitors
}

/// Blocks that `greenlight::api::lint`'s Gradle dependency / method-call hooks deliver.
const SUPPORTED_GRADLE_BLOCKS: &[&str] = &["dependencies", "declarativeDependencies", "constraints"];

/// Non-dependency Gradle/Android DSL blocks that `greenlight::api::lint` does not expose.
const UNSUPPORTED_GRADLE_BLOCKS: &[&str] = &[
    "android",
    "defaultConfig",
    "buildTypes",
    "productFlavors",
    "flavorDimensions",
    "compileOptions",
    "kotlinOptions",
    "buildFeatures",
    "packaging",
    "packagingOptions",
    "signingConfigs",
    "lint",
    "lintOptions",
    "plugins",
    "repositories",
    "tasks",
    "allprojects",
    "subprojects",
    "testOptions",
    "sourceSets",
    "composeOptions",
    "aaptOptions",
    "androidResources",
    "publishing",
    "dependencyResolutionManagement",
    "pluginManagement",
    "java",
    "kotlin",
    "ksp",
    "kapt",
    "hilt",
    "room",
    "splits",
    "externalNativeBuild",
    "dataBinding",
    "viewBinding",
];

/// Android/Gradle DSL properties outside dependency blocks that `greenlight::api::lint` does not expose.
const UNSUPPORTED_GRADLE_PROPERTIES: &[&str] = &[
    "compileSdk",
    "compileSdkVersion",
    "minSdk",
    "minSdkVersion",
    "targetSdk",
    "targetSdkVersion",
    "applicationId",
    "versionCode",
    "versionName",
    "namespace",
    "jvmTarget",
    "sourceCompatibility",
    "targetCompatibility",
    "minifyEnabled",
    "isMinifyEnabled",
    "shrinkResources",
    "isShrinkResources",
    "abiFilters",
    "multiDexEnabled",
    "testInstrumentationRunner",
    "kotlinCompilerExtensionVersion",
    "buildToolsVersion",
    "ndkVersion",
];

fn is_name_ref(f: &KtFile, n: u32, target: &str) -> bool {
    let n = psi::deparenthesize(f, n);
    f.tree.k(n) == K::NameRef && f.text_str(n) == target
}

fn check_gradle_block_value(
    ev: &mut Evaluator,
    fi: usize,
    det_name: &str,
    cb_name: &str,
    param_name: &str,
    expr: u32,
    checks_dep_parent_parent: bool,
    is_parent_parent: bool,
    blockers: &mut Vec<Diag>,
) {
    match ev.eval(fi, expr) {
        Ok(Value::Null) => {}
        Ok(Value::Str(s)) => {
            let unsupported = if is_parent_parent {
                UNSUPPORTED_GRADLE_BLOCKS.contains(&s.as_str())
            } else {
                UNSUPPORTED_GRADLE_BLOCKS.contains(&s.as_str()) || (!checks_dep_parent_parent && !SUPPORTED_GRADLE_BLOCKS.contains(&s.as_str()))
            };
            if unsupported {
                block(
                    blockers,
                    ev,
                    fi,
                    det_name,
                    expr,
                    format!("`{cb_name}` inspects Gradle DSL block `{s}`: greenlight::api::lint only exposes Kotlin `build.gradle.kts` dependency declarations and dependency-block calls, not `{s}` blocks"),
                );
            }
        }
        Ok(_) => {
            block(
                blockers,
                ev,
                fi,
                det_name,
                expr,
                format!("`{cb_name}` compares `{param_name}` against a non-string value: cannot verify it only inspects dependency blocks"),
            );
        }
        Err(u) => {
            block(
                blockers,
                ev,
                fi,
                det_name,
                expr,
                format!("`{cb_name}` compares `{param_name}` against a dynamic or unresolved expression ({}): cannot verify it only inspects dependency blocks", u.reason),
            );
        }
    }
}

fn check_gradle_block_collection(
    ev: &mut Evaluator,
    fi: usize,
    det_name: &str,
    cb_name: &str,
    param_name: &str,
    expr: u32,
    checks_dep_parent_parent: bool,
    is_parent_parent: bool,
    blockers: &mut Vec<Diag>,
) {
    match ev.eval(fi, expr) {
        Ok(Value::List(items)) => {
            for item in items {
                match item {
                    Value::Str(s) => {
                        let unsupported = if is_parent_parent {
                            UNSUPPORTED_GRADLE_BLOCKS.contains(&s.as_str())
                        } else {
                            UNSUPPORTED_GRADLE_BLOCKS.contains(&s.as_str()) || (!checks_dep_parent_parent && !SUPPORTED_GRADLE_BLOCKS.contains(&s.as_str()))
                        };
                        if unsupported {
                            block(
                                blockers,
                                ev,
                                fi,
                                det_name,
                                expr,
                                format!("`{cb_name}` inspects Gradle DSL block `{s}`: greenlight::api::lint only exposes Kotlin `build.gradle.kts` dependency declarations and dependency-block calls, not `{s}` blocks"),
                            );
                        }
                    }
                    _ => {
                        block(
                            blockers,
                            ev,
                            fi,
                            det_name,
                            expr,
                            format!("`{cb_name}` checks `{param_name}` against a collection with non-string values: cannot verify it only inspects dependency blocks"),
                        );
                    }
                }
            }
        }
        Ok(_) => {
            block(
                blockers,
                ev,
                fi,
                det_name,
                expr,
                format!("`{cb_name}` checks `{param_name}` against a non-list value: cannot verify it only inspects dependency blocks"),
            );
        }
        Err(u) => {
            block(
                blockers,
                ev,
                fi,
                det_name,
                expr,
                format!("`{cb_name}` checks `{param_name}` against a dynamic or unresolved expression ({}): cannot verify it only inspects dependency blocks", u.reason),
            );
        }
    }
}

/// Inspect a `GradleScanner` callback body (`checkDslPropertyAssignment` or `checkMethodCall`) for
/// unsupported DSL blocks/properties and dynamic block predicates.
fn check_gradle_callback(
    ev: &mut Evaluator,
    fi: usize,
    det_name: &str,
    cb_name: &str,
    fun: u32,
    property_param: Option<&str>,
    parent_param: &str,
    parent_parent_param: Option<&str>,
    blockers: &mut Vec<Diag>,
) {
    let files = ev.files;
    let f = files[fi].file();
    let Some(body) = psi::body_expression(&f, fun) else { return };

    // First pass: check whether the callback filters on `parentParent == "dependencies"` (or `!=`).
    let mut checks_dep_parent_parent = false;
    if let Some(pp) = parent_parent_param {
        for n in f.tree.descendants(body) {
            if f.tree.k(n) == K::Binary && matches!(f.op_text(n), b"==" | b"!=") {
                let mut kids = f.tree.children(n);
                let (Some(l), Some(_), Some(r)) = (kids.next(), kids.next(), kids.next()) else { continue };
                let other = if is_name_ref(&f, l, pp) {
                    r
                } else if is_name_ref(&f, r, pp) {
                    l
                } else {
                    continue;
                };
                if matches!(ev.eval(fi, other), Ok(Value::Str(ref s)) if s == "dependencies") {
                    checks_dep_parent_parent = true;
                }
            }
        }
    }

    // Second pass: validate comparisons, `in`/`!in`, `when`, and string-method predicates on `parent`/`parentParent`/`property`.
    for n in f.tree.descendants(body) {
        match f.tree.k(n) {
            K::Binary => {
                let op = f.op_text(n);
                let mut kids = f.tree.children(n);
                let (Some(l), Some(_), Some(r)) = (kids.next(), kids.next(), kids.next()) else { continue };
                match op {
                    b"==" | b"!=" => {
                        if is_name_ref(&f, l, parent_param) {
                            check_gradle_block_value(ev, fi, det_name, cb_name, parent_param, r, checks_dep_parent_parent, false, blockers);
                        } else if is_name_ref(&f, r, parent_param) {
                            check_gradle_block_value(ev, fi, det_name, cb_name, parent_param, l, checks_dep_parent_parent, false, blockers);
                        } else if let Some(pp) = parent_parent_param {
                            if is_name_ref(&f, l, pp) {
                                check_gradle_block_value(ev, fi, det_name, cb_name, pp, r, checks_dep_parent_parent, true, blockers);
                            } else if is_name_ref(&f, r, pp) {
                                check_gradle_block_value(ev, fi, det_name, cb_name, pp, l, checks_dep_parent_parent, true, blockers);
                            }
                        }
                        if let Some(prop) = property_param {
                            let other = if is_name_ref(&f, l, prop) {
                                Some(r)
                            } else if is_name_ref(&f, r, prop) {
                                Some(l)
                            } else {
                                None
                            };
                            if let Some(other) = other {
                                if let Ok(Value::Str(s)) = ev.eval(fi, other) {
                                    if UNSUPPORTED_GRADLE_PROPERTIES.contains(&s.as_str()) {
                                        block(
                                            blockers,
                                            ev,
                                            fi,
                                            det_name,
                                            other,
                                            format!("`{cb_name}` inspects Gradle DSL property `{s}`: greenlight::api::lint only exposes Kotlin `build.gradle.kts` dependency declarations, not `{s}`"),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    b"in" | b"!in" => {
                        if is_name_ref(&f, l, parent_param) {
                            check_gradle_block_collection(ev, fi, det_name, cb_name, parent_param, r, checks_dep_parent_parent, false, blockers);
                        } else if let Some(pp) = parent_parent_param {
                            if is_name_ref(&f, l, pp) {
                                check_gradle_block_collection(ev, fi, det_name, cb_name, pp, r, checks_dep_parent_parent, true, blockers);
                            }
                        }
                    }
                    _ => {}
                }
            }
            K::When => {
                let Some(subj) = f.tree.first_child(n).filter(|&c| f.tree.k(c) != K::WhenEntry) else { continue };
                let (matched_param, is_pp) = if is_name_ref(&f, subj, parent_param) {
                    (parent_param, false)
                } else if let Some(pp) = parent_parent_param.filter(|pp| is_name_ref(&f, subj, pp)) {
                    (pp, true)
                } else {
                    continue;
                };
                for entry in f.tree.children(n).filter(|&c| f.tree.k(c) == K::WhenEntry) {
                    for cond in f.tree.children(entry) {
                        match f.tree.k(cond) {
                            K::WhenConditionExpr => {
                                if let Some(expr) = f.tree.first_child(cond) {
                                    check_gradle_block_value(ev, fi, det_name, cb_name, matched_param, expr, checks_dep_parent_parent, is_pp, blockers);
                                }
                            }
                            K::WhenConditionInRange => {
                                if let Some(expr) = f.tree.last_child(cond).filter(|&c| psi::is_expression(f.tree.k(c))) {
                                    check_gradle_block_collection(ev, fi, det_name, cb_name, matched_param, expr, checks_dep_parent_parent, is_pp, blockers);
                                }
                            }
                            K::WhenConditionIsPattern => {
                                block(
                                    blockers,
                                    ev,
                                    fi,
                                    det_name,
                                    cond,
                                    format!("`{cb_name}` branches on `{matched_param}` with a type check: cannot verify it only inspects dependency blocks"),
                                );
                            }
                            _ => {}
                        }
                    }
                }
            }
            K::DotQualified | K::SafeQualified => {
                let Some((recv, sel)) = psi::qualified_parts(&f, n) else { continue };
                if f.tree.k(sel) != K::Call {
                    continue;
                }
                let matched_param = if is_name_ref(&f, recv, parent_param) {
                    Some((parent_param, false))
                } else {
                    parent_parent_param.filter(|pp| is_name_ref(&f, recv, pp)).map(|pp| (pp, true))
                };
                let Some((param, is_pp)) = matched_param else { continue };
                let Some(callee) = psi::callee_name(&f, sel).map(|b| String::from_utf8_lossy(b).into_owned()) else { continue };
                match callee.as_str() {
                    "equals" => {
                        let args: Vec<u32> = psi::value_args(&f, sel).collect();
                        if let Some(arg_expr) = args.first().and_then(|&a| psi::arg_expression(&f, a)) {
                            check_gradle_block_value(ev, fi, det_name, cb_name, param, arg_expr, checks_dep_parent_parent, is_pp, blockers);
                        } else {
                            block(blockers, ev, fi, det_name, n, format!("`{cb_name}` calls `{param}.equals(…)` with dynamic arguments: cannot verify it only inspects dependency blocks"));
                        }
                    }
                    "startsWith" | "endsWith" | "contains" | "matches" => {
                        block(
                            blockers,
                            ev,
                            fi,
                            det_name,
                            n,
                            format!("`{cb_name}` filters `{param}` with dynamic predicate `{callee}(…)`: cannot verify it only inspects dependency blocks"),
                        );
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn read_detector(ev: &mut Evaluator, inputs: &Inputs, fi: usize, class: u32) -> DetectorInfo {
    let files = ev.files;
    let f = files[fi].file();
    let name = f.name(class).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let loc = ev.loc(fi, class);
    let mut blockers: Vec<Diag> = Vec::new();

    // Supertypes.
    let supers = supertypes(&f, class);
    let super_node = f.tree.child(class, K::SuperTypeList).unwrap_or(class);
    let mut base = None;
    for s in &supers {
        if s.is_delegated {
            block(&mut blockers, ev, fi, &name, s.node, format!("supertype `{}` is delegated (`… by …`): the object that supplies its members may bring any callback; not followed", s.name));
            continue;
        }
        match s.name.as_str() {
            "Detector" if s.is_call => base = base.or(Some(Base::Detector)),
            "ResourceXmlDetector" if s.is_call => base = base.or(Some(Base::ResourceXml)),
            "LayoutDetector" if s.is_call => base = base.or(Some(Base::Layout)),
            "SourceCodeScanner" | "XmlScanner" | "GradleScanner" if !s.is_call => {}
            "ClassScanner" | "OtherFileScanner" | "BinaryResourceScanner" | "ResourceFolderScanner" | "TomlScanner" => {
                block(&mut blockers, ev, fi, &name, s.node, format!("scanner interface `{}` (class-file, other-file, resource-folder and TOML scanning is not in greenlight::api::lint)", s.name))
            }
            "UastScanner" | "JavaPsiScanner" | "JavaScanner" => block(&mut blockers, ev, fi, &name, s.node, format!("legacy scanner interface `{}`: not read; port by hand", s.name)),
            other => {
                let local = ev.find_class(fi, f.tree.parent_of(class).unwrap_or(0), other).is_ok();
                let why = if local { "defined in the given sources: the callbacks it adds or inherits are not followed" } else { "not a lint class the scaffold knows" };
                block(&mut blockers, ev, fi, &name, s.node, format!("supertype `{other}` is {why}"));
            }
        }
    }
    if base.is_none() && !blockers.iter().any(|d| d.blocks) {
        block(&mut blockers, ev, fi, &name, super_node, "no `Detector`, `ResourceXmlDetector` or `LayoutDetector` superclass".into());
    }

    // Callbacks.
    let body = f.tree.child(class, K::ClassBody);
    let mut callbacks: Vec<Callback> = Vec::new();
    let mut funs: BTreeMap<String, u32> = BTreeMap::new();
    if let Some(body) = body {
        for m in f.tree.children(body) {
            if f.tree.k(m) != K::Fun || !f.has_modifier(m, Soft::Override) {
                continue;
            }
            let Some(fname) = f.name(m).map(|b| String::from_utf8_lossy(b).into_owned()) else { continue };
            let status = match classify(&fname) {
                Cb::Handled => CallbackStatus::Handled,
                Cb::NotScaffolded(why) => CallbackStatus::NotScaffolded(why.to_string()),
                Cb::Unsupported(why) => CallbackStatus::Unsupported(why.to_string()),
            };
            match &status {
                CallbackStatus::Handled => {}
                CallbackStatus::NotScaffolded(why) | CallbackStatus::Unsupported(why) => {
                    let at = f.name_node(m).unwrap_or(m);
                    block(&mut blockers, ev, fi, &name, at, format!("`{fname}`: {why}"));
                }
            }
            if funs.contains_key(&fname) {
                let at = f.name_node(m).unwrap_or(m);
                block(&mut blockers, ev, fi, &name, at, format!("`{fname}` is overridden more than once (an overload): the scaffold reads one definition per callback"));
            }
            funs.entry(fname.clone()).or_insert(m);
            callbacks.push(Callback { name: fname, loc: ev.loc(fi, m), status });
        }
    }

    // Supported shapes.
    let has = |n: &str| funs.contains_key(n);
    let mut method = None;
    if has("getApplicableMethodNames") || has("visitMethodCall") {
        let names = match funs.get("getApplicableMethodNames") {
            Some(&m) => returned_expr(ev, fi, m).and_then(|e| str_list(ev, fi, e)),
            None => Err(ev.unres(fi, class, "`visitMethodCall` without `getApplicableMethodNames`")),
        };
        if !(has("getApplicableMethodNames") && has("visitMethodCall")) {
            let at = funs.get("getApplicableMethodNames").or(funs.get("visitMethodCall")).copied().unwrap_or(class);
            block(&mut blockers, ev, fi, &name, at, "method visitor is incomplete: it needs both `getApplicableMethodNames` and `visitMethodCall`".into());
        }
        if let Some(&v) = funs.get("visitMethodCall") {
            if psi::value_params(&f, v).count() != 3 {
                block(&mut blockers, ev, fi, &name, v, "`visitMethodCall` does not take (context, node, method)".into());
            }
        }
        method = Some(MethodShape { names, visit: funs.get("visitMethodCall").map(|&v| fun_ref(ev, fi, v)) });
    }
    let mut uast = None;
    if has("getApplicableUastTypes") || has("createUastHandler") {
        if !(has("getApplicableUastTypes") && has("createUastHandler")) {
            let at = funs.get("getApplicableUastTypes").or(funs.get("createUastHandler")).copied().unwrap_or(class);
            block(&mut blockers, ev, fi, &name, at, "UAST handler is incomplete: it needs both `getApplicableUastTypes` and `createUastHandler`".into());
        }
        let types = match funs.get("getApplicableUastTypes") {
            Some(&m) => read_uast_types(ev, fi, &name, m, &mut blockers),
            None => Err(ev.unres(fi, class, "`createUastHandler` without `getApplicableUastTypes`")),
        };
        let visitors = match funs.get("createUastHandler") {
            Some(&h) => read_uast_handler(ev, fi, &name, h, &mut blockers),
            None => Vec::new(),
        };
        if let Ok(ref list) = types {
            for v in &visitors {
                if !list.contains(&v.kind) {
                    let at = funs.get("createUastHandler").copied().unwrap_or(class);
                    block(
                        &mut blockers,
                        ev,
                        fi,
                        &name,
                        at,
                        format!("`createUastHandler` overrides `{}` (`Uast::{}`), which is not listed by `getApplicableUastTypes`", v.kotlin_name, v.kind.rust_variant()),
                    );
                }
            }
            for &k in list {
                if !visitors.iter().any(|v| v.kind == k) {
                    let at = funs.get("getApplicableUastTypes").copied().unwrap_or(class);
                    blockers.push(note(
                        ev,
                        fi,
                        at,
                        &name,
                        &format!("`getApplicableUastTypes` lists `Uast::{}`, but `createUastHandler` does not override a matching visitor method", k.rust_variant()),
                    ));
                }
            }
        }
        uast = Some(UastShape { types, visitors });
    }
    let mut attribute = None;
    if has("getApplicableAttributes") || has("visitAttribute") || has("appliesTo") {
        let attributes = match funs.get("getApplicableAttributes") {
            Some(&m) => returned_expr(ev, fi, m).and_then(|e| attr_list(ev, fi, e)),
            None => Err(ev.unres(fi, class, "`visitAttribute` without `getApplicableAttributes`")),
        };
        if !(has("getApplicableAttributes") && has("visitAttribute")) {
            let at = funs.get("getApplicableAttributes").or(funs.get("visitAttribute")).or(funs.get("appliesTo")).copied().unwrap_or(class);
            block(&mut blockers, ev, fi, &name, at, "attribute visitor is incomplete: it needs both `getApplicableAttributes` and `visitAttribute`".into());
        }
        if let Some(&v) = funs.get("visitAttribute") {
            if psi::value_params(&f, v).count() != 2 {
                block(&mut blockers, ev, fi, &name, v, "`visitAttribute` does not take (context, attribute)".into());
            }
        }
        let applies = funs.get("appliesTo").map(|&m| applies_to(ev, fi, m));
        attribute = Some(AttrShape { attributes, manifest: Ok(ManifestScope::No), applies_to: applies, visit: funs.get("visitAttribute").map(|&v| fun_ref(ev, fi, v)) });
    }
    let mut gradle = None;
    if has("checkDslPropertyAssignment") || has("checkMethodCall") {
        let mut dsl_property = None;
        if let Some(&m) = funs.get("checkDslPropertyAssignment") {
            let params: Vec<u32> = psi::value_params(&f, m).collect();
            if !matches!(params.len(), 6 | 7 | 8) {
                block(&mut blockers, ev, fi, &name, m, "`checkDslPropertyAssignment` does not take a recognised `GradleScanner` parameter list (6, 7 or 8 parameters)".into());
            } else {
                let p_name = |idx: usize| params.get(idx).and_then(|&p| f.name(p)).map(|b| String::from_utf8_lossy(b).into_owned());
                let prop_param = p_name(1);
                let parent_param = p_name(3).unwrap_or_default();
                let pp_param = if params.len() >= 7 { p_name(4) } else { None };
                if !parent_param.is_empty() {
                    check_gradle_callback(ev, fi, &name, "checkDslPropertyAssignment", m, prop_param.as_deref(), &parent_param, pp_param.as_deref(), &mut blockers);
                }
            }
            dsl_property = Some(fun_ref(ev, fi, m));
        }
        let mut method_call = None;
        if let Some(&m) = funs.get("checkMethodCall") {
            let params: Vec<u32> = psi::value_params(&f, m).collect();
            if !matches!(params.len(), 6 | 7) {
                block(&mut blockers, ev, fi, &name, m, "`checkMethodCall` does not take a recognised `GradleScanner` parameter list (6 or 7 parameters)".into());
            } else {
                let p_name = |idx: usize| params.get(idx).and_then(|&p| f.name(p)).map(|b| String::from_utf8_lossy(b).into_owned());
                let parent_param = p_name(2).unwrap_or_default();
                let pp_param = p_name(3);
                if !parent_param.is_empty() {
                    check_gradle_callback(ev, fi, &name, "checkMethodCall", m, None, &parent_param, pp_param.as_deref(), &mut blockers);
                }
            }
            method_call = Some(fun_ref(ev, fi, m));
        }
        if !blockers.iter().any(|d| d.blocks) {
            blockers.push(note(
                ev,
                fi,
                class,
                &name,
                "`GradleScanner`: greenlight::api::lint only runs Gradle hooks on Kotlin `build.gradle.kts` dependency declarations and dependency-block calls, not Groovy `build.gradle` scripts",
            ));
        }
        gradle = Some(GradleShape { dsl_property, method_call });
    }
    if method.is_none() && uast.is_none() && attribute.is_none() && gradle.is_none() && !blockers.iter().any(|d| d.blocks) {
        block(&mut blockers, ev, fi, &name, class, "no supported shape: none of method visitor (`getApplicableMethodNames` + `visitMethodCall`), UAST handler (`getApplicableUastTypes` + `createUastHandler`), attribute visitor (`getApplicableAttributes` + `visitAttribute`) or Gradle dependency scanner (`checkDslPropertyAssignment` / `checkMethodCall`)".into());
    }

    // Quick fixes are listed wherever they are; the starter reports nothing, so none is carried.
    let mut fixes: Vec<Diag> = Vec::new();
    for n in f.tree.descendants(class) {
        let is_fix = match f.tree.k(n) {
            K::NameRef => f.text(n) == b"LintFix",
            K::Call => psi::callee_name(&f, n) == Some(b"fix") && f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) != K::DotQualified || f.tree.first_child(p) == Some(n)),
            _ => false,
        };
        if is_fix {
            fixes.push(Diag {
                kind: DiagKind::Unsupported,
                loc: ev.loc(fi, n),
                subject: name.clone(),
                message: "quick fix (`LintFix`): greenlight has no fixes; the starter reports without one".into(),
                text: one_line(f.text_str(n), 100),
                blocks: false,
            });
        }
    }
    // Several `LintFix` mentions in one expression are one finding to a reader: keep the first per line.
    fixes.dedup_by(|b, a| a.loc.file == b.loc.file && a.loc.line == b.loc.line);
    let _ = inputs;
    blockers.extend(fixes);

    let info = DetectorInfo {
        name: name.clone(),
        loc,
        source: fun_text(ev, fi, class),
        supertypes: supers.iter().map(|s| s.name.clone()).collect(),
        base,
        callbacks,
        method,
        uast,
        attribute,
        gradle,
        diags: blockers,
        issues: Vec::new(),
        rust_file: None,
    };
    info
}
