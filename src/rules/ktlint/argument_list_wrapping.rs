//! `standard:argument-list-wrapping` (`ArgumentListWrappingRule`): the arguments of a call that
//! spans lines (or whose line is longer than `max_line_length`) go one per line, with the `)` on a
//! line of its own and no line break before the `(`.
//!
//! "Spans lines" is ktlint's `textContainsIgnoringLambda`: a line break in the white space of the
//! list itself, of an argument, or of an argument's expression (one level down), or in a
//! collection literal there; a lambda's or a nested call's own line breaks do not count. Lists with
//! more than `ktlint_argument_list_wrapping_ignore_when_parameter_count_greater_or_equal_than`
//! arguments (8, but no limit for `ktlint_official`) are left alone, as are empty ones. Nothing
//! runs when `indent_size` is unset.

use super::line_util as line;
use super::util::*;
use crate::rules::prelude::*;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("standard:argument-list-wrapping")
    }

    fn kinds(&self) -> &'static [K] {
        &[K::ValueArgumentList]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let tree = f.tree;
        let ec = super::props(out);
        if ec.indent_size() <= 0 {
            return;
        }
        let (Some(lpar), Some(last)) = (first_tok(f, n), last_tok(f, n)) else { return };
        if f.tok(lpar).kind != T::LPar {
            return;
        }
        // `()` with nothing between.
        if last == lpar + 1 && f.tok(last).kind == T::RPar && f.tok(lpar).end == f.tok(last).start {
            return;
        }
        let ignore = ec.arg_list_wrapping_ignore_count();
        if ignore < usize::MAX && tree.children(n).filter(|&c| tree.k(c) == K::ValueArgument).count() > ignore {
            return;
        }
        let max = super::spacing2_util::max_line_length(out);
        if !(contains_newline_ignoring_lambda(f, n) || exceeds_max_line_length(f, n, lpar, max)) {
            return;
        }
        if prev_leaf_of_tok(f, lpar).is_some_and(|l| l.is_ws_with_newline(f)) {
            out.ktlint(f.tok(lpar).start, "Unnecessary newline before \"(\"");
        }
        for a in tree.children(n) {
            if tree.k(a) != K::ValueArgument {
                continue;
            }
            if let Some(t) = first_tok(f, a) {
                if !newline_before(f, t) {
                    out.ktlint(f.tok(t).start, "Argument should be on a separate line (unless all arguments can fit a single line)");
                }
            }
        }
        if f.tok(last).kind == T::RPar && !newline_before(f, last) {
            out.ktlint(f.tok(last).start, "Missing newline before \")\"");
        }
    }
}

/// `prevWhiteSpaceWithNewLine`: white space with a line break among the white space and comments
/// right before the token.
fn newline_before(f: &KtFile, t: u32) -> bool {
    let mut cur = prev_leaf_of_tok(f, t);
    while let Some(l) = cur {
        match l {
            Leaf::Ws(..) => {
                if l.text(f).contains(&b'\n') {
                    return true;
                }
            }
            Leaf::Comment(_) => {}
            Leaf::Tok(_) => return false,
        }
        cur = prev_leaf(f, l);
    }
    false
}

/// White space with a line break among a node's own leaves (between its children and tokens).
fn own_ws_newline(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let (s, e) = (tree.tok_start[n as usize], tree.tok_end[n as usize]);
    if e <= s + 1 {
        return false;
    }
    let mut t = s;
    loop {
        // The last token of the element (own token or child) that starts at `t`.
        let end = match super::tree_util::child_of(f, n, t) {
            super::tree_util::Elem::Node(c) => tree.tok_end[c as usize] - 1,
            super::tree_util::Elem::Tok(t) => t,
        };
        if end + 1 >= e {
            return false;
        }
        if gap_ws_newline(f, end, end + 1) {
            return true;
        }
        t = end + 1;
    }
}

/// White space with a line break between tokens `a` and `a + 1`, comments aside; a doc comment's
/// own line breaks are white space in ktlint's tree only inside the doc comment, which is not a
/// child here.
fn gap_ws_newline(f: &KtFile, a: u32, b: u32) -> bool {
    let (gs, ge) = (f.tok(a).end, f.tok(b).start);
    let mut at = gs;
    for c in leaves::comments_in(f, gs, ge) {
        let cm = f.lexed.comments[c as usize];
        if text(f, at, cm.start).contains(&b'\n') {
            return true;
        }
        at = cm.end;
    }
    text(f, at, ge).contains(&b'\n')
}

fn node_has_nl(f: &KtFile, n: u32) -> bool {
    let (s, e) = f.span(n);
    !is_empty(f, n) && text(f, s, e).contains(&b'\n')
}

/// `textContainsIgnoringLambda`.
fn contains_newline_ignoring_lambda(f: &KtFile, list: u32) -> bool {
    let tree = f.tree;
    if own_ws_newline(f, list) {
        return true;
    }
    for a in tree.children(list) {
        if tree.k(a) != K::ValueArgument {
            continue;
        }
        // The argument's own white space does not count; its children's does.
        for c in tree.children(a) {
            // One level down: the expression's own white space and collection literals.
            if own_ws_newline(f, c) {
                return true;
            }
            if tree.children(c).any(|g| tree.k(g) == K::CollectionLiteral && node_has_nl(f, g)) {
                return true;
            }
        }
    }
    false
}

fn exceeds_max_line_length(f: &KtFile, n: u32, lpar: u32, max: i32) -> bool {
    if max == i32::MAX {
        return false;
    }
    let (s, e) = f.span(n);
    if text(f, s, e).contains(&b'\n') {
        return false;
    }
    // Fast path: if the physical line's byte length is already `<= max` (UTF-16 length <= bytes)
    // and the preceding `\n` is at the start of a comment-free whitespace gap (no trailing spaces
    // on the prior line and no multiline comment/string ending on this line), `line::length`
    // cannot exceed `max`.
    let ls = &f.lexed.line_starts;
    let line_idx = ls.partition_point(|&off| off <= s).saturating_sub(1);
    let phys_start = ls[line_idx];
    let phys_end = ls.get(line_idx + 1).map_or(f.src.len() as u32, |&next| next.saturating_sub(1));
    if (phys_end - phys_start) as i32 <= max {
        if phys_start == 0 {
            return false;
        }
        let nl = phys_start - 1;
        let mut t = lpar;
        let mut steps = 0u32;
        while t > 0 && f.tok(t - 1).end > nl && steps < 16 {
            t -= 1;
            steps += 1;
        }
        if t > 0 && f.tok(t - 1).end == nl && leaves::comments_in(f, nl, f.tok(t).start).is_empty() {
            return false;
        }
    }
    line::length(f, line::drop_trailing_eol_comment(f, line::on_line_of_node(f, s, e))) > max
}
