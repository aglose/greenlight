//! lint's `ExtraTextDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ExtraTextDetector.kt`.
//! Issues:
//! - ExtraText: Extraneous text in resource files (xml-local)
//!
//! The detector walks the document and reports text between elements, in every resource file
//! that is not a values, `xml` or `raw` file, and in the manifest. It stops at the first text
//! with a letter, digit or other identifier character in it; text that is punctuation only is
//! reported once per file, and does not stop the walk. Nothing below an `<item>` or an
//! `<aapt:…>` element is looked at, and CDATA sections are not text nodes.
//! The punctuation-only case is reported as a warning, as lint overrides its severity; the
//! rest have the issue's own (error).

use super::typography::{decode, is_java_space, is_kotlin_space, is_letter_or_digit, is_plain, nodes, text_offset, to_string, NodeKind, Seq};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static EXTRA_TEXT: RuleMeta = RuleMeta {
    id: "ExtraText",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&EXTRA_TEXT];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        // Every folder type but values, xml and raw; and the manifest.
        &[
            XmlKind::Manifest,
            XmlKind::Layout,
            XmlKind::Drawable,
            XmlKind::Mipmap,
            XmlKind::Menu,
            XmlKind::Navigation,
            XmlKind::Color,
            XmlKind::Anim,
            XmlKind::Animator,
            XmlKind::Transition,
            XmlKind::Font,
            XmlKind::Interpolator,
        ]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        let ty = if f.kind == XmlKind::Manifest {
            "manifest"
        } else {
            split_folder(f.folder()).0
        };
        let mut st = State { ty, warned: false, buf: Vec::new() };
        visit(f, root, &mut st, out);
    }
}

struct State<'a> {
    ty: &'a str,
    /// A punctuation-only text has been reported: lint reports one per file.
    warned: bool,
    buf: Vec<u16>,
}

/// Walk an element's content in document order. True once a text has been reported as an
/// error: lint reports at most one per file, and looks no further.
fn visit(f: &XmlFile, e: u32, st: &mut State, out: &mut Sink) -> bool {
    let el = f.elem(e);
    if el.open_end == el.content_end {
        return false;
    }
    let name = f.name(e);
    // `<aapt:attr>` holds an inline resource, where text may be meant; and `<item>` is
    // allowed text in some drawables and animators.
    if name == b"item" || name.starts_with(b"aapt:") {
        return false;
    }
    if !el.has_child_elems && f.content(e).iter().all(|&b| is_space_byte(b)) {
        return false;
    }
    for node in nodes(f, e) {
        match node.kind {
            NodeKind::Elem => {
                if visit(f, node.start, st, out) {
                    return true;
                }
            }
            NodeKind::Cdata => {}
            NodeKind::Text => {
                let raw = node.raw(f);
                if raw.iter().all(|&b| is_space_byte(b)) {
                    continue;
                }
                let hit = if is_plain(raw, false) {
                    text(raw, st.ty, st.warned).map(|(msg, warn_only)| (msg, warn_only, text_offset(f, &node, raw, None)))
                } else {
                    decode(raw, false, &mut st.buf);
                    text(&st.buf[..], st.ty, st.warned).map(|(msg, warn_only)| (msg, warn_only, text_offset(f, &node, &st.buf[..], None)))
                };
                if let Some((msg, warn_only, off)) = hit {
                    // lint downgrades punctuation-only text to a warning (`overrideSeverity`).
                    let severity = if warn_only { Some(Severity::Warning) } else { None };
                    out.report_with(&EXTRA_TEXT, e, off, severity, msg);
                    if !warn_only {
                        return true;
                    }
                    st.warned = true;
                }
            }
        }
    }
    false
}

#[inline(always)]
fn is_space_byte(b: u8) -> bool {
    matches!(b, 9..=13 | 28..=32)
}

/// The message for a text node, and whether it is punctuation only; `None` when the node is
/// whitespace, or punctuation only after another one was reported.
fn text<S: Seq>(t: S, ty: &str, warned: bool) -> Option<(String, bool)> {
    let n = t.len();
    if (0..n).all(|i| is_java_space(t.at(i))) {
        return None;
    }
    let warn_only = (0..n).all(|i| !is_identifier_part(t.at(i)));
    if warn_only && warned {
        return None;
    }
    // The text, trimmed, on one line, each run of whitespace a single space.
    let mut from = 0;
    while from < n && is_kotlin_space(t.at(from)) {
        from += 1;
    }
    let mut to = n;
    while to > from && is_kotlin_space(t.at(to - 1)) {
        to -= 1;
    }
    let mut snippet: Vec<u16> = Vec::with_capacity(to - from);
    let mut in_space = false;
    for i in from..to {
        let c = t.at(i);
        if matches!(c, 9..=13 | 32) {
            if !in_space {
                snippet.push(32);
            }
            in_space = true;
        } else {
            snippet.push(c);
            in_space = false;
        }
    }
    let mut shown = to_string(&snippet[..], 0, snippet.len().min(100));
    if snippet.len() > 100 {
        shown.push_str("...");
    }
    Some((format!("Unexpected text found in {ty} file: \"{shown}\""), warn_only))
}

/// `Character.isJavaIdentifierPart`: letters, digits, currency signs, connecting punctuation,
/// combining marks, and the characters an identifier ignores (controls and format characters).
fn is_identifier_part(u: u16) -> bool {
    match u {
        0..=8 | 14..=27 | 0x7F..=0x9F => true,
        0x24 | 0x5F => true,
        0..=0x7E => (u as u8).is_ascii_alphanumeric(),
        // Currency signs.
        0xA2..=0xA5 | 0x58F | 0x60B | 0x9F2 | 0x9F3 | 0x9FB | 0xAF1 | 0xBF9 | 0xE3F | 0x17DB | 0x20A0..=0x20C0 | 0xA838 | 0xFDFC | 0xFE69 | 0xFF04 | 0xFFE0 | 0xFFE1 | 0xFFE5 | 0xFFE6 => true,
        // Connecting punctuation.
        0x203F | 0x2040 | 0x2054 | 0xFE33 | 0xFE34 | 0xFE4D..=0xFE4F | 0xFF3F => true,
        // Format characters.
        0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB => true,
        // Combining marks: the blocks that are marks throughout.
        0x0300..=0x036F | 0x0483..=0x0489 | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20F0 | 0xFE20..=0xFE2F => true,
        // Letter numbers are identifier parts though not letters.
        0x16EE..=0x16F0 | 0x2160..=0x2188 | 0x3007 | 0x3021..=0x3029 | 0x3038..=0x303A | 0xA6E6..=0xA6EF => true,
        _ => is_letter_or_digit(u) || char::from_u32(u as u32).is_some_and(|c| c.is_alphabetic()),
    }
}
