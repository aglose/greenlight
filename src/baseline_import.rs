//! `greenlight baseline --import`: the baselines detekt, Android lint and ktlint already keep, read
//! and matched to greenlight's findings the way each tool matches its own.
//!
//! - **detekt** (`detekt-baseline.xml`, `<SmellBaseline>`): an entry is `<rule id>:<file name>:<signature>`.
//!   A finding is in the baseline when its own such string is one of the entries (`DefaultBaseline.contains`,
//!   `BaselineResultMapping.filterByBaseline`; the id is `Issue.baselineId`). The file is its *name*,
//!   not its path, and the signature is the entity's (`crate::signature`), so identical findings
//!   share an entry, and a module's baseline holds for every file of that name in the module.
//! - **lint** (`lint-baseline.xml`, `<issues>`): an entry is an issue id, a message and a path. The
//!   line and the line's text are not read (`LintBaseline.readBaselineFile`: "not used for baseline
//!   entry matching"). A reported incident takes the first entry with its id, its exact message and
//!   a path it ends with (`isSamePathSuffix`), and that entry, with the entries of the same issue's
//!   other locations, is used up (`findAndMark`): N entries hold N incidents, wherever they are.
//!   Where several incidents could take an entry, the one on a line that reads like `errorLine1`
//!   takes it, so the findings kept are the ones the baseline was made of.
//! - **ktlint** (`ktlint-baseline.xml`, `<baseline>`): an entry is a file, a line, a column and a rule
//!   (`BaselineKt.isSameAs`: column, line, rule id with `standard:` where it is missing; the message
//!   is not compared). Nothing is used up.
//!
//! An entry whose rule greenlight does not run (not ported, or off in this configuration) is kept
//! as it is in a `#pending` section at the end of the baseline file, and applied the same way when
//! `greenlight check` meets findings of that rule. Entries of a rule that runs and found nothing the
//! entry holds are reported: fixed code, or something greenlight misses.

use crate::baseline::Baseline;
use crate::engine::Run;
use crate::oracle::decode_refs;
use crate::rules::Origin;
use crate::xml::{XmlDoc, XmlFile};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// One entry of another tool's baseline, with where it was found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Foreign {
    /// `<ID>rule:File.kt:signature</ID>`. `scope` is the module (a directory relative to the
    /// root) the baseline belongs to; detekt looked only at its files.
    Detekt { scope: String, rule: String, file: String, sig: String },
    /// An `<issue>`'s id, message, `errorLine1` and the path of its first location, as written.
    /// `deps`: the baseline says `dependencies="true"` (it was made by a module that checks its
    /// dependencies, so an entry may name a file of a module that one depends on, relative to
    /// that module).
    Lint { scope: String, id: String, path: String, message: String, text: String, deps: bool },
    /// An `<error>` of a `<file name>`.
    Ktlint { scope: String, rule: String, path: String, line: u32, col: u32 },
}

impl Foreign {
    pub fn origin(&self) -> Origin {
        match self {
            Foreign::Detekt { .. } => Origin::Detekt,
            Foreign::Lint { .. } => Origin::Lint,
            Foreign::Ktlint { .. } => Origin::Ktlint,
        }
    }

    pub fn rule(&self) -> &str {
        match self {
            Foreign::Detekt { rule, .. } | Foreign::Ktlint { rule, .. } => rule,
            Foreign::Lint { id, .. } => id,
        }
    }

    /// Whether the file this entry is about is surely one `pick` picks (a path relative to the
    /// root). A detekt entry names only the file's name, and a lint entry may match by the end of
    /// its path: those are never sure.
    pub fn names_file(&self, root: &Path, pick: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Foreign::Detekt { .. } => false,
            Foreign::Lint { scope, path, .. } => pick(&join(scope, path)),
            Foreign::Ktlint { scope, path, .. } => {
                let abs = path.strip_prefix(&format!("{}/", root.to_string_lossy())).unwrap_or(path);
                let (a, b) = (join(scope, abs), join("", abs));
                pick(&a) && pick(&b)
            }
        }
    }

    /// Whether the entry is about a Java source file, which greenlight does not read.
    pub fn is_java(&self) -> bool {
        match self {
            Foreign::Detekt { file, .. } => file.ends_with(".java"),
            Foreign::Lint { path, .. } | Foreign::Ktlint { path, .. } => path.ends_with(".java"),
        }
    }

    fn tool(&self) -> &'static str {
        match self {
            Foreign::Detekt { .. } => "detekt",
            Foreign::Lint { .. } => "lint",
            Foreign::Ktlint { .. } => "ktlint",
        }
    }

    /// How an entry reads in a report.
    pub fn describe(&self) -> String {
        match self {
            Foreign::Detekt { rule, file, sig, .. } => format!("{rule}:{file}:{sig}"),
            Foreign::Lint { id, path, message, .. } => format!("{id} {path}: {}", message.lines().next().unwrap_or("")),
            Foreign::Ktlint { rule, path, line, col, .. } => format!("{rule} {path}:{line}:{col}"),
        }
    }

    /// The line of the baseline file's `#pending` section: tab-separated, `\` `\t` `\n` `\r` escaped.
    pub fn encode(&self) -> String {
        let fields: Vec<String> = match self {
            Foreign::Detekt { scope, rule, file, sig } => vec![scope.clone(), rule.clone(), file.clone(), sig.clone()],
            Foreign::Lint { scope, id, path, message, text, deps } => {
                let mut v = vec![scope.clone(), id.clone(), path.clone(), message.clone(), text.clone()];
                // A sixth field only where it says something: a baseline written before it existed reads the same.
                if *deps {
                    v.push("dependencies".into());
                }
                v
            }
            Foreign::Ktlint { scope, rule, path, line, col } => vec![scope.clone(), rule.clone(), path.clone(), line.to_string(), col.to_string()],
        };
        let mut out = format!("#pending\t{}", self.tool());
        for f in fields {
            out.push('\t');
            for c in f.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '\t' => out.push_str("\\t"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    c => out.push(c),
                }
            }
        }
        out
    }

    pub fn decode(line: &str) -> Option<Foreign> {
        let rest = line.strip_prefix("#pending\t")?;
        let mut parts = rest.split('\t');
        let tool = parts.next()?;
        let f: Vec<String> = parts.map(unescape).collect();
        Some(match (tool, f.len()) {
            ("detekt", 4) => Foreign::Detekt { scope: f[0].clone(), rule: f[1].clone(), file: f[2].clone(), sig: f[3].clone() },
            ("lint", 5) => Foreign::Lint { scope: f[0].clone(), id: f[1].clone(), path: f[2].clone(), message: f[3].clone(), text: f[4].clone(), deps: false },
            ("lint", 6) if f[5] == "dependencies" => Foreign::Lint { scope: f[0].clone(), id: f[1].clone(), path: f[2].clone(), message: f[3].clone(), text: f[4].clone(), deps: true },
            ("ktlint", 5) => Foreign::Ktlint { scope: f[0].clone(), rule: f[1].clone(), path: f[2].clone(), line: f[3].parse().ok()?, col: f[4].parse().ok()? },
            _ => return None,
        })
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(c) => out.push(c),
            None => out.push('\\'),
        }
    }
    out
}

// --- reading --------------------------------------------------------------------------------

/// The module a baseline file belongs to: the nearest directory from its own up to the root that
/// holds a Gradle build script, else its own. Relative to the root, `/`-separated, `""` for the root.
pub fn module_scope(file: &Path, root: &Path) -> String {
    let rel_of = |d: &Path| d.strip_prefix(root).ok().map(|r| r.to_string_lossy().replace('\\', "/"));
    let abs = crate::paths::canonical(file).unwrap_or_else(|_| file.to_path_buf());
    let Some(own) = abs.parent() else { return String::new() };
    let mut dir = Some(own);
    while let Some(d) = dir {
        if rel_of(d).is_none() {
            break;
        }
        if d.join("build.gradle").is_file() || d.join("build.gradle.kts").is_file() {
            return rel_of(d).unwrap_or_default();
        }
        dir = d.parent();
    }
    rel_of(own).unwrap_or_default()
}

