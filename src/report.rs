//! Output: findings as text, as GitHub annotations, as JSON, as SARIF, or compact agent format.

use crate::engine::{FixEntry, Run};
use crate::rules::own::{self, Autofix, Remedy};
use crate::rules::{Origin, RuleMeta, Severity};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Github,
    Json,
    Sarif,
    Agent,
}

impl Format {
    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "text" => Some(Format::Text),
            "github" => Some(Format::Github),
            "json" => Some(Format::Json),
            "sarif" => Some(Format::Sarif),
            "agent" => Some(Format::Agent),
            _ => None,
        }
    }
}

pub(crate) fn sev(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}

pub(crate) fn json_escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

/// Render the findings at `indices` (all of them if `None`).
pub fn render(run: &Run, indices: Option<&[usize]>, format: Format) -> String {
    render_with_root(run, indices, format, None)
}

/// Render findings, using `root` when available to include trimmed source snippets in `Format::Agent`.
pub fn render_with_root(run: &Run, indices: Option<&[usize]>, format: Format, root: Option<&Path>) -> String {
    let all: Vec<usize>;
    let idx: &[usize] = match indices {
        Some(i) => i,
        None => {
            all = (0..run.findings.len()).collect();
            &all
        }
    };
    let mut out = String::with_capacity(idx.len() * 96);
    match format {
        Format::Text => {
            for &i in idx {
                let f = &run.findings[i];
                let m = run.metas[f.rule as usize];
                // A finding about a whole file or folder has no line (lint's `Location.create(file)`).
                if f.line == 0 {
                    let _ = writeln!(out, "{}: {}: {} [{}]", run.files[f.file as usize].rel, sev(run.severity(f)), f.msg, m.id);
                } else {
                    let _ = writeln!(out, "{}:{}:{}: {}: {} [{}]", run.files[f.file as usize].rel, f.line, f.col, sev(run.severity(f)), f.msg, m.id);
                }
            }
        }
        Format::Github => {
            // Workflow commands: GitHub turns each into an annotation on the pull request's diff.
            for &i in idx {
                let f = &run.findings[i];
                let m = run.metas[f.rule as usize];
                let level = if run.severity(f) == Severity::Info { "notice" } else { sev(run.severity(f)) };
                let msg = f.msg.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
                if f.line == 0 {
                    let _ = writeln!(out, "::{} file={},title={}::{}", level, run.files[f.file as usize].rel, m.id, msg);
                } else {
                    let _ = writeln!(out, "::{} file={},line={},col={},title={}::{}", level, run.files[f.file as usize].rel, f.line, f.col, m.id, msg);
                }
            }
        }
        Format::Json => {
            out.push('[');
            for (n, &i) in idx.iter().enumerate() {
                let f = &run.findings[i];
                let m = run.metas[f.rule as usize];
                if n > 0 {
                    out.push(',');
                }
                out.push_str("\n{\"rule\":\"");
                out.push_str(m.id);
                out.push_str("\",\"origin\":\"");
                out.push_str(match m.origin { Origin::Detekt => "detekt", Origin::Lint => "lint", Origin::Custom => "custom", Origin::Ktlint => "ktlint", Origin::Greenlight => "greenlight" });
                out.push_str("\",\"file\":\"");
                json_escape(&run.files[f.file as usize].rel, &mut out);
                let _ = write!(out, "\",\"line\":{},\"col\":{},\"severity\":\"{}\",\"message\":\"", f.line, f.col, sev(run.severity(f)));
                json_escape(&f.msg, &mut out);
                out.push('"');
                if let Some(r) = own::remedy(m) {
                    own_json(run, f, m.id, r, &mut out);
                }
                out.push('}');
            }
            out.push_str("\n]\n");
        }
        Format::Sarif => {
            out.push_str("{\"$schema\":\"https://json.schemastore.org/sarif-2.1.0.json\",\"version\":\"2.1.0\",\"runs\":[{\"tool\":{\"driver\":{\"name\":\"greenlight\",\"rules\":[");
            let mut used: Vec<u16> = idx.iter().map(|&i| run.findings[i].rule).collect();
            used.sort_unstable();
            used.dedup();
            for (n, r) in used.iter().enumerate() {
                if n > 0 {
                    out.push(',');
                }
                let m = run.metas[*r as usize];
                match own::remedy(m) {
                    Some(remedy) => own_sarif_rule(m, remedy, &mut out),
                    None => {
                        let _ = write!(out, "{{\"id\":\"{}\"}}", m.id);
                    }
                }
            }
            out.push_str("]}},\"results\":[");
            for (n, &i) in idx.iter().enumerate() {
                let f = &run.findings[i];
                let m = run.metas[f.rule as usize];
                if n > 0 {
                    out.push(',');
                }
                let _ = write!(out, "\n{{\"ruleId\":\"{}\",\"level\":\"{}\",\"message\":{{\"text\":\"", m.id, sev(run.severity(f)));
                json_escape(&f.msg, &mut out);
                out.push_str("\"},\"locations\":[{\"physicalLocation\":{\"artifactLocation\":{\"uri\":\"");
                json_escape(&run.files[f.file as usize].rel, &mut out);
                if f.line == 0 {
                    out.push_str("\"}}}]");
                } else {
                    let _ = write!(out, "\"}},\"region\":{{\"startLine\":{},\"startColumn\":{}}}}}}}]", f.line, f.col);
                }
                if let (Some(remedy), Some(fix)) = (own::remedy(m), run.fix_of(f)) {
                    if remedy.autofix != Autofix::None {
                        own_sarif_fix(&run.files[f.file as usize].rel, remedy, fix, &mut out);
                    }
                }
                out.push('}');
            }
            out.push_str("\n]}]}\n");
        }
        Format::Agent => {
            render_agent(run, idx, root, &mut out);
        }
    }
    out
}

