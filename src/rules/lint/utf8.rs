//! lint's `Utf8Detector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/Utf8Detector.java`.
//! Issues:
//! - EnforceUTF8: Encoding used in resource files is not UTF-8 (xml-local)
//!
//! The detector reads the first line of every resource file but those in `raw`. If `utf-8`
//! (any case, `-` or `_`) is nowhere on it, it takes the last `encoding` on that line and
//! reports the first `encoding="…"` from there on, at the value.
//!
//! Quirks kept because lint has them:
//! - `utf-8` is looked for from the 17th character of the line and must end at least two
//!   characters before the line does, wherever on the line it is.
//! - The value is `\S*` between quotes, greedy: it runs to the last quote before the next
//!   whitespace, so `encoding="x"standalone="no"` is reported as `x"standalone="no`.
//! - The search for `encoding="…"` starts on the first line but does not end with it.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static ENFORCE_UTF8: RuleMeta = RuleMeta {
    id: "EnforceUTF8",
    origin: Origin::Lint,
    set: "Internationalization",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&ENFORCE_UTF8];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        // Every resource folder but `raw`.
        &[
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
        ]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        // lint drops a UTF-8 byte order mark before the detector sees the text.
        let bom = if f.src.len() > 4 && f.src.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
        let src = &f.src[bom..];
        // The declaration must be on the first line (aapt wants it there).
        let line_end = src.iter().position(|&b| b == b'\n' || b == b'\r').unwrap_or(src.len());
        let mut i = 16;
        while i + 5 < line_end {
            if is_utf8_name(&src[i..]) {
                return;
            }
            i += 1;
        }
        let Some(from) = src[..line_end].windows(8).rposition(|w| w == b"encoding") else { return };
        // lint does not check a file it finds no root element in.
        let Some(root) = f.root() else { return };
        // lint reads the file in the encoding its declaration names. If that is one in which
        // these bytes are not this text (the file is not in the encoding it says: UTF-16, say,
        // when greenlight could read it), lint finds no XML in it and so nothing to report.
        if bom == 0 && declared_charset(src).is_some_and(garbles_ascii) {
            return;
        }
        let Some((start, end)) = encoding_value(src, from) else { return };
        let encoding = String::from_utf8_lossy(&src[start..end]);
        out.report(&ENFORCE_UTF8, root, (bom + start) as u32, format!("{encoding}: Not using UTF-8 as the file encoding. This can lead to subtle bugs with non-ascii characters"));
    }
}

/// `utf-8`, in any case and with `-` or `_`, at the start of `s`.
#[inline]
fn is_utf8_name(s: &[u8]) -> bool {
    s.len() >= 5 && s[0] | 0x20 == b'u' && s[1] | 0x20 == b't' && s[2] | 0x20 == b'f' && (s[3] == b'-' || s[3] == b'_') && s[4] == b'8'
}

/// The encoding lint decodes the file with when it has no byte order mark
/// (`PositionXmlParser.getXmlString`): what the declaration says, read off the first line up to
/// its first `>`. `None` for UTF-8, said or assumed.
fn declared_charset(src: &[u8]) -> Option<&[u8]> {
    let mut open = None;
    for (k, &b) in src.iter().enumerate() {
        match b {
            b'\n' | b'\r' => return None,
            b'<' => open = Some(k),
            b'>' => {
                if k >= 4 && (0..=k - 4).any(|i| is_utf8_name(&src[i..])) {
                    return None;
                }
                let prologue = &src[open?..=k];
                let at = prologue.windows(8).position(|w| w == b"encoding")?;
                return encoding_value(prologue, at).map(|(s, e)| &prologue[s..e]);
            }
            _ => {}
        }
    }
    None
}

/// Whether Java knows an encoding by this name in which ASCII bytes do not read as themselves
/// (UTF-16, UTF-32, EBCDIC and a few symbol sets).
fn garbles_ascii(name: &[u8]) -> bool {
    let Ok(name) = std::str::from_utf8(name) else { return false };
    let name = name.to_ascii_lowercase();
    NOT_ASCII.binary_search(&name.as_str()).is_ok()
}

