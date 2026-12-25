//! lint's `ByteOrderMarkDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ByteOrderMarkDetector.kt`.
//! Issues:
//! - ByteOrderMark: Byte order mark inside files (kotlin-syntactic)
//!
//! lint scans the text of every manifest, resource XML file (not those in `res/raw`), Kotlin or
//! Java source, Gradle script, `.properties` and ProGuard file for U+FEFF and reports each one
//! but the first character, at that character. greenlight reads the manifest, resource XML, Kotlin
//! and `.gradle.kts` files; Java, Groovy Gradle, `.properties` and ProGuard files are not read.
//!
//! lint's text has a leading byte order mark stripped (the column of a later mark on line 1
//! does not count it), and its loop starts at the second character: so a mark at the very start
//! of the file is never reported, nor one right after a stripped leading mark.
//!
//! lint skips an XML file its parser rejects, and a mark in markup (outside character data,
//! attribute values and comments) is a syntax error: such a file reports nothing.
//!
//! Suppression: in XML lint reports at the DOM node under the mark, so `tools:ignore` on the
//! element around it applies (greenlight reports at the innermost element containing the offset). In
//! Kotlin lint reports at an element of the file's Java (light) PSI; measured, `@SuppressLint`
//! on an enclosing class or property suppresses it, `@SuppressLint` on a function and Kotlin's
//! `@Suppress` do not. greenlight does not reproduce that and reports Kotlin findings without a scope
//! node (no annotation suppresses them). A Gradle script's finding has no scope in lint either.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static BYTE_ORDER_MARK: RuleMeta = RuleMeta {
    id: "ByteOrderMark",
    origin: Origin::Lint,
    set: "Internationalization",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&BYTE_ORDER_MARK];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const MESSAGE: &str = "Found byte-order-mark in the middle of a file";
const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// Every resource folder type but `raw` (and not files of folders lint does not know).
const XML_KINDS: &[XmlKind] = &[
    XmlKind::Manifest,
    XmlKind::Layout,
    XmlKind::Values,
    XmlKind::Drawable,
    XmlKind::Mipmap,
    XmlKind::Menu,
    XmlKind::Xml,
    XmlKind::Navigation,
    XmlKind::Color,
    XmlKind::Anim,
    XmlKind::Animator,
    XmlKind::Transition,
    XmlKind::Font,
    XmlKind::Interpolator,
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn wants_kt_file(&self) -> bool {
        true
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        each_mark(f.src, |off| out.report(&BYTE_ORDER_MARK, u32::MAX, off, MESSAGE));
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::File]
    }

    fn gradle_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if n == 0 {
            each_mark(f.src, |off| out.report(&BYTE_ORDER_MARK, u32::MAX, off, MESSAGE));
        }
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        XML_KINDS
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        // lint does not analyse a document its parser rejects, and U+FEFF is neither white space
        // nor allowed in markup: a mark anywhere but in character data, an attribute value or a
        // comment makes the file unparsable, and nothing in it is reported (measured: before
        // the root, after it, in a tag name, between attributes, in an end tag, in the XML
        // declaration).
        let mut ok = true;
        each_mark(f.src, |off| ok &= in_text(f, off).is_some());
        if !ok {
            return;
        }
        each_mark(f.src, |off| {
            let at = in_text(f, off).unwrap_or(u32::MAX);
            out.report(&BYTE_ORDER_MARK, at, off, MESSAGE);
        });
    }
}

/// Where a mark at `off` may stand in a well-formed document: `Some` of the innermost element
/// around it (or `u32::MAX` for a comment outside the root), `None` if it is in markup.
fn in_text(f: &XmlFile, off: u32) -> Option<u32> {
    // Elements are in document order, so the last one that contains the offset is the deepest.
    let mut at = u32::MAX;
    for e in f.elems() {
        let el = f.elem(e);
        if el.start > off {
            break;
        }
        if off < el.close_end {
            at = e;
        }
    }
    if f.doc.comments.iter().any(|&(s, e)| s <= off && off < e) {
        return Some(at);
    }
    if at == u32::MAX {
        return None;
    }
    let el = f.elem(at);
    if off >= el.open_end && off < el.content_end {
        return Some(at);
    }
    if off < el.open_end && f.attrs(at).iter().any(|a| a.value_start <= off && off < a.value_end) {
        return Some(at);
    }
    None
}

/// Calls `report` with the byte offset of every U+FEFF lint reports.
fn each_mark(src: &[u8], mut report: impl FnMut(u32)) {
    // lint's text starts after a leading mark, and its loop after the text's first character.
    let skip = if src.starts_with(BOM) { 4 } else { 1 };
    let mut i = 0;
    while let Some(p) = src[i..].iter().position(|&b| b == 0xEF) {
        let at = i + p;
        if src[at..].starts_with(BOM) {
            if at >= skip {
                report(at as u32);
            }
            i = at + 3;
        } else {
            i = at + 1;
        }
    }
}
