//! The file as ktlint sees it: every leaf of the compiler's AST, white space and comments
//! included.
//!
//! greenlight's tree has no white space or comment nodes, but the lexer keeps every token's offsets
//! and every comment, so the leaves are recovered without another pass: between two tokens lie
//! zero or more comments, and the runs of characters around them are white space (the compiler's
//! `WHITE_SPACE`: spaces, tabs, form feeds and line breaks). A doc comment is one leaf here; in
//! the compiler's AST it is a `KDoc` element with leaves of its own, which no ktlint rule of the
//! first group looks inside.
//!
//! The leaf a token belongs to (its parent in the AST) is the deepest node whose tokens include it
//! (`owner`), found by a binary search over the pre-order node starts and a short walk up. White
//! space has no owner here; rules that ask for it use the nodes on either side.
//!
//! Every query is computed from the token and comment arrays; nothing is built per file.

use super::syntax::{KtFile, K};
use super::token::{CommentKind, T};

/// One leaf of ktlint's AST.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leaf {
    /// A token, by index into `lexed.toks`.
    Tok(u32),
    /// White space: a byte range.
    Ws(u32, u32),
    /// A comment, by index into `lexed.comments`.
    Comment(u32),
}

impl Leaf {
    pub fn start(self, f: &KtFile) -> u32 {
        match self {
            Leaf::Tok(t) => f.tok(t).start,
            Leaf::Ws(s, _) => s,
            Leaf::Comment(c) => f.lexed.comments[c as usize].start,
        }
    }

    pub fn end(self, f: &KtFile) -> u32 {
        match self {
            Leaf::Tok(t) => f.tok(t).end,
            Leaf::Ws(_, e) => e,
            Leaf::Comment(c) => f.lexed.comments[c as usize].end,
        }
    }

    pub fn text<'a>(self, f: &KtFile<'a>) -> &'a [u8] {
        &f.src[self.start(f) as usize..self.end(f) as usize]
    }

    pub fn is_ws(self) -> bool {
        matches!(self, Leaf::Ws(..))
    }

    pub fn is_comment(self) -> bool {
        matches!(self, Leaf::Comment(_))
    }

    /// White space holding a line break.
    pub fn is_ws_with_newline(self, f: &KtFile) -> bool {
        self.is_ws() && self.text(f).contains(&b'\n')
    }

    pub fn tok(self) -> Option<u32> {
        match self {
            Leaf::Tok(t) => Some(t),
            _ => None,
        }
    }
}

/// The byte range between token `t` and the one before it (from the file's start for the first).
#[inline]
pub fn gap_before(f: &KtFile, t: u32) -> (u32, u32) {
    let start = if t == 0 { 0 } else { f.tok(t - 1).end };
    (start, f.tok(t).start)
}

/// The comments that start within `[from, to)`, as a range of indices into `lexed.comments`.
#[inline]
pub fn comments_in(f: &KtFile, from: u32, to: u32) -> std::ops::Range<u32> {
    let cs = &f.lexed.comments;
    if cs.is_empty() || from >= to || cs[0].start >= to || cs[cs.len() - 1].start < from {
        return 0..0;
    }
    let a = cs.partition_point(|c| c.start < from);
    if a == cs.len() || cs[a].start >= to {
        return a as u32..a as u32;
    }
    let mut b = a + 1;
    while b < cs.len() && cs[b].start < to {
        b += 1;
    }
    a as u32..b as u32
}

/// The leaves of the gap before token `t`, in order: white space and comments.
pub fn gap_leaves(f: &KtFile, t: u32, out: &mut Vec<Leaf>) {
    let (mut at, end) = gap_before(f, t);
    for c in comments_in(f, at, end) {
        let cm = f.lexed.comments[c as usize];
        if cm.start > at {
            out.push(Leaf::Ws(at, cm.start));
        }
        out.push(Leaf::Comment(c));
        at = cm.end;
    }
    if end > at {
        out.push(Leaf::Ws(at, end));
    }
}

/// The leaf directly before token `t` (`prevLeaf`), `None` at the start of the file.
pub fn prev_leaf_of_tok(f: &KtFile, t: u32) -> Option<Leaf> {
    let (from, to) = gap_before(f, t);
    if from == to {
        return if t == 0 { None } else { Some(Leaf::Tok(t - 1)) };
    }
    let cs = comments_in(f, from, to);
    if let Some(last) = cs.clone().last() {
        let cm = f.lexed.comments[last as usize];
        if cm.end >= to {
            return Some(Leaf::Comment(last));
        }
        return Some(Leaf::Ws(cm.end, to));
    }
    Some(Leaf::Ws(from, to))
}

/// The leaf directly after token `t` (`nextLeaf`), `None` at the end of the file.
pub fn next_leaf_of_tok(f: &KtFile, t: u32) -> Option<Leaf> {
    let n = t + 1;
    if n as usize >= f.lexed.toks.len() {
        return None;
    }
    let (from, to) = gap_before(f, n);
    if from == to {
        return if f.tok(n).kind == T::Eof { None } else { Some(Leaf::Tok(n)) };
    }
    let cs = comments_in(f, from, to);
    if let Some(first) = cs.clone().next() {
        let cm = f.lexed.comments[first as usize];
        if cm.start <= from {
            return Some(Leaf::Comment(first));
        }
        return Some(Leaf::Ws(from, cm.start));
    }
    Some(Leaf::Ws(from, to))
}

/// The token whose gap holds the byte `off` (the first token starting at or after it).
fn tok_at_or_after(f: &KtFile, off: u32) -> u32 {
    f.lexed.toks.partition_point(|t| t.start < off) as u32
}