/// The names and aliases, in lower case and sorted, of the encodings of Java 21 that decode
/// the characters XML is written in to something else.
static NOT_ASCII: &[&str] = &[
    "037", "1025", "1026", "1047", "1097", "1112", "1122", "1123", "1140", "1141", "1142", "1143", "1144", "1145", "1146", "1147", "1148", "1149",
    "1166", "1364", "273", "277", "278", "280", "284", "285", "290", "297", "300", "420", "424", "500", "833", "834", "838", "870", "871", "875",
    "918", "930", "933", "935", "937", "939", "ccsid01140", "ccsid01141", "ccsid01142", "ccsid01143", "ccsid01144", "ccsid01145", "ccsid01146",
    "ccsid01147", "ccsid01148", "ccsid01149", "cp01140", "cp01141", "cp01142", "cp01143", "cp01144", "cp01145", "cp01146", "cp01147", "cp01148",
    "cp01149", "cp037", "cp1025", "cp1026", "cp1047", "cp1097", "cp1112", "cp1122", "cp1123", "cp1140", "cp1141", "cp1142", "cp1143", "cp1144",
    "cp1145", "cp1146", "cp1147", "cp1148", "cp1149", "cp1166", "cp1364", "cp273", "cp277", "cp278", "cp280", "cp284", "cp285", "cp290", "cp297",
    "cp300", "cp420", "cp424", "cp500", "cp833", "cp834", "cp838", "cp870", "cp871", "cp875", "cp918", "cp930", "cp933", "cp935", "cp937", "cp939",
    "cpibm284", "cpibm285", "cpibm297", "cpibm37", "cs-ebcdic-cp-ca", "cs-ebcdic-cp-nl", "cs-ebcdic-cp-us", "cs-ebcdic-cp-wt", "csibm037",
    "csibm278", "csibm284", "csibm285", "csibm290", "csibm297", "csibm420", "csibm424", "csibm500", "csibm870", "csibm871", "csiso159jisx02121990",
    "csiso87jisx0208", "ebcdic-cp-ar1", "ebcdic-cp-ar2", "ebcdic-cp-bh", "ebcdic-cp-ca", "ebcdic-cp-ch", "ebcdic-cp-fr", "ebcdic-cp-gb",
    "ebcdic-cp-he", "ebcdic-cp-is", "ebcdic-cp-nl", "ebcdic-cp-roece", "ebcdic-cp-se", "ebcdic-cp-us", "ebcdic-cp-wt", "ebcdic-cp-yu",
    "ebcdic-de-273+euro", "ebcdic-dk-277+euro", "ebcdic-es-284+euro", "ebcdic-fi-278+euro", "ebcdic-fr-277+euro", "ebcdic-gb", "ebcdic-gb-285+euro",
    "ebcdic-international-500+euro", "ebcdic-it-280+euro", "ebcdic-jp-kana", "ebcdic-no-277+euro", "ebcdic-s-871+euro", "ebcdic-se-278+euro",
    "ebcdic-sv", "ebcdic-us-037+euro", "ibm-037", "ibm-1025", "ibm-1026", "ibm-1047", "ibm-1097", "ibm-1112", "ibm-1122", "ibm-1123", "ibm-1140",
    "ibm-1141", "ibm-1142", "ibm-1143", "ibm-1144", "ibm-1145", "ibm-1146", "ibm-1147", "ibm-1148", "ibm-1149", "ibm-1166", "ibm-1364", "ibm-273",
    "ibm-277", "ibm-278", "ibm-280", "ibm-284", "ibm-285", "ibm-290", "ibm-297", "ibm-300", "ibm-37", "ibm-420", "ibm-424", "ibm-500", "ibm-833",
    "ibm-834", "ibm-838", "ibm-870", "ibm-871", "ibm-875", "ibm-918", "ibm-930", "ibm-933", "ibm-935", "ibm-937", "ibm-939", "ibm-thai", "ibm01140",
    "ibm01141", "ibm01142", "ibm01143", "ibm01144", "ibm01145", "ibm01146", "ibm01147", "ibm01148", "ibm01149", "ibm037", "ibm1025", "ibm1026",
    "ibm1047", "ibm1097", "ibm1112", "ibm1122", "ibm1123", "ibm1140", "ibm1141", "ibm1142", "ibm1143", "ibm1144", "ibm1145", "ibm1146", "ibm1147",
    "ibm1148", "ibm1149", "ibm1166", "ibm1364", "ibm273", "ibm277", "ibm278", "ibm280", "ibm284", "ibm285", "ibm290", "ibm297", "ibm300", "ibm420",
    "ibm424", "ibm500", "ibm833", "ibm834", "ibm838", "ibm870", "ibm871", "ibm875", "ibm918", "ibm930", "ibm933", "ibm935", "ibm937", "ibm939",
    "iso-10646-ucs-2", "iso-ir-159", "iso-ir-87", "jis0208", "jis0212", "jis_c6226-1983", "jis_x0208-1983", "jis_x0212-1990", "macdingbat",
    "macsymbol", "unicode", "unicodebig", "unicodebigunmarked", "unicodelittle", "unicodelittleunmarked", "utf-16", "utf-16be", "utf-16le", "utf-32",
    "utf-32be", "utf-32be-bom", "utf-32le", "utf-32le-bom", "utf16", "utf32", "utf_16", "utf_16be", "utf_16le", "utf_32", "utf_32be", "utf_32be_bom",
    "utf_32le", "utf_32le_bom", "x-ibm1025", "x-ibm1097", "x-ibm1112", "x-ibm1122", "x-ibm1123", "x-ibm1166", "x-ibm1364", "x-ibm300", "x-ibm833",
    "x-ibm834", "x-ibm875", "x-ibm930", "x-ibm933", "x-ibm935", "x-ibm937", "x-ibm939", "x-jis0208", "x-macdingbat", "x-macsymbol", "x-utf-16be",
    "x-utf-16le", "x-utf-16le-bom", "x-utf-32be", "x-utf-32be-bom", "x-utf-32le", "x-utf-32le-bom", "x0208", "x0212",
];

#[inline]
fn is_quote(b: u8) -> bool {
    b == b'"' || b == b'\''
}

/// The first match of `encoding=['"](\S*)['"]` at or after `from`: the range of the group.
fn encoding_value(src: &[u8], from: usize) -> Option<(usize, usize)> {
    const KEY: &[u8] = b"encoding=";
    let mut at = from;
    while at + KEY.len() < src.len() {
        if src[at..].starts_with(KEY) && is_quote(src[at + KEY.len()]) {
            let start = at + KEY.len() + 1;
            // `\S*` takes all it can and gives back as far as the last quote.
            let run = src[start..].iter().position(|&b| matches!(b, 9..=13 | 32)).unwrap_or(src.len() - start);
            if let Some(close) = src[start..start + run].iter().rposition(|&b| is_quote(b)) {
                return Some((start, start + close));
            }
        }
        at += 1;
        match src[at..].iter().position(|&b| b == b'e') {
            Some(d) => at += d,
            None => return None,
        }
    }
    None
}
