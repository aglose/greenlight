//! What the manifest merger (`com.android.manifmerger`, 32.6.0-alpha02) says of one manifest.
//!
//! Outside Gradle lint merges the project's own manifest itself, and maps what it finds in the
//! merged one back to the source with the merger's records. They are lost when the merger reports
//! an error: lint then falls back to a document without them, and a finding on an attribute lands
//! on its element. This is the merger's own judgement of a manifest that has no other to be merged
//! with: `XmlElement.extractOperationAndSelectors`, `PreValidator`, the validators and keys of
//! `ManifestModel`, and `ManifestMerger2.checkExportedDeclaration`, compared with where lint 9.6
//! put its findings in some 3,000 manifests.

use super::fine_location::to_int_or_null;
use crate::rules::prelude::*;
use std::borrow::Cow;
use std::collections::HashMap;

/// What makes an element the same one as another of its name (`NodeKeyResolver`).
#[derive(Clone, Copy)]
enum Key {
    /// Nothing, and the merger does not ask for it.
    None,
    /// The first of these `android:` attributes that is not empty.
    First(&'static [&'static [u8]]),
    /// These two `android:` attributes, or the one there is.
    Both(&'static [u8], &'static [u8]),
    /// Its actions, categories and data. Two alike may differ.
    Intent,
}

const NAME: Key = Key::First(&[b"name"]);

/// The key of an element of this type (`ManifestModel.NodeTypes`).
fn key_of_type(ty: &[u8]) -> Key {
    match ty {
        b"ACTION" | b"ACTIVITY" | b"ACTIVITY_ALIAS" | b"CATEGORY" | b"GENERAL_PURPOSE" | b"META_DATA" | b"PACKAGE" | b"PERMISSION" | b"PERMISSION_GROUP" | b"PERMISSION_TREE"
        | b"PROPERTY" | b"PROTECTED_BROADCAST" | b"PURPOSE" | b"RECEIVER" | b"SERVICE" | b"SPECIFIC_PURPOSE" | b"SUPPORTS_GL_TEXTURE" | b"USES_LIBRARY" | b"USES_PERMISSION"
        | b"USES_PERMISSION_SDK_23" | b"USES_SDK_LIBRARY" => NAME,
        b"ALLOW_COMPONENT_ACCESS" => Key::First(&[b"accessDefaultComponents"]),
        b"ATTRIBUTION" => Key::First(&[b"tag"]),
        b"USES_FEATURE" => Key::First(&[b"name", b"glEsVersion"]),
        b"SCREEN" => Key::Both(b"screenSize", b"screenDensity"),
        b"SDK_LIBRARY" => Key::Both(b"name", b"versionMajor"),
        b"INTENT" | b"INTENT_FILTER" => Key::Intent,
        _ => Key::None,
    }
}

/// The type of an element: its name after a prefix, as `xmlNameToConstantName` writes it, so that
/// `Activity` and `uses_feature` are elements of the model too.
fn type_of(f: &XmlFile, e: u32) -> Vec<u8> {
    let tag = f.name(e);
    constant_name(tag.iter().position(|&b| b == b':').map_or(tag, |i| &tag[i + 1..]))
}

fn constant_name(xml_name: &[u8]) -> Vec<u8> {
    xml_name.iter().map(|&b| if b == b'-' { b'_' } else { b.to_ascii_uppercase() }).collect()
}

/// `tools:node`'s value as a `NodeOperationType` (`camelCaseToConstantName`), if it is one.
pub(super) fn node_operation(value: &[u8]) -> Option<&'static [u8]> {
    let mut name = Vec::new();
    for (i, b) in value.iter().enumerate() {
        if i > 0 && b.is_ascii_uppercase() {
            name.push(b'_');
        }
        name.push(b.to_ascii_uppercase());
    }
    let all: [&[u8]; 7] = [b"MERGE", b"MERGE_ONLY_ATTRIBUTES", b"REPLACE", b"REMOVE", b"REMOVE_ALL", b"REMOVE_CHILDREN", b"STRICT"];
    all.into_iter().find(|op| *op == name)
}

/// An attribute that a `tools:` one names: whether by the prefix `xmlns`, and the name without it.
/// The merger takes any other prefix, or none, for `android:`.
type Named = (bool, Vec<u8>);

