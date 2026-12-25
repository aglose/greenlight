//! Custom rules: a project's own checks, written as data and loaded at run time.
//!
//! A rule pack is a YAML file. Each rule is a Kotlin code pattern (see `pattern`) with conditions,
//! or an XML element/attribute selector, plus the message, severity and files. Packs are read on
//! every run, so changing a rule needs no build, and a pack is versioned with the project (or
//! shared between projects as a file). Custom rules are rules like any other: the same walk, the
//! same baseline, `@Suppress("Id")` / `tools:ignore`, the same reports. `greenlight test-rules PACK`
//! runs the examples each rule carries.
//!
//! ```yaml
//! pack: element            # the rule set name (`@Suppress("element")` silences them all)
//! version: 1.0.0
//! rules:
//!   - id: RunCatchingNotAllowed
//!     message: Use `runCatchingExceptions` or `tryOrNull` instead of `$CALL`.
//!     severity: error
//!     any: ["runCatching($$$)", "$R.mapCatching($$$)"]
//!     report: CALL         # optional: report at a hole instead of the whole match
//!     files: ["**/src/main/**"]
//!     tests:
//!       match: ["fun f() { runCatching { x() } }"]
//!       no-match: ["fun f() { runCatchingExceptions { x() } }"]
//!   - id: NoHardcodedTextColor
//!     language: xml
//!     folders: [layout]
//!     element: "*"
//!     attribute: android:textColor
//!     value: "^#"
//!     message: Use a color resource for `$VALUE`.
//! ```
//!
//! Rules that need more than patterns (state across a class, arithmetic, project-wide facts) are
//! written in Rust against the same API as greenlight's own rules and compiled into a binary with
//! `greenlight::cli::run_with`; see docs/CUSTOM-RULES.md.

pub mod pattern;

use crate::config::RuleConfig;
use crate::kotlin::{KtFile, KtWorkspace, K};
use crate::regex::Regex;
use crate::rules::android;
use crate::rules::{KtRule, LintCheck, Origin, RuleMeta, Severity, Sink, XmlKind};
use crate::xml::{Attr, XmlFile};
use crate::yaml::{self, Yaml};
use pattern::{Bindings, Pattern};
use std::path::Path;

/// A loaded pack.
pub struct Pack {
    pub name: String,
    pub version: String,
    pub path: String,
    pub kt: Vec<Box<dyn KtRule>>,
    pub checks: Vec<Box<dyn LintCheck>>,
    /// Per rule: its id and examples.
    pub tests: Vec<(String, Tests)>,
}

#[derive(Default, Clone)]
pub struct Tests {
    pub matching: Vec<String>,
    pub not_matching: Vec<String>,
}

/// Read a rule pack.
pub fn load(path: &Path) -> Result<Pack, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc = yaml::parse(&text);
    let at = |msg: String| format!("{}: {msg}", path.display());
    let name = doc.get("pack").and_then(|v| v.as_str()).unwrap_or("custom").to_string();
    let version = doc.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let set: &'static str = Box::leak(name.clone().into_boxed_str());
    let mut pack = Pack { name, version, path: path.display().to_string(), kt: Vec::new(), checks: Vec::new(), tests: Vec::new() };
    let Some(Yaml::List(rules)) = doc.get("rules") else {
        return Err(at("a rule pack needs a `rules:` list".into()));
    };
    for (i, r) in rules.iter().enumerate() {
        let id = r.get("id").and_then(|v| v.as_str()).ok_or_else(|| at(format!("rule {} has no `id`", i + 1)))?.to_string();
        let ctx = |msg: String| at(format!("rule {id}: {msg}"));
        let message = r.get("message").and_then(|v| v.as_str()).ok_or_else(|| ctx("no `message`".into()))?.to_string();
        let severity = match r.get("severity").and_then(|v| v.as_str()).unwrap_or("warning") {
            "error" | "fatal" => Severity::Error,
            "warning" => Severity::Warning,
            "info" | "information" | "informational" => Severity::Info,
            other => return Err(ctx(format!("unknown severity `{other}`"))),
        };
        let meta: &'static RuleMeta = Box::leak(Box::new(RuleMeta {
            id: Box::leak(id.clone().into_boxed_str()),
            origin: Origin::Custom,
            set,
            default_active: r.get("active").and_then(|v| v.as_bool()).unwrap_or(true),
            severity,
            default_excludes: &[],
            aliases: &[],
        }));
        let files = r.get("files").map(|v| v.as_str_list()).unwrap_or_default();
        let excludes = r.get("excludes").map(|v| v.as_str_list()).unwrap_or_default();
        let scope = Scope { files, excludes };
        let tests = Tests {
            matching: r.get("tests").and_then(|t| t.get("match")).map(|v| v.as_str_list()).unwrap_or_default(),
            not_matching: r.get("tests").and_then(|t| t.get("no-match")).map(|v| v.as_str_list()).unwrap_or_default(),
        };
        pack.tests.push((id.clone(), tests));
        match r.get("language").and_then(|v| v.as_str()).unwrap_or("kotlin") {
            "kotlin" => pack.kt.push(Box::new(KtPatternRule::new(meta, r, message, scope).map_err(ctx)?)),
            "xml" => pack.checks.push(Box::new(XmlSelectorRule::new(meta, r, message, scope).map_err(ctx)?)),
            other => return Err(ctx(format!("unknown language `{other}` (kotlin or xml)"))),
        }
    }
    Ok(pack)
}