/// Read a baseline of any of the three tools, told apart by what the file holds: `<SmellBaseline>`
/// is detekt's, `<issues>` lint's, `<baseline>` ktlint's. `Ok(None)` for another file.
pub fn read(path: &Path, root: &Path) -> Result<Option<Vec<Foreign>>, String> {
    let mut src = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    crate::xml::decode_xml(&mut src, &mut Vec::new());
    let mut doc = XmlDoc::default();
    doc.parse(&src);
    let f = XmlFile { path: "", src: &src, doc: &doc, kind: crate::rules::XmlKind::Other };
    let Some(top) = f.root() else { return Ok(None) };
    let scope = module_scope(path, root);
    let attr = |e: u32, name: &[u8]| f.attr_str(e, name).map(decode_refs).unwrap_or_default();
    let mut out = Vec::new();
    match f.name(top) {
        b"SmellBaseline" => {
            for list in f.children(top) {
                if !matches!(f.name(list), b"CurrentIssues" | b"ManuallySuppressedIssues") {
                    continue;
                }
                for id in f.children(list).filter(|&c| f.name(c) == b"ID") {
                    let text = String::from_utf8_lossy(&f.text_content(id)).into_owned();
                    // detekt 2.x: `rule:File.kt:signature`; detekt 1.x: `rule:File.kt$signature`.
                    let (rule, rest) = text.split_once(':').unwrap_or((text.as_str(), ""));
                    let (file, sig) = match rest.find(':') {
                        Some(colon) if rest.find('$').map_or(true, |dollar| colon < dollar) => {
                            (&rest[..colon], &rest[colon + 1..])
                        }
                        // The file's name may hold a `$` (`my-script$3.kts`): the signature starts at
                        // the first `$` that follows a Kotlin file name.
                        _ => match rest.match_indices('$').map(|(i, _)| (&rest[..i], &rest[i + 1..])).find(|(f, _)| f.ends_with(".kt") || f.ends_with(".kts")) {
                            Some((fpart, spart)) => (fpart, spart),
                            None => match rest.split_once(':') {
                                Some((fpart, spart)) => (fpart, spart),
                                None => (rest, ""),
                            },
                        },
                    };
                    out.push(Foreign::Detekt { scope: scope.clone(), rule: rule.to_string(), file: file.to_string(), sig: sig.to_string() });
                }
            }
        }
        b"issues" => {
            let deps = f.attr_str(top, b"dependencies") == Some(b"true");
            let mut seen: HashSet<(String, String, u32, u32, String)> = HashSet::new();
            for e in f.children(top).filter(|&c| f.name(c) == b"issue") {
                let message = attr(e, b"message");
                // lint skips an entry with no message or no path.
                let Some(loc) = f.children(e).find(|&c| f.name(c) == b"location") else { continue };
                let path = attr(loc, b"file");
                if message.trim().is_empty() || path.is_empty() {
                    continue;
                }
                let id = attr(e, b"id");
                let line: u32 = attr(loc, b"line").parse().unwrap_or(0);
                let col: u32 = attr(loc, b"column").parse().unwrap_or(0);
                if line > 0 && !seen.insert((id.clone(), fold(&path), line, col, norm_lint_message(&message))) {
                    continue;
                }
                out.push(Foreign::Lint { scope: scope.clone(), id, path, message, text: attr(e, b"errorLine1"), deps });
            }
        }
        b"baseline" => {
            for file in f.children(top).filter(|&c| f.name(c) == b"file") {
                let name = attr(file, b"name");
                for e in f.children(file).filter(|&c| f.name(c) == b"error") {
                    let rule = attr(e, b"source");
                    out.push(Foreign::Ktlint {
                        scope: scope.clone(),
                        rule: prefix_standard(&rule),
                        path: name.clone(),
                        line: attr(e, b"line").parse().unwrap_or(0),
                        col: attr(e, b"column").parse().unwrap_or(0),
                    });
                }
            }
        }
        _ => return Ok(None),
    }
    Ok(Some(out))
}

/// `RuleId.prefixWithStandardRuleSetIdWhenMissing`.
fn prefix_standard(rule: &str) -> String {
    if rule.contains(':') {
        rule.to_string()
    } else {
        format!("standard:{rule}")
    }
}

/// The files the patterns name: a pattern is a path, or a glob over paths relative to the root
/// (`**/detekt-baseline.xml`; `*` within a name, `**` across directories, `{a,b}`).
pub fn expand(patterns: &[String], root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut walked: Option<Vec<String>> = None;
    for p in patterns {
        let wild = p.contains(['*', '?', '{']);
        if !wild {
            for cand in [PathBuf::from(p), root.join(p)] {
                if cand.is_file() {
                    out.push(cand);
                    break;
                }
            }
            continue;
        }
        let pat = p.strip_prefix(&format!("{}/", root.to_string_lossy())).unwrap_or(p);
        let all = walked.get_or_insert_with(|| {
            let mut v = Vec::new();
            walk(root, "", &mut v);
            v
        });
        for rel in all.iter().filter(|r| crate::glob::glob_match(pat.as_bytes(), r.as_bytes())) {
            if !pat.contains("build") && rel.split('/').any(|s| s == "build") {
                continue;
            }
            out.push(root.join(rel));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Whether any file the patterns name is a ktlint baseline: then ktlint's rules run too, as the
/// entries need them to match.
pub fn has_ktlint_baseline(patterns: &[String], root: &Path) -> bool {
    expand(patterns, root).iter().any(|p| {
        let mut head = vec![0u8; 512];
        let n = std::fs::File::open(p).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
        String::from_utf8_lossy(&head[..n]).contains("<baseline")
    })
}

fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let Ok(ty) = e.file_type() else { continue };
        if ty.is_dir() {
            if !matches!(name.as_str(), ".git" | ".gradle" | "node_modules" | ".idea") {
                walk(&e.path(), &path, out);
            }
        } else if name.ends_with(".xml") {
            out.push(path);
        }
    }
}

// --- matching -------------------------------------------------------------------------------

/// What matching did to one entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Findings the entry holds.
    pub hits: usize,
    /// The entry's rule does not run: nothing to match it against.
    pub inactive: bool,
}

