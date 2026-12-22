//! lint's `CredentialManagerDigitalAssetLinkDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/CredentialManagerDigitalAssetLinkDetector.kt`.
//! Issues:
//! - CredManMissingDal: Missing Digital Asset Link for Credential Manager (xml-cross)
//!
//! When code calls the `androidx.credentials.CreatePasswordRequest` constructor, the app's merged
//! manifest must declare `<meta-data android:name="asset_statements"
//! android:resource="@string/…">` in `<application>`, and the string must contain `include` and
//! `.well-known/assetlinks.json`. Kotlin only (greenlight does not parse Java): a call of
//! `CreatePasswordRequest(…)` whose name the file's imports resolve to that class, or the fully
//! qualified `androidx.credentials.CreatePasswordRequest(…)`.
//!
//! What lint reads, reproduced:
//! - the `<meta-data>` is the *last* one with that name; where it is reported follows lint's
//!   manifest merge (see `leanback_wifi_usage`): the first one with that name when the merge
//!   succeeds, the element itself when it fails; a manifest without `<application>` gets one from
//!   the merger, which lint cannot place: the finding is about the file;
//! - the resource is looked up by name only (`@android:string/x` finds the project's `x`), among
//!   all its configurations, and lint takes the one with the smallest key (`string-de/x` before
//!   `string-fr/x` before `string/x`: `-` sorts before `/`);
//! - the string's value is the resource repository's: the text and CDATA directly inside, child
//!   elements' text, an `<xliff:g>` as `(example)` or `${id}`, then `ValueXmlHelper
//!   .unescapeResourceString` (quotes dropped, `\uXXXX` and other backslash escapes, white space
//!   collapsed outside quotes, trimmed).
//!
//! lint's command-line layout is reported. In a Gradle build the merged manifest is AGP's, and
//! the resources include libraries' (AARs) that greenlight cannot see; greenlight reports there only when
//! the answer does not depend on them (see `finish`).

use super::foreground_service_permission::depends_on;
use super::leanback_wifi_usage::merge_succeeds;
use super::restrictions::java_digit;
use crate::rules::prelude::*;
use std::borrow::Cow;

pub const IMPLEMENTED: bool = true;

pub static CRED_MAN_MISSING_DAL: RuleMeta = RuleMeta {
    id: "CredManMissingDal",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&CRED_MAN_MISSING_DAL];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A `CreatePasswordRequest` constructor call.
const CALL: u16 = 1;
/// A manifest, at its root.
const MANIFEST: u16 = 2;
/// The manifest's first `<application>`, where lint reports it.
const APPLICATION: u16 = 3;
/// An `asset_statements` `<meta-data>` of that application, where lint reports it: `a` its
/// `android:resource`, `n` its place among them (above `SEQ_SHIFT`) and the bits below.
const METADATA: u16 = 4;
/// A string resource whose value contains `include`: `a` its name, `c` its folder configuration;
/// `n` is `ASSET_LINKS` when it also contains `.well-known/assetlinks.json`.
const INCLUDE: u16 = 5;

const ASSET_LINKS: u64 = 1;
/// greenlight cannot tell whether lint's merge of the manifest succeeds, which decides the place.
const UNSURE_PLACE: u64 = 2;
const SEQ_SHIFT: u32 = 8;

const CLASS: &str = "androidx.credentials.CreatePasswordRequest";

#[derive(Default)]
pub struct Check;