/// Which files a custom rule looks at, beyond the project's own includes and excludes.
#[derive(Clone, Default)]
struct Scope {
    files: Vec<String>,
    excludes: Vec<String>,
}

impl Scope {
    fn wants(&self, path: &str) -> bool {
        let p = path.as_bytes();
        (self.files.is_empty() || self.files.iter().any(|g| crate::glob::glob_match(g.as_bytes(), p)))
            && !self.excludes.iter().any(|g| crate::glob::glob_match(g.as_bytes(), p))
    }
}

/// Fill `$NAME` in a message with what the name is bound to (whitespace folded, long text cut).
fn render(message: &str, mut lookup: impl FnMut(&str) -> Option<String>) -> String {
    let b = message.as_bytes();
    let mut out = String::with_capacity(message.len() + 16);
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'$' {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            if j > i + 1 {
                if let Some(v) = lookup(&message[i + 1..j]) {
                    let folded: String = v.split_whitespace().collect::<Vec<_>>().join(" ");
                    if folded.chars().count() > 80 {
                        out.extend(folded.chars().take(77));
                        out.push_str("...");
                    } else {
                        out.push_str(&folded);
                    }
                    i = j;
                    continue;
                }
            }
        }
        let c = message[i..].chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

fn regex_opt(v: Option<&Yaml>, what: &str) -> Result<Option<Regex>, String> {
    match v.and_then(|v| v.as_str()) {
        Some(s) => Regex::new(s).map(Some).map_err(|e| format!("{what}: {e}")),
        None => Ok(None),
    }
}

/// A node kind by its name in greenlight's tree (`Fun`, `Call`, `NameRef`, …).
fn kind_by_name(name: &str) -> Option<K> {
    let last = K::FunctionLiteral as u8;
    (0..=last).map(|i| {
        // SAFETY: K is repr(u8) with variants numbered 0..=last without gaps.
        unsafe { std::mem::transmute::<u8, K>(i) }
    })
    .find(|k| format!("{k:?}") == name)
}

fn kinds(v: Option<&Yaml>) -> Result<Vec<K>, String> {
    let mut out = Vec::new();
    for name in v.map(|v| v.as_str_list()).unwrap_or_default() {
        out.push(kind_by_name(&name).ok_or_else(|| format!("unknown node kind `{name}`"))?);
    }
    Ok(out)
}

/// A condition on a node: a pattern, or properties, all of which must hold.
enum Cond {
    Pattern(Pattern),
    Kind(Vec<K>),
    /// The node, or the declaration it is, carries one of these annotations (simple names).
    Annotated(Vec<String>),
    /// Its declared name (or, for anything else, its text) matches.
    Name(Regex),
    Text(Regex),
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Not(Box<Cond>),
}

impl Cond {
    fn parse(v: &Yaml) -> Result<Cond, String> {
        if let Some(s) = v.as_str() {
            return Ok(Cond::Pattern(Pattern::new(s)?));
        }
        if let Yaml::List(items) = v {
            return Ok(Cond::Any(items.iter().map(Cond::parse).collect::<Result<_, _>>()?));
        }
        let mut all = Vec::new();
        if let Some(p) = v.get("pattern") {
            all.push(Cond::parse(p)?);
        }
        if let Some(Yaml::List(items)) = v.get("any") {
            all.push(Cond::Any(items.iter().map(Cond::parse).collect::<Result<_, _>>()?));
        }
        if v.get("kind").is_some() {
            all.push(Cond::Kind(kinds(v.get("kind"))?));
        }
        if let Some(a) = v.get("annotated") {
            all.push(Cond::Annotated(a.as_str_list().into_iter().map(|s| s.trim_start_matches('@').to_string()).collect()));
        }
        if let Some(r) = regex_opt(v.get("name"), "name")? {
            all.push(Cond::Name(r));
        }
        if let Some(r) = regex_opt(v.get("regex"), "regex")? {
            all.push(Cond::Text(r));
        }
        if let Some(n) = v.get("not") {
            all.push(Cond::Not(Box::new(Cond::parse(n)?)));
        }
        if all.is_empty() {
            return Err("a condition needs a pattern, any, kind, annotated, name, regex or not".into());
        }
        Ok(if all.len() == 1 { all.pop().unwrap() } else { Cond::All(all) })
    }

    fn holds(&self, f: &KtFile, n: u32) -> bool {
        match self {
            Cond::Pattern(p) => p.matches(f, n).is_some(),
            Cond::Kind(ks) => ks.contains(&f.tree.k(n)),
            Cond::Annotated(names) => {
                let decl = match f.tree.k(n) {
                    K::Annotated => return f.tree.children(n).any(|c| f.tree.k(c) == K::AnnotationEntry && names.iter().any(|w| f.annotation_name(c) == w.as_bytes())),
                    _ => n,
                };
                f.annotations(decl).any(|a| names.iter().any(|w| f.annotation_name(a) == w.as_bytes()))
            }
            Cond::Name(r) => match f.name(n) {
                Some(name) => r.matches(std::str::from_utf8(name).unwrap_or("")),
                None => false,
            },
            Cond::Text(r) => r.contains_match(f.text_str(n)),
            Cond::All(cs) => cs.iter().all(|c| c.holds(f, n)),
            Cond::Any(cs) => cs.iter().any(|c| c.holds(f, n)),
            Cond::Not(c) => !c.holds(f, n),
        }
    }

    fn any_ancestor(&self, f: &KtFile, n: u32) -> bool {
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            if self.holds(f, a) {
                return true;
            }
            p = f.tree.parent_of(a);
        }
        false
    }

    fn any_descendant(&self, f: &KtFile, n: u32) -> bool {
        f.tree.descendants(n).any(|d| self.holds(f, d))
    }
}