/// `.`/`..` folded away, `/`-separated.
fn fold(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

fn join(scope: &str, rel: &str) -> String {
    if scope.is_empty() || rel.starts_with('/') {
        fold(rel)
    } else {
        fold(&format!("{scope}/{rel}"))
    }
}

fn within(scope: &str, file: &str) -> bool {
    scope.is_empty() || (file.len() > scope.len() && file.starts_with(scope) && file.as_bytes()[scope.len()] == b'/')
}

/// The anchor of a line's text, as the engine computes it (FNV-1a over its bytes without white space).
fn anchor_of(text: &str) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for &b in text.as_bytes() {
        if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
            continue;
        }
        h ^= b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

/// Normalize a lint message for `sameMessage` baseline matching: strip quotes/backticks,
/// collapse runs of ASCII whitespace, and trim trailing spaces/periods.
pub(crate) fn norm_lint_message(msg: &str) -> String {
    let mut out = String::with_capacity(msg.len());
    let mut prev_space = true;
    for c in msg.chars() {
        if matches!(c, '`' | '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201C}' | '\u{201D}') {
            continue;
        }
        if matches!(c, ' ' | '\t' | '\r' | '\n') {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
            continue;
        }
        prev_space = false;
        out.push(c);
    }
    while out.ends_with([' ', '.']) {
        out.pop();
    }
    out
}

/// Whether `file` is a file of a module the baseline's module (`scope`) depends on that the
/// entry's path, as written, names relative to that module. A module that checks its dependencies
/// (`checkDependencies = true`, the baseline's `dependencies="true"`) reports their files too, and
/// lint writes each path relative to the module the file is in; reading the baseline, lint takes
/// any reported file whose path ends with the entry's (`LintBaseline.isSamePathSuffix`).
/// greenlight sees the whole build, so it takes only the files that module's lint run would have
/// seen: those of the modules it depends on.
fn in_dependency(graph: &std::cell::OnceCell<crate::lintopts::ModuleGraph>, root: &Path, scope: &str, file: &str, stripped: &str) -> bool {
    if stripped.is_empty() || file.len() <= stripped.len() || !file.ends_with(stripped) || file.as_bytes()[file.len() - stripped.len() - 1] != b'/' {
        return false;
    }
    let g = graph.get_or_init(|| crate::lintopts::ModuleGraph::scan(root));
    let owner = g.owner(file);
    owner != scope && g.depends_on(scope, owner)
}

/// Whether lint takes the message `new` of a finding of issue `id` for the message `old` of a
/// baseline entry (`LintBaseline.sameMessage`): messages change between lint versions, and some
/// name things that change while the finding stays (the minSdkVersion, an API level). On top of
/// lint's own rules, two messages that differ only in quotes, runs of white space and a trailing
/// period are the same (`norm_lint_message`).
pub fn same_message(id: &str, new: &str, old: &str) -> bool {
    new == old || lint_same_message(id, new, old) || norm_lint_message(new) == norm_lint_message(old)
}

/// `LintBaseline.sameMessage`, issue by issue. The last case's `Detector.sameMessage` (a
/// detector's own say) is left out: no detector of lint-checks overrides it (32.3.2's classes
/// do not name it), only a third-party one could.
fn lint_same_message(id: &str, new: &str, old: &str) -> bool {
    let (n, o): (Vec<char>, Vec<char>) = (new.chars().collect(), old.chars().collect());
    let equivalent = |a: &str, b: &str| strings_equivalent(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>(), 0, 0);
    // `sameSuffixFrom(target, new, old)`: `stringsEquivalent(new, old, i1 + target.length, i2 + ...)`.
    let same_suffix_from = |target: &str| {
        let t: Vec<char> = target.chars().collect();
        let find = |s: &[char]| (0..=s.len().saturating_sub(t.len())).find(|&i| s[i..].starts_with(&t));
        match (find(&n), find(&o)) {
            (Some(i1), Some(i2)) => strings_equivalent(&n, &o, i1 + t.len(), i2 + t.len()),
            _ => false,
        }
    };
    match id {
        "InvalidPackage" => same_suffix_from("not included in"),
        "IconDensities" | "UselessLeaf" | "NonResizeableActivity" | "MinSdkTooLow" => true,
        "ScopedStorage" => same_suffix_from("MANAGE_EXTERNAL_STORAGE"),
        "SmallSp" => same_suffix_from("sp:"),
        "BatteryLife" => {
            let s = "Use of REQUEST_IGNORE_BATTERY_OPTIMIZATIONS";
            old.starts_with(s) && new.starts_with(s)
        }
        "ContentDescription" => equivalent(old.strip_prefix("[Accessibility] ").unwrap_or(old), new),
        "HardcodedText" => equivalent(old.strip_prefix("[I18N] ").unwrap_or(old), new),
        "NewApi" | "InlinedApi" | "UnusedAttribute" => {
            // The symbol in backticks and the kind (`Call`, `Field`, …) decide; the levels do not.
            if new.contains('`') && symbols_match(old, new) && o.len() >= 4 && n.len() >= 4 && o[..4] == n[..4] {
                true
            } else if old == "This Kotlin extension function will be hidden by java.util.SequencedCollection starting in API 35" {
                new.starts_with(old)
            } else {
                let suffix = " (called from ";
                let before = |s: &str| -> Vec<char> { s.rfind(suffix).map_or(s, |i| &s[..i]).chars().collect() };
                strings_equivalent_skipping(&before(old), &before(new), &|s, i| {
                    token_preceded_by(s, "min is ", i, ' ') || token_preceded_by(s, "API level ", i, ' ') || token_preceded_by(s, "version ", i, ' ')
                })
            }
        }
        "ObsoleteSdkInt" => {
            let (s1, s2) = ("Unnecessary; SDK_INT is", "Unnecessary; `SDK_INT` is");
            let starts = |s: &str| s.starts_with(s1) || s.starts_with(s2);
            if starts(old) && old.contains(" is never ") && !starts(new) {
                new.contains(" is never ")
            } else {
                equivalent(old, new)
            }
        }
        "WebpUnsupported" | "OverrideAbstract" | "GetLocales" => strings_equivalent_skipping(&o, &n, &|s, i| token_preceded_by(s, "minSdkVersion is ", i, ' ')),
        "FontValidation" => strings_equivalent_skipping(&o, &n, &|s, i| token_preceded_by(s, "`minSdkVersion`", i, '=')),
        "RestrictedApi" => match old.find('(') {
            Some(i1) => new.find('(') == Some(i1) && old[..i1] == new[..i1],
            None => equivalent(old, new),
        },
        "IconMissingDensityFolder" | "IconXmlAndPng" => same_with_absolute_path(&n, &o),
        "MissingQuantity" => same_suffix_from("should also be defined"),
        "RtlCompat" => strings_equivalent_skipping(&o, &n, &|s, i| token_preceded_by(s, "project specifies ", i, ' ')),
        _ => equivalent(old, new),
    }
}

/// `LintBaseline.stringsEquivalent(s1, s2)`: the same but for backticks, white space, what
/// follows where one of them ends, the rest of a URL and the slash of a path.
fn strings_equivalent(s1: &[char], s2: &[char], start1: usize, start2: usize) -> bool {
    let (mut i1, mut i2) = (start1, start2);
    let (n1, n2) = (s1.len(), s2.len());
    if start1 >= n1 || start2 >= n2 {
        return true;
    }
    let last_index_of = |s: &[char], pat: &[char], from: usize| -> Option<usize> { (0..=from.min(s.len().saturating_sub(pat.len()))).rev().find(|&i| s[i..].starts_with(pat)) };
    let index_of = |s: &[char], c: char, from: usize| -> Option<usize> { (from..s.len()).find(|&i| s[i] == c) };
    loop {
        if s1[i1] != s2[i2] {
            while i1 < n1 && (s1[i1] == '`' || s1[i1].is_whitespace()) {
                i1 += 1;
            }
            while i2 < n2 && (s2[i2] == '`' || s2[i2].is_whitespace()) {
                i2 += 1;
            }
            if i1 == n1 || i2 == n2 {
                return true;
            }
            if s1[i1] != s2[i2] {
                // Inside a URL: the two are the same up to its end.
                let mut resumed = false;
                if let Some(http) = last_index_of(s1, &['h', 't', 't', 'p'], i1) {
                    match (index_of(s1, ' ', http), index_of(s2, ' ', http)) {
                        (Some(b1), Some(b2)) => {
                            if i1 < b1 {
                                i1 = b1;
                                i2 = b2;
                                resumed = true;
                            }
                        }
                        _ => return true,
                    }
                }
                if resumed {
                    continue;
                }
                let slash = |c: char| c == '/' || c == '\\';
                if !(slash(s1[i1]) && slash(s2[i2])) {
                    return false;
                }
            }
        }
        i1 += 1;
        i2 += 1;
        if i1 >= n1 || i2 >= n2 {
            return true;
        }
    }
}

/// `LintBaseline.stringsEquivalent(s1, s2, skipTokenAt)`: the same but for backticks, white space
/// and the tokens `skip` allows to differ.
fn strings_equivalent_skipping(s1: &[char], s2: &[char], skip: &dyn Fn(&[char], usize) -> bool) -> bool {
    let (mut i1, mut i2) = (0, 0);
    let (n1, n2) = (s1.len(), s2.len());
    loop {
        while i1 < n1 && (s1[i1].is_whitespace() || s1[i1] == '`') {
            i1 += 1;
        }
        while i2 < n2 && (s2[i2].is_whitespace() || s2[i2] == '`') {
            i2 += 1;
        }
        if i1 >= n1 {
            return i2 >= n2;
        } else if i2 >= n2 {
            return false;
        }
        if s1[i1] != s2[i2] {
            if !skip(s1, i1) {
                return false;
            }
            while i1 < n1 && !s1[i1].is_whitespace() {
                i1 += 1;
            }
            while i2 < n2 && !s2[i2].is_whitespace() {
                i2 += 1;
            }
        } else {
            i1 += 1;
            i2 += 1;
        }
    }
}

/// `String.tokenPrecededBy(prev, offset, separator)`: whether the token at `offset` comes right after `prev`.
fn token_preceded_by(s: &[char], prev: &str, offset: usize, separator: char) -> bool {
    let mut i = offset;
    while i > 0 && s[i] != separator && s[i - 1] != ' ' {
        i -= 1;
    }
    let p: Vec<char> = prev.chars().collect();
    i >= p.len() && s[i - p.len()..i] == p[..]
}

/// `LintBaseline.symbolsMatch`: the spans in backticks of `s1` are those of `s2`, in order.
fn symbols_match(s1: &str, s2: &str) -> bool {
    let (a, b) = (s1.as_bytes(), s2.as_bytes());
    let tick = |s: &[u8], from: usize| -> Option<usize> { (from..s.len()).find(|&i| s[i] == b'`') };
    let Some(mut start) = tick(a, 0) else { return false };
    let mut start2 = 0;
    loop {
        let Some(end) = tick(a, start + 1) else { return false };
        let Some(st2) = tick(b, start2) else { return false };
        let Some(end2) = tick(b, st2 + 1) else { return false };
        if end2 - st2 != end - start || a[start..end] != b[st2..end2] {
            return false;
        }
        start2 = end2 + 1;
        match tick(a, end + 1) {
            Some(next) => start = next,
            None => return true,
        }
    }
}

/// `LintBaseline.sameWithAbsolutePath(relative, full)`: the two differ only in a path, relative
/// in one and absolute in the other.
fn same_with_absolute_path(relative: &[char], full: &[char]) -> bool {
    if relative.len() > full.len() {
        return false;
    }
    let first = relative.iter().zip(full).take_while(|(a, b)| a == b).count();
    let last = relative.iter().rev().zip(full.iter().rev()).take_while(|(a, b)| a == b).count();
    let Some(len) = relative.len().checked_sub(first + last) else { return true };
    relative[first..first + len] == full[full.len() - last - len..full.len() - last]
}

/// Match entries to the findings `avail` allows, each tool's way. Returns each entry's outcome
/// and which findings are held.
pub fn apply(entries: &[Foreign], run: &Run, root: &Path, active: &dyn Fn(Origin, &str) -> bool, avail: &[bool]) -> (Vec<Outcome>, Vec<bool>) {
    let mut has_imported: HashSet<(Origin, &str)> = HashSet::new();
    for i in 0..run.findings.len() {
        if avail[i] {
            let m = run.metas[run.findings[i].rule as usize];
            if m.set == crate::import::SET {
                has_imported.insert((m.origin, m.id));
            }
        }
    }
    let native_active: Vec<bool> = entries.iter().map(|e| active(e.origin(), e.rule())).collect();
    let mut out: Vec<Outcome> = entries
        .iter()
        .enumerate()
        .map(|(k, e)| Outcome { hits: 0, inactive: !(native_active[k] || has_imported.contains(&(e.origin(), e.rule()))) })
        .collect();
    let mut covered = vec![false; run.findings.len()];
    // A source rule's finding is a detekt finding in a detekt baseline (a plugin's rule).
    let origin = |i: usize| {
        let m = run.metas[run.findings[i].rule as usize];
        if crate::rulesrc::run::origin_is(m, Origin::Detekt) {
            Origin::Detekt
        } else {
            m.origin
        }
    };
    let rule_of = |i: usize| run.metas[run.findings[i].rule as usize].id;
    let file_of = |i: usize| run.files[run.findings[i].file as usize].rel.as_str();

    // detekt: by rule id, file name and signature.
    let mut by_key: HashMap<(&str, &str, &str), Vec<usize>> = HashMap::new();
    let mut names: HashSet<(&str, &str)> = HashSet::new();
    for (k, e) in entries.iter().enumerate() {
        if let Foreign::Detekt { rule, file, sig, .. } = e {
            if !out[k].inactive {
                by_key.entry((rule, file, sig)).or_default().push(k);
                names.insert((rule, file));
            }
        }
    }
    if !by_key.is_empty() {
        let wanted = |i: usize, f: &crate::engine::Finding| {
            let m = run.metas[f.rule as usize];
            avail[i] && crate::rulesrc::run::origin_is(m, Origin::Detekt) && names.contains(&(m.id, run.files[f.file as usize].rel.rsplit('/').next().unwrap_or("")))
        };
        let sigs = crate::signature::all_of_findings(run, root, &wanted);
        for (i, (sig, legacy)) in &sigs {
            if !avail[*i] || origin(*i) != Origin::Detekt {
                continue;
            }
            let file = file_of(*i);
            let name = file.rsplit('/').next().unwrap_or("");
            let rule = rule_of(*i);
            let mut matched = false;
            if let Some(ks) = by_key.get(&(rule, name, sig.as_str())) {
                for &k in ks {
                    let Foreign::Detekt { scope, .. } = &entries[k] else { continue };
                    if within(scope, file) {
                        out[k].hits += 1;
                        covered[*i] = true;
                        matched = true;
                    }
                }
            }
            // A ktlint wrapper finding is named by another entity in detekt 2.0.0-alpha.5/alpha.6
            // (`Finding::alt`): both names are tried, since either release may have written the
            // baseline and the newer name may be another finding's older one.
            if !matched || run.findings[*i].alt != crate::rules::NO_SIG {
                if let Some(lsig) = legacy.as_deref() {
                    if let Some(ks) = by_key.get(&(rule, name, lsig)) {
                        for &k in ks {
                            let Foreign::Detekt { scope, .. } = &entries[k] else { continue };
                            if within(scope, file) {
                                out[k].hits += 1;
                                covered[*i] = true;
                            }
                        }
                    }
                }
            }
        }
    }

    // lint: by id, message (exact, then as `same_message` reads two alike) and path; an entry holds one incident.
    let mut exact_pool: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    let mut by_rule: HashMap<&str, Vec<usize>> = HashMap::new();
    for i in 0..run.findings.len() {
        if avail[i] && origin(i) == Origin::Lint {
            let rule = rule_of(i);
            exact_pool.entry((rule, run.findings[i].msg.as_str())).or_default().push(i);
            by_rule.entry(rule).or_default().push(i);
        }
    }
    // The build's modules, read the first time an entry of a `dependencies="true"` baseline needs them.
    let graph: std::cell::OnceCell<crate::lintopts::ModuleGraph> = std::cell::OnceCell::new();
    for (k, e) in entries.iter().enumerate() {
        let Foreign::Lint { scope, id, path, message, text, deps } = e else { continue };
        if out[k].inactive {
            continue;
        }
        let Some(of_rule) = by_rule.get(id.as_str()) else { continue };
        let resolved = join(scope, path);
        let stripped = path.trim_start_matches(['.', '/', '\\']).replace('\\', "/");
        let anchor = anchor_of(text);
        // (message exact before alike, path exact before suffix before a dependency's, line text alike before not), then source order.
        let pick = |msg_tier: u8, i: usize| {
            let file = file_of(i);
            let tier = if file == resolved {
                0u8
            } else if within(scope, file) && !stripped.is_empty() && file.ends_with(&stripped) {
                1u8
            } else if *deps && in_dependency(&graph, root, scope, file, &stripped) {
                2u8
            } else {
                return None;
            };
            let same_text = run.findings[i].line > 0 && run.findings[i].anchor == anchor && !text.is_empty();
            Some(((msg_tier, tier, !same_text as u8), i))
        };
        let exact = exact_pool.get(&(id.as_str(), message.as_str()));
        let mut best = exact.into_iter().flatten().copied().filter(|&i| !covered[i]).filter_map(|i| pick(0, i)).min();
        if best.is_none() {
            best = of_rule
                .iter()
                .copied()
                .filter(|&i| !covered[i] && run.findings[i].msg != *message && same_message(id, &run.findings[i].msg, message))
                .filter_map(|i| pick(1, i))
                .min();
        }
        if let Some((_, i)) = best {
            covered[i] = true;
            out[k].hits = 1;
        }
    }

    // ktlint: by file, line, column and rule.
    let files: HashSet<&str> = run.files.iter().map(|f| f.rel.as_str()).collect();
    let mut at: HashMap<(String, &str, u32, u32), Vec<usize>> = HashMap::new();
    for (k, e) in entries.iter().enumerate() {
        let Foreign::Ktlint { scope, rule, path, line, col } = e else { continue };
        if out[k].inactive {
            continue;
        }
        let abs = path.strip_prefix(&format!("{}/", root.to_string_lossy())).unwrap_or(path);
        let mut file = join(scope, abs);
        for base in [scope.as_str(), ""] {
            let c = join(base, abs);
            if files.contains(c.as_str()) {
                file = c;
                break;
            }
        }
        at.entry((file, rule.as_str(), *line, *col)).or_default().push(k);
    }
    if !at.is_empty() {
        for i in 0..run.findings.len() {
            if !avail[i] || origin(i) != Origin::Ktlint {
                continue;
            }
            let f = &run.findings[i];
            if let Some(ks) = at.get(&(file_of(i).to_string(), rule_of(i), f.line, f.col)) {
                for &k in ks {
                    out[k].hits += 1;
                }
                covered[i] = true;
            }
        }
    }
    // Unmatched entries for rules only seen via `[import]` stay pending, never stale/gone; so do
    // those about a Java file, which greenlight does not read (only an imported report's findings
    // can take them).
    for (k, o) in out.iter_mut().enumerate() {
        if o.hits == 0 && (!native_active[k] || entries[k].is_java()) {
            o.inactive = true;
        }
    }
    (out, covered)
}

// --- the command ----------------------------------------------------------------------------

/// What the run says of a rule, for the report's reasons: why an entry is kept, or found nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleStatus {
    /// It runs.
    Runs,
    /// It runs, but needs the libraries' types and the run has none (no model, no classpath).
    RunsWithoutTypes,
    /// It needs types, which this run turned off (`--no-types`, `[types] enabled = false`).
    TypesOff,
    /// greenlight has it, but this configuration turns it off.
    Off,
    /// greenlight does not have it.
    NotPorted,
}

