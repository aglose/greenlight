//! The edits an own rule offers with a finding (`Sink::fix`), built from the syntax tree. Each
//! leaves the code around it as written: tokens are replaced or removed, nothing is re-indented.
//! A builder answers `None` where an edit would lose something (a comment), and the rule then
//! reports without a fix.

use crate::rules::prelude::*;
use crate::rules::Edit;

/// Whether the bytes between consecutive tokens of `range` (token indices) are white space only:
/// no comment would be lost by replacing them.
fn no_comment_between(f: &KtFile, range: std::ops::Range<u32>) -> bool {
    let toks = f.toks();
    let (s, e) = (range.start as usize, range.end as usize);
    if e <= s + 1 || e > toks.len() {
        return true;
    }
    toks[s..e].windows(2).all(|w| f.src[w[0].end as usize..w[1].start as usize].iter().all(|b| b.is_ascii_whitespace()))
}

/// Rename a call: its callee's name becomes `new` (`map { … }` → `mapNotNull { … }`). `None` when
/// the call's callee is not a plain name.
pub fn rename_call(f: &KtFile, call: u32, new: &str) -> Option<Edit> {
    let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
    let (start, end) = f.span(callee);
    Some(Edit { start, end, text: new.to_string() })
}

/// Delete a call from a chain: `recv.call(…)` or `recv?.call(…)` becomes `recv`, the `.` or `?.`
/// and any line break before it going too. `None` when `call` is not the selector of a qualified
/// expression, or a comment sits between the receiver and the end of the call.
pub fn delete_chained_call(f: &KtFile, call: u32) -> Option<Edit> {
    let tree = f.tree;
    let q = tree.parent_of(call).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call))?;
    let recv = tree.first_child(q).filter(|&r| r != call)?;
    let first = tree.tok_end[recv as usize].checked_sub(1)?;
    if !no_comment_between(f, first..tree.tok_end[call as usize]) {
        return None;
    }
    let start = f.span(recv).1;
    let end = f.span(call).1;
    (start < end).then(|| Edit { start, end, text: String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kotlin::KtWorkspace;

    fn apply(src: &str, edits: &[Edit]) -> String {
        let mut out = src.to_string();
        let mut edits = edits.to_vec();
        edits.sort_by_key(|e| std::cmp::Reverse(e.start));
        for e in edits {
            out.replace_range(e.start as usize..e.end as usize, &e.text);
        }
        out
    }

    /// The `Call` whose callee is `name`.
    fn call_named(f: &KtFile, name: &str) -> u32 {
        (0..f.tree.len()).find(|&n| f.tree.k(n) == K::Call && callee_name(f, n) == Some(name.as_bytes())).expect("the call")
    }

    fn fixed(src: &str) -> Option<String> {
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("A.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let rename = rename_call(&f, call_named(&f, "map"), "mapNotNull")?;
        let delete = delete_chained_call(&f, call_named(&f, "filterNotNull"))?;
        Some(apply(src, &[rename, delete]))
    }

    #[test]
    fn renames_and_deletes_tokens_only() {
        assert_eq!(fixed("val a = xs.map { f(it) }.filterNotNull()\n").as_deref(), Some("val a = xs.mapNotNull { f(it) }\n"));
        assert_eq!(fixed("val a = xs?.map(::f)?.filterNotNull()\n").as_deref(), Some("val a = xs?.mapNotNull(::f)\n"));
        assert_eq!(fixed("val a = xs\n    .map { f(it) }\n    .filterNotNull()\n    .size\n").as_deref(), Some("val a = xs\n    .mapNotNull { f(it) }\n    .size\n"));
    }

    #[test]
    fn a_comment_in_the_way_is_never_deleted() {
        assert_eq!(fixed("val a = xs.map { f(it) } // keep\n    .filterNotNull()\n"), None);
        assert_eq!(fixed("val a = xs.map { f(it) }./* keep */filterNotNull()\n"), None);
        assert_eq!(fixed("val a = xs.map { f(it) }.filterNotNull(/* keep */)\n"), None);
    }
}
