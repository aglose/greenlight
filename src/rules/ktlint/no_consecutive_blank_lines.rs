//! `standard:no-consecutive-blank-lines` (`NoConsecutiveBlankLinesRule`): white space with more
//! than one blank line; or with one, at the end of the file or between a class's name and its
//! primary constructor.
//!
//! ktlint skips white space that is the first child of its parent: at the start of a file, the
//! compiler's tree puts it first when the file has a package directive or file annotations, and
//! always in a script (where it is the first child of the script's block).

use super::util::*;
use crate::kotlin::token::CommentKind;
use crate::rules::prelude::*;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

const MSG: &str = "Needless blank line(s)";

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("standard:no-consecutive-blank-lines")
    }

    fn wants_gaps(&self) -> bool {
        true
    }

    fn gap(&self, f: &KtFile, t: u32, from: u32, to: u32, out: &mut Sink) {
        visit_gap(f, t, from, to, &mut |site| out.ktlint(site.off, MSG));
    }
}

/// White space the rule reports: its range, where it is reported, and what is left of its blank
/// lines when it is corrected (none at the end of the file or before a primary constructor).
pub(super) struct Site {
    pub s: u32,
    pub e: u32,
    pub off: u32,
    pub keep_blank_line: bool,
}

/// Every site of the file, in order.
pub(super) fn sites(f: &KtFile) -> Vec<Site> {
    let mut v = Vec::new();
    let toks = &f.lexed.toks;
    for t in 0..toks.len() {
        let from = if t > 0 {
            toks[t - 1].end
        } else if f.src.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        if from < toks[t].start {
            visit_gap(f, t as u32, from, toks[t].start, &mut |site| v.push(site));
        }
    }
    v
}

fn visit_gap(f: &KtFile, t: u32, from: u32, to: u32, out: &mut dyn FnMut(Site)) {
    let at_eof = f.tok(t).kind == T::Eof;
    if is_script(f) && f.tree.child(0, K::Script).and_then(|n| first_tok(f, n)) == Some(t) {
        // The white space before a script's first statement is its block's first child
        // (what follows a comment there is not known here: none of it is checked).
        return;
    }
    let mut first = t == 0;
    each_gap_leaf(f, from, to, |l| {
        let was_first = first;
        first = false;
        match l {
            Leaf::Ws(s, e) => {
                let b = text(f, s, e);
                let mut breaks = [0usize; 3];
                let mut count = 0usize;
                for (i, &c) in b.iter().enumerate() {
                    if c == b'\n' {
                        breaks[count] = i;
                        count += 1;
                        if count == 3 {
                            break;
                        }
                    }
                }
                if count < 2 {
                    return;
                }
                if was_first && first_child_at_file_start(f) {
                    return;
                }
                let eof = at_eof && e == to;
                let between = e == to && !at_eof && between_class_and_primary_constructor(f, t);
                if !(count > 2 || eof || between) {
                    return;
                }
                let off = if between {
                    let p = breaks[1];
                    if p > 0 && b[p - 1] == b'\r' { p - 1 } else { p }
                } else {
                    breaks[1] + 1
                };
                out(Site { s, e, off: s + off as u32, keep_blank_line: !eof && !between });
            }
            Leaf::Comment(c) => {
                let cm = f.lexed.comments[c as usize];
                if cm.kind == CommentKind::KDoc {
                    kdoc(f, cm.start, cm.end, out);
                }
            }
            Leaf::Tok(_) => {}
        }
    });
}

/// Checks white space `s..e` for needless blank lines using stack-only newline counting.
fn check(f: &KtFile, s: u32, e: u32, eof: bool, between: bool, out: &mut dyn FnMut(Site)) {
    let b = text(f, s, e);
    let mut breaks = [0usize; 3];
    let mut count = 0usize;
    for (i, &c) in b.iter().enumerate() {
        if c == b'\n' {
            breaks[count] = i;
            count += 1;
            if count == 3 {
                break;
            }
        }
    }
    if count < 2 || !(count > 2 || eof || between) {
        return;
    }
    let off = if between {
        let p = breaks[1];
        if p > 0 && b[p - 1] == b'\r' { p - 1 } else { p }
    } else {
        breaks[1] + 1
    };
    out(Site { s, e, off: s + off as u32, keep_blank_line: !eof && !between });
}

/// Inside a doc comment: each run of white space with more than one blank line.
fn kdoc(f: &KtFile, s: u32, e: u32, out: &mut dyn FnMut(Site)) {
    let b = text(f, s, e);
    let ws = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c');
    let mut i = 0;
    while i < b.len() {
        if !ws(b[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && ws(b[i]) {
            i += 1;
        }
        check(f, s + start as u32, s + i as u32, false, false, out);
    }
}

/// Whether white space at the very start of the file is the first child of its parent.
fn first_child_at_file_start(f: &KtFile) -> bool {
    if is_script(f) {
        return true;
    }
    let tree = f.tree;
    [K::PackageDirective, K::FileAnnotationList].iter().any(|&k| tree.child(0, k).is_some_and(|n| !is_empty(f, n)))
}

/// White space before token `t`, the first of a primary constructor, right after the class's
/// name.
fn between_class_and_primary_constructor(f: &KtFile, t: u32) -> bool {
    if t == 0 || f.tok(t - 1).kind != T::Ident {
        return false;
    }
    let name_owner = owner(f, t - 1);
    let class = if f.tree.k(name_owner) == K::Class { Some(name_owner) } else { f.tree.parent_of(name_owner).filter(|&p| f.tree.k(p) == K::Class) };
    let Some(class) = class else { return false };
    let Some(pc) = f.tree.child(class, K::PrimaryConstructor) else { return false };
    first_tok(f, pc) == Some(t) && !f.tree.child(class, K::Name).is_some_and(|nm| nm != name_owner)
}

fn is_script(f: &KtFile) -> bool {
    f.script || f.path.ends_with(".kts")
}
