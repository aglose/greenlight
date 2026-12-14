//! `internal:ktlint-suppression` (`KtlintSuppressionRule`, the engine's own rule, which every run
//! has): what ktlint 1.8.0 says about the ways of suppressing its rules.
//!
//! - In an annotation's argument, a string `"ktlint:<id>"` naming no loaded rule: "Ktlint rule with
//!   id '…' is unknown or not loaded"; one without its rule set (`"ktlint:no-semi"`): "Identifier
//!   to suppress ktlint rule must be fully qualified with the rule set id".
//! - `ktlint-disable` and `ktlint-enable` comments, which 1.8.0 no longer honours: each is reported
//!   as deprecated or obsolete (with the unknown rule ids a `ktlint-disable` names), and a
//!   `// ktlint-disable` on a line of its own as ignored.
//!
//! The rules ktlint knows are the ones loaded in the run, which greenlight cannot know beyond the
//! standard set: an id of another rule set (`ktlint:compose:…`) is taken as loaded. That is a miss
//! when ktlint runs without that rule set, and right when it runs with it.
//!
//! Its findings are never suppressed (`IgnoreKtlintSuppressions`).

use super::util::*;
use crate::kotlin::token::CommentKind;
use crate::rules::prelude::*;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

const DISABLE: &str = "ktlint-disable";
const ENABLE: &str = "ktlint-enable";

/// ktlint's `qualifiedRuleIdString`: `ktlint:` dropped, `standard` when no rule set is named,
/// `experimental` read as `standard`.
fn qualified(id: &str) -> String {
    let s = id.strip_prefix("ktlint:").unwrap_or(id);
    let (set, rule) = match s.split_once(':') {
        Some((a, b)) => (a, b),
        None => ("standard", s),
    };
    let set = if set == "experimental" { "standard" } else { set };
    format!("{set}:{rule}")
}

/// Whether ktlint, with its standard rules loaded, knows this qualified id (another rule set's
/// ids are taken as known).
fn known(q: &str) -> bool {
    match q.strip_prefix("standard:") {
        Some(_) => super::inventory::METAS.iter().any(|m| m.id == q),
        None => true,
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("internal:ktlint-suppression")
    }

    fn file(&self, f: &KtFile, out: &mut Sink) {
        let has_ktlint = match f.utf8 {
            Some(s) => s.contains("ktlint"),
            None => crate::classpath::contains(f.src, b"ktlint"),
        };
        if !has_ktlint {
            return;
        }
        annotations(f, out);
        directives(f, out);
    }
}

fn annotations(f: &KtFile, out: &mut Sink) {
    let tree = f.tree;
    for n in 0..tree.len() as u32 {
        if tree.k(n) != K::StringTemplate {
            continue;
        }
        let text = f.text_str(n);
        if !text.strip_prefix('"').unwrap_or(text).starts_with("ktlint:") {
            continue;
        }
        // Inside a value argument that is inside an annotation.
        let Some(arg) = tree.ancestor(n, &[K::ValueArgument]) else { continue };
        if tree.ancestor(arg, &[K::Annotation, K::AnnotationEntry]).is_none() {
            continue;
        }
        let Some(entry) = tree.descendants(n).find(|&d| tree.k(d) == K::LiteralStringEntry) else { continue };
        let et = f.text_str(entry);
        let prefixed = if et == "\"ktlint\"" || et == "ktlint" { "ktlint".to_string() } else { format!("ktlint:{}", qualified(et.trim_matches('"'))) };
        let off = f.span(entry).0;
        if !known(&qualified(&prefixed)) {
            out.ktlint(off, format!("Ktlint rule with id '{prefixed}' is unknown or not loaded"));
        } else if prefixed != et {
            out.ktlint(off, "Identifier to suppress ktlint rule must be fully qualified with the rule set id");
        }
    }
}

struct Directive {
    comment: u32,
    enable: bool,
    /// What follows `ktlint-disable`/`ktlint-enable` in the comment's trimmed text.
    ids: String,
    offset: u32,
}