/// Why an entry is kept rather than matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kept {
    /// lint's own baseline, which every run reads (`lint { baseline }`), already held the finding.
    OwnLintBaseline,
    Java,
    NeedsTypes,
    Off,
    NotPorted,
}

impl Kept {
    fn label(self) -> &'static str {
        match self {
            Kept::OwnLintBaseline => "already held by the module's own lint baseline, which every run reads (not copied)",
            Kept::Java => "Java source (greenlight does not read .java files)",
            Kept::NeedsTypes => "needs types, which this run turned off",
            Kept::Off => "off in this configuration",
            Kept::NotPorted => "not ported",
        }
    }
}

/// Why an entry of a rule that runs matched nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Missed {
    FileGone,
    OutOfScope,
    NeedsTypes,
    CodeChanged,
    OtherSignature,
    Misses,
}

impl Missed {
    fn label(self) -> &'static str {
        match self {
            Missed::FileGone => "file gone",
            Missed::OutOfScope => "file out of scope (on disk, but not checked in this configuration)",
            Missed::NeedsTypes => "the rule needs the libraries' types, and this run has none (run `greenlight model`)",
            Missed::CodeChanged => "code changed (no line of the file reads like the entry's)",
            Missed::OtherSignature => "different signature or message (greenlight reports the rule in that file, but not this)",
            Missed::Misses => "greenlight misses it (the rule finds nothing of this in the file)",
        }
    }
}

