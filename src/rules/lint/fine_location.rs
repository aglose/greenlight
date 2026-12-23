//! lint's `FineLocationDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/FineLocationDetector.kt`.
//! Issues:
//! - CoarseFineLocation: Cannot use ACCESS_FINE_LOCATION without ACCESS_COARSE_LOCATION (xml-local)
//!
//! lint reads the main project's merged manifest (`checkMergedProject`). On lint's command line
//! that is the manifest merger's output for the one manifest, or, if the merger rejects it, the
//! manifest as it is: two declarations of one location permission that differ (other than in
//! `tools:` attributes) make it fail, and `finish` follows both cases. In a Gradle build it is the
//! app's manifests merged with its modules' and libraries': greenlight takes the union of the
//! project's own (`mains`), and decides only where the merger cannot change the answer (no
//! `tools:` instructions on these permissions, declarations of one permission agreeing).
//! The merger also rejects a manifest for reasons of other elements (`manifest_merger::merge_state`).
//! Not seen: libraries' (AARs') manifests.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static COARSE_FINE_LOCATION: RuleMeta = RuleMeta {
    id: "CoarseFineLocation",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&COARSE_FINE_LOCATION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

use super::foreground_service_permission::{mains, target_of, CLI};

/// A `<uses-permission>` for fine or coarse location that is a child of the root element. `n`:
/// `FINE` (else coarse), `APPLIES` (on Android 12), `EDITED` (it carries `tools:` attributes, an
/// instruction to the manifest merger). `a`: its other attributes, sorted, `name=value` a line
/// each (what the manifest merger compares two declarations of one permission by).
const LOCATION: u16 = 1;

/// A manifest lint's command line fails to merge (`manifest_merger::merge_state`), at its root.
const MERGE_LOST: u16 = 2;

const FINE: u64 = 1;
const APPLIES: u64 = 2;
const EDITED: u64 = 4;

/// Android 12.
const S: i32 = 31;

/// Kotlin's `String.toIntOrNull()`: an optional `+` or `-`, then decimal digits (any Unicode
/// decimal digit, as `Character.digit` reads it), no white space, within `Int`'s range.
pub(super) fn to_int_or_null(v: &[u8]) -> Option<i32> {
    let s = std::str::from_utf8(v).ok()?;
    let (negative, digits) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() {
        return None;
    }
    let mut n: i64 = 0;
    for c in digits.chars() {
        n = n * 10 + digit(c)? as i64;
        if n > i32::MAX as i64 + 1 {
            return None;
        }
    }
    let n = if negative { -n } else { n };
    i32::try_from(n).ok()
}

/// `Character.digit(c, 10)`: a Unicode decimal digit's value. Decimal digits are encoded in
/// contiguous runs from 0 to 9, so a digit's value is its distance from the start of its block
/// of digits, modulo 10.
fn digit(c: char) -> Option<u32> {
    if c.is_ascii_digit() {
        return Some(c as u32 - '0' as u32);
    }
    if !java::is_digit(c) {
        return None;
    }
    let mut start = c as u32;
    while start > 0 && char::from_u32(start - 1).is_some_and(java::is_digit) {
        start -= 1;
    }
    Some((c as u32 - start) % 10)
}