/// A condition on what one hole is bound to.
struct Where {
    name: String,
    regex: Option<Regex>,
    not_regex: Option<Regex>,
    kinds: Vec<K>,
    /// The name stands for this declaration, going by the file's imports and package.
    refers_to: Vec<String>,
    /// Typed predicates (resolved via `Sem` when any is set):
    subtype_of: Vec<String>,
    type_is: Vec<String>,
    resolves_to: Vec<String>,
    annotated_with: Vec<String>,
    cond: Option<Cond>,
}

impl Where {
    fn is_typed(&self) -> bool {
        !self.subtype_of.is_empty() || !self.type_is.is_empty() || !self.resolves_to.is_empty() || !self.annotated_with.is_empty()
    }

    fn parse(name: &str, v: &Yaml) -> Result<Where, String> {
        if let Some(s) = v.as_str() {
            // `X: "^[a-z]"` is shorthand for a regex.
            return Ok(Where {
                name: name.into(),
                regex: Some(Regex::new(s)?),
                not_regex: None,
                kinds: Vec::new(),
                refers_to: Vec::new(),
                subtype_of: Vec::new(),
                type_is: Vec::new(),
                resolves_to: Vec::new(),
                annotated_with: Vec::new(),
                cond: None,
            });
        }
        let cond = match v.get("matches") {
            Some(c) => Some(Cond::parse(c)?),
            None => None,
        };
        Ok(Where {
            name: name.into(),
            regex: regex_opt(v.get("regex"), "regex")?,
            not_regex: regex_opt(v.get("not-regex"), "not-regex")?,
            kinds: kinds(v.get("kind"))?,
            refers_to: v.get("refers-to").map(|v| v.as_str_list()).unwrap_or_default(),
            subtype_of: v.get("subtype-of").map(|v| v.as_str_list()).unwrap_or_default(),
            type_is: v.get("type-is").map(|v| v.as_str_list()).unwrap_or_default(),
            resolves_to: v.get("resolves-to").map(|v| v.as_str_list()).unwrap_or_default(),
            annotated_with: v.get("annotated-with").map(|v| v.as_str_list().into_iter().map(|s| s.trim_start_matches('@').to_string()).collect()).unwrap_or_default(),
            cond,
        })
    }