pub struct Report {
    pub text: String,
    pub read: usize,
    pub matched: usize,
    pub pending: usize,
    pub unmatched: usize,
    pub held: usize,
    /// Entries whose finding the module's own lint baseline already held in the run.
    pub own: usize,
    /// The kept entries (`own` too) and those that matched nothing, counted by reason.
    pub kept_why: Vec<(&'static str, usize)>,
    pub missed_why: Vec<(&'static str, usize)>,
}

/// Read the baselines the patterns name, match their entries to the run's findings and add the
/// held findings (as greenlight's fingerprints) and the entries of rules that do not run (as they
/// are) to the baseline at `out`, which keeps what it already holds.
pub fn import(run: &Run, root: &Path, patterns: &[String], out: &Path, active: &dyn Fn(Origin, &str) -> bool) -> Result<Report, String> {
    import_with(run, root, patterns, out, active, &|o, id| if active(o, id) { RuleStatus::Runs } else { RuleStatus::Off })
}

/// `import`, with what the run says of each rule (`status`) to explain the entries kept and those
/// that matched nothing.
pub fn import_with(run: &Run, root: &Path, patterns: &[String], out: &Path, active: &dyn Fn(Origin, &str) -> bool, status: &dyn Fn(Origin, &str) -> RuleStatus) -> Result<Report, String> {
    let files = expand(patterns, root);
    if files.is_empty() {
        return Err(format!("--import: no file matches {}", patterns.join(", ")));
    }
    let mut entries: Vec<Foreign> = Vec::new();
    let mut sources: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut ranges: Vec<(String, usize, usize)> = Vec::new();
    let mut skipped = Vec::new();
    // Multiset union of Foreign::Lint entries per module scope across multiple variant baseline files.
    let mut lint_scope_max: HashMap<(String, String, String, String, u32), usize> = HashMap::new();
    for p in &files {
        let label = p.strip_prefix(root).unwrap_or(p).to_string_lossy().into_owned();
        match read(p, root)? {
            Some(es) => {
                let start = entries.len();
                let mut file_seen: HashMap<(String, String, String, String, u32), usize> = HashMap::new();
                for e in es {
                    if let Foreign::Lint { scope, id, path, message, text, .. } = &e {
                        let key = (scope.clone(), id.clone(), join(scope, path), norm_lint_message(message), anchor_of(text));
                        let n = file_seen.entry(key.clone()).or_insert(0);
                        *n += 1;
                        let prev = lint_scope_max.get(&key).copied().unwrap_or(0);
                        if *n <= prev {
                            continue;
                        }
                    }
                    sources.push(label.clone());
                    entries.push(e);
                }
                for (key, n) in file_seen {
                    let max = lint_scope_max.entry(key).or_insert(0);
                    *max = (*max).max(n);
                }
                ranges.push((label, start, entries.len() - start));
            }
            None => skipped.push(label),
        }
    }
    if ranges.is_empty() {
        return Err(format!("--import: none of the {} file(s) is a detekt, lint or ktlint baseline: {}", skipped.len(), skipped.join(", ")));
    }
    // The entries of a lint baseline the run itself read (`lint { baseline }`) whose findings it
    // already held: the run never shows those findings, and every run will hold them again.
    let mut own_left: HashMap<(&str, &str, String, &str), usize> = HashMap::new();
    for h in &run.lint_held {
        *own_left.entry((h.baseline.as_str(), h.id.as_str(), h.file.clone(), h.msg.as_str())).or_default() += 1;
    }
    let own: Vec<bool> = entries
        .iter()
        .zip(&sources)
        .map(|(e, label)| {
            let Foreign::Lint { id, path, message, .. } = e else { return false };
            let dir = label.rsplit_once('/').map_or("", |(d, _)| d);
            match own_left.get_mut(&(label.as_str(), id.as_str(), join(dir, path), message.as_str())) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    true
                }
                _ => false,
            }
        })
        .collect();
    let judged: Vec<Foreign> = entries.iter().zip(&own).filter(|(_, &o)| !o).map(|(e, _)| e.clone()).collect();
    let all = vec![true; run.findings.len()];
    let (judged_outcomes, covered) = apply(&judged, run, root, active, &all);
    let mut outcomes: Vec<Outcome> = Vec::with_capacity(entries.len());
    let mut next = judged_outcomes.into_iter();
    for &o in &own {
        outcomes.push(if o { Outcome { hits: 0, inactive: true } } else { next.next().unwrap_or_default() });
    }
    let held_findings: Vec<usize> = (0..covered.len()).filter(|&i| covered[i]).collect();
    let pending: Vec<&Foreign> = entries.iter().zip(&outcomes).zip(&own).filter(|((_, o), &own)| o.inactive && !own).map(|((e, _), _)| e).collect();
    let mut baseline = if out.exists() { Baseline::load(out)? } else { Baseline::default() };
    baseline.add_findings(run, &held_findings);
    for e in &pending {
        baseline.add_pending((*e).clone());
    }
    baseline.save(out).map_err(|e| format!("{}: {e}", out.display()))?;

    let kept: Vec<Option<Kept>> = entries
        .iter()
        .zip(&outcomes)
        .zip(&own)
        .map(|((e, o), &own)| {
            if own {
                Some(Kept::OwnLintBaseline)
            } else if !o.inactive {
                None
            } else if e.is_java() {
                Some(Kept::Java)
            } else {
                Some(match status(e.origin(), e.rule()) {
                    RuleStatus::TypesOff => Kept::NeedsTypes,
                    RuleStatus::NotPorted => Kept::NotPorted,
                    _ => Kept::Off,
                })
            }
        })
        .collect();
    let explain = Explain::new(run, root);
    let missed: Vec<Option<Missed>> = entries.iter().zip(&outcomes).map(|(e, o)| (!o.inactive && o.hits == 0).then(|| explain.missed(e, status(e.origin(), e.rule())))).collect();

    let matched = outcomes.iter().filter(|o| !o.inactive && o.hits > 0).count();
    let unmatched = missed.iter().filter(|m| m.is_some()).count();
    let own_n = own.iter().filter(|&&o| o).count();
    let _ = writeln!(text, "greenlight baseline --import: {} baseline file(s), {} entries read", ranges.len(), entries.len());
    for (label, start, n) in &ranges {
        let os = &outcomes[*start..start + n];
        let owned = own[*start..start + n].iter().filter(|&&o| o).count();
        let tool = if *n == 0 { "" } else { entries[*start].tool() };
        let _ = writeln!(
            text,
            "  {label} ({tool}): {n} entries, {} matched, {} kept for rules that do not run, {} matched nothing{}",
            os.iter().filter(|o| !o.inactive && o.hits > 0).count(),
            os.iter().filter(|o| o.inactive).count() - owned,
            os.iter().filter(|o| !o.inactive && o.hits == 0).count(),
            if owned > 0 { format!(", {owned} already held by this baseline in the run") } else { String::new() }
        );
    }
    for s in &skipped {
        let _ = writeln!(text, "  {s}: not a detekt, lint or ktlint baseline, skipped");
    }
    let _ = writeln!(
        text,
        "entries read {}, matched {} (holding {} findings), kept for rules that do not run {}, matched nothing {}{}",
        entries.len(),
        matched,
        held_findings.len(),
        pending.len(),
        unmatched,
        if own_n > 0 { format!(", already held by lint's own baseline {own_n}") } else { String::new() }
    );
    let mut kept_why: BTreeMap<Kept, BTreeMap<(&str, &str), usize>> = BTreeMap::new();
    for (e, k) in entries.iter().zip(&kept) {
        if let Some(k) = k {
            *kept_why.entry(*k).or_default().entry((e.tool(), e.rule())).or_default() += 1;
        }
    }
    if !kept_why.is_empty() {
        let _ = writeln!(text, "Kept, by reason (they hold once the rule runs here; those of lint's own baseline hold while it is read):");
        for (why, rules) in &kept_why {
            let _ = writeln!(text, "  {}: {}", why.label(), rules.values().sum::<usize>());
            for ((tool, rule), n) in rules {
                let _ = writeln!(text, "    {tool} {rule}: {n}");
            }
        }
    }
    if unmatched > 0 {
        let missed_entries: Vec<&Foreign> = entries.iter().zip(&missed).filter(|(_, m)| m.is_some()).map(|(e, _)| e).collect();
        let mut by_rule: BTreeMap<(&str, &str), (usize, usize)> = BTreeMap::new();
        for ((e, o), m) in entries.iter().zip(&outcomes).zip(&missed) {
            if !o.inactive {
                let c = by_rule.entry((e.tool(), e.rule())).or_default();
                c.1 += 1;
                c.0 += m.is_some() as usize;
            }
        }
        let _ = writeln!(text, "Matched nothing, by rule (of the rule's entries):");
        for ((tool, rule), (none, all)) in by_rule.iter().filter(|(_, (none, _))| *none > 0) {
            let _ = writeln!(text, "  {tool} {rule}: {none} of {all}");
        }
        let _ = writeln!(text, "Matched nothing, by reason:");
        let hints = Hints::new(run, root, &missed_entries);
        let mut reasons: Vec<Missed> = missed.iter().flatten().copied().collect();
        reasons.sort();
        reasons.dedup();
        for why in reasons {
            let n = missed.iter().filter(|m| **m == Some(why)).count();
            let _ = writeln!(text, "  {} ({n}):", why.label());
            for (k, m) in missed.iter().enumerate() {
                if *m == Some(why) {
                    let _ = writeln!(text, "    {}: {}{}", sources[k], entries[k].describe(), hints.of(&entries[k], run));
                }
            }
        }
    }
    let _ = writeln!(text, "wrote {} fingerprints and {} entries kept to {}", baseline.count, baseline.pending.len(), out.display());
    let count_kept = |k: Kept| kept.iter().filter(|x| **x == Some(k)).count();
    let kept_counts = kept_why.keys().map(|&k| (k.label(), count_kept(k))).collect();
    let mut missed_counts: Vec<(&'static str, usize)> = Vec::new();
    for m in missed.iter().flatten() {
        match missed_counts.iter_mut().find(|(l, _)| *l == m.label()) {
            Some((_, n)) => *n += 1,
            None => missed_counts.push((m.label(), 1)),
        }
    }
    Ok(Report { text, read: entries.len(), matched, pending: pending.len(), unmatched, held: held_findings.len(), own: own_n, kept_why: kept_counts, missed_why: missed_counts })
}

/// Why an entry of a rule that runs matched nothing, from the run and the files on disk.
struct Explain<'a> {
    run: &'a Run,
    root: &'a Path,
    /// The run's files, and its findings by rule and file.
    files: HashSet<&'a str>,
    by_rule_file: HashSet<(&'a str, &'a str)>,
    /// Kotlin files on disk by name (read the first time a detekt entry needs them).
    on_disk: std::cell::OnceCell<HashMap<String, Vec<String>>>,
    graph: std::cell::OnceCell<crate::lintopts::ModuleGraph>,
}

