//! `greenlight fix --greenlight`: apply the edits greenlight's own rules offer with their findings
//! (`Sink::fix`, kept in `Run::fixes`), for the rules whose fix is safe (`Autofix::Safe`).
//!
//! A finding's edits go in together or not at all. Findings are taken in the order of their place
//! in the file; one whose edits overlap an edit already taken is skipped (run again to fix it). An
//! edit applies only if the file still has, at its place, the text the rule saw (`FixEdit::old`):
//! a file changed since is left alone. A file with `\r` line ends is left alone in this release
//! (the engine's offsets are into its text with `\n` line ends).

use crate::engine::{FixEdit, FixEntry};

/// One file's text after its fixes.
#[derive(Debug, PartialEq, Eq)]
pub struct Fixed {
    pub output: Vec<u8>,
    /// Findings fixed, and findings whose edits overlapped another's (fixed by the next run).
    pub applied: usize,
    pub skipped: usize,
    /// Edits made.
    pub edits: usize,
}

/// What fixing one file came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to change.
    Unchanged,
    Fixed(Fixed),
    /// The file is left alone, for this reason.
    LeftAlone(&'static str),
}

/// Apply the fixes of one file's findings to its bytes as on disk.
pub fn fix_file(buf: &[u8], fixes: &[&FixEntry]) -> Outcome {
    if std::str::from_utf8(buf).is_err() {
        return Outcome::LeftAlone("it is not UTF-8");
    }
    if buf.contains(&b'\r') {
        return Outcome::LeftAlone("it has \\r line ends (greenlight fixes files with \\n line ends only, for now)");
    }
    let mut order: Vec<&FixEntry> = fixes.to_vec();
    order.sort_by_key(|e| (e.line, e.col, e.rule));
    let mut taken: Vec<&FixEdit> = Vec::new();
    let (mut applied, mut skipped) = (0, 0);
    for fix in order {
        let fits = |e: &FixEdit| buf.get(e.start as usize..e.end as usize) == Some(e.old.as_bytes());
        if fix.edits.is_empty() || !fix.edits.iter().all(fits) {
            return Outcome::LeftAlone("it changed since greenlight read it");
        }
        // The same edit twice (two findings that agree) is made once.
        let new: Vec<&FixEdit> = fix.edits.iter().filter(|e| !taken.contains(e)).collect();
        let clash = |a: &FixEdit, b: &FixEdit| a.start < b.end && b.start < a.end || (a.start == b.start && (a.start == a.end || b.start == b.end));
        let overlaps = new.iter().enumerate().any(|(i, a)| taken.iter().any(|b| clash(a, b)) || new[i + 1..].iter().any(|b| clash(a, b)));
        if overlaps {
            skipped += 1;
            continue;
        }
        taken.extend(new);
        applied += 1;
    }
    if taken.is_empty() {
        return Outcome::Unchanged;
    }
    taken.sort_by_key(|e| e.start);
    let mut output = Vec::with_capacity(buf.len());
    let mut at = 0;
    for e in &taken {
        output.extend_from_slice(&buf[at..e.start as usize]);
        output.extend_from_slice(e.new.as_bytes());
        at = e.end as usize;
    }
    output.extend_from_slice(&buf[at..]);
    if output == buf {
        return Outcome::Unchanged;
    }
    Outcome::Fixed(Fixed { output, applied, skipped, edits: taken.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: u32, end: u32, old: &str, new: &str) -> FixEdit {
        FixEdit { start, end, from: (1, start + 1), to: (1, end + 1), old: old.into(), new: new.into() }
    }

    fn entry(col: u32, edits: Vec<FixEdit>) -> FixEntry {
        FixEntry { file: 0, line: 1, col, rule: 0, edits }
    }

    #[test]
    fn edits_apply_together_and_overlaps_wait_for_the_next_run() {
        let src = b"xs.map { f(it) }.filterNotNull()";
        let a = entry(4, vec![edit(3, 6, "map", "mapNotNull"), edit(16, 32, ".filterNotNull()", "")]);
        let Outcome::Fixed(f) = fix_file(src, &[&a]) else { panic!() };
        assert_eq!(f.output, b"xs.mapNotNull { f(it) }");
        assert_eq!((f.applied, f.skipped, f.edits), (1, 0, 2));
        // The same fix twice is made once; one that overlaps it is skipped.
        let b = entry(5, vec![edit(3, 8, "map {", "x")]);
        let Outcome::Fixed(f) = fix_file(src, &[&b, &a, &a]) else { panic!() };
        assert_eq!(f.output, b"xs.mapNotNull { f(it) }");
        assert_eq!((f.applied, f.skipped), (2, 1));
    }

    #[test]
    fn a_file_changed_since_or_with_crlf_is_left_alone() {
        let a = entry(4, vec![edit(3, 6, "map", "mapNotNull")]);
        assert!(matches!(fix_file(b"xs.zip { }", &[&a]), Outcome::LeftAlone(_)));
        assert!(matches!(fix_file(b"xs.map {}\r\n", &[&a]), Outcome::LeftAlone(_)));
        assert!(matches!(fix_file(b"xs.map\xff", &[&a]), Outcome::LeftAlone(_)));
        assert_eq!(fix_file(b"xs.map", &[]), Outcome::Unchanged);
    }
}
