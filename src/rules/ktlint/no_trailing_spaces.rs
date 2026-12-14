//! `standard:no-trailing-spaces` (`NoTrailingSpacesRule`): a line of white space or of a comment
//! that ends in a space. In white space the last line is the next line's indent, not checked
//! unless the file ends there; in a doc comment only the first ` \n` of each run of white space
//! counts, as the KDoc lexer splits it.

use super::util::*;
use crate::kotlin::token::CommentKind;
use crate::rules::prelude::*;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

const MSG: &str = "Trailing space(s)";

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("standard:no-trailing-spaces")
    }

    fn wants_gaps(&self) -> bool {
        true
    }

    fn gap(&self, f: &KtFile, t: u32, from: u32, to: u32, out: &mut Sink) {
        let at_eof = f.tok(t).kind == T::Eof;
        each_gap_leaf(f, from, to, |l| match l {
            Leaf::Ws(s, e) => lines(f, s, e, !(at_eof && e == to), out),
            Leaf::Comment(c) => {
                let cm = f.lexed.comments[c as usize];
                match cm.kind {
                    CommentKind::Line => lines(f, cm.start, cm.end, false, out),
                    CommentKind::Block => lines(f, cm.start, cm.end, true, out),
                    CommentKind::KDoc => kdoc(f, cm.start, cm.end, out),
                    CommentKind::Shebang => {}
                }
            }
            Leaf::Tok(_) => {}
        });
    }
}

/// Each line of `s..e` that ends in a space, the last one too unless `skip_last`.
fn lines(f: &KtFile, s: u32, e: u32, skip_last: bool, out: &mut Sink) {
    let bytes = text(f, s, e);
    if !bytes.contains(&b' ') {
        return;
    }
    if skip_last && !bytes.contains(&b'\n') {
        return;
    }
    let mut off = s as usize;
    let mut it = bytes.split(|&b| b == b'\n').peekable();
    while let Some(line) = it.next() {
        let last = it.peek().is_none();
        // ktlint reads `\r\n` as `\n`.
        let l = if !last { line.strip_suffix(b"\r").unwrap_or(line) } else { line };
        if !(last && skip_last) && l.ends_with(b" ") {
            let text_str = std::str::from_utf8(l).unwrap_or("");
            let trimmed = if !text_str.is_empty() || l.is_empty() {
                trim_end_len(text_str)
            } else {
                let cow = String::from_utf8_lossy(l);
                trim_end_len(&cow)
            };
            out.ktlint((off + trimmed) as u32, MSG);
        }
        off += line.len() + 1;
    }
}

/// The runs of white space holding a line break inside a doc comment: the first ` \n` of each.
fn kdoc(f: &KtFile, s: u32, e: u32, out: &mut Sink) {
    let b = text(f, s, e);
    let mut i = 0;
    while i < b.len() {
        if !matches!(b[i], b' ' | b'\t' | b'\n' | b'\r' | b'\x0c') {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r' | b'\x0c') {
            i += 1;
        }
        let run = &b[start..i];
        if !run.contains(&b'\n') {
            continue;
        }
        let norm: Vec<u8> = run.iter().copied().filter(|&c| c != b'\r').collect();
        if let Some(k) = norm.windows(2).position(|w| w == b" \n") {
            let mut p = k;
            while p > 0 && norm[p - 1] == b' ' {
                p -= 1;
            }
            // Map back to the original bytes (`\r` dropped before a `\n` only).
            let mut seen = 0;
            let mut orig = 0;
            while seen < p {
                if run[orig] != b'\r' {
                    seen += 1;
                }
                orig += 1;
            }
            out.ktlint(s + (start + orig) as u32, MSG);
        }
    }
}