/// Facts noted about manifest elements, grouped by the main project whose merged manifest they are
/// part of (`mains`), in order of first appearance. In lint's command-line layout the merged
/// manifest is the root `AndroidManifest.xml` itself, read as it is; other manifests are not in it.
pub(super) fn merged_groups<'f>(p: &Project, facts: &'f [Fact]) -> Vec<(u32, Vec<&'f Fact>)> {
    let mut groups: Vec<(u32, Vec<&Fact>)> = Vec::new();
    for fact in facts {
        for main in mains(p, fact.file) {
            if main == CLI && p.path(fact.file) != "AndroidManifest.xml" {
                continue;
            }
            match groups.iter_mut().find(|g| g.0 == main) {
                Some(g) => g.1.push(fact),
                None => groups.push((main, vec![fact])),
            }
        }
    }
    groups
}

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["uses-permission"]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        if super::manifest_merger::merge_state(f, root) == Some(false) {
            out.fact(MERGE_LOST, root, f.elem(root).start, b"", b"", b"", 0);
        }
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        // lint walks the child elements of the merged manifest's root and compares tag names
        // whole.
        if f.name(e) != b"uses-permission" || f.parent(e).is_none() || f.parent(e) != f.root() {
            return;
        }
        let Some(name) = f.attr_uri(e, ANDROID_URI, b"name") else { return };
        let mut n = match f.value(name).as_ref() {
            b"android.permission.ACCESS_FINE_LOCATION" => FINE,
            b"android.permission.ACCESS_COARSE_LOCATION" => 0,
            _ => return,
        };
        // A permission capped below Android 12 by `maxSdkVersion` does not count; a cap that is
        // not a number is no cap.
        let max = f.attr_uri(e, ANDROID_URI, b"maxSdkVersion").and_then(|a| to_int_or_null(&f.value(a)));
        if max.is_none_or(|max| max >= S) {
            n |= APPLIES;
        }
        if f.attrs(e).iter().any(|a| f.attr_ns_uri(e, a) == Some(TOOLS_URI)) {
            n |= EDITED;
        }
        let mut attrs: Vec<Vec<u8>> = f
            .attrs(e)
            .iter()
            .filter(|a| f.attr_ns_uri(e, a) != Some(TOOLS_URI) && f.prefix(a) != b"xmlns" && f.attr_name(a) != b"xmlns")
            .map(|a| [f.attr_name(a), b"=", f.value(a).as_ref(), b"\n"].concat())
            .collect();
        attrs.sort();
        // `context.getLocation(element)` on a `Context` that is not the file's.
        out.fact(LOCATION, e, f.element_location(e), &attrs.concat(), b"", b"", n);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let facts = p.own(LOCATION);
        if facts.is_empty() {
            return;
        }
        let message = "If you need access to FINE location, you must request both `ACCESS_FINE_LOCATION` and `ACCESS_COARSE_LOCATION`";
        let groups = merged_groups(p, facts);
        let mut reported: Vec<&Fact> = Vec::new();
        for (main, group) in &groups {
            if target_of(p, *main).is_none_or(|t| (t as i32) < S) {
                continue;
            }
            let fine = if *main == CLI {
                // lint's command line runs the manifest merger on the one manifest. Two
                // declarations of a permission that differ (other than in `tools:` attributes)
                // make it fail, and lint then reads the manifest as it is, where the last of
                // each that applies decides. Otherwise the merged manifest has the first
                // declaration of each, `tools:` attributes and all.
                // The merge also fails for reasons of other elements (`manifest_merger::merge_state`).
                let conflict = group.iter().enumerate().any(|(i, a)| {
                    group[..i].iter().any(|b| (a.n & FINE) == (b.n & FINE) && p.s(a.a) != p.s(b.a))
                }) || p.own(MERGE_LOST).iter().any(|m| m.file == group[0].file);
                let pick = |want: u64| {
                    if conflict {
                        group.iter().rev().find(|f| f.n & (FINE | APPLIES) == want).copied()
                    } else {
                        group.iter().find(|f| f.n & FINE == want & FINE).filter(|f| f.n & APPLIES != 0).copied()
                    }
                };
                if pick(APPLIES).is_some() {
                    continue;
                }
                pick(FINE | APPLIES)
            } else {
                // A Gradle build's merged manifest is the manifest merger's output: one element
                // per permission, attributes merged by priority, `tools:` instructions applied,
                // the libraries' (AARs') manifests in. greenlight decides only where that cannot
                // change the answer: no merger instructions on these permissions, and every
                // declaration of one permission agreeing on whether it applies; it reports only
                // a permission declared once, where lint traces the merged element back to.
                if group.iter().any(|f| f.n & EDITED != 0) {
                    continue;
                }
                let of = |kind: u64| -> Option<Option<bool>> {
                    let mut it = group.iter().filter(|f| f.n & FINE == kind);
                    let Some(first) = it.next() else { return Some(None) };
                    let applies = first.n & APPLIES != 0;
                    it.all(|f| (f.n & APPLIES != 0) == applies).then_some(Some(applies))
                };
                let (Some(fine), Some(coarse)) = (of(FINE), of(0)) else { continue };
                if fine != Some(true) || coarse == Some(true) {
                    continue;
                }
                let mut fines = group.iter().filter(|f| f.n & FINE != 0);
                match (fines.next(), fines.next()) {
                    (Some(only), None) => Some(*only),
                    _ => None,
                }
            };
            if let Some(fine) = fine {
                if !reported.iter().any(|r| std::ptr::eq(*r, fine)) {
                    reported.push(fine);
                    out.report(&COARSE_FINE_LOCATION, fine, message);
                }
            }
        }
    }
}