/// What a `tools:` attribute tells the merger to do (`AttributeOperationType`) with which
/// attributes. `None` for one that is no such instruction.
fn instruction(f: &XmlFile, a: &Attr) -> Option<(Vec<u8>, Vec<Named>)> {
    let operation = constant_name(f.local(a));
    if !matches!(operation.as_slice(), b"REMOVE" | b"REPLACE" | b"STRICT" | b"IGNORE_WARNING") {
        return None;
    }
    let value = f.value(a);
    let named = value.split(|&b| b == b',').map(|name| {
        let name = name.trim_ascii();
        match name.iter().position(|&b| b == b':') {
            Some(i) => (&name[..i] == b"xmlns", name[i + 1..].to_vec()),
            None => (false, name.to_vec()),
        }
    });
    Some((operation, named.collect()))
}

/// The `tools:` attributes of an element.
fn tools<'a>(f: &'a XmlFile, e: u32) -> impl Iterator<Item = &'a Attr> {
    f.attrs(e).iter().filter(move |a| f.attr_ns_uri(e, a) == Some(TOOLS_URI))
}

/// Whether the merger throws an exception: for an `xmlns` without a prefix, or for an attribute that
/// an element names in its instructions twice. A lint check that asks for the merged manifest ends
/// with it.
pub(super) fn throws(f: &XmlFile) -> bool {
    f.elems().any(|e| {
        let mut named: Vec<Named> = tools(f, e).filter_map(|a| instruction(f, a)).flat_map(|(_, named)| named).collect();
        named.sort();
        f.attr(e, b"xmlns").is_some() || named.windows(2).any(|w| w[0] == w[1])
    })
}

/// Whether lint's own manifest merge (outside Gradle) keeps the records that map merged nodes to
/// the source: `Some(true)` when it does, `Some(false)` when it loses them, `None` when that
/// depends on more than this file, or on something greenlight does not compare.
pub(super) fn merge_state(f: &XmlFile, root: u32) -> Option<bool> {
    let package = f.attr(root, b"package").map(|a| f.value(a)).unwrap_or_default();
    let m = Manifest { f, package: &package };
    // An application's package has two segments, a library's need not.
    let stated = f.attr(root, b"package").or_else(|| f.attr_uri(root, ANDROID_URI, b"package")).map(|a| f.value(a));
    let mut unknown = stated.is_some_and(|p| !p.contains(&b'.') && !is_placeholder(&p));
    let (mut applications, mut uses_sdks) = (Vec::new(), Vec::new());
    // The content of a `removeAll` element is not validated.
    let mut removed: Option<u32> = None;
    // By parent, tag, key and feature flag.
    let mut seen = HashMap::new();
    for e in f.elems() {
        let ty = type_of(f, e);
        let mut operation: &[u8] = b"MERGE";
        for a in tools(f, e) {
            match f.local(a) {
                b"node" => match node_operation(&f.value(a)) {
                    Some(op) => operation = op,
                    None => return Some(false),
                },
                b"selector" | b"overrideLibrary" | b"requiredByPrivacySandboxSdk" => {}
                other if other.eq_ignore_ascii_case(b"ignore") || other.eq_ignore_ascii_case(b"targetApi") => {}
                _ if instruction(f, a).is_none() => return Some(false),
                _ => {}
            }
        }
        if removed.is_some_and(|r| f.elem(e).start < f.elem(r).close_end) {
            continue;
        }
        if operation == b"REMOVE_ALL" {
            if f.attrs(e).len() > 1 {
                return Some(false);
            }
            removed = Some(e);
            continue;
        }
        match ty.as_slice() {
            b"APPLICATION" => applications.push(e),
            b"USES_SDK" => uses_sdks.push(e),
            // Replaced by the filters of the navigation file it names, which is not looked for here.
            b"NAV_GRAPH" if f.parent(e).is_some_and(|p| f.name(p) == b"activity") => unknown = true,
            _ => {}
        }
        if !m.valid(e, &ty, operation) {
            return Some(false);
        }
        let Some(parent) = f.parent(e) else { continue };
        let key = m.key(e, &ty);
        if key.is_none() && !matches!(key_of_type(&ty), Key::None) {
            return Some(false);
        }
        // The same element twice is a warning, two that differ an error.
        if key.is_none() || matches!(key_of_type(&ty), Key::Intent) {
            continue;
        }
        let flag = f.attr_uri(e, ANDROID_URI, b"featureFlag").map(|a| f.value(a));
        if let Some(twin) = seen.insert((parent, f.name(e), key, flag), e) {
            match m.same(twin, e) {
                Some(true) => {}
                Some(false) => return Some(false),
                None => unknown = true,
            }
        }
    }
    // `checkExportedDeclaration`: the target level is the `<uses-sdk>`'s `targetSdkVersion`, else
    // its `minSdkVersion`, else 1.
    let level = |e: u32, name: &[u8]| f.attr_uri(e, ANDROID_URI, name).map(|a| f.value(a));
    let stated = |e: u32| [&b"minSdkVersion"[..], b"targetSdkVersion", b"maxSdkVersion"].into_iter().filter_map(move |name| level(e, name));
    // One that is no level fails too, in a way of its own.
    unknown |= uses_sdks.iter().any(|&e| stated(e).any(|v| v.first().is_none_or(u8::is_ascii_digit) && to_int_or_null(&v).is_none()));
    let needs_exported = applications.first().is_some_and(|&app| {
        f.children(app).any(|c| {
            matches!(type_of(f, c).as_slice(), b"ACTIVITY" | b"ACTIVITY_ALIAS" | b"SERVICE" | b"RECEIVER")
                && f.attr_uri(c, ANDROID_URI, b"exported").is_none()
                && f.children(c).any(|i| type_of(f, i) == b"INTENT_FILTER")
        })
    });
    if needs_exported {
        let target = uses_sdks.first().map_or(Some(Cow::Borrowed(&b"1"[..])), |&e| level(e, b"targetSdkVersion").or_else(|| level(e, b"minSdkVersion")).or(Some(Cow::Borrowed(b"1"))));
        // A codename or another value is not decided here.
        match target.filter(|v| v.iter().all(u8::is_ascii_digit)).and_then(|v| to_int_or_null(&v)) {
            Some(t) if t > 30 => {
                if uses_sdks.len() < 2 && uses_sdks.iter().chain(&applications).all(|&e| f.parent(e) == Some(root)) {
                    return Some(false);
                }
                unknown = true;
            }
            Some(_) => {}
            None => unknown = true,
        }
    }
    if unknown || applications.len() > 1 || uses_sdks.len() > 1 {
        None
    } else {
        Some(true)
    }
}

