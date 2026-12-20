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
/// the call's callee is not a plain name, or when a label in the call names its old or its new
/// name (`return@map`, `return@mapNotNull`, ``break@`forEach` ``, `this@map`): the rename would
/// move the implicit label of its lambda, so that one of them would mean another lambda or none.
pub fn rename_call(f: &KtFile, call: u32, new: &str) -> Option<Edit> {
    let callee = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef)?;
    let old = String::from_utf8_lossy(f.text(callee)).replace('`', "");
    if names_label(f, call, &[&old, new]) {
        return None;
    }
    let (start, end) = f.span(callee);
    Some(Edit { start, end, text: new.to_string() })
}

/// Whether a label in node `n` (a reference, `return@x`, `break@x`, `continue@x`, `this@x`,
/// `super@x`, or a definition `x@`) is one of `names`, backticks aside. A fix that renames a call
/// or moves a lambda to another call changes which lambda an implicit label (the call's name)
/// means, and must not be offered where one of the names is used.
pub fn names_label(f: &KtFile, n: u32, names: &[&str]) -> bool {
    let tree = f.tree;
    (n..tree.end[n as usize]).any(|x| {
        if tree.k(x) != K::LabelQualifier {
            return false;
        }
        let text = String::from_utf8_lossy(f.text(x)).replace(['`', '@'], "");
        let text = text.trim();
        names.iter().any(|m| *m == text)
    })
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
    fn a_label_naming_the_old_or_the_new_name_withholds_the_rename() {
        assert_eq!(fixed("val a = xs.map { if (it == 1) return@`map` null else it }.filterNotNull()\n"), None);
        assert_eq!(fixed("val a = xs.map { if (it == 1) return@map null else it }.filterNotNull()\n"), None);
        assert_eq!(fixed("val a = ys.mapNotNull { y -> xs.map { if (it == 1) return@mapNotNull null; it }.filterNotNull().size }\n").map(|_| ()), None);
        assert_eq!(fixed("val a = xs.map { this@map; it }.filterNotNull()\n"), None);
        assert_eq!(fixed("val a = xs.map { for (y in it) break@`mapNotNull`; it }.filterNotNull()\n"), None);
        assert!(fixed("val a = xs.map { if (it == 1) return@forEach; it }.filterNotNull()\n").is_some());
    }

    #[test]
    fn a_comment_in_the_way_is_never_deleted() {
        assert_eq!(fixed("val a = xs.map { f(it) } // keep\n    .filterNotNull()\n"), None);
        assert_eq!(fixed("val a = xs.map { f(it) }./* keep */filterNotNull()\n"), None);
        assert_eq!(fixed("val a = xs.map { f(it) }.filterNotNull(/* keep */)\n"), None);
    }
}

/// Import `fq` (`androidx.compose.ui.graphics.graphicsLayer`) for an edit that brings in its
/// simple name: `Some(None)` when the file imports it already (by name, by `*` or by default),
/// `Some(Some(edit))` inserting `import fq` among the imports in sorted place (or after the
/// package directive, or at the start of a file with neither), and `None` when another import
/// takes the simple name (the edit would make it ambiguous).
pub fn add_import(f: &KtFile, fq: &str) -> Option<Option<Edit>> {
    if has_import(f, fq) {
        return Some(None);
    }
    let simple = fq.rsplit('.').next().unwrap_or(fq);
    if imported(f, simple.as_bytes()).is_some() {
        return None;
    }
    let tree = f.tree;
    let root = 0;
    let list = tree.child(root, K::ImportList);
    let imports: Vec<u32> = list.map(|l| tree.children(l).filter(|&d| tree.k(d) == K::ImportDirective).collect()).unwrap_or_default();
    let line = format!("import {fq}");
    if let Some(&before) = imports.iter().find(|&&d| f.text(d) > line.as_bytes()) {
        let start = f.span(before).0;
        return Some(Some(Edit { start, end: start, text: format!("{line}\n") }));
    }
    if let Some(&last) = imports.last() {
        let end = f.span(last).1;
        return Some(Some(Edit { start: end, end, text: format!("\n{line}") }));
    }
    if let Some(pkg) = tree.child(root, K::PackageDirective).filter(|&p| f.span(p).1 > f.span(p).0) {
        let end = f.span(pkg).1;
        return Some(Some(Edit { start: end, end, text: format!("\n\n{line}") }));
    }
    Some(Some(Edit { start: 0, end: 0, text: format!("{line}\n\n") }))
}

#[cfg(test)]
mod add_import_tests {
    use super::*;
    use crate::kotlin::KtWorkspace;

    fn imported_into(src: &str, fq: &str) -> Option<String> {
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("A.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        let mut out = src.to_string();
        if let Some(e) = add_import(&f, fq)? {
            out.replace_range(e.start as usize..e.end as usize, &e.text);
        }
        Some(out)
    }

    #[test]
    fn imports_in_sorted_place_once() {
        let fq = "androidx.compose.ui.graphics.graphicsLayer";
        assert_eq!(imported_into("package p\n\nimport a.B\nimport z.C\n\nfun f() {}\n", fq).as_deref(), Some("package p\n\nimport a.B\nimport androidx.compose.ui.graphics.graphicsLayer\nimport z.C\n\nfun f() {}\n"));
        assert_eq!(imported_into("package p\n\nimport a.B\n\nfun f() {}\n", fq).as_deref(), Some("package p\n\nimport a.B\nimport androidx.compose.ui.graphics.graphicsLayer\n\nfun f() {}\n"));
        assert_eq!(imported_into("package p\n\nfun f() {}\n", fq).as_deref(), Some("package p\n\nimport androidx.compose.ui.graphics.graphicsLayer\n\nfun f() {}\n"));
        assert_eq!(imported_into("fun f() {}\n", fq).as_deref(), Some("import androidx.compose.ui.graphics.graphicsLayer\n\nfun f() {}\n"));
        let star = "import androidx.compose.ui.graphics.*\n\nfun f() {}\n";
        assert_eq!(imported_into(star, fq).as_deref(), Some(star));
        assert_eq!(imported_into("import other.graphicsLayer\n\nfun f() {}\n", fq), None);
    }
}