fn local_name(tag: &[u8]) -> &[u8] {
    tag.iter().position(|&b| b == b':').map_or(tag, |i| &tag[i + 1..])
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) == Some(b"CreatePasswordRequest") {
            constructor_call(f, n, b"CreatePasswordRequest", out);
        }
    }

    // A file that imports the class under another name (`import … as Cpr`): calls of that name.
    fn wants_kt_file(&self) -> bool {
        true
    }

    fn kt_file(&self, f: &KtFile, out: &mut Sink) {
        if !contains(f.src, b"CreatePasswordRequest") {
            return;
        }
        for alias in imports(f).filter(|i| !i.star && i.path == CLASS.as_bytes()).filter_map(|i| i.alias) {
            if alias == b"CreatePasswordRequest" {
                continue;
            }
            for n in f.tree.descendants(0) {
                if f.tree.k(n) == K::Call && callee_name(f, n) == Some(alias) {
                    constructor_call(f, n, alias, out);
                }
            }
        }
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest, XmlKind::Values]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        if f.kind == XmlKind::Values {
            strings(f, root, out);
            return;
        }
        out.fact(MANIFEST, root, f.elem(root).start, b"", b"", b"", 0);
        // `manifest.subtag(TAG_APPLICATION)`: by local name. lint places the merged
        // `<application>` by its place among the source's `application` tags: the first.
        let Some(application) = f.children(root).find(|&c| local_name(f.name(c)) == b"application") else { return };
        if let Some(placed) = f.children(root).find(|&c| f.name(c) == b"application") {
            out.fact(APPLICATION, placed, f.element_location(placed), b"", b"", b"", 0);
        }
        let mut first = None;
        let mut merge = None;
        let mut seq = 0u64;
        for m in f.children(application) {
            if local_name(f.name(m)) != b"meta-data" || !f.attr_uri(m, ANDROID_URI, b"name").is_some_and(|a| &*f.value(a) == b"asset_statements") {
                continue;
            }
            let resource = f.attr_uri(m, ANDROID_URI, b"resource").map(|a| f.value(a));
            let mut bits = seq << SEQ_SHIFT;
            seq += 1;
            // The merger keys `<meta-data>` by name: a later one is a duplicate of the first.
            let at = match first {
                None => {
                    first = Some(m);
                    m
                }
                Some(first) => match *merge.get_or_insert_with(|| merge_succeeds(f, root)) {
                    Some(true) => first,
                    Some(false) => m,
                    None => {
                        bits |= UNSURE_PLACE;
                        m
                    }
                },
            };
            out.fact(METADATA, at, f.element_location(at), resource.as_deref().unwrap_or(b""), b"", b"", bits);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let calls = p.own(CALL);
        if calls.is_empty() {
            return;
        }
        // lint's command line: one project, the root manifest, every resource.
        let cli = |file: u32| p.module_info(file).is_none();
        if calls.iter().any(|c| cli(c.file)) && !p.android_library {
            if let Some(manifest) = p.own(MANIFEST).iter().find(|m| cli(m.file) && p.path(m.file) == "AndroidManifest.xml") {
                check(p, out, manifest.file, &|file| cli(file));
            }
        }
        // Gradle: each application module, with what the modules it depends on contribute.
        for (a, info) in p.module_info.iter().enumerate() {
            if info.kind != ModuleKind::Application {
                continue;
            }
            let a = a as u32;
            let member = |file: u32| {
                let m = p.module(file);
                m != u32::MAX && !p.in_test_sources(file) && (m == a || depends_on(p, a, m))
            };
            if !calls.iter().any(|c| member(c.file)) {
                continue;
            }
            // Only where one manifest of the build says everything: the app's own, with no
            // `asset_statements` anywhere else, and every string resource of the name in the
            // project's modules (a library's AAR may define it too: then lint may find another).
            let manifests: Vec<&Fact> = p.own(MANIFEST).iter().filter(|m| member(m.file)).collect();
            let [manifest] = manifests[..] else { continue };
            if p.module(manifest.file) != a {
                continue;
            }
            check(p, out, manifest.file, &member);
        }
    }
}

/// A call of `name`: the constructor when the name resolves to the class, or, qualified, when the
/// receiver is the package itself.
fn constructor_call(f: &KtFile, n: u32, name: &[u8], out: &mut Sink) {
    let parent = f.tree.parent_of(n);
    let qualified = parent.filter(|&q| matches!(f.tree.k(q), K::DotQualified | K::SafeQualified) && f.tree.last_child(q) == Some(n));
    let constructor = match qualified {
        // `androidx.credentials.CreatePasswordRequest(…)`.
        Some(q) => name == b"CreatePasswordRequest" && f.tree.k(q) == K::DotQualified && f.tree.first_child(q).is_some_and(|r| f.text(r) == b"androidx.credentials"),
        None => refers_to(f, name, CLASS),
    };
    if constructor {
        out.fact(CALL, n, f.span(n).0, b"", b"", b"", 0);
    }
}