/// A manifest and the value of its `package`, or "".
struct Manifest<'a, 'b> {
    f: &'b XmlFile<'a>,
    package: &'b [u8],
}

impl Manifest<'_, '_> {
    /// An attribute's value, with the package before a class name that leaves it out
    /// (`XmlAttribute.checkAndExpandPlaceHolder`, for the model's `setIsPackageDependent`).
    fn value(&self, e: u32, ty: &[u8], a: &Attr) -> Cow<'_, [u8]> {
        let v = self.f.value(a);
        let class = self.f.attr_ns_uri(e, a) == Some(ANDROID_URI)
            && match self.f.local(a) {
                b"name" => matches!(ty, b"ACTIVITY" | b"ACTIVITY_ALIAS" | b"APPLICATION" | b"PROPERTY" | b"PROVIDER" | b"RECEIVER" | b"SDK_LIBRARY" | b"SERVICE" | b"USES_SDK_LIBRARY"),
                b"parentActivityName" => ty == b"ACTIVITY",
                b"targetActivity" => ty == b"ACTIVITY_ALIAS",
                b"backupAgent" => ty == b"APPLICATION",
                _ => false,
            };
        if !class || v.is_empty() || is_placeholder(&v) || (ty == b"PROPERTY" && v.as_ref() == b"REQUIRE_SECURE_ENV") {
            return v;
        }
        match v[0] {
            b'.' => Cow::Owned([self.package, &v].concat()),
            _ if !v.contains(&b'.') => Cow::Owned([self.package, b".", &v].concat()),
            _ => v,
        }
    }

    /// `NodeKeyResolver.getKey`: `None` for one that is empty too.
    fn key(&self, e: u32, ty: &[u8]) -> Option<Vec<u8>> {
        let f = self.f;
        let of = |name: &[u8]| {
            let v = f.attr_uri(e, ANDROID_URI, name).map(|a| self.value(e, ty, a)).filter(|v| !v.is_empty())?;
            Some(if name == b"name" && v[0] == b'.' { [self.package, &v].concat() } else { v.into_owned() })
        };
        match key_of_type(ty) {
            Key::None => None,
            Key::First(names) => names.iter().find_map(|name| of(name)),
            Key::Both(first, second) => match (of(first), of(second)) {
                (Some(a), Some(b)) => Some([a, b].join(&b'+')),
                (a, b) => a.or(b),
            },
            Key::Intent => {
                let mut parts: Vec<Vec<u8>> = Vec::new();
                for c in f.children(e) {
                    let names: &[&[u8]] = match type_of(f, c).as_slice() {
                        b"ACTION" | b"CATEGORY" => &[b"name"],
                        b"DATA" => &[b"scheme", b"host", b"mimeType", b"port", b"path", b"pathPattern", b"pathPrefix"],
                        _ => continue,
                    };
                    parts.extend(names.iter().filter_map(|name| Some([f.name(c), b":", name, b":", &f.value(f.attr_uri(c, ANDROID_URI, name)?)].concat())));
                }
                parts.sort();
                (!parts.is_empty()).then(|| parts.join(&b'+'))
            }
        }
    }

    /// `PreValidator.validateAttributeInstructions`, `checkSelectorPresence` and
    /// `validateAndroidAttributes`.
    fn valid(&self, e: u32, ty: &[u8], operation: &[u8]) -> bool {
        let f = self.f;
        let android = |name: &[u8]| f.attr_uri(e, ANDROID_URI, name).map(|a| f.value(a));
        for a in tools(f, e) {
            if f.local(a) == b"selector" && operation != b"REMOVE" {
                return false;
            }
            let Some((instruction, named)) = instruction(f, a) else { continue };
            let there = |(xmlns, name): &Named| if *xmlns { f.attr(e, &[b"xmlns:", name.as_slice()].concat()).is_some() } else { android(name).is_some() };
            match instruction.as_slice() {
                b"REMOVE" if named.iter().any(there) => return false,
                b"REPLACE" if !named.iter().all(there) => return false,
                _ => {}
            }
        }
        let boolean = |v: Cow<[u8]>| matches!(v.as_ref(), b"true" | b"True" | b"TRUE" | b"false" | b"False" | b"FALSE") || is_reference(&v, b"bool");
        match ty {
            b"USES_FEATURE" => android(b"required").is_none_or(boolean) && android(b"glEsVersion").is_none_or(|v| is_gles_version(&v)),
            b"USES_LIBRARY" => android(b"required").is_none_or(boolean),
            b"USES_PERMISSION" | b"USES_PERMISSION_SDK_23" => f.tools_attr(e, b"requiredByPrivacySandboxSdk").map(|a| f.value(a)).is_none_or(boolean),
            b"PERMISSION" => android(b"protectionLevel").is_none_or(|v| is_protection_level(&v)),
            b"PURPOSE" | b"GENERAL_PURPOSE" | b"SPECIFIC_PURPOSE" => {
                [&b"minSdkVersion"[..], b"maxSdkVersion"].into_iter().filter_map(android).all(|v| to_int_or_null(&v).is_some() || is_reference(&v, b"integer"))
            }
            _ => true,
        }
    }

    /// `XmlElement.compareTo`: the same attributes, but for `tools:` ones, and the same children, in
    /// any order. `None` with text, CDATA or a processing instruction, which greenlight does not
    /// count as the merger does.
    fn same(&self, a: u32, b: u32) -> Option<bool> {
        let f = self.f;
        if f.name(a) != f.name(b) {
            return if f.name(a).contains(&b':') || f.name(b).contains(&b':') { None } else { Some(false) };
        }
        let ty = type_of(f, a);
        let own = |e: u32| -> Vec<(Option<&[u8]>, &[u8], Cow<[u8]>)> {
            f.attrs(e)
                .iter()
                .map(|p| match f.attr_ns_uri(e, p) {
                    Some(uri) => (Some(uri), f.local(p), self.value(e, &ty, p)),
                    None => (None, f.attr_name(p), self.value(e, &ty, p)),
                })
                .filter(|p| p.0 != Some(TOOLS_URI))
                .collect()
        };
        let (x, y) = (own(a), own(b));
        if x.len() != y.len() || !x.iter().all(|p| y.contains(p)) {
            return Some(false);
        }
        let odd = |e: u32| f.content(e).windows(2).any(|w| w == b"<?") || f.text_nodes(e).any(|t| t.cdata || !f.node_value(&t).iter().all(|&b| b <= b' '));
        if odd(a) || odd(b) {
            return None;
        }
        if f.children(a).count() != f.children(b).count() {
            return Some(false);
        }
        // Each child of the first has its like in the second (`findAndCompareNode`).
        for c in f.children(a) {
            let ty = type_of(f, c);
            let keyed = matches!(key_of_type(&ty), Key::First(_) | Key::Both(..));
            let mut likes = f.children(b).filter(|&d| type_of(f, d) == ty);
            let found = if keyed {
                let key = self.key(c, &ty);
                likes.find(|&d| self.key(d, &ty) == key).map_or(Some(false), |d| self.same(c, d))
            } else {
                let all: Vec<Option<bool>> = likes.map(|d| self.same(c, d)).collect();
                if all.contains(&Some(true)) { Some(true) } else if all.contains(&None) { None } else { Some(false) }
            };
            if found != Some(true) {
                return found;
            }
        }
        Some(true)
    }
}