    fn holds(&self, f: &KtFile, b: &Bindings, types: Option<&mut crate::api::Types<'_>>) -> bool {
        let Some((first, last)) = b.get(&self.name) else { return false };
        let text = b.text(f, &self.name).unwrap_or("");
        if let Some(r) = &self.regex {
            if !r.matches(text) {
                return false;
            }
        }
        if let Some(r) = &self.not_regex {
            if r.matches(text) {
                return false;
            }
        }
        if first == u32::MAX {
            return self.kinds.is_empty() && self.refers_to.is_empty() && !self.is_typed() && self.cond.is_none();
        }
        if !self.kinds.is_empty() && !(first == last && self.kinds.contains(&f.tree.k(first))) {
            return false;
        }
        if !self.refers_to.is_empty() {
            let ok = self.refers_to.iter().any(|fq| {
                // Written in full, or a simple name the imports or package resolve to it.
                text == fq.as_str() || (!text.contains('.') && android::refers_to(f, text.as_bytes(), fq))
            });
            if !ok {
                return false;
            }
        }
        if let Some(c) = &self.cond {
            if !(first == last && c.holds(f, first)) {
                return false;
            }
        }
        if self.is_typed() {
            let Some(types) = types else { return false };
            if first != last {
                return false;
            }
            if !self.subtype_of.is_empty() {
                let ok = if matches!(f.tree.k(first), K::Class | K::ObjectDeclaration) {
                    self.subtype_of.iter().any(|fq| types.is_subtype_of(first, fq) == Some(true))
                } else if let Some(ty) = types.type_of_expr(first) {
                    self.subtype_of.iter().any(|fq| ty.fq == *fq || types.class_is_subtype_of(&ty.fq, fq) == Some(true))
                } else {
                    false
                };
                if !ok {
                    return false;
                }
            }
            if !self.type_is.is_empty() {
                let Some(ty) = types.type_of_expr(first) else { return false };
                if !self.type_is.iter().any(|fq| ty.fq == *fq) {
                    return false;
                }
            }
            if !self.resolves_to.is_empty() {
                let call = if f.tree.k(first) == K::Call {
                    first
                } else if matches!(f.tree.k(first), K::DotQualified | K::SafeQualified) {
                    f.tree.last_child(first).unwrap_or(first)
                } else {
                    first
                };
                if !self.resolves_to.iter().any(|fq| types.resolves_to(call, fq) == Some(true)) {
                    return false;
                }
            }
            if !self.annotated_with.is_empty() {
                if !self.annotated_with.iter().any(|fq| types.has_annotation(f, first, fq) == Some(true)) {
                    return false;
                }
            }
        }
        true
    }
}

/// Where a Kotlin rule starts: a code pattern, or nodes of given kinds that meet a condition.
enum Root {
    Pattern(Pattern),
    Select(Vec<K>, Option<Cond>),
}

/// A Kotlin rule made of patterns (or a selector) and conditions.
struct KtPatternRule {
    meta: &'static RuleMeta,
    kinds: &'static [K],
    roots: Vec<Root>,
    wheres: Vec<Where>,
    not: Vec<Cond>,
    inside: Option<Cond>,
    not_inside: Option<Cond>,
    has: Option<Cond>,
    not_has: Option<Cond>,
    /// Rule-level typed predicates (run in the second pass via `Sem` when any is set).
    receiver_subtype: Vec<String>,
    resolves_to: Vec<String>,
    extends: Vec<String>,
    annotated_with: Vec<String>,
    in_composable: Option<bool>,
    typed: bool,
    report: Option<String>,
    message: String,
    scope: Scope,
}

impl KtPatternRule {
    fn new(meta: &'static RuleMeta, r: &Yaml, message: String, scope: Scope) -> Result<KtPatternRule, String> {
        let mut roots = Vec::new();
        if let Some(p) = r.get("pattern").and_then(|v| v.as_str()) {
            roots.push(Root::Pattern(Pattern::new(p)?));
        }
        for p in r.get("any").map(|v| v.as_str_list()).unwrap_or_default() {
            roots.push(Root::Pattern(Pattern::new(&p)?));
        }
        if roots.is_empty() {
            // A selector: nodes of these kinds, with the conditions of a `Cond` map beside it
            // (`regex` on the node's text, `name`, `annotated`).
            let ks = kinds(r.get("kind"))?;
            if ks.is_empty() {
                return Err("a Kotlin rule needs `pattern`, `any`, or `kind`".into());
            }
            let mut conds = Vec::new();
            if let Some(re) = regex_opt(r.get("regex"), "regex")? {
                conds.push(Cond::Text(re));
            }
            if let Some(re) = regex_opt(r.get("name"), "name")? {
                conds.push(Cond::Name(re));
            }
            if let Some(a) = r.get("annotated") {
                conds.push(Cond::Annotated(a.as_str_list().into_iter().map(|s| s.trim_start_matches('@').to_string()).collect()));
            }
            let cond = match conds.len() {
                0 => None,
                1 => conds.pop(),
                _ => Some(Cond::All(conds)),
            };
            roots.push(Root::Select(ks, cond));
        }
        let mut ks: Vec<K> = roots
            .iter()
            .flat_map(|r| match r {
                Root::Pattern(p) => vec![p.root_kind],
                Root::Select(ks, _) => ks.clone(),
            })
            .collect();
        ks.sort();
        ks.dedup();
        let mut wheres = Vec::new();
        if let Some(Yaml::Map(entries)) = r.get("where") {
            for (name, v) in entries {
                wheres.push(Where::parse(name.trim_start_matches('$'), v)?);
            }
        }
        let cond = |key: &str| -> Result<Option<Cond>, String> { r.get(key).map(Cond::parse).transpose() };
        let not = match r.get("not") {
            Some(Yaml::List(items)) => items.iter().map(Cond::parse).collect::<Result<_, _>>()?,
            Some(v) => vec![Cond::parse(v)?],
            None => Vec::new(),
        };
        let report = r.get("report").and_then(|v| v.as_str()).map(|s| s.trim_start_matches('$').to_string());
        // A name the conditions or the report use must be a hole of every pattern, or the rule
        // would quietly never fire.
        let used: Vec<&str> = wheres.iter().map(|w| w.name.as_str()).chain(report.as_deref()).collect();
        for p in roots.iter().filter_map(|r| match r {
            Root::Pattern(p) => Some(p),
            Root::Select(..) => None,
        }) {
            let holes = p.holes();
            if let Some(missing) = used.iter().find(|n| !holes.iter().any(|h| h == *n)) {
                return Err(format!("`${missing}` is not a hole of pattern `{}`", p.text));
            }
        }
        let receiver_subtype = r.get("receiver-subtype").map(|v| v.as_str_list()).unwrap_or_default();
        let resolves_to = r.get("resolves-to").map(|v| v.as_str_list()).unwrap_or_default();
        let extends = r.get("extends").map(|v| v.as_str_list()).unwrap_or_default();
        let annotated_with: Vec<String> = r.get("annotated-with").map(|v| v.as_str_list().into_iter().map(|s| s.trim_start_matches('@').to_string()).collect()).unwrap_or_default();
        let in_composable = r.get("in-composable").and_then(|v| v.as_bool());
        let typed = !receiver_subtype.is_empty()
            || !resolves_to.is_empty()
            || !extends.is_empty()
            || !annotated_with.is_empty()
            || in_composable.is_some()
            || wheres.iter().any(Where::is_typed);
        Ok(KtPatternRule {
            meta,
            kinds: Box::leak(ks.into_boxed_slice()),
            roots,
            wheres,
            not,
            inside: cond("inside")?,
            not_inside: cond("not-inside")?,
            has: cond("has")?,
            not_has: cond("not-has")?,
            receiver_subtype,
            resolves_to,
            extends,
            annotated_with,
            in_composable,
            typed,
            report,
            message,
            scope,
        })
    }

