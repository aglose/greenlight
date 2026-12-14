//! `standard:import-ordering` (`ImportOrderingRule`): imports out of the order of
//! `ij_kotlin_imports_layout` (by default `*,java.**,javax.**,kotlin.**,^`, and `*` in
//! `android_studio`), blank lines between them where the layout has none (or none where it has a
//! `|`), and imports that repeat another one.
//!
//! In check mode: each repeated directive (by its text, with the comments after it on its line) is
//! reported where it starts; the list is reported once, at its start, when it has a comment on a
//! line of its own between two imports (whatever the order), when the imports sorted by layout
//! entry and then by path differ from the imports as written (a blank line counts as an element,
//! `"\n\n"` exactly), or when two imports share a line (with the `*` and the default layouts only).

use super::imports::{find_import_index, import_path, parse_imports_layout, ImportPath, PatternEntry};
use super::CodeStyle;
use crate::rules::prelude::*;
use crate::rules::psi::trailing_end;
use crate::sem::fx::FxSet;
use std::borrow::Cow;
use std::sync::OnceLock;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

const IDEA: &str = "*,java.**,javax.**,kotlin.**,^";
const IDEA_MESSAGE: &str =
    "Imports must be ordered in lexicographic order without any empty lines in-between with \"java\", \"javax\", \"kotlin\" and aliases in the end";
const ASCII_MESSAGE: &str = "Imports must be ordered in lexicographic order without any empty lines in-between";
const CUSTOM_MESSAGE: &str = "Imports must be ordered according to the pattern specified in .editorconfig";

fn idea_layout() -> &'static [PatternEntry] {
    static L: OnceLock<Box<[PatternEntry]>> = OnceLock::new();
    L.get_or_init(|| parse_imports_layout(IDEA).unwrap().into_boxed_slice())
}

fn ascii_layout() -> &'static [PatternEntry] {
    static L: OnceLock<Box<[PatternEntry]>> = OnceLock::new();
    L.get_or_init(|| parse_imports_layout("*").unwrap().into_boxed_slice())
}

pub(super) fn resolve_layout(raw: Option<&str>, code_style: CodeStyle) -> (Box<[PatternEntry]>, &'static str, bool) {
    let idea = idea_layout();
    let ascii = ascii_layout();
    let default = if code_style == CodeStyle::AndroidStudio { ascii } else { idea };
    let layout: Box<[PatternEntry]> = match raw {
        None => default.into(),
        Some(v) if v.trim().is_empty() => default.into(),
        Some("idea") => idea.into(),
        Some("ascii") => ascii.into(),
        Some(v) => parse_imports_layout(v).map(Vec::into_boxed_slice).unwrap_or_else(|| default.into()),
    };
    if &*layout == idea {
        (layout, IDEA_MESSAGE, false)
    } else if &*layout == ascii {
        (layout, ASCII_MESSAGE, false)
    } else {
        (layout, CUSTOM_MESSAGE, true)
    }
}

/// An element of the import list as ktlint keeps it: an import directive (by index), or white
/// space with more than one line break (its text, line breaks normalised).
#[derive(PartialEq)]
enum Item<'a> {
    Import(usize),
    Blank(Cow<'a, str>),
}

/// What the rule makes of an import list: what it reports, and the list as ktlint rewrites it.
pub(super) struct Analysis {
    /// The bytes of the list: from its first directive to the end of its last one.
    pub start: u32,
    pub end: u32,
    pub message: &'static str,
    /// The repeated directives: where each starts, and its text.
    pub duplicates: Vec<(u32, String)>,
    /// A comment between two directives: reported, never corrected.
    pub has_comments: bool,
    /// The list is not as the layout orders it (or holds white space without a line break).
    pub out_of_order: bool,
    /// The text of the list without its repeated directives, as written (its blank lines kept)
    /// and as the layout orders it.
    pub as_written: String,
    pub sorted: String,
}

