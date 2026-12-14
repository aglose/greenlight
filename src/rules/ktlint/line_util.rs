//! ktlint's line measures (`ASTNodeExtension.kt`): `leavesOnLine20`, `dropTrailingEolComment`,
//! `lineLength`, over greenlight's leaves, as byte ranges of the file.
//!
//! `leavesOnLine20` of a node runs from the first leaf of its line (the nearest leaf before the
//! node that holds a line break and is not a comment, else the file's first leaf) to the last leaf
//! before the next leaf holding a line break (comments included), looking from the node's first
//! leaf when it is a node and from the leaf after it when it is a leaf. `lineLength` joins their
//! text, drops the leading line breaks and counts up to the next line break: so a line after one
//! that ends in white space measures that white space, as ktlint's does.
//!
//! A doc comment is one leaf here and several in ktlint's AST; a line break inside it ends the
//! line at the break.

use super::util::*;
use crate::kotlin::token::CommentKind;
use crate::kotlin::{KtFile, T};

/// A run of leaves as a byte range `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub start: u32,
    pub end: u32,
}

fn has_nl(f: &KtFile, l: Leaf) -> bool {
    l.text(f).contains(&b'\n')
}

/// The leaf that starts at byte `off`, if any starts there.
pub fn leaf_at(f: &KtFile, off: u32) -> Option<Leaf> {
    let toks = &f.lexed.toks;
    let t = toks.partition_point(|x| x.start < off) as u32;
    if (t as usize) < toks.len() && f.tok(t).start == off && f.tok(t).kind != T::Eof {
        // A token, unless a comment or white space of the gap before it starts here too (empty).
        return Some(Leaf::Tok(t));
    }
    let cs = &f.lexed.comments;
    let c = cs.partition_point(|c| c.start < off);
    if c < cs.len() && cs[c].start == off {
        return Some(Leaf::Comment(c as u32));
    }
    // White space: from `off` to the next comment or token.
    let to = if (t as usize) < toks.len() { f.tok(t).start } else { f.src.len() as u32 };
    let to = if c < cs.len() { to.min(cs[c].start) } else { to };
    (to > off).then_some(Leaf::Ws(off, to))
}

/// The first leaf of the line of a node or leaf that starts at byte `start` (where the leaf that
/// ends there, if any, is the one before it): `firstLeafOnLineOrSelf`.
pub fn first_leaf_on_line(f: &KtFile, start: u32) -> u32 {
    // Fast path via precomputed line starts: if there is no newline before `start`, or the
    // immediately preceding `\n` lies inside a comment-free whitespace gap before `start`,
    // avoid leaf-by-leaf binary searches.
    let ls = &f.lexed.line_starts;
    let line_idx = ls.partition_point(|&off| off <= start).saturating_sub(1);
    let phys_start = ls[line_idx];
    if phys_start == 0 {
        return 0;
    }
    let nl = phys_start - 1;
    let toks = &f.lexed.toks;
    let t = toks.partition_point(|x| x.start < phys_start);
    if t < toks.len() && toks[t].start <= start {
        let gap_s = if t == 0 { 0 } else { toks[t - 1].end };
        if gap_s <= nl && leaves::comments_in(f, gap_s, toks[t].start).is_empty() {
            return gap_s;
        }
    }
    let mut cur = match leaf_at(f, start) {
        Some(l) => prev_leaf(f, l),
        None => last_leaf_before(f, start),
    };
    while let Some(l) = cur {
        let prev = prev_leaf(f, l);
        if (has_nl(f, l) && !l.is_comment()) || prev.is_none() {
            return l.start(f);
        }
        cur = prev;
    }
    start
}

/// The last leaf ending at or before `off` (for an offset where no leaf starts: the end of the
/// file).
fn last_leaf_before(f: &KtFile, off: u32) -> Option<Leaf> {
    let n = f.lexed.toks.len() as u32;
    if n == 0 {
        return None;
    }
    // The token at or after `off`; its gap's leaves, or the token before.
    let t = f.lexed.toks.partition_point(|x| x.start < off) as u32;
    let t = t.min(n - 1);
    let mut gap = Vec::new();
    leaves::gap_leaves(f, t, &mut gap);
    if let Some(&l) = gap.iter().rev().find(|l| l.end(f) <= off) {
        return Some(l);
    }
    if t == 0 {
        None
    } else {
        Some(Leaf::Tok(t - 1))
    }
}