fn directive(f: &KtFile, c: u32) -> Option<Directive> {
    let cm = f.lexed.comments[c as usize];
    let raw = std::str::from_utf8(&f.src[cm.start as usize..cm.end as usize]).ok()?;
    let body = match cm.kind {
        CommentKind::Line => raw.strip_prefix("//").unwrap_or(raw),
        CommentKind::Block => {
            let r = raw.strip_prefix("/*").unwrap_or(raw);
            r.strip_suffix("*/").unwrap_or(r)
        }
        _ => return None,
    };
    let body = body.trim_matches(kt_whitespace);
    let (enable, rest) = if let Some(r) = body.strip_prefix(DISABLE) {
        (false, r)
    } else if let Some(r) = body.strip_prefix(ENABLE) {
        (true, r)
    } else {
        return None;
    };
    let id = if enable { ENABLE } else { DISABLE };
    let offset = cm.start + raw.find(id)? as u32;
    Some(Directive { comment: c, enable, ids: rest.to_string(), offset })
}

fn directives(f: &KtFile, out: &mut Sink) {
    let n = f.lexed.comments.len() as u32;
    for c in 0..n {
        let Some(d) = directive(f, c) else { continue };
        if d.enable {
            out.ktlint(d.offset, "Directive 'ktlint-enable' is obsolete after migrating to suppress annotations");
            continue;
        }
        let cm = f.lexed.comments[c as usize];
        if cm.kind == CommentKind::Line && prev_leaf(f, Leaf::Comment(c)).is_some_and(|l| l.is_ws_with_newline(f)) {
            out.ktlint(d.offset, "Directive 'ktlint-disable' in EOL comment is ignored as it is not preceded by a code element");
            continue;
        }
        if cm.kind == CommentKind::Block && has_no_matching_enable(f, &d) {
            out.ktlint(
                d.offset,
                "Directive 'ktlint-disable' is deprecated. The matching 'ktlint-enable' directive is not found in same scope. Replace with @Suppress annotation",
            );
            continue;
        }
        out.ktlint(d.offset, "Directive 'ktlint-disable' is deprecated. Replace with @Suppress annotation");
        let mut seen: Vec<String> = Vec::new();
        for id in d.ids.trim_matches(kt_whitespace).split(' ') {
            let id = id.trim_matches(kt_whitespace);
            if id.is_empty() {
                continue;
            }
            let q = qualified(id);
            if seen.contains(&q) || known(&q) {
                continue;
            }
            let at = d.ids.find(&q).map(|i| i as i64).unwrap_or(-1);
            let off = d.offset as i64 + DISABLE.len() as i64 + at;
            out.ktlint(off as u32, format!("Ktlint rule with id '{q}' is unknown or not loaded"));
            seen.push(q);
        }
    }
}

fn is_suppressible_declaration(f: &KtFile, p: u32) -> bool {
    matches!(f.tree.k(p), K::Class | K::Fun | K::Property)
}

fn is_top_level(f: &KtFile, p: u32) -> bool {
    f.tree.k(p) == K::File
}

fn has_no_matching_enable(f: &KtFile, d: &Directive) -> bool {
    let tree = f.tree;
    let p = super::comment_util::comment_parent_bound(f, d.comment);
    // `shouldBeConvertedToFileAnnotation`.
    if is_top_level(f, p) || (is_suppressible_declaration(f, p) && tree.parent_of(p).is_some_and(|g| is_top_level(f, g))) {
        return false;
    }
    // The siblings after the comment, or after its declaration.
    let (scope, after) = if is_suppressible_declaration(f, p) {
        (tree.parent_of(p).unwrap_or(0), crate::rules::ktlint::spacing2_util::psi_range(f, p).1)
    } else {
        (p, f.lexed.comments[d.comment as usize].end)
    };
    let n = f.lexed.comments.len() as u32;
    for c in 0..n {
        let cm = f.lexed.comments[c as usize];
        if cm.start < after {
            continue;
        }
        let Some(e) = directive(f, c) else { continue };
        if e.enable && e.ids == d.ids && super::comment_util::comment_parent_bound(f, c) == scope {
            return false;
        }
    }
    true
}