/// `checkPartialResults` for one project, whose manifest is `manifest` and whose files are those
/// `member` accepts.
fn check(p: &Project, out: &mut ProjectSink, manifest: u32, member: &dyn Fn(u32) -> bool) {
    let Some(application) = p.own(APPLICATION).iter().find(|a| a.file == manifest) else {
        // The merger adds an `<application>` lint cannot find in the source.
        out.report_file(&CRED_MAN_MISSING_DAL, manifest, "Missing `<meta-data>` tag for asset statements for Credential Manager");
        return;
    };
    let Some(metadata) = p.own(METADATA).iter().filter(|m| m.file == manifest).max_by_key(|m| m.n >> SEQ_SHIFT) else {
        out.report(&CRED_MAN_MISSING_DAL, application, "Missing `<meta-data>` tag for asset statements for Credential Manager");
        return;
    };
    let resource = p.s(metadata.a);
    if resource.is_empty() {
        if metadata.n & UNSURE_PLACE == 0 {
            out.report(&CRED_MAN_MISSING_DAL, metadata, "Missing `android:resource` attribute for asset statements string resource");
        }
        return;
    }
    // `ResourceUrl.parse`: the type must be `string`; the namespace is not looked at.
    let Some(url) = parse_ref(resource) else { return };
    if url.ty != b"string" {
        return;
    }
    // The definition with the smallest key, `string[-qualifiers]/name`; with no definition,
    // nothing. Two with that key (two files of one folder, `product` variants): which one the
    // repository keeps is not modelled.
    let key = |config: &[u8]| {
        let mut k = Vec::with_capacity(config.len() + 2);
        if !config.is_empty() {
            k.push(b'-');
            k.extend_from_slice(config);
        }
        k.push(b'/');
        k
    };
    let mut best: Option<(Vec<u8>, &[u8], bool)> = None;
    for def in p.core(core::RES_DEF) {
        if p.s(def.a) != b"string" || p.s(def.b) != url.name || !member(def.file) {
            continue;
        }
        let config = p.s(def.c);
        let k = key(config);
        match &mut best {
            Some((bk, _, tie)) if *bk == k => *tie = true,
            Some((bk, _, _)) if *bk < k => {}
            _ => best = Some((k, config, false)),
        }
    }
    let Some((_, config, tie)) = best else { return };
    if tie || metadata.n & UNSURE_PLACE != 0 {
        return;
    }
    let found = p.own(INCLUDE).iter().find(|s| p.s(s.a) == url.name && p.s(s.c) == config && member(s.file));
    match found {
        None => out.report(&CRED_MAN_MISSING_DAL, metadata, "Could not find \"include\" in asset statements string resource"),
        Some(s) if s.n & ASSET_LINKS == 0 => {
            out.report(&CRED_MAN_MISSING_DAL, metadata, "Could not find `.well-known/assetlinks.json` in asset statements string resource")
        }
        Some(_) => {}
    }
}

/// The string resources of a values file whose value contains `include`.
fn strings(f: &XmlFile, root: u32, out: &mut Sink) {
    let mut config = None;
    for e in f.children(root) {
        if value_type(f, e) != Some(b"string") {
            continue;
        }
        let Some(name) = f.attr(e, b"name") else { continue };
        let raw = f.content(e);
        // Plain text: the value is the text trimmed, white space collapsed, which neither makes
        // nor breaks the words looked for. Otherwise the value is computed only where markup or
        // an escape could make `include` out of text that does not spell it.
        let plain = !raw.iter().any(|&b| matches!(b, b'\\' | b'"' | b'&' | b'<'));
        let value: Cow<[u8]> = if plain || (!contains(raw, b"include") && !may_spell_include(raw)) {
            Cow::Borrowed(raw)
        } else {
            Cow::Owned(unescape_resource_string(&text_node(f, e)))
        };
        if !contains(&value, b"include") {
            continue;
        }
        let bits = if contains(&value, b".well-known/assetlinks.json") { ASSET_LINKS } else { 0 };
        let config = *config.get_or_insert_with(|| split_folder(f.folder()).1);
        out.fact(INCLUDE, e, name.name_start, &f.value(name), b"", config.as_bytes(), bits);
    }
}

/// Whether markup or escapes in a string's raw text could produce `include` where the text does
/// not spell it: quotes (dropped, `&quot;` too), markup (`<`: elements, CDATA, comments), numeric
/// character references, `\\u` escapes, and a backslash before one of the word's letters (dropped).
fn may_spell_include(raw: &[u8]) -> bool {
    raw.iter().enumerate().any(|(i, &b)| match b {
        b'"' | b'<' => true,
        b'&' => raw[i + 1..].starts_with(b"#") || raw[i + 1..].starts_with(b"quot;"),
        b'\\' => matches!(raw.get(i + 1), Some(b'u' | b'i' | b'c' | b'l' | b'd' | b'e')),
        _ => false,
    })
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w[0] == needle[0] && w == needle)
}