    fn eval_node(&self, f: &KtFile, n: u32, mut types: Option<&mut crate::api::Types<'_>>, out: &mut Sink) {
        let k = f.tree.k(n);
        for root in &self.roots {
            let (b, first) = match root {
                Root::Pattern(p) => {
                    if p.root_kind != k {
                        continue;
                    }
                    match p.matches(f, n) {
                        Some((b, first, _)) => (b, first),
                        None => continue,
                    }
                }
                Root::Select(ks, cond) => {
                    if !ks.contains(&k) || cond.as_ref().is_some_and(|c| !c.holds(f, n)) {
                        continue;
                    }
                    (Bindings::default(), n)
                }
            };
            if !self.scope.wants(f.path) {
                return;
            }
            if !self.wheres.iter().all(|w| w.holds(f, &b, types.as_deref_mut())) || self.not.iter().any(|c| c.holds(f, n)) {
                continue;
            }
            if self.inside.as_ref().is_some_and(|c| !c.any_ancestor(f, n)) || self.not_inside.as_ref().is_some_and(|c| c.any_ancestor(f, n)) {
                continue;
            }
            if self.has.as_ref().is_some_and(|c| !c.any_descendant(f, n)) || self.not_has.as_ref().is_some_and(|c| c.any_descendant(f, n)) {
                continue;
            }
            if self.typed {
                let Some(t) = types.as_deref_mut() else { continue };
                if !self.check_rule_types(f, n, t) {
                    continue;
                }
            }
            let at = match &self.report {
                Some(name) => match b.get(name) {
                    Some((x, _)) if x != u32::MAX => x,
                    _ => first,
                },
                None => first,
            };
            let msg = render(&self.message, |name| b.text(f, name).map(str::to_string));
            out.at(n, f.span(at).0, msg);
            // One finding per node, whichever pattern matched first.
            return;
        }
    }