impl<'a> Explain<'a> {
    fn new(run: &'a Run, root: &'a Path) -> Explain<'a> {
        let files = run.files.iter().map(|f| f.rel.as_str()).collect();
        let by_rule_file = run.findings.iter().map(|f| (run.metas[f.rule as usize].id, run.files[f.file as usize].rel.as_str())).collect();
        Explain { run, root, files, by_rule_file, on_disk: std::cell::OnceCell::new(), graph: std::cell::OnceCell::new() }
    }

    fn missed(&self, e: &Foreign, status: RuleStatus) -> Missed {
        // The run's files the entry may be about, and whether one is on disk where it points.
        let (checked, on_disk): (Vec<&str>, bool) = match e {
            Foreign::Detekt { scope, file, .. } => {
                let checked = self.run.files.iter().map(|f| f.rel.as_str()).filter(|f| within(scope, f) && f.rsplit('/').next() == Some(file.as_str())).collect();
                let disk = self.on_disk.get_or_init(|| {
                    let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
                    walk_sources(&crate::skipped::Skipped::new(self.root), self.root, "", &mut by_name);
                    by_name
                });
                (checked, disk.get(file).is_some_and(|v| v.iter().any(|f| within(scope, f))))
            }
            Foreign::Lint { scope, path, deps, .. } => {
                let resolved = join(scope, path);
                let stripped = path.trim_start_matches(['.', '/', '\\']).replace('\\', "/");
                let checked = self
                    .run
                    .files
                    .iter()
                    .map(|f| f.rel.as_str())
                    .filter(|&f| f == resolved || within(scope, f) && !stripped.is_empty() && f.ends_with(&stripped) || *deps && in_dependency(&self.graph, self.root, scope, f, &stripped))
                    .collect();
                let disk = self.root.join(&resolved).is_file()
                    || *deps && !stripped.is_empty() && {
                        let g = self.graph.get_or_init(|| crate::lintopts::ModuleGraph::scan(self.root));
                        g.modules().iter().any(|m| m != scope && g.depends_on(scope, m) && self.root.join(m).join(&stripped).is_file())
                    };
                (checked, disk)
            }
            Foreign::Ktlint { scope, path, .. } => {
                let abs = path.strip_prefix(&format!("{}/", self.root.to_string_lossy())).unwrap_or(path);
                let cands = [join(scope, abs), join("", abs)];
                let checked = cands.iter().filter_map(|c| self.files.get(c.as_str()).copied()).collect();
                (checked, cands.iter().any(|c| self.root.join(c).is_file()))
            }
        };
        if checked.is_empty() {
            return if on_disk { Missed::OutOfScope } else { Missed::FileGone };
        }
        if status == RuleStatus::RunsWithoutTypes {
            return Missed::NeedsTypes;
        }
        if let Foreign::Lint { text, .. } = e {
            let want = anchor_of(text);
            let reads_alike = |f: &str| std::fs::read_to_string(self.root.join(f)).is_ok_and(|src| src.lines().any(|l| anchor_of(l) == want));
            if !text.trim().is_empty() && !checked.iter().any(|f| reads_alike(f)) {
                return Missed::CodeChanged;
            }
        }
        if checked.iter().any(|f| self.by_rule_file.contains(&(e.rule(), *f))) {
            return Missed::OtherSignature;
        }
        Missed::Misses
    }
}

/// The Kotlin and Java sources under `dir` (build output and tool directories aside), by name.
fn walk_sources(skipped: &crate::skipped::Skipped, dir: &Path, rel: &str, out: &mut HashMap<String, Vec<String>>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let Ok(ty) = e.file_type() else { continue };
        if ty.is_dir() {
            let tool = matches!(name.as_str(), ".git" | ".gradle" | "node_modules" | ".idea" | ".kotlin" | ".greenlight");
            if !tool && (name != "build" || !skipped.is_output(dir, &path)) {
                walk_sources(skipped, &e.path(), &path, out);
            }
        } else if name.ends_with(".kt") || name.ends_with(".kts") || name.ends_with(".java") {
            out.entry(name).or_default().push(path);
        }
    }
}

/// Why an entry may have found nothing, for the report: what greenlight does report of the same rule
/// in a file of the same name (for detekt, the signatures it would have given).
struct Hints {
    by_rule_file: HashMap<(String, String), Vec<usize>>,
    sigs: HashMap<usize, String>,
}

impl Hints {
    fn new(run: &Run, root: &Path, unmatched: &[&Foreign]) -> Hints {
        let name_of = |f: &crate::engine::Finding| run.files[f.file as usize].rel.rsplit('/').next().unwrap_or("").to_string();
        let mut by_rule_file: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for (i, f) in run.findings.iter().enumerate() {
            by_rule_file.entry((run.metas[f.rule as usize].id.to_string(), name_of(f))).or_default().push(i);
        }
        let want: HashSet<(&str, &str)> = unmatched.iter().filter_map(|e| if let Foreign::Detekt { rule, file, .. } = e { Some((rule.as_str(), file.as_str())) } else { None }).collect();
        let sigs = crate::signature::of_findings(run, root, &|_, f| {
            let m = run.metas[f.rule as usize];
            crate::rulesrc::run::origin_is(m, Origin::Detekt) && want.contains(&(m.id, run.files[f.file as usize].rel.rsplit('/').next().unwrap_or("")))
        });
        Hints { by_rule_file, sigs }
    }