/// Token-efficient output for AI coding agents (`--format agent`): grouped by file, deduplicated,
/// with trimmed source snippets, autofix markers, 1-line remediation, and a trailing summary.
fn render_agent(run: &Run, idx: &[usize], root: Option<&Path>, out: &mut String) {
    let mut by_file: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for &i in idx {
        let f = &run.findings[i];
        let rel = run.files[f.file as usize].rel.as_str();
        by_file.entry(rel).or_default().push(i);
    }
    let mut total = 0usize;
    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut autofixable = 0usize;
    let mut files_with = 0usize;
    for (rel, list) in by_file {
        let src_lines: Vec<String> = root
            .and_then(|r| std::fs::read_to_string(r.join(rel)).ok())
            .map(|s| s.lines().map(str::to_string).collect())
            .unwrap_or_default();
        let mut seen: HashSet<(u32, &str, &str)> = HashSet::new();
        let mut header_emitted = false;
        for &i in &list {
            let f = &run.findings[i];
            let m = run.metas[f.rule as usize];
            if !seen.insert((f.line, m.id, f.msg.as_str())) {
                continue;
            }
            if !header_emitted {
                let _ = writeln!(out, "{rel}");
                header_emitted = true;
                files_with += 1;
            }
            total += 1;
            match run.severity(f) {
                Severity::Error => errors += 1,
                Severity::Warning => warnings += 1,
                Severity::Info => {}
            }
            let fix_tag = if m.origin == Origin::Ktlint && crate::rules::ktlint::fix::has_fixer(m.id) {
                autofixable += 1;
                " autofix:ktlint"
            } else if m.origin == Origin::Lint && crate::lintfix::fix_for(m.id).is_some() {
                autofixable += 1;
                " autofix:lint"
            } else if own::remedy(m).is_some_and(|r| r.autofix == Autofix::Safe) && run.fix_of(f).is_some() {
                autofixable += 1;
                " autofix:greenlight"
            } else {
                ""
            };
            if f.line == 0 {
                let _ = writeln!(out, "  file [{} {}{}] {}", sev(run.severity(f)), m.id, fix_tag, f.msg);
            } else {
                let _ = writeln!(out, "  L{}:{} [{} {}{}] {}", f.line, f.col, sev(run.severity(f)), m.id, fix_tag, f.msg);
                if let Some(line_txt) = src_lines.get(f.line.saturating_sub(1) as usize) {
                    let trimmed = line_txt.trim();
                    if !trimmed.is_empty() {
                        let _ = writeln!(out, "    > {trimmed}");
                    }
                }
            }
            if let Some(remedy) = own::remedy(m) {
                let _ = writeln!(out, "    fix: {}", remedy.how_to_fix);
            }
        }
    }
    let _ = writeln!(
        out,
        "SUMMARY: {total} findings ({errors} errors, {warnings} warnings, {autofixable} autofixable) across {files_with} files"
    );
}