    fn check_rule_types(&self, f: &KtFile, n: u32, types: &mut crate::api::Types<'_>) -> bool {
        let call_node = if f.tree.k(n) == K::Call {
            Some(n)
        } else if matches!(f.tree.k(n), K::DotQualified | K::SafeQualified) {
            f.tree.last_child(n).filter(|&c| f.tree.k(c) == K::Call)
        } else {
            None
        };
        if !self.receiver_subtype.is_empty() {
            let recv_ty = call_node.and_then(|c| types.receiver_type(c)).or_else(|| {
                matches!(f.tree.k(n), K::DotQualified | K::SafeQualified)
                    .then(|| f.tree.first_child(n).and_then(|r| types.type_of_expr(r)))
                    .flatten()
            });
            let Some(ty) = recv_ty else { return false };
            if !self.receiver_subtype.iter().any(|fq| ty.fq == *fq || types.class_is_subtype_of(&ty.fq, fq) == Some(true)) {
                return false;
            }
        }
        if !self.resolves_to.is_empty() {
            let Some(c) = call_node else { return false };
            if !self.resolves_to.iter().any(|fq| types.resolves_to(c, fq) == Some(true)) {
                return false;
            }
        }
        if !self.extends.is_empty() {
            if !self.extends.iter().any(|fq| types.is_subtype_of(n, fq) == Some(true)) {
                return false;
            }
        }
        if !self.annotated_with.is_empty() {
            if !self.annotated_with.iter().any(|fq| types.has_annotation(f, n, fq) == Some(true)) {
                return false;
            }
        }
        if let Some(want) = self.in_composable {
            if types.is_in_composable(n) != Some(want) {
                return false;
            }
        }
        true
    }
}

impl KtRule for KtPatternRule {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn configure(&mut self, _cfg: &RuleConfig) {}

    fn kinds(&self) -> &'static [K] {
        if self.typed { &[] } else { self.kinds }
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if !self.typed {
            self.eval_node(f, n, None, out);
        }
    }

    fn sem_kinds(&self) -> &'static [K] {
        if self.typed { self.kinds } else { &[] }
    }

    fn sem_node(&self, cx: &mut crate::sem::Sem, n: u32, out: &mut Sink) {
        if self.typed {
            let f = cx.f;
            let mut r = crate::api::SemResolver { sem: cx };
            let mut types = crate::api::Types { r: &mut r };
            self.eval_node(f, n, Some(&mut types), out);
        }
    }
}

/// An XML rule: an element (and maybe an attribute of it) that must not, or must, look a way.
struct XmlSelectorRule {
    metas: &'static [&'static RuleMeta],
    kinds: &'static [XmlKind],
    elements: &'static [&'static str],
    attribute: Option<String>,
    value: Option<Regex>,
    missing: Vec<String>,
    parent: Option<String>,
    message: String,
    scope: Scope,
}

fn xml_kind(name: &str) -> Option<XmlKind> {
    Some(match name {
        "manifest" => XmlKind::Manifest,
        "layout" => XmlKind::Layout,
        "values" => XmlKind::Values,
        "drawable" => XmlKind::Drawable,
        "mipmap" => XmlKind::Mipmap,
        "menu" => XmlKind::Menu,
        "xml" => XmlKind::Xml,
        "navigation" => XmlKind::Navigation,
        "color" => XmlKind::Color,
        "anim" => XmlKind::Anim,
        "animator" => XmlKind::Animator,
        "transition" => XmlKind::Transition,
        "font" => XmlKind::Font,
        "raw" => XmlKind::Raw,
        _ => return None,
    })
}

impl XmlSelectorRule {
    fn new(meta: &'static RuleMeta, r: &Yaml, message: String, scope: Scope) -> Result<XmlSelectorRule, String> {
        let folders = r.get("folders").map(|v| v.as_str_list()).unwrap_or_default();
        let kinds: Vec<XmlKind> = if folders.is_empty() {
            crate::rules::ALL_XML.to_vec()
        } else {
            folders.iter().map(|f| xml_kind(f).ok_or_else(|| format!("unknown folder type `{f}`"))).collect::<Result<_, _>>()?
        };
        let element = r.get("element").and_then(|v| v.as_str()).unwrap_or("*").to_string();
        let attribute = r.get("attribute").and_then(|v| v.as_str()).map(str::to_string);
        let missing = r.get("missing").map(|v| v.as_str_list()).unwrap_or_default();
        if attribute.is_none() && missing.is_empty() && r.get("parent").is_none() && element == "*" {
            return Err("an XML rule needs at least one of `element`, `attribute`, `missing`, `parent`".into());
        }
        Ok(XmlSelectorRule {
            metas: Box::leak(vec![meta].into_boxed_slice()),
            kinds: Box::leak(kinds.into_boxed_slice()),
            elements: Box::leak(vec![&*Box::leak(element.into_boxed_str())].into_boxed_slice()),
            attribute,
            value: regex_opt(r.get("value"), "value")?,
            missing,
            parent: r.get("parent").and_then(|v| v.as_str()).map(str::to_string),
            message,
            scope,
        })
    }
}