    fn of(&self, e: &Foreign, run: &Run) -> String {
        let clip = |s: String| if s.chars().count() > 80 { format!("{}...", s.chars().take(77).collect::<String>()) } else { s };
        let (rule, name) = match e {
            Foreign::Detekt { rule, file, .. } => (rule.clone(), file.clone()),
            Foreign::Lint { id, path, .. } => (id.clone(), path.rsplit('/').next().unwrap_or("").to_string()),
            Foreign::Ktlint { rule, path, .. } => (rule.clone(), path.rsplit('/').next().unwrap_or("").to_string()),
        };
        let Some(v) = self.by_rule_file.get(&(rule, name)) else { return "  [greenlight has no finding of this rule in a file of this name]".to_string() };
        let mut shown: Vec<String> = v
            .iter()
            .take(3)
            .map(|&i| match (e, self.sigs.get(&i)) {
                (Foreign::Detekt { .. }, Some(sig)) => clip(format!("{sig:?}")),
                _ => format!("{}:{}", run.findings[i].line, run.findings[i].col),
            })
            .collect();
        if v.len() > 3 {
            shown.push("...".into());
        }
        format!("  [greenlight reports in a file of this name: {}]", shown.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_line_round_trips() {
        let e = Foreign::Lint { scope: "app".into(), id: "X".into(), path: "../a\tb.kt".into(), message: "two\nlines \\ end".into(), text: String::new(), deps: false };
        // Without `dependencies`, the line is the one earlier versions wrote.
        assert_eq!(e.encode().split('\t').count(), 7);
        assert_eq!(Foreign::decode(&e.encode()), Some(e));
        let e = Foreign::Lint { scope: "app".into(), id: "X".into(), path: "src/A.kt".into(), message: "m".into(), text: "t".into(), deps: true };
        assert_eq!(Foreign::decode(&e.encode()), Some(e));
        let e = Foreign::Ktlint { scope: String::new(), rule: "standard:no-semi".into(), path: "a.kt".into(), line: 3, col: 9 };
        assert_eq!(Foreign::decode(&e.encode()), Some(e));
        let e = Foreign::Detekt { scope: "m".into(), rule: "R".into(), file: "A.kt".into(), sig: "A$fun f: Int".into() };
        assert_eq!(Foreign::decode(&e.encode()), Some(e));
    }

    #[test]
    fn a_detekt_1x_entry_for_a_file_name_with_a_dollar_is_split_after_the_file_name() {
        let dir = std::env::temp_dir().join(format!("greenlight-bl-dollar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("detekt-baseline.xml");
        std::fs::write(
            &path,
            "<?xml version=\"1.0\" ?>\n<SmellBaseline><CurrentIssues>\n<ID>R:my-script$3.kts$s3.my-script$3.kts</ID>\n<ID>R:A.kt$a.A.kt</ID>\n</CurrentIssues></SmellBaseline>\n",
        )
        .unwrap();
        let read = read(&path, &dir).unwrap().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let pairs: Vec<(String, String)> = read.iter().filter_map(|e| if let Foreign::Detekt { file, sig, .. } = e { Some((file.clone(), sig.clone())) } else { None }).collect();
        assert_eq!(pairs, [("my-script$3.kts".to_string(), "s3.my-script$3.kts".to_string()), ("A.kt".to_string(), "a.A.kt".to_string())]);
    }

    fn meta(id: &'static str, origin: Origin) -> &'static crate::rules::RuleMeta {
        Box::leak(Box::new(crate::rules::RuleMeta {
            id,
            origin,
            set: "test",
            default_active: true,
            severity: crate::rules::Severity::Warning,
            default_excludes: &[],
            aliases: &[],
        }))
    }

    /// A run of the given files with findings `(rule, file, line, col, message, line text)`.
    fn run_of(metas: Vec<&'static crate::rules::RuleMeta>, files: &[&str], found: &[(u16, u32, u32, u32, &str, &str)]) -> Run {
        use crate::engine::{FileKind, Finding, SourceFile};
        Run {
            files: files.iter().map(|f| SourceFile { rel: f.to_string(), kind: FileKind::Kotlin }).collect(),
            findings: found
                .iter()
                .map(|&(rule, file, line, col, msg, text)| Finding {
                    rule,
                    file,
                    line,
                    col,
                    msg: msg.to_string(),
                    anchor: anchor_of(text),
                    severity: None,
                    node: u32::MAX,
                    sig: crate::rules::NO_SIG,
                    alt: crate::rules::NO_SIG,
                })
                .collect(),
            stats: Default::default(),
            severities: vec![crate::rules::Severity::Warning; metas.len()],
            metas,
            lint_held: Vec::new(),
            fixes: Vec::new(),
        }
    }

    fn lint(scope: &str, path: &str, message: &str, text: &str) -> Foreign {
        Foreign::Lint { scope: scope.into(), id: "Rule".into(), path: path.into(), message: message.into(), text: text.into(), deps: false }
    }

    #[test]
    fn a_lint_entry_holds_one_finding_wherever_it_is_and_prefers_the_line_that_reads_alike() {
        let run = run_of(
            vec![meta("Rule", Origin::Lint)],
            &["app/src/A.kt", "lib/src/A.kt"],
            &[(0, 0, 3, 1, "m", "first"), (0, 0, 40, 1, "m", "second"), (0, 0, 50, 1, "other", "second"), (0, 1, 3, 1, "m", "first")],
        );
        let active = |_: Origin, _: &str| true;
        let all = vec![true; 4];
        let root = Path::new(".");
        // One entry, naming the second line's text: the finding on it is held, not the first.
        let (o, covered) = apply(&[lint("app", "src/A.kt", "m", "  second ")], &run, root, &active, &all);
        assert_eq!((o[0].hits, covered.clone()), (1, vec![false, true, false, false]));
        // Two entries hold both, a third holds nothing: they are used up. The message is exact.
        let es = [lint("app", "src/A.kt", "m", ""), lint("app", "src/A.kt", "m", ""), lint("app", "src/A.kt", "m", "")];
        let (o, covered) = apply(&es, &run, root, &active, &all);
        assert_eq!((o.iter().map(|o| o.hits).collect::<Vec<_>>(), covered), (vec![1, 1, 0], vec![true, true, false, false]));
        // The module's baseline does not hold another module's file, and `../` reaches a sibling.
        let (_, covered) = apply(&[lint("app", "src/A.kt", "other", ""), lint("app", "../lib/src/A.kt", "m", "")], &run, root, &active, &all);
        assert_eq!(covered, vec![false, false, true, true]);
    }

    /// A build on disk: `settings.gradle.kts` including the modules, each `deps` line a module's
    /// `project(...)` dependencies, and the files listed (empty).
    fn build_on_disk(tag: &str, modules: &[&str], deps: &[(&str, &[&str])], files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("greenlight-import-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let include: Vec<String> = modules.iter().map(|m| format!("\":{m}\"")).collect();
        std::fs::write(root.join("settings.gradle.kts"), format!("include({})\n", include.join(", "))).unwrap();
        for m in modules {
            let ds: Vec<String> = deps.iter().filter(|(from, _)| from == m).flat_map(|(_, to)| to.iter().map(|t| format!("    implementation(project(\":{t}\"))\n"))).collect();
            std::fs::create_dir_all(root.join(m)).unwrap();
            std::fs::write(root.join(m).join("build.gradle.kts"), format!("plugins {{ id(\"com.android.library\") }}\ndependencies {{\n{}}}\n", ds.concat())).unwrap();
        }
        for (f, text) in files {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        crate::paths::canonical(&root).unwrap()
    }

    #[test]
    fn a_dependencies_baseline_holds_a_file_of_a_module_its_own_depends_on_by_its_path_there() {
        // `:app` checks its dependencies; `:feature` is one (through `:mid`), `:other` is not.
        let files = ["app/src/main/java/App.kt", "feature/src/main/java/Lib.kt", "other/src/main/java/Lib.kt"];
        let root = build_on_disk("deps", &["app", "mid", "feature", "other"], &[("app", &["mid"]), ("mid", &["feature"])], &[]);
        let run = run_of(vec![meta("Rule", Origin::Lint)], &files, &[(0, 2, 3, 1, "m", ""), (0, 1, 3, 1, "m", "")]);
        let active = |_: Origin, _: &str| true;
        let deps = |path: &str| Foreign::Lint { scope: "app".into(), id: "Rule".into(), path: path.into(), message: "m".into(), text: String::new(), deps: true };
        // Two entries: the dependency's file is held, the other module's is not.
        let (o, covered) = apply(&[deps("src/main/java/Lib.kt"), deps("src/main/java/Lib.kt")], &run, &root, &active, &[true, true]);
        assert_eq!((o.iter().map(|o| o.hits).collect::<Vec<_>>(), covered), (vec![1, 0], vec![false, true]));
        // Without `dependencies="true"` the entry is the app's own path, as before.
        let (_, covered) = apply(&[lint("app", "src/main/java/Lib.kt", "m", "")], &run, &root, &active, &[true, true]);
        assert_eq!(covered, vec![false, false]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lint_reads_two_messages_alike_where_only_what_changes_between_versions_differs() {
        // The API checks: the symbol and the kind decide, not the levels.
        assert!(same_message("NewApi", "Call requires API level 29 (current min is 26): `android.view.View#setTransitionAlpha`", "Call requires API level 29 (current min is 21): `android.view.View#setTransitionAlpha`"));
        assert!(same_message("InlinedApi", "Field requires API level 31 (current min is 26): `android.view.View#X`", "Field requires API level 30 (current min is 21): `android.view.View#X`"));
        assert!(!same_message("NewApi", "Call requires API level 29 (current min is 26): `android.view.View#a`", "Call requires API level 29 (current min is 26): `android.view.View#b`"));
        assert!(!same_message("NewApi", "Field requires API level 26 (current min is 21): `a.B#C`", "Class requires API level 26 (current min is 21): `a.B#C`"));
        // Without symbols, the tokens after "min is" and "API level" may differ.
        assert!(same_message("UnusedAttribute", "Attribute is only used in API level 26 and higher (current min is 21)", "Attribute is only used in API level 24 and higher (current min is 16)"));
        // Backticks, white space and what follows where one message ends.
        assert!(same_message("SomeIssue", "Use `foo` instead.", "Use foo instead"));
        assert!(!same_message("SomeIssue", "Use foo instead", "Use bar instead"));
        // A URL's tail.
        assert!(same_message("SomeIssue", "See https://a.example/x for why", "See https://a.example/y for why"));
        // Issue by issue.
        assert!(same_message("IconDensities", "anything", "else"));
        assert!(same_message("HardcodedText", "Hardcoded string \"x\", should use `@string` resource", "[I18N] Hardcoded string \"x\", should use `@string` resource"));
        assert!(same_message("RestrictedApi", "Foo.bar can only be called from within the same library (group:a)", "Foo.bar can only be called from within the same library (group:b)"));
        assert!(!same_message("RestrictedApi", "Foo.baz can only be called from within the same library (g)", "Foo.bar can only be called from within the same library (g)"));
        assert!(same_message("ObsoleteSdkInt", "Unnecessary; `Build.VERSION.SDK_INT >= 21` is never true here", "Unnecessary; SDK_INT is never < 21"));
        assert!(same_message("RtlCompat", "Inconsistent alignment specification between `textAlignment` and `gravity` attributes: was `end`, expected `start` (Incompatible direction here); the project specifies 17", "Inconsistent alignment specification between `textAlignment` and `gravity` attributes: was `end`, expected `start` (Incompatible direction here); the project specifies 21"));
    }

    #[test]
    fn the_import_report_says_why_an_entry_is_kept_or_matched_nothing() {
        let root = build_on_disk("why", &["app"], &[], &[("app/src/A.kt", "val x = 1\nfoo()\n"), ("app/src/Out.kt", "foo()\n")]);
        std::fs::write(
            root.join("app/lint-baseline.xml"),
            r#"<issues format="6" by="lint 9.3.2" type="baseline">
    <issue id="Rule" message="m" errorLine1="foo()"><location file="src/A.kt" line="2"/></issue>
    <issue id="Rule" message="another" errorLine1="foo()"><location file="src/A.kt" line="2"/></issue>
    <issue id="Rule" message="m2" errorLine1="bar()"><location file="src/A.kt" line="9"/></issue>
    <issue id="Rule" message="m" errorLine1="foo()"><location file="src/Gone.kt" line="2"/></issue>
    <issue id="Rule" message="m" errorLine1="foo()"><location file="src/Out.kt" line="1"/></issue>
    <issue id="Rule" message="m" errorLine1="foo();"><location file="src/B.java" line="1"/></issue>
    <issue id="Unported" message="u"><location file="src/A.kt" line="1"/></issue>
    <issue id="Off" message="o"><location file="src/A.kt" line="1"/></issue>
    <issue id="Rule" message="held"><location file="src/A.kt" line="1"/></issue>
</issues>
"#,
        )
        .unwrap();
        let mut run = run_of(vec![meta("Rule", Origin::Lint)], &["app/src/A.kt"], &[(0, 0, 2, 1, "m", "foo()")]);
        run.lint_held.push(crate::lintopts::Held { baseline: "app/lint-baseline.xml".into(), id: "Rule".into(), file: "app/src/A.kt".into(), msg: "held".into() });
        let active = |_: Origin, id: &str| id == "Rule";
        let status = |_: Origin, id: &str| match id {
            "Rule" => RuleStatus::Runs,
            "Off" => RuleStatus::Off,
            _ => RuleStatus::NotPorted,
        };
        let out = root.join("greenlight-baseline.txt");
        let r = import_with(&run, &root, &["app/lint-baseline.xml".to_string()], &out, &active, &status).unwrap();
        assert_eq!((r.read, r.matched, r.unmatched, r.own), (9, 1, 4, 1), "{}", r.text);
        let count = |v: &[(&'static str, usize)], k: Kept| v.iter().find(|(l, _)| *l == k.label()).map_or(0, |(_, n)| *n);
        assert_eq!([Kept::OwnLintBaseline, Kept::Java, Kept::Off, Kept::NotPorted].map(|k| count(&r.kept_why, k)), [1, 1, 1, 1], "{}", r.text);
        let missed = |m: Missed| r.missed_why.iter().find(|(l, _)| *l == m.label()).map_or(0, |(_, n)| *n);
        assert_eq!([Missed::OtherSignature, Missed::CodeChanged, Missed::FileGone, Missed::OutOfScope].map(missed), [1, 1, 1, 1], "{}", r.text);
        // What lint's own baseline holds is not copied; the Java, off and unported entries are kept.
        assert_eq!(r.pending, 3, "{}", r.text);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_ktlint_entry_holds_every_finding_at_its_place_and_a_rule_without_a_set_is_standard() {
        let run = run_of(vec![meta("standard:no-semi", Origin::Ktlint)], &["a.kt"], &[(0, 0, 2, 5, "x", ""), (0, 0, 2, 5, "y", ""), (0, 0, 2, 6, "x", "")]);
        let e = Foreign::Ktlint { scope: String::new(), rule: prefix_standard("no-semi"), path: "a.kt".into(), line: 2, col: 5 };
        let (o, covered) = apply(&[e], &run, Path::new("."), &|_, _| true, &[true; 3]);
        assert_eq!((o[0].hits, covered), (2, vec![true, true, false]));
    }

    #[test]
    fn an_entry_of_a_rule_that_does_not_run_is_pending_and_holds_nothing() {
        let run = run_of(vec![meta("standard:no-semi", Origin::Ktlint)], &["a.kt"], &[(0, 0, 2, 5, "x", "")]);
        let e = Foreign::Ktlint { scope: String::new(), rule: "standard:no-semi".into(), path: "a.kt".into(), line: 2, col: 5 };
        let (o, covered) = apply(&[e], &run, Path::new("."), &|_, _| false, &[true]);
        assert_eq!((o[0], covered), (Outcome { hits: 0, inactive: true }, vec![false]));
    }

    #[test]
    fn paths_fold_and_scopes_contain() {
        assert_eq!(join("app", "../core/src/A.kt"), "core/src/A.kt");
        assert_eq!(join("", "./src/A.kt"), "src/A.kt");
        assert!(within("app", "app/src/A.kt"));
        assert!(!within("app", "app2/src/A.kt"));
        assert!(within("", "x"));
    }

    #[test]
    fn norm_lint_message_strips_quotes_collapses_spaces_and_trims_trailing_dot() {
        assert_eq!(norm_lint_message("  Use `View`  \n  or \"Text\". "), "Use View or Text");
        assert_eq!(norm_lint_message("Avoid \u{2018}single\u{2019} and \u{201C}curly\u{201D} 'quotes'..."), "Avoid single and curly quotes");
    }

    #[test]
    fn lint_entry_falls_back_to_normalized_message_and_prefers_exact() {
        let run = run_of(
            vec![meta("Rule", Origin::Lint)],
            &["app/src/A.kt"],
            &[(0, 0, 2, 1, "Use \"bar\" instead.", "a"), (0, 0, 4, 1, "Use 'bar' instead", "b")],
        );
        let active = |_: Origin, _: &str| true;
        let (o, covered) = apply(
            &[lint("app", "src/A.kt", "Use `bar` instead", ""), lint("app", "src/A.kt", "Use 'bar' instead", "")],
            &run,
            Path::new("."),
            &active,
            &[true, true],
        );
        assert_eq!((o[0].hits, o[1].hits), (1, 1));
        assert_eq!(covered, vec![true, true]);

        // Exact match takes priority over normalized match.
        let (_, covered_exact) = apply(
            &[lint("app", "src/A.kt", "Use 'bar' instead", "")],
            &run,
            Path::new("."),
            &active,
            &[true, true],
        );
        assert_eq!(covered_exact, vec![false, true]);
    }

    #[test]
    fn read_deduplicates_positioned_lint_issues_and_keeps_unpositioned() {
        let dir = std::env::temp_dir().join(format!("greenlight-bl-read-dedup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lint-baseline.xml");
        std::fs::write(
            &path,
            r#"<issues format="6">
  <issue id="HardcodedText" message="Hardcoded string &quot;Ok&quot;">
    <location file="res/layout/a.xml" line="4" column="9"/>
  </issue>
  <issue id="HardcodedText" message="Hardcoded string `Ok`">
    <location file="res/layout/a.xml" line="4" column="9"/>
  </issue>
  <issue id="MissingTranslation" message="Missing `x`">
    <location file="res/values/strings.xml"/>
  </issue>
  <issue id="MissingTranslation" message="Missing `x`">
    <location file="res/values/strings.xml"/>
  </issue>
</issues>
"#,
        )
        .unwrap();
        let entries = read(&path, &dir).unwrap().unwrap();
        assert_eq!(entries.len(), 3, "positioned duplicate collapsed, unpositioned kept: {entries:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imported_findings_hold_pending_entries_without_marking_unmatched_stale() {
        static IMP_META: crate::rules::RuleMeta = crate::rules::RuleMeta {
            id: "CustomLintRule",
            origin: Origin::Lint,
            set: "imported",
            default_active: true,
            severity: crate::rules::Severity::Warning,
            default_excludes: &[],
            aliases: &[],
        };
        let run = run_of(vec![&IMP_META], &["app/src/A.kt"], &[(0, 0, 10, 1, "msg here", "")]);
        let entries = [
            Foreign::Lint { scope: "app".into(), id: "CustomLintRule".into(), path: "src/A.kt".into(), message: "msg here".into(), text: String::new(), deps: false },
            Foreign::Lint { scope: "app".into(), id: "CustomLintRule".into(), path: "src/A.kt".into(), message: "fixed or another variant".into(), text: String::new(), deps: false },
        ];
        // Native rule is off: first matches the imported finding, second stays inactive (pending) rather than stale.
        let (o, covered) = apply(&entries, &run, Path::new("."), &|_, _| false, &[true]);
        assert_eq!(covered, vec![true]);
        assert_eq!(o[0], Outcome { hits: 1, inactive: false });
        assert_eq!(o[1], Outcome { hits: 0, inactive: true });
    }
}