/// Where the line's leaves end: the start of the first leaf at or after `from` that holds a line
/// break (`lastLeafOnLineOrNull`), the end of the file when there is none.
pub fn line_end_from(f: &KtFile, from: u32) -> u32 {
    let ls = &f.lexed.line_starts;
    let next_idx = ls.partition_point(|&off| off <= from);
    if next_idx == ls.len() {
        return f.src.len() as u32;
    }
    let nl = ls[next_idx] - 1;
    let toks = &f.lexed.toks;
    let t = toks.partition_point(|x| x.start <= nl);
    let gap_s = if t == 0 { 0 } else { toks[t - 1].end };
    if gap_s <= nl && gap_s >= from {
        let gap_e = if t < toks.len() { toks[t].start } else { f.src.len() as u32 };
        if leaves::comments_in(f, gap_s, gap_e).is_empty() {
            return gap_s;
        }
    }
    let mut cur = leaf_at(f, from);
    while let Some(l) = cur {
        if has_nl(f, l) {
            if let Leaf::Comment(c) = l {
                if f.lexed.comments[c as usize].kind == CommentKind::KDoc {
                    let s = l.start(f);
                    return s + l.text(f).iter().position(|&b| b == b'\n').unwrap_or(0) as u32;
                }
            }
            return l.start(f);
        }
        cur = next_leaf(f, l);
    }
    f.src.len() as u32
}

/// `leavesOnLine20` of a node with these byte extents (`start..end`; an empty node has
/// `start == end`).
pub fn on_line_of_node(f: &KtFile, start: u32, end: u32) -> Line {
    let _ = end;
    Line { start: first_leaf_on_line(f, start), end: line_end_from(f, start) }
}

/// `leavesOnLine20` of a leaf.
pub fn on_line_of_leaf(f: &KtFile, l: Leaf) -> Line {
    let start = first_leaf_on_line(f, l.start(f));
    let end = match next_leaf(f, l) {
        Some(n) => line_end_from(f, n.start(f)),
        None => f.src.len() as u32,
    };
    Line { start, end }
}

/// `dropTrailingEolComment`: the leaves up to the first end-of-line comment, or to the white space
/// without a line break before it.
pub fn drop_trailing_eol_comment(f: &KtFile, line: Line) -> Line {
    if line.start >= line.end {
        return line;
    }
    let cs = &f.lexed.comments;
    for c in leaves::comments_in(f, line.start, line.end.saturating_add(1)) {
        let cm = cs[c as usize];
        if cm.kind == CommentKind::Line {
            if let Some(p) = prev_leaf(f, Leaf::Comment(c)) {
                if p.start(f) >= line.start && p.is_ws() && !has_nl(f, p) {
                    return Line { start: line.start, end: p.start(f) };
                }
            }
            return Line { start: line.start, end: cm.start };
        }
    }
    line
}

/// The leaves up to and including the leaf that ends at byte `through` (`takeWhile { prevLeaf
/// != stop }`).
pub fn take_through(line: Line, through: u32) -> Line {
    Line { start: line.start, end: line.end.min(through.max(line.start)) }
}

/// The leaves before the leaf that starts at byte `before` (`takeWhile { it != stop }`).
pub fn take_before(line: Line, before: u32) -> Line {
    Line { start: line.start, end: line.end.min(before.max(line.start)) }
}

/// `lineLength`: the joined text with its leading line breaks dropped, up to the next line break,
/// in UTF-16 units.
pub fn length(f: &KtFile, line: Line) -> i32 {
    let bom = if f.src.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    let s0 = (line.start as usize).max(bom).min(line.end as usize);
    let text = &f.src[s0..line.end as usize];
    let mut s = 0;
    while s < text.len() && (text[s] == b'\n' || (text[s] == b'\r' && text.get(s + 1) == Some(&b'\n'))) {
        s += 1;
    }
    let mut e = s;
    while e < text.len() && text[e] != b'\n' && !(text[e] == b'\r' && text.get(e + 1) == Some(&b'\n')) {
        e += 1;
    }
    text[s..e].iter().map(|&b| ((b & 0xC0) != 0x80) as i32 + (b >= 0xF0) as i32).sum()
}
