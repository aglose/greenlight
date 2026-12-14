//! `standard:no-unused-imports` (`NoUnusedImportsRule`), run only when `.editorconfig` enables it
//! (`Rule.OnlyWhenEnabledInEditorconfig`). It compares names, resolving nothing:
//!
//! - the references are the identifiers of every reference expression outside the import
//!   directives (the package directive's included), of every operation that is an identifier
//!   (an infix call), and the first and last dot-separated parts of every doc comment link
//!   (`[name]`, and a tag's subject); backticks are removed;
//! - an import whose path is the same as an earlier one's is reported where it is;
//! - a call qualified by a class (`Outer.member(…)`, the text before its last `(` starting with
//!   an upper-case letter) whose text ends an import's path, while another import starts the
//!   same way, makes the imports ending in it unused unless some reference that is not a `.`'s
//!   selector ends their path too;
//! - an import is unused when no reference has its name (the alias, else the last segment),
//!   unless it imports from the file's own package without an alias, its name is an operator's
//!   or `componentN`, or it ends in `.provideDelegate` and the file delegates with `by`.

use super::imports::import_path;
use crate::kotlin::kdoc;
use crate::rules::prelude::*;
use crate::sem::fx::FxSet;
use std::borrow::Cow;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

/// `OPERATOR_SET`.
const OPERATORS: &[&str] = &[
    "unaryPlus", "unaryMinus", "not", "inc", "dec", "plus", "minus", "times", "div", "rem", "mod", "rangeTo", "rangeUntil", "contains", "get", "set", "invoke",
    "assign", "plusAssign", "minusAssign", "timesAssign", "divAssign", "modAssign", "equals", "compareTo", "iterator", "getValue", "setValue",
];

/// `removeBackticksAndTrim` without allocating in the common case (no backticks).
#[inline]
fn clean_cow(s: &str) -> Cow<'_, str> {
    if !s.as_bytes().contains(&b'`') {
        Cow::Borrowed(s.trim())
    } else {
        Cow::Owned(s.replace('`', "").trim().to_string())
    }
}

/// `removeBackticksAndTrim`.
fn clean(s: &str) -> String {
    clean_cow(s).into_owned()
}

/// `COMPONENT_N_REGEX`: `^component\d+$`.
fn is_component_n(s: &str) -> bool {
    s.strip_prefix("component").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether the second child of a `.` expression (its selector) is `n`.
fn is_selector(f: &KtFile, dq: u32, n: u32) -> bool {
    f.tree.k(dq) == K::DotQualified && f.tree.children(dq).nth(1) == Some(n)
}

/// `isParentDotQualifiedExpressionOrNull`: the reference, or the call it is the callee of, is
/// the selector of a `.` expression.
fn in_dot(f: &KtFile, n: u32) -> bool {
    let Some(p) = f.tree.parent_of(n) else { return false };
    let target = if f.tree.k(p) == K::Call { p } else { n };
    f.tree.parent_of(target).is_some_and(|dq| is_selector(f, dq, target))
}

struct Import {
    node: u32,
    /// `removeBackticksAndTrim(importPath.pathStr)`.
    path: String,
    /// `importedName` without backticks; `None` for a star import.
    name: Option<String>,
    alias: bool,
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("standard:no-unused-imports")
    }

    fn file(&self, f: &KtFile, out: &mut Sink) {
        for (node, is_repeated) in unused_import_entries(f) {
            out.ktlint(f.span(node).0, "Unused import");
            // ktlint emits a repeated import while visiting it, the others after visiting the file.
            out.sig_visiting(if is_repeated { node } else { 0 });
        }
    }
}

/// All `K::ImportDirective` nodes reported by `standard:no-unused-imports`.
pub(super) fn unused_import_nodes(f: &KtFile) -> Vec<u32> {
    unused_import_entries(f).into_iter().map(|(n, _)| n).collect()
}