/// `PlaceholderHandler.isPlaceHolder`: `([^\$]*)\$\{([^\}]*)\}(.*)`.
fn is_placeholder(v: &[u8]) -> bool {
    let Some(at) = v.iter().position(|&b| b == b'$') else { return false };
    v[at + 1..].starts_with(b"{") && v[at + 2..].contains(&b'}')
}

/// `[@?](package:)?type/\w+`.
fn is_reference(v: &[u8], ty: &[u8]) -> bool {
    let Some(v) = v.strip_prefix(b"@").or_else(|| v.strip_prefix(b"?")) else { return false };
    let word = |s: &[u8]| !s.is_empty() && s.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    let v = match v.iter().position(|&b| b == b':') {
        Some(i) if v[..i].split(|&b| b == b'.').all(|s| word(s) && s[0].is_ascii_alphabetic()) => &v[i + 1..],
        Some(_) => return false,
        None => v,
    };
    v.strip_prefix(ty).and_then(|v| v.strip_prefix(b"/")).is_some_and(word)
}

/// `Hexadecimal32BitsWithMinimumValue(0x10000)`: a `glEsVersion` the merger takes.
fn is_gles_version(v: &[u8]) -> bool {
    let Some(digits) = v.strip_prefix(b"0x").or_else(|| v.strip_prefix(b"0X")) else { return false };
    let n = std::str::from_utf8(digits).ok().filter(|d| d.len() <= 8 && d.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|d| u32::from_str_radix(d, 16).ok());
    n.is_some_and(|n| (0x10000..u32::MAX).contains(&n))
}

/// `SeparatedValuesValidator`: a `protectionLevel` the merger takes. Java's `split` leaves out the
/// empty parts at the end.
fn is_protection_level(v: &[u8]) -> bool {
    let end = v.iter().rposition(|&b| b != b'|').map_or(0, |i| i + 1);
    v[..end].split(|&b| b == b'|').all(|level| PROTECTION_LEVELS.contains(&level))
}

/// The parts of a `protectionLevel` the merger takes (`ManifestModel.NodeTypes.PERMISSION`).
const PROTECTION_LEVELS: [&[u8]; 30] = [
    b"normal",
    b"dangerous",
    b"signature",
    b"signatureOrSystem",
    b"internal",
    b"privileged",
    b"system",
    b"development",
    b"appop",
    b"pre23",
    b"installer",
    b"verifier",
    b"preinstalled",
    b"setup",
    b"ephemeral",
    b"instant",
    b"runtime",
    b"oem",
    b"vendorPrivileged",
    b"textClassifier",
    b"wellbeing",
    b"documenter",
    b"configurator",
    b"incidentReportApprover",
    b"appPredictor",
    b"companion",
    b"retailDemo",
    b"recents",
    b"role",
    b"knownSigner",
];