/// `ResourceMergerItem.getTextNode`: the text and CDATA children, child elements' text in their
/// place, an `<xliff:g>` (any `urn:oasis:names:tc:xliff:document:` namespace) as `(example)` or
/// `${id}` when it has one of those attributes.
pub(super) fn text_node(f: &XmlFile, e: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut nodes = f.text_nodes(e).peekable();
    let mut children = f.children(e).peekable();
    // Text nodes and child elements, in document order.
    loop {
        let next_text = nodes.peek().map(|n| n.start);
        let next_child = children.peek().map(|&c| f.elem(c).start);
        match (next_text, next_child) {
            (None, None) => break,
            (Some(t), c) if c.is_none_or(|c| t < c) => {
                let n = nodes.next().unwrap();
                out.extend_from_slice(&f.node_value(&n));
            }
            _ => {
                let c = children.next().unwrap();
                let tag = f.name(c);
                let (prefix, local) = match tag.iter().position(|&b| b == b':') {
                    Some(i) => (&tag[..i], &tag[i + 1..]),
                    None => (&tag[..0], tag),
                };
                let xliff = local == b"g" && f.ns_uri(c, prefix).is_some_and(|u| u.starts_with(b"urn:oasis:names:tc:xliff:document:"));
                if xliff {
                    if let Some(example) = f.attr(c, b"example") {
                        out.push(b'(');
                        out.extend_from_slice(&f.value(example));
                        out.push(b')');
                        continue;
                    }
                    if let Some(id) = f.attr(c, b"id") {
                        out.extend_from_slice(b"${");
                        out.extend_from_slice(&f.value(id));
                        out.push(b'}');
                        continue;
                    }
                }
                out.extend_from_slice(&text_node(f, c));
            }
        }
    }
    out
}

/// `ValueXmlHelper.unescapeResourceString(s, escapeEntities = false, trim = true)`, on UTF-16
/// units as Java runs it.
pub(super) fn unescape_resource_string(s: &[u8]) -> Vec<u8> {
    let s: Vec<u16> = String::from_utf8_lossy(s).encode_utf16().collect();
    let ws = |u: u16| char::from_u32(u as u32).is_some_and(java::is_whitespace);
    let escaped = |i: usize| {
        if i == 0 || i == s.len() {
            return false;
        }
        s[..i].iter().rev().take_while(|&&u| u == b'\\' as u16).count() % 2 == 1
    };
    let (mut start, mut end) = (0, s.len());
    while start < end && ws(s[start]) {
        start += 1;
    }
    while end > start {
        if ws(s[end - 1]) {
            end -= 1;
            continue;
        }
        // A trailing space that is escaped is kept.
        if end < s.len() && escaped(end) {
            end += 1;
        }
        break;
    }
    // Only a value with something to rewrite is: a tab between two words is otherwise kept.
    let rewrite = |i: usize| matches!(s[i], 0x0A | 0x22 | 0x26 | 0x5C) || (i > start && ws(s[i]) && ws(s[i - 1]));
    if end - start == s.len() && !(start..end).any(rewrite) {
        return String::from_utf16_lossy(&s).into_bytes();
    }
    let mut out: Vec<u16> = Vec::with_capacity(end - start);
    let (mut quoted, mut prev_ws) = (false, false);
    let mut i = start;
    while i < end {
        let mut c = s[i];
        let mut at_end = false;
        while c == b'"' as u16 {
            quoted = !quoted;
            prev_ws = false;
            i += 1;
            if i == end {
                at_end = true;
                break;
            }
            c = s[i];
        }
        if at_end {
            break;
        }
        if c == b'\\' as u16 && i + 1 < end {
            prev_ws = false;
            let next = s[i + 1];
            if next == b'u' as u16 && i + 5 < end {
                match parse_hex4(&s[i + 2..i + 6]) {
                    Some(v) => {
                        out.push(v);
                        i += 6;
                    }
                    None => {
                        out.push(c);
                        i += 1;
                    }
                }
                continue;
            }
            out.push(match next {
                0x6E => b'\n' as u16,
                0x74 => b'\t' as u16,
                other => other,
            });
            i += 2;
            continue;
        }
        if !quoted {
            let w = ws(c);
            if w {
                if !prev_ws {
                    out.push(b' ' as u16);
                }
            } else {
                out.push(c);
            }
            prev_ws = w;
        } else {
            out.push(c);
        }
        i += 1;
    }
    String::from_utf16_lossy(&out).into_bytes()
}

/// `Integer.parseInt(four, 16)` as a `char`: an optional sign, then digits `Character.digit`
/// reads in base 16.
fn parse_hex4(four: &[u16]) -> Option<u16> {
    let (negative, digits) = match four[0] {
        0x2D => (true, &four[1..]),
        0x2B => (false, &four[1..]),
        _ => (false, four),
    };
    if digits.is_empty() {
        return None;
    }
    let mut v: i64 = 0;
    for &u in digits {
        v = v * 16 + java_digit(u, 16)? as i64;
    }
    Some((if negative { -v } else { v }) as i32 as u16)
}