/// All `K::ImportDirective` nodes reported by `standard:no-unused-imports`, paired with whether
/// each was reported as a duplicate of an earlier import.
fn unused_import_entries(f: &KtFile) -> Vec<(u32, bool)> {
    let mut unused: Vec<(u32, bool)> = Vec::new();
    let tree = f.tree;
    let Some(list) = tree.child(0, K::ImportList) else { return unused };
    let (list_start, list_end) = f.span(list);

    // The imports, by path; a repeated path is reported where it is repeated.
    let mut imports: Vec<Import> = Vec::new();
    let mut keys: FxSet<(Vec<String>, bool, Option<String>)> = FxSet::default();
    for n in tree.descendants(list) {
        if tree.k(n) != K::ImportDirective {
            continue;
        }
        let Some(ip) = import_path(f, n) else { continue };
        let key = (ip.segments.clone(), ip.all_under, ip.alias.clone());
        if !keys.insert(key) {
            unused.push((n, true));
            continue;
        }
        let mut path = ip.segments.join(".");
        if ip.all_under {
            path.push_str(".*");
        }
        let name = if ip.all_under { None } else { Some(clean(ip.alias.as_deref().unwrap_or_else(|| ip.segments.last().map(String::as_str).unwrap_or("")))) };
        imports.push(Import { node: n, path: clean(&path), name, alias: ip.alias.is_some() });
    }
    if imports.is_empty() {
        return unused;
    }

    // Only track names actually needed by the file's imports (imported simple names and the last
    // segment of each import path for `direct_refs`), avoiding inserting hundreds of unrelated
    // identifiers into hash sets and rehashing on every file.
    let mut wanted: crate::sem::fx::FxMap<&str, usize> = crate::sem::fx::FxMap::default();
    let mut lengths: u64 = 0;
    for imp in &imports {
        if let Some(name) = &imp.name {
            let n = name.as_str();
            if !wanted.contains_key(n) {
                let id = wanted.len();
                wanted.insert(n, id);
                lengths |= 1u64 << n.len().min(63);
            }
        }
        if let Some((_, last)) = imp.path.rsplit_once('.') {
            if !wanted.contains_key(last) {
                let id = wanted.len();
                wanted.insert(last, id);
                lengths |= 1u64 << last.len().min(63);
            }
        }
    }
    let mut seen_all = vec![false; wanted.len()];
    let mut seen_direct = vec![false; wanted.len()];
    let mark_ref = |s: &str, direct: bool, seen_all: &mut [bool], seen_direct: &mut [bool]| {
        if lengths & (1u64 << s.len().min(63)) != 0 {
            if let Some(&id) = wanted.get(s) {
                seen_all[id] = true;
                if direct {
                    seen_direct[id] = true;
                }
            }
        }
    };

    let mut package = String::new();
    if let Some(p) = tree.child(0, K::PackageDirective) {
        let mut segs: Vec<&str> = Vec::new();
        let mut after_kw = false;
        for t in f.tok_range(p) {
            match f.tok(t).kind {
                T::Package => after_kw = true,
                T::Ident if after_kw => {
                    let s = match f.utf8 {
                        Some(u) => {
                            let tok = f.tok(t);
                            &u[tok.start as usize..tok.end as usize]
                        }
                        None => std::str::from_utf8(f.tok_text(t)).unwrap_or(""),
                    };
                    segs.push(s);
                }
                _ => {}
            }
        }
        // `package a.b.c`: `a` is a receiver, `b` and `c` are selectors.
        for (i, &s) in segs.iter().enumerate() {
            let text = clean_cow(s);
            if !text.is_empty() {
                mark_ref(text.as_ref(), i == 0, &mut seen_all, &mut seen_direct);
            }
        }
        package = segs.iter().map(|s| s.trim_matches('`')).collect::<Vec<_>>().join(".");
    }

    // Pre-check whether any import has an uppercase segment before its last segment and shares a
    // prefix with another import (otherwise `static_import_parent` can never match).
    let may_have_static_parent = imports.len() > 1
        && imports.iter().any(|imp| {
            let mut segs = imp.path.split('.');
            let _ = segs.next_back();
            segs.any(|s| s.as_bytes().first().is_some_and(|b| b.is_ascii_uppercase()))
        });
    let mut parent_exprs: Vec<String> = Vec::new();
    let mut found_by = false;
    let mut n = 0u32;
    let tree_len = tree.len();
    while n < tree_len {
        if n == list {
            n = tree.end[list as usize];
            continue;
        }
        match tree.k(n) {
            K::NameRef => {
                let raw = f.text_str(n);
                let text = clean_cow(raw);
                if !text.is_empty() && (lengths & (1u64 << text.len().min(63)) != 0) {
                    if let Some(&id) = wanted.get(text.as_ref()) {
                        seen_all[id] = true;
                        if !seen_direct[id] && !in_dot(f, n) {
                            seen_direct[id] = true;
                        }
                    }
                }
            }
            K::OperationRef => {
                let t = f.tree.tok_start[n as usize];
                if f.tok(t).kind == T::Ident {
                    let raw = f.tok_text(t);
                    let text: Cow<'_, str> = match std::str::from_utf8(raw) {
                        Ok(s) => clean_cow(s),
                        Err(_) => Cow::Owned(clean(&String::from_utf8_lossy(raw))),
                    };
                    if !text.is_empty() && (lengths & (1u64 << text.len().min(63)) != 0) {
                        if let Some(&id) = wanted.get(text.as_ref()) {
                            seen_all[id] = true;
                            if !seen_direct[id] && !in_dot(f, n) {
                                seen_direct[id] = true;
                            }
                        }
                    }
                }
            }
            K::PropertyDelegate | K::DelegatedSuperTypeEntry => found_by = true,
            K::DotQualified if may_have_static_parent && f.span(n).0 >= list_end => {
                if let Some(expr) = static_import_parent(f.text_str(n), &imports) {
                    if !parent_exprs.contains(&expr) {
                        parent_exprs.push(expr);
                    }
                }
            }
            _ => {}
        }
        n += 1;
    }
    // Doc comment links, wherever the comment is.
    for c in f.lexed.comments.iter().filter(|c| c.kind == CommentKind::KDoc) {
        kdoc::tokens(f.src, c.start, c.end, |toks| {
            for t in toks.iter().filter(|t| t.kind == kdoc::Kind::Link) {
                let raw = String::from_utf8_lossy(&f.src[t.start as usize..t.end as usize]);
                let inner = match raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                    Some(i) if raw.len() >= 2 => i,
                    _ => raw.as_ref(),
                };
                let text = clean(inner);
                let first = text.split('.').next().unwrap_or("");
                let last = text.rsplit('.').next().unwrap_or("");
                mark_ref(first, true, &mut seen_all, &mut seen_direct);
                mark_ref(last, true, &mut seen_all, &mut seen_direct);
            }
        });
    }

    // Imports made unused by a call qualified by their class.
    for pe in &parent_exprs {
        for imp in &imports {
            if !ends_with_dot(&imp.path, pe) {
                continue;
            }
            let has_direct_end = match imp.path.rsplit_once('.') {
                Some((_, last)) => last == "*" || wanted.get(last).is_some_and(|&id| seen_direct[id]),
                None => false,
            };
            if !has_direct_end {
                unused.push((imp.node, false));
            }
        }
    }

    let pkg_chars = package.chars().count();
    for imp in &imports {
        let p = &imp.path;
        if !imp.alias && (package.is_empty() || (p.starts_with(package.as_str()) && p.as_bytes().get(package.len()) == Some(&b'.'))) {
            // `importPath.substring(packageName.length + 1).indexOf('.') == -1`: from the
            // file's own package (in a file without one, a path of one segment).
            let rest = match p.char_indices().nth(pkg_chars + 1) {
                Some((i, _)) => &p[i..],
                None => "",
            };
            if !rest.contains('.') {
                continue;
            }
        }
        let Some(name) = &imp.name else { continue };
        if name == "*" || wanted.get(name.as_str()).is_some_and(|&id| seen_all[id]) {
            continue;
        }
        if OPERATORS.contains(&name.as_str()) || is_component_n(name) || (p.ends_with(".provideDelegate") && found_by) {
            continue;
        }
        unused.push((imp.node, false));
    }
    let _ = list_start;
    unused
}