/// The leaf before any leaf.
pub fn prev_leaf(f: &KtFile, l: Leaf) -> Option<Leaf> {
    match l {
        Leaf::Tok(t) => prev_leaf_of_tok(f, t),
        _ => {
            let s = l.start(f);
            let t = tok_at_or_after(f, s);
            let (from, _) = gap_before(f, t);
            if s == from {
                return if t == 0 { None } else { Some(Leaf::Tok(t - 1)) };
            }
            // Within the gap: the comment ending at `s`, or the white space before it.
            let cs = comments_in(f, from, s);
            if let Some(last) = cs.clone().last() {
                let cm = f.lexed.comments[last as usize];
                if cm.end >= s {
                    return Some(Leaf::Comment(last));
                }
                return Some(Leaf::Ws(cm.end, s));
            }
            Some(Leaf::Ws(from, s))
        }
    }
}

/// The leaf after any leaf.
pub fn next_leaf(f: &KtFile, l: Leaf) -> Option<Leaf> {
    match l {
        Leaf::Tok(t) => next_leaf_of_tok(f, t),
        _ => {
            let e = l.end(f);
            let t = tok_at_or_after(f, e);
            if t as usize >= f.lexed.toks.len() {
                return None;
            }
            let to = f.tok(t).start;
            if e >= to {
                return if f.tok(t).kind == T::Eof { None } else { Some(Leaf::Tok(t)) };
            }
            let cs = comments_in(f, e, to);
            if let Some(first) = cs.clone().next() {
                let cm = f.lexed.comments[first as usize];
                if cm.start <= e {
                    return Some(Leaf::Comment(first));
                }
                return Some(Leaf::Ws(e, cm.start));
            }
            Some(Leaf::Ws(e, to))
        }
    }
}

/// The white space directly before token `t`, if the leaf before it is white space.
#[inline]
pub fn ws_before(f: &KtFile, t: u32) -> Option<(u32, u32)> {
    match prev_leaf_of_tok(f, t)? {
        Leaf::Ws(s, e) => Some((s, e)),
        _ => None,
    }
}

/// The white space directly after token `t`, if the leaf after it is white space.
#[inline]
pub fn ws_after(f: &KtFile, t: u32) -> Option<(u32, u32)> {
    match next_leaf_of_tok(f, t)? {
        Leaf::Ws(s, e) => Some((s, e)),
        _ => None,
    }
}

/// The deepest node whose tokens include token `t`: the token's parent in the AST (for a keyword
/// or punctuation; for a name, the `Name` or `NameRef` node, whose PSI counterpart is the leaf's
/// parent or the leaf itself).
pub fn owner(f: &KtFile, t: u32) -> u32 {
    let starts = &f.tree.tok_start;
    let mut n = starts.partition_point(|&s| s <= t).saturating_sub(1) as u32;
    loop {
        if f.tree.tok_end[n as usize] > t && f.tree.tok_start[n as usize] <= t {
            return n;
        }
        match f.tree.parent_of(n) {
            Some(p) => n = p,
            None => return 0,
        }
    }
}

/// The kind of a token's owner.
#[inline]
pub fn owner_kind(f: &KtFile, t: u32) -> K {
    f.tree.k(owner(f, t))
}

/// The number of tokens in the file, without the end-of-file marker.
#[inline]
pub fn tok_count(f: &KtFile) -> u32 {
    let n = f.lexed.toks.len() as u32;
    if n > 0 && f.tok(n - 1).kind == T::Eof {
        n - 1
    } else {
        n
    }
}

/// Every leaf of the file, in order.
pub fn all(f: &KtFile) -> Vec<Leaf> {
    let mut out = Vec::new();
    let n = f.lexed.toks.len() as u32;
    for t in 0..n {
        gap_leaves(f, t, &mut out);
        if f.tok(t).kind != T::Eof {
            out.push(Leaf::Tok(t));
        }
    }
    out
}

/// The leaves as `greenlight dump --leaves` prints them, one per line: start and end offsets (in
/// UTF-16 units, as ktlint's AST counts them), `WHITE_SPACE`, `EOL_COMMENT`, `BLOCK_COMMENT`,
/// `KDoc` or `TOKEN`, and the text. `tools/ktlint/run.sh leaves` prints ktlint's own the same way.
pub fn dump(f: &KtFile) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    // Offsets in UTF-16 units from the start of the text without its byte-order mark.
    let bom = if f.src.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    let mut units = vec![0u32; f.src.len() + 1];
    let mut u = 0u32;
    for (i, &b) in f.src.iter().enumerate() {
        units[i] = u;
        if i >= bom {
            u += ((b & 0xC0) != 0x80) as u32 + (b >= 0xF0) as u32;
        }
    }
    units[f.src.len()] = u;
    for l in all(f) {
        let kind = match l {
            Leaf::Ws(..) => "WHITE_SPACE",
            Leaf::Comment(c) => match f.lexed.comments[c as usize].kind {
                CommentKind::Line => "EOL_COMMENT",
                CommentKind::Block => "BLOCK_COMMENT",
                CommentKind::KDoc => "KDoc",
                CommentKind::Shebang => "SHEBANG_COMMENT",
            },
            Leaf::Tok(_) => "TOKEN",
        };
        let text = String::from_utf8_lossy(l.text(f));
        let _ = writeln!(out, "{} {} {} {:?}", units[l.start(f) as usize], units[l.end(f) as usize], kind, text);
    }
    out
}