impl LintCheck for XmlSelectorRule {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        self.metas
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        self.kinds
    }

    fn elements(&self) -> &'static [&'static str] {
        self.elements
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if !self.scope.wants(f.path) {
            return;
        }
        if let Some(p) = &self.parent {
            match f.parent(e) {
                Some(pe) if f.name(pe) == p.as_bytes() => {}
                _ => return,
            }
        }
        let issue = self.metas[0];
        let element = f.name_str(e);
        let mut hit: Option<(&Attr, &str)> = None;
        if let Some(name) = &self.attribute {
            let Some(a) = f.attr(e, name.as_bytes()) else { return };
            let value = std::str::from_utf8(f.attr_value(a)).unwrap_or("");
            if let Some(r) = &self.value {
                if !r.contains_match(value) {
                    return;
                }
            }
            hit = Some((a, value));
        }
        let absent: Vec<&str> = self.missing.iter().filter(|m| f.attr(e, m.as_bytes()).is_none()).map(String::as_str).collect();
        if !self.missing.is_empty() && absent.is_empty() {
            return;
        }
        let msg = render(&self.message, |name| match name {
            "ELEMENT" => Some(element.to_string()),
            "ATTRIBUTE" => self.attribute.clone(),
            "VALUE" => hit.map(|(_, v)| v.to_string()),
            "MISSING" => Some(absent.join(", ")),
            _ => None,
        });
        match hit {
            Some((a, _)) => out.report_attr(issue, e, a, msg),
            None => out.report_elem(issue, f, e, msg),
        }
    }
}

/// Run the examples of every rule of a pack. Returns one line per failure.
pub fn run_tests(pack: &Pack) -> Vec<String> {
    let mut failures = Vec::new();
    for (id, tests) in &pack.tests {
        let Some(rule) = pack.kt.iter().find(|r| r.meta().id == id) else {
            if !tests.matching.is_empty() || !tests.not_matching.is_empty() {
                failures.push(format!("{id}: examples are only run for Kotlin rules"));
            }
            continue;
        };
        for (code, want) in tests.matching.iter().map(|c| (c, true)).chain(tests.not_matching.iter().map(|c| (c, false))) {
            let n = count(rule.as_ref(), code);
            if (n > 0) != want {
                failures.push(format!("{id}: expected {} in:\n    {}\n  found {n}", if want { "a finding" } else { "no finding" }, code.replace('\n', "\n    ")));
            }
        }
    }
    failures
}