/// The keys an own rule's finding has after `message` in the JSON report: `fix` (the edits, or
/// `null`) and `remediation` (what to do, where to read more, how to suppress it).
fn own_json(run: &Run, f: &crate::engine::Finding, id: &str, r: &Remedy, out: &mut String) {
    out.push_str(",\"fix\":");
    match run.fix_of(f).filter(|_| r.autofix != Autofix::None) {
        Some(fix) => {
            let _ = write!(out, "{{\"autofix\":\"{}\",\"edits\":[", r.autofix.name());
            for (n, e) in fix.edits.iter().enumerate() {
                if n > 0 {
                    out.push(',');
                }
                let _ = write!(out, "{{\"start\":{{\"line\":{},\"col\":{}}},\"end\":{{\"line\":{},\"col\":{}}},\"old\":\"", e.from.0, e.from.1, e.to.0, e.to.1);
                json_escape(&e.old, out);
                out.push_str("\",\"new\":\"");
                json_escape(&e.new, out);
                out.push_str("\"}");
            }
            out.push_str("]}");
        }
        None => out.push_str("null"),
    }
    out.push_str(",\"remediation\":{\"how_to_fix\":\"");
    json_escape(r.how_to_fix, out);
    let _ = write!(out, "\",\"explain\":\"greenlight explain {id} --json\",\"suppress\":\"@Suppress(\\\"{id}\\\")\"}}");
}

/// An own rule's SARIF descriptor: its summary, rationale, how to fix it (with the example in the
/// Markdown), its set and whether it is heuristic.
fn own_sarif_rule(m: &RuleMeta, r: &Remedy, out: &mut String) {
    let _ = write!(out, "{{\"id\":\"{}\",\"shortDescription\":{{\"text\":\"", m.id);
    json_escape(r.summary, out);
    out.push_str("\"},\"fullDescription\":{\"text\":\"");
    json_escape(r.rationale, out);
    out.push_str("\"},\"help\":{\"text\":\"");
    json_escape(r.how_to_fix, out);
    out.push_str("\",\"markdown\":\"");
    json_escape(&format!("{}\n\nBefore:\n\n```kotlin\n{}```\n\nAfter:\n\n```kotlin\n{}```\n", r.how_to_fix, r.before, r.after), out);
    let _ = write!(out, "\"}},\"properties\":{{\"tags\":[\"greenlight\",\"{}\"],\"heuristic\":{}}}}}", m.set, r.heuristic);
}

/// A result's SARIF `fixes`: one fix, the edits of one file (columns in UTF-16 units, the end
/// exclusive, as SARIF's default `columnKind` counts them).
fn own_sarif_fix(file: &str, r: &Remedy, fix: &FixEntry, out: &mut String) {
    out.push_str(",\"fixes\":[{\"description\":{\"text\":\"");
    json_escape(r.how_to_fix, out);
    out.push_str("\"},\"artifactChanges\":[{\"artifactLocation\":{\"uri\":\"");
    json_escape(file, out);
    out.push_str("\"},\"replacements\":[");
    for (n, e) in fix.edits.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        let _ = write!(out, "{{\"deletedRegion\":{{\"startLine\":{},\"startColumn\":{},\"endLine\":{},\"endColumn\":{}}},\"insertedContent\":{{\"text\":\"", e.from.0, e.from.1, e.to.0, e.to.1);
        json_escape(&e.new, out);
        out.push_str("\"}}");
    }
    out.push_str("]}]}]");
}