#[inline]
fn ends_with_dot(path: &str, suffix: &str) -> bool {
    path.len() > suffix.len()
        && path.as_bytes()[path.len() - suffix.len() - 1] == b'.'
        && path.ends_with(suffix)
}

/// `isExpressionForStaticImportWithExistingParentImport`: for a `.` expression whose text has a
/// `(` after its last dot, the text before its last `(` when that starts with an upper-case
/// letter (or is empty), ends some import's path, and that import's path up to it starts more
/// than one import's path.
fn static_import_parent(text: &str, imports: &[Import]) -> Option<String> {
    if text.as_bytes().first().is_some_and(|b| !b.is_ascii_uppercase()) {
        return None;
    }
    let last = text.rsplit('.').next().unwrap_or(text);
    if !last.as_bytes().contains(&b'(') {
        return None;
    }
    let expr = match text.rfind('(') {
        Some(i) => &text[..i],
        None => text,
    };
    if expr.chars().next().is_some_and(|c| !c.is_ascii_uppercase()) {
        return None;
    }
    for m in imports.iter().filter(|i| ends_with_dot(&i.path, expr)) {
        let before = match m.path.find(expr) {
            Some(i) => &m.path[..i],
            None => m.path.as_str(),
        };
        if imports.iter().filter(|i| i.path.starts_with(before)).count() > 1 {
            return Some(expr.to_string());
        }
    }
    None
}
