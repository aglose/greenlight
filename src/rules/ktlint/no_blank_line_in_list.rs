//! `standard:no-blank-line-in-list` (`NoBlankLineInListRule`, ktlint_official only): a blank line
//! in white space that lies in a list (super types, type arguments, type constraints, type
//! parameters, value arguments, value parameters) or right before or after one. Each of the three
//! is its own finding, one character into the white space.

use super::tree_util::{child_of, common_parent, Elem};
use super::util::*;
use crate::rules::prelude::*;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

fn list_name(k: K) -> Option<&'static str> {
    Some(match k {
        K::SuperTypeList => "super type list",
        K::TypeArgumentList => "type argument list",
        K::TypeConstraintList => "type constraint list",
        K::TypeParameterList => "type parameter list",
        K::ValueArgumentList => "value argument list",
        K::ValueParameterList => "value parameter list",
        _ => return None,
    })
}

/// White space with a blank line that the rule reports: its bytes, the lists it is reported for
/// (the one it lies in, the one right after it, the one right before it), and whether the
/// correction is a single space (before a type constraint list, or between a list and a class
/// body) rather than a single line break.
pub(super) struct Blank {
    pub ws: (u32, u32),
    pub names: Vec<&'static str>,
    pub single_space: bool,
}

/// The reported white space of the gap `from..to` before token `t`.
pub(super) fn blanks(f: &KtFile, t: u32, from: u32, to: u32) -> Vec<Blank> {
    let mut res = Vec::new();
    // Only a gap with two line breaks can hold a blank line.
    if to - from < 2 || t == 0 || f.tok(t).kind == T::Eof {
        return res;
    }
    let bytes = text(f, from, to);
    let mut nl = 0usize;
    for &c in bytes {
        if c == b'\n' {
            nl += 1;
            if nl == 2 {
                break;
            }
        }
    }
    if nl < 2 {
        return res;
    }
    let mut blanks: Vec<Leaf> = Vec::new();
    let (mut first, mut last) = (None, None);
    each_gap_leaf(f, from, to, |l| {
        if first.is_none() {
            first = Some(l);
        }
        last = Some(l);
        if l.is_ws() && l.text(f).iter().filter(|&&c| c == b'\n').count() >= 2 {
            blanks.push(l);
        }
    });
    if blanks.is_empty() {
        return res;
    }
    let tree = f.tree;
    let (a, b) = (t - 1, t);
    let parent = common_parent(f, a, b);
    let prev = child_of(f, parent, a);
    let next = child_of(f, parent, b);
    // Where the white space at the parent's level lies: not in the comments the elements on
    // either side take.
    let lo = match prev {
        Elem::Node(p) if comment_binder(f, p) != Binds::Nothing => {
            let limit = f.tok(b).start;
            trailing_end(f, f.span(p).1, limit)
        }
        _ => from,
    };
    let hi = match next {
        Elem::Node(nx) => psi_start(f, nx).max(from),
        Elem::Tok(_) => to,
    };
    for ws in blanks {
        let (s, e) = (ws.start(f), ws.end(f));
        if s < lo || e > hi {
            continue;
        }
        let mut names = Vec::new();
        let mut single_space = false;
        if let Some(name) = list_name(tree.k(parent)) {
            names.push(name);
        }
        if Some(ws) == last {
            if let Elem::Node(nx) = next {
                if let Some(name) = list_name(tree.k(nx)) {
                    if names.is_empty() {
                        single_space = tree.k(nx) == K::TypeConstraintList;
                    }
                    names.push(name);
                }
            }
        }
        if Some(ws) == first {
            if let Elem::Node(p) = prev {
                if let Some(name) = list_name(tree.k(p)) {
                    if names.is_empty() {
                        single_space = Some(ws) == last && matches!(next, Elem::Node(nx) if tree.k(nx) == K::ClassBody);
                    }
                    names.push(name);
                }
            }
        }
        if !names.is_empty() {
            res.push(Blank { ws: (s, e), names, single_space });
        }
    }
    res
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("standard:no-blank-line-in-list")
    }

    fn wants_gaps(&self) -> bool {
        true
    }

    fn gap(&self, f: &KtFile, t: u32, from: u32, to: u32, out: &mut Sink) {
        for b in blanks(f, t, from, to) {
            for name in b.names {
                out.ktlint(b.ws.0 + 1, format!("Unexpected blank line(s) in {name}"));
            }
        }
    }
}