/// The text of a list of items: a line break between two directives, a blank item as it is.
fn render(f: &KtFile, dirs: &[(u32, u32, ImportPath)], items: &[Item<'_>]) -> String {
    let mut text = String::new();
    let mut prev_import = false;
    for it in items {
        match it {
            Item::Import(i) => {
                if prev_import {
                    text.push('\n');
                }
                text.push_str(&normalise(&f.src[dirs[*i].0 as usize..dirs[*i].1 as usize]));
                prev_import = true;
            }
            Item::Blank(b) => {
                text.push_str(b);
                prev_import = false;
            }
        }
    }
    text
}

/// Compare two strings in UTF-16 code unit order (exact match to Kotlin/JVM `String.compareTo`),
/// with a zero-allocation ASCII fast path.
#[inline]
fn cmp_utf16(a: &str, b: &str) -> std::cmp::Ordering {
    if a.is_ascii() && b.is_ascii() {
        return a.as_bytes().cmp(b.as_bytes());
    }
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `None`: a list the rule leaves alone (no directive, one without a path, a doc comment in it).
pub(super) fn analyse(f: &KtFile, list: u32, ec: &super::EcView) -> Option<Analysis> {
    analyse_mode(f, list, ec, true)
}

fn analyse_mode(f: &KtFile, list: u32, ec: &super::EcView, need_rendered: bool) -> Option<Analysis> {
    let tree = f.tree;
    // The directives, each with where it ends in the compiler's tree (the comments after it on
    // its line are its own), and its path.
    let mut dirs: Vec<(u32, u32, ImportPath)> = Vec::new();
    for d in tree.children(list) {
        if tree.k(d) != K::ImportDirective {
            return None;
        }
        let path = import_path(f, d)?;
        let (s, e) = f.span(d);
        let next = tree.tok_end[d as usize];
        let limit = if (next as usize) < f.lexed.toks.len() { f.tok(next).start } else { f.src.len() as u32 };
        dirs.push((s, trailing_end(f, e, limit), path));
    }
    if dirs.is_empty() {
        return None;
    }
    let (layout, message, custom) = ec.imports_layout();

    // Walk the list's children: directives, and between them white space and comments.
    let mut items: Vec<Item<'_>> = Vec::with_capacity(dirs.len());
    let mut seen: FxSet<Cow<'_, str>> = FxSet::default();
    let mut has_comments = false;
    let mut too_much_whitespace = false;
    let mut duplicates: Vec<(u32, String)> = Vec::new();
    for (i, (s, e, _)) in dirs.iter().enumerate() {
        if i > 0 {
            let from = dirs[i - 1].1;
            let mut at = from;
            for c in crate::kotlin::leaves::comments_in(f, from, *s) {
                let cm = f.lexed.comments[c as usize];
                if cm.kind == CommentKind::KDoc {
                    return None;
                }
                has_comments = true;
                ws(f, at, cm.start, &mut items, &mut too_much_whitespace);
                at = cm.end;
            }
            ws(f, at, *s, &mut items, &mut too_much_whitespace);
        }
        let text = normalise_cow(f, *s, *e);
        if !seen.insert(text.clone()) {
            duplicates.push((*s, text.into_owned()));
        } else {
            items.push(Item::Import(i));
        }
    }

    // The unique imports sorted (stably) by layout entry, then by path without backticks; a
    // blank line between two whose entries have a `|` between them.
    let mut unique: Vec<(i32, String, usize)> = Vec::with_capacity(dirs.len());
    for it in &items {
        if let Item::Import(i) = *it {
            let p = &dirs[i].2;
            let disp = p.display();
            let clean = if disp.as_bytes().contains(&b'`') { disp.replace('`', "") } else { disp };
            unique.push((find_import_index(layout, p), clean, i));
        }
    }
    unique.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| cmp_utf16(&a.1, &b.1)));
    let mut expected: Vec<Item<'_>> = Vec::with_capacity(unique.len() + 2);
    let mut prev: Option<i32> = None;
    for (index, _, i) in &unique {
        if let Some(p) = prev {
            if ((p + 1)..*index).any(|k| layout[k as usize] == PatternEntry::blank_line()) {
                expected.push(Item::Blank(Cow::Borrowed("\n\n")));
            }
        }
        expected.push(Item::Import(*i));
        prev = Some(*index);
    }
    let out_of_order = items != expected || (too_much_whitespace && !custom);
    let (as_written, sorted) = if need_rendered {
        (render(f, &dirs, &items), render(f, &dirs, &expected))
    } else {
        (String::new(), String::new())
    };
    Some(Analysis {
        start: dirs[0].0,
        end: dirs[dirs.len() - 1].1,
        message,
        duplicates,
        has_comments,
        out_of_order,
        as_written,
        sorted,
    })
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("standard:import-ordering")
    }

    fn kinds(&self) -> &'static [K] {
        &[K::ImportList]
    }

    fn node(&self, f: &KtFile, list: u32, out: &mut Sink) {
        let Some(a) = analyse_mode(f, list, &super::props(out), false) else { return };
        for (off, text) in a.duplicates {
            out.ktlint(off, format!("Duplicate '{text}' found"));
        }
        if a.has_comments {
            out.ktlint(a.start, format!("{} -- no autocorrection due to comments in the import list", a.message));
        } else if a.out_of_order {
            out.ktlint(a.start, a.message);
        }
    }
}

/// The white space between two children of the list: a blank line goes into the items, white
/// space without a line break is noted.
fn ws<'a>(f: &KtFile<'a>, from: u32, to: u32, items: &mut Vec<Item<'a>>, too_much: &mut bool) {
    if to <= from {
        return;
    }
    let raw = &f.src[from as usize..to as usize];
    // Fast path for the 99% case: single `\n` (with optional spaces/tabs, no `\r`).
    if !raw.contains(&b'\r') {
        let breaks = raw.iter().filter(|&&b| b == b'\n').count();
        if breaks == 1 {
            return;
        }
        if breaks == 0 {
            *too_much = true;
            return;
        }
        items.push(Item::Blank(normalise_cow(f, from, to)));
        return;
    }
    let text = normalise(raw);
    let breaks = text.matches('\n').count();
    if breaks > 1 {
        items.push(Item::Blank(Cow::Owned(text)));
    } else if breaks == 0 {
        *too_much = true;
    }
}

#[inline]
fn normalise_cow<'a>(f: &KtFile<'a>, s: u32, e: u32) -> Cow<'a, str> {
    let raw = &f.src[s as usize..e as usize];
    if !raw.contains(&b'\r') {
        if let Some(u) = f.utf8 {
            return Cow::Borrowed(&u[s as usize..e as usize]);
        }
        if let Ok(st) = std::str::from_utf8(raw) {
            return Cow::Borrowed(st);
        }
    }
    Cow::Owned(normalise(raw))
}

/// Text as ktlint reads it: `\r\n` and `\r` are line breaks `\n`.
fn normalise(b: &[u8]) -> String {
    if !b.contains(&b'\r') {
        return String::from_utf8_lossy(b).into_owned();
    }
    String::from_utf8_lossy(b).replace("\r\n", "\n").replace('\r', "\n")
}