/// Findings a Kotlin rule makes in a snippet (a file, or statements wrapped in a function).
fn count(rule: &dyn KtRule, code: &str) -> usize {
    let mut ws = KtWorkspace::default();
    ws.parse(code.as_bytes());
    let src: String = if ws.syntax_errors > 0 { format!("fun __greenlight_example() {{\n{code}\n}}\n") } else { code.to_string() };
    ws.parse(src.as_bytes());
    let f = KtFile::new("Example.kt", src.as_bytes(), &ws.lexed, &ws.tree);
    let mut sink = Sink::new();
    let kinds = rule.kinds();
    rule.file(&f, &mut sink);
    for n in 0..ws.tree.len() {
        if kinds.contains(&ws.tree.k(n)) {
            rule.node(&f, n, &mut sink);
        }
    }
    let sem_kinds = rule.sem_kinds();
    if !sem_kinds.is_empty() || rule.wants_sem_file() {
        let stub = crate::sem::stub::extract(&f, 0);
        let cp = crate::classpath::Classpath::open(&[]);
        let world = crate::sem::stub::World::build(vec![stub], cp, false);
        if let Some(fs) = world.file_stub(0) {
            let mut cache = crate::sem::Cache::default();
            let mut cx = crate::sem::Sem::new(&f, &world, fs, &mut cache);
            if rule.wants_sem_file() {
                rule.sem_file(&mut cx, &mut sink);
            }
            for n in 0..ws.tree.len() {
                if sem_kinds.contains(&ws.tree.k(n)) {
                    rule.sem_node(&mut cx, n, &mut sink);
                }
            }
        }
    }
    sink.raw.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(yaml: &str) -> Pack {
        let dir = std::env::temp_dir().join(format!("greenlight-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("{}.yml", yaml.len()));
        std::fs::write(&p, yaml).unwrap();
        load(&p).unwrap()
    }

    #[test]
    fn element_x_rules_as_patterns() {
        let p = pack(
            r#"
pack: element
rules:
  - id: RunCatchingNotAllowed
    message: Use `runCatchingExceptions` or `tryOrNull` instead of `runCatching`.
    any: ["runCatching($$$)", "$R.mapCatching($$$)", "mapCatching($$$)"]
    tests:
      match:
        - "fun f() { runCatching { x() } }"
        - "fun f() { val r = runCatching(::g) }"
        - "fun f() { result.mapCatching { it + 1 } }"
      no-match:
        - "fun f() { runCatchingExceptions { x() } }"
        - "fun runCatching() = 1"
  - id: NoRunBlocking
    message: Don't block in a composable.
    pattern: runBlocking($$$)
    inside:
      kind: [Fun]
      annotated: [Composable]
    tests:
      match: ["@Composable fun Screen() { runBlocking { } }"]
      no-match: ["fun screen() { runBlocking { } }"]
  - id: EmptyCatch
    message: Empty catch of `$E`.
    pattern: "try { $$$ } catch ($E: $T) { }"
    tests:
      match: ["fun f() { try { a() } catch (e: Exception) { } }"]
      no-match: ["fun f() { try { a() } catch (e: Exception) { log(e) } }"]
"#,
        );
        let failures = run_tests(&p);
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn a_packs_rule_set_is_not_noted_as_unknown() {
        let dir = std::env::temp_dir().join(format!("greenlight-pack-set-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("rules.yml");
        std::fs::write(&p, "pack: house\nrules:\n  - id: NoFoo\n    message: No foo.\n    pattern: foo()\n").unwrap();
        let mut cfg = crate::config::Config::new(dir.clone());
        cfg.rule_packs = vec![p];
        cfg.detekt = crate::yaml::parse("house:\n  active: true\n  NoFoo:\n    active: true\nother:\n  NoBar:\n    active: true\n");
        let engine = crate::engine::Engine::new(cfg);
        let _ = std::fs::remove_dir_all(&dir);
        let notes: Vec<&String> = engine.cfg.warnings.iter().filter(|w| w.contains("rule set `")).collect();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("`other`"), "{notes:?}");
    }

    #[test]
    fn messages() {
        assert_eq!(render("Use `$A` not `$B`", |n| (n == "A").then(|| "x  +\n y".to_string())), "Use `x + y` not `$B`");
    }

    #[test]
    fn errors_name_the_rule() {
        let dir = std::env::temp_dir().join(format!("greenlight-pack-err-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("bad.yml");
        std::fs::write(&p, "rules:\n  - id: Bad\n    message: m\n    pattern: \"fun (\"\n").unwrap();
        let e = load(&p).err().unwrap();
        assert!(e.contains("rule Bad") && e.contains("not valid Kotlin"), "{e}");
        std::fs::write(&p, "rules:\n  - id: Unbound\n    message: m\n    pattern: f($$$)\n    where:\n      F: x\n").unwrap();
        let e = load(&p).err().unwrap();
        assert!(e.contains("`$F` is not a hole"), "{e}");
    }

    #[test]
    fn declaration_name_where_and_multiline_pack_tests_work() {
        let dir = std::env::temp_dir().join(format!("greenlight-pack-name-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("naming.yml");
        std::fs::write(
            &p,
            "\
rules:
  - id: BadFunName
    message: \"Bad fun name `$F`\"
    pattern: fun $F($$$)
    where:
      F:
        not-regex: \"^[a-z].*\"
    tests:
      match:
        - |
          @Composable
          private fun BadName() {
              Unit
          }
      no-match:
        - |
          @Composable
          private fun goodName() {
              Unit
          }
  - id: BadClassName
    message: \"Bad class `$C`\"
    pattern: class $C
    where:
      C:
        not-regex: \"^[A-Z].*\"
    tests:
      match:
        - |
          private class badClass
      no-match:
        - |
          private class GoodClass
",
        )
        .unwrap();
        let pack = load(&p).unwrap();
        let failures = run_tests(&pack);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(failures.is_empty(), "unexpected pack test failures: {}", failures.join("\n"));
    }

    #[test]
    fn typed_declarative_yaml_predicates_work() {
        let p = pack(
            r#"
pack: typed_team
rules:
  - id: NoDirectDbCall
    message: "Do not call `$R.exec()` on a Database subtype."
    pattern: "$R.exec($$$)"
    where:
      R:
        subtype-of: ["app.Database"]
    tests:
      match:
        - "package app\nopen class Database { fun exec(q: String) {} }\nclass AppDb : Database()\nfun f(db: AppDb) { db.exec(\"SELECT 1\") }"
      no-match:
        - "package app\nclass Helper { fun exec(q: String) {} }\nfun f(h: Helper) { h.exec(\"SELECT 1\") }"
  - id: ViewModelMustBeNamed
    message: "ViewModel subclass `$C` must end with ViewModel."
    kind: [Class]
    extends: ["app.BaseViewModel"]
    not:
      name: ".*ViewModel$"
    tests:
      match:
        - "package app\nopen class BaseViewModel\nclass HomeController : BaseViewModel()"
      no-match:
        - "package app\nopen class BaseViewModel\nclass HomeViewModel : BaseViewModel()"
  - id: ForbiddenHelperCall
    message: "Do not call legacy helper."
    pattern: "legacyCall($$$)"
    resolves-to: ["legacy.legacyCall"]
    tests:
      match:
        - "package legacy\nfun legacyCall() {}\nfun f() { legacyCall() }"
      no-match:
        - "package modern\nfun legacyCall() {}\nfun f() { legacyCall() }"
"#,
        );
        let failures = run_tests(&p);
        assert!(failures.is_empty(), "typed YAML rule failures:\n{}", failures.join("\n"));
    }
}
