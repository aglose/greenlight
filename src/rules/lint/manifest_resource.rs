//! lint's `ManifestResourceDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ManifestResourceDetector.java`.
//! Issues: ManifestResource.
//!
//! The manifest is read with a configuration that has only the API level set, so a resource it
//! refers to must not have one value for `es` and another for `fr`, or for `land` and `port`.
//! The detector asks the project's resource repository for every definition of the resource and
//! lists the configurations that are not just a density and/or a version. A few attributes
//! (label, icon, theme, …) are kept by the package manager as resource ids and resolved later, so
//! they may vary; `<meta-data>` is not looked at.
//!
//! The reference is in the manifest and the definitions are in `res`, so each reference is noted
//! as a fact and decided in `finish` against the shared resource definitions of the same module
//! (the repository lint asks is the project's own, without its dependencies). lint builds that
//! repository from the source sets of the variant it analyses; greenlight counts the `res` folders of
//! every source set of the module but the test ones (`debug` and `release` both, say).
//!
//! The finding is at the value, as `getValueLocation` puts it: on the line of the attribute's
//! name, at the column of its value (which differ when the value starts on a later line).

use crate::rules::prelude::*;
use std::collections::HashMap;

pub const IMPLEMENTED: bool = true;

pub static MANIFEST_RESOURCE: RuleMeta = RuleMeta {
    id: "ManifestResource",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&MANIFEST_RESOURCE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A manifest attribute that refers to a resource of the project and may not vary, at its value:
/// `a` the resource type, `b` its name; `n` lint's line (high 32 bits) and column of the value.
const REFERENCE: u16 = 1;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn attributes(&self) -> &'static [&'static str] {
        ALL
    }

    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        // `getNodeValue()`: references decoded.
        let value = f.value(a);
        if value.first() != Some(&b'@') || f.name(e) == b"meta-data" {
            return;
        }
        // `isAllowedToVary`: by the DOM's local name (none for an unprefixed attribute) and the
        // Android namespace, whatever its prefix.
        if f.dom_local_name(a).is_some_and(|l| matches!(l, b"label" | b"icon" | b"theme" | b"description" | b"logo" | b"banner" | b"sharedUserLabel" | b"roundIcon"))
            && f.attr_ns_uri(e, a) == Some(ANDROID_URI)
        {
            return;
        }
        let Some(r) = parse_ref(&value) else { return };
        // A framework resource is not the project's. One of any other package is looked up like
        // the project's own: the repository is asked by type and name alone.
        if r.is_framework() {
            return;
        }
        // `getValueLocation`: the line of the attribute's name, the column of its value.
        let (line, col) = f.value_line_col(a);
        out.fact(REFERENCE, e, a.value_start, r.ty, r.name, b"", (line as u64) << 32 | col as u64);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let references = p.own(REFERENCE);
        if references.is_empty() {
            return;
        }
        // For each resource referred to: how many definitions its module has, and the
        // configurations among them that are a variation.
        let mut found: HashMap<(u32, &[u8], &[u8]), (u32, Vec<String>)> = HashMap::new();
        for r in references {
            found.entry((p.module(r.file), p.s(r.a), p.s(r.b))).or_default();
        }
        for d in p.core(core::RES_DEF) {
            // The repository of the variant lint analyses has no test resources.
            if p.in_test_sources(d.file) {
                continue;
            }
            let Some((count, variations)) = found.get_mut(&(p.module(d.file), p.s(d.a), p.s(d.b))) else { continue };
            // A folder whose name is not a configuration holds no resources for lint.
            let Some(configuration) = Configuration::of_folder(p.str(d.c)) else { continue };
            *count += 1;
            // The default folder is fine, and so is a version, a density, or both.
            if !configuration.only_density_and_version {
                variations.push(configuration.qualifiers);
            }
        }
        for r in references {
            let Some((count, variations)) = found.get_mut(&(p.module(r.file), p.s(r.a), p.s(r.b))) else { continue };
            if *count > 1 && !variations.is_empty() {
                variations.sort();
                if out.suppressed_at(&MANIFEST_RESOURCE, r) {
                    continue;
                }
                out.report_at(
                    &MANIFEST_RESOURCE,
                    r.file,
                    (r.n >> 32) as u32,
                    r.n as u32,
                    format!("Resources referenced from the manifest cannot vary by configuration (except for version qualifiers, e.g. `-v21`). Found variation in {}", variations.join(", ")),
                );
            }
        }
    }
}

/// A resource folder's configuration as lint's `FolderConfiguration` has it once the repository
/// has read the folder: parsed, put in canonical spelling, and with the version its qualifiers
/// imply added (`night` is `night-v8`, `sw600dp` is `sw600dp-v13`). The message quotes this
/// string, not the folder's name.
pub(super) struct Configuration {
    /// `FolderConfiguration.getQualifierString()`: empty for the default folder.
    pub(super) qualifiers: String,
    /// Nothing but a density, a version, or both.
    only_density_and_version: bool,
}

/// The place of the locale, the density and the version among a folder name's qualifiers.
const LOCALE: u8 = 2;
const DENSITY: u8 = 16;
const VERSION: u8 = 23;

impl Configuration {
    /// The configuration of a folder name's qualifiers (`es-rMX-night` of `values-es-rMX-night`),
    /// or `None` when they are not qualifiers in the order Android requires.
    pub(super) fn of_folder(config: &str) -> Option<Configuration> {
        let mut qualifiers = String::new();
        if config.is_empty() {
            return Some(Configuration { qualifiers, only_density_and_version: true });
        }
        // Case does not matter in a folder name; the canonical spelling is lower case, but for a
        // region (`rUS`) and a script (`Latn`).
        let lower = config.to_ascii_lowercase();
        let mut segments = lower.split('-').peekable();
        // The next place a qualifier may take: each kind has its place, and they come in order.
        let mut next = 0u8;
        let mut implied = 1u32;
        let mut version = None;
        let mut only_density_and_version = true;
        while let Some(segment) = segments.next() {
            let mut text = std::borrow::Cow::Borrowed(segment);
            let (place, since) = if let Some(locale) = (next <= LOCALE).then(|| locale(segment, segments.peek().copied())).flatten() {
                if locale.took_region {
                    segments.next();
                }
                text = std::borrow::Cow::Owned(locale.text);
                (LOCALE, 1)
            } else {
                let (place, since, canonical) = qualifier(segment)?;
                if let Some(canonical) = canonical {
                    text = std::borrow::Cow::Owned(canonical);
                }
                (place, since)
            };
            if place < next {
                return None;
            }
            next = place + 1;
            implied = implied.max(since);
            if place == VERSION {
                version = text[1..].parse::<u32>().ok();
                continue;
            }
            if text.is_empty() {
                continue;
            }
            only_density_and_version &= place == DENSITY;
            if !qualifiers.is_empty() {
                qualifiers.push('-');
            }
            qualifiers.push_str(&text);
        }
        // `normalizeByAddingImpliedVersionQualifier`: a qualifier that only exists from some API
        // level on makes the folder one for that level, whatever lower version it names.
        if implied > 1 && version.is_none_or(|v| v < implied) {
            version = Some(implied);
        }
        if let Some(v) = version {
            if !qualifiers.is_empty() {
                qualifiers.push('-');
            }
            qualifiers.push('v');
            qualifiers.push_str(&v.to_string());
        }
        Some(Configuration { qualifiers, only_density_and_version })
    }
}

struct Locale {
    text: String,
    /// The segment after the language was its region (`en`, `rUS`).
    took_region: bool,
}

/// A language, with the region the next segment may give it, or a BCP 47 tag (`b+sr+Latn`), as
/// `LocaleQualifier` spells it: `en`, `en-rUS`, and the `b+` form only for what the first cannot
/// say (a script, a region that is not two letters, a variant).
fn locale(segment: &str, following: Option<&str>) -> Option<Locale> {
    let letters = |s: &str, n: std::ops::RangeInclusive<usize>| n.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase());
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(tag) = segment.strip_prefix("b+") {
        let mut parts = tag.split('+');
        let language = parts.next().filter(|l| letters(l, 2..=3))?;
        let mut rest: Vec<String> = Vec::new();
        let mut classic = true;
        let mut region = None;
        for (i, part) in parts.enumerate() {
            if i == 0 && letters(part, 4..=4) {
                // A script: `Latn`.
                classic = false;
                rest.push(part[..1].to_ascii_uppercase() + &part[1..]);
            } else if region.is_none() && rest.len() == i && (letters(part, 2..=2) || digits(part, 3)) {
                classic &= part.len() == 2;
                region = Some(part.to_ascii_uppercase());
                rest.push(part.to_ascii_uppercase());
            } else {
                classic = false;
                rest.push(part.to_string());
            }
        }
        let text = if classic {
            match region {
                Some(region) => format!("{language}-r{region}"),
                None => language.to_string(),
            }
        } else {
            format!("b+{language}+{}", rest.join("+"))
        };
        return Some(Locale { text, took_region: false });
    }
    // `car` is the car dock, not a language.
    if !letters(segment, 2..=3) || segment == "car" {
        return None;
    }
    let region = following.and_then(|r| r.strip_prefix('r')).filter(|r| letters(r, 2..=2) || digits(r, 3));
    Some(match region {
        Some(region) => Locale { text: format!("{segment}-r{}", region.to_ascii_uppercase()), took_region: true },
        None => Locale { text: segment.to_string(), took_region: false },
    })
}

/// A qualifier other than a locale: its place in the order, the API level it exists from
/// (`ResourceQualifier.since()`), and its canonical spelling where that is not the segment.
fn qualifier(segment: &str) -> Option<(u8, u32, Option<String>)> {
    let fixed = match segment {
        "feminine" | "masculine" | "neuter" => (3, 34),
        "ldrtl" | "ldltr" => (4, 17),
        "small" | "normal" | "large" | "xlarge" => (8, 4),
        "long" | "notlong" => (9, 4),
        "round" | "notround" => (10, 23),
        "widecg" | "nowidecg" => (11, 26),
        "highdr" | "lowdr" => (12, 26),
        "port" | "land" | "square" => (13, 1),
        "car" | "desk" => (14, 8),
        "television" => (14, 13),
        "appliance" => (14, 16),
        "watch" => (14, 20),
        "vrheadset" => (14, 26),
        "night" | "notnight" => (15, 8),
        "ldpi" | "mdpi" | "tvdpi" | "hdpi" | "xhdpi" | "xxhdpi" | "xxxhdpi" | "nodpi" | "anydpi" => (DENSITY, 4),
        "notouch" | "stylus" | "finger" => (17, 1),
        "keysexposed" | "keyshidden" | "keyssoft" => (18, 1),
        "nokeys" | "qwerty" | "12key" => (19, 1),
        "navexposed" | "navhidden" => (20, 1),
        "nonav" | "dpad" | "trackball" | "wheel" => (21, 1),
        _ => (u8::MAX, 0),
    };
    if fixed.0 != u8::MAX {
        return Some((fixed.0, fixed.1, None));
    }
    // The ones that carry a number, which is spelled without leading zeros.
    let number = |prefix: &str, suffix: &str| -> Option<u32> {
        let digits = segment.strip_prefix(prefix)?.strip_suffix(suffix)?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok()
    };
    if let Some(n) = number("v", "") {
        return Some((VERSION, 1, Some(format!("v{n}"))));
    }
    if let Some(n) = number("sw", "dp") {
        return Some((5, 13, Some(format!("sw{n}dp"))));
    }
    if let Some(n) = number("w", "dp") {
        return Some((6, 13, Some(format!("w{n}dp"))));
    }
    if let Some(n) = number("h", "dp") {
        return Some((7, 13, Some(format!("h{n}dp"))));
    }
    if let Some(n) = number("", "dpi") {
        // A density given as a number is the named one when there is one.
        let name = match n {
            120 => "ldpi",
            160 => "mdpi",
            213 => "tvdpi",
            240 => "hdpi",
            320 => "xhdpi",
            480 => "xxhdpi",
            640 => "xxxhdpi",
            65534 => "anydpi",
            65535 => "nodpi",
            _ => return Some((DENSITY, 4, Some(format!("{n}dpi")))),
        };
        return Some((DENSITY, 4, Some(name.to_string())));
    }
    // A mobile country code below 100 and a network code of 0 are taken for "any": the
    // qualifier is accepted and leaves nothing in the configuration.
    if segment.len() == 6 && segment.starts_with("mcc") {
        return number("mcc", "").map(|n| (0, 1, (n < 100).then(String::new)));
    }
    if (4..=6).contains(&segment.len()) && segment.starts_with("mnc") {
        return number("mnc", "").map(|n| (1, 1, Some(if n == 0 { String::new() } else { format!("mnc{n:03}") })));
    }
    if let Some((a, b)) = segment.split_once('x') {
        let side = |s: &str| if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) { s.parse::<u32>().ok() } else { None };
        let (a, b) = (side(a)?, side(b)?);
        // The longer side first.
        return Some((22, 1, Some(format!("{}x{}", a.max(b), a.min(b)))));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::Configuration;

    /// Folder qualifiers and what `FolderConfiguration.getConfigForFolder`,
    /// `normalizeByAddingImpliedVersionQualifier` and `getQualifierString` make of them, taken
    /// from the classes lint runs (sdk-common of the command-line tools); `!` for a name that is
    /// not a configuration, and a trailing `*` where only a density and/or a version is left.
    const CASES: &[(&str, &str)] = &[
        ("", "*"),
        ("es", "es"),
        ("en-rGB", "en-rGB"),
        ("en-rgb", "en-rGB"),
        ("EN-rGB", "en-rGB"),
        ("b+sr+Latn", "b+sr+Latn"),
        ("b+sr+latn", "b+sr+Latn"),
        ("b+SR+LATN", "b+sr+Latn"),
        ("b+es", "es"),
        ("b+ES", "es"),
        ("b+en+US", "en-rUS"),
        ("b+en+us", "en-rUS"),
        ("b+es+419", "b+es+419"),
        ("b+fil", "fil"),
        ("b+fil+PH", "fil-rPH"),
        ("b+zh+Hans+CN", "b+zh+Hans+CN"),
        ("b+zh+hant", "b+zh+Hant"),
        ("b+en+Latn+001", "b+en+Latn+001"),
        ("b+es+ES+valencia", "b+es+ES+valencia"),
        ("b+e", "!"),
        ("b+", "!"),
        ("fil-rPH", "fil-rPH"),
        ("en-r001", "en-r001"),
        ("en-rUSA", "!"),
        ("en-r", "!"),
        ("en-rUS-rGB", "!"),
        ("es-es", "!"),
        ("foo", "foo"),
        ("abcd", "!"),
        ("e", "!"),
        ("car", "car-v8"),
        ("desk", "desk-v8"),
        ("television", "television-v13"),
        ("appliance", "appliance-v16"),
        ("watch", "watch-v20"),
        ("vrheadset", "vrheadset-v26"),
        ("watch-v30", "watch-v30"),
        ("car-v4", "car-v8"),
        ("car-night", "car-night-v8"),
        ("night", "night-v8"),
        ("notnight", "notnight-v8"),
        ("night-v4", "night-v8"),
        ("night-v21", "night-v21"),
        ("Night", "night-v8"),
        ("land", "land"),
        ("LAND", "land"),
        ("port", "port"),
        ("square", "square"),
        ("land-v21", "land-v21"),
        ("hdpi", "hdpi-v4*"),
        ("xxxhdpi", "xxxhdpi-v4*"),
        ("tvdpi", "tvdpi-v4*"),
        ("nodpi", "nodpi-v4*"),
        ("anydpi", "anydpi-v4*"),
        ("anydpi-v26", "anydpi-v26*"),
        ("280dpi", "280dpi-v4*"),
        ("160dpi", "mdpi-v4*"),
        ("65535dpi", "nodpi-v4*"),
        ("hdpi-v21", "hdpi-v21*"),
        ("hdpi-v2", "hdpi-v4*"),
        ("sw600dp", "sw600dp-v13"),
        ("sw0600dp", "sw600dp-v13"),
        ("sw600dp-v11", "sw600dp-v13"),
        ("w720dp-h480dp", "w720dp-h480dp-v13"),
        ("small", "small-v4"),
        ("xlarge-v4", "xlarge-v4"),
        ("long", "long-v4"),
        ("round", "round-v23"),
        ("round-v20", "round-v23"),
        ("widecg", "widecg-v26"),
        ("lowdr", "lowdr-v26"),
        ("ldrtl", "ldrtl-v17"),
        ("ldrtl-sw600dp", "ldrtl-sw600dp-v17"),
        ("sw600dp-ldrtl", "!"),
        ("feminine", "feminine-v34"),
        ("en-rUS-feminine-ldrtl", "en-rUS-feminine-ldrtl-v34"),
        ("notouch", "notouch"),
        ("keyssoft", "keyssoft"),
        ("12key-dpad", "12key-dpad"),
        ("navhidden", "navhidden"),
        ("1024x768", "1024x768"),
        ("768x1024", "1024x768"),
        ("v21", "v21*"),
        ("v021", "v21*"),
        ("v1", "v1*"),
        ("v", "!"),
        ("v21-v22", "!"),
        ("mcc310", "mcc310"),
        ("mcc31", "!"),
        ("mcc099", "*"),
        ("mcc001-es", "es"),
        ("mnc0", "*"),
        ("mcc310-mnc0", "mcc310"),
        ("rUS-land", "rus-land"),
        ("mcc310-mnc4", "mcc310-mnc004"),
        ("mnc26", "mnc026"),
        ("mnc1234", "!"),
        ("mcc310-mnc004-en-rUS", "mcc310-mnc004-en-rUS"),
        ("es-land", "es-land"),
        ("land-es", "!"),
        ("es-night-land", "!"),
        ("es-foo", "!"),
        ("port-land", "!"),
        ("hdpi-xhdpi", "!"),
        ("es-v21", "es-v21"),
        ("b+sr+Latn-land", "b+sr+Latn-land"),
        ("television-night-xhdpi", "television-night-xhdpi-v13"),
        ("large-notlong-land-night", "large-notlong-land-night-v8"),
        ("es-rUS-land-night-hdpi-v21", "es-rUS-land-night-hdpi-v21"),
        (
            "en-rUS-sw600dp-w720dp-h480dp-large-long-round-widecg-highdr-land-car-night-hdpi-finger-keysexposed-qwerty-navexposed-dpad-1024x768-v30",
            "en-rUS-sw600dp-w720dp-h480dp-large-long-round-widecg-highdr-land-car-night-hdpi-finger-keysexposed-qwerty-navexposed-dpad-1024x768-v30",
        ),
        ("en--land", "!"),
        ("en-rUS-night", "en-rUS-night-v8"),
        ("mcc310-mnc260", "mcc310-mnc260"),
        ("ldrtl-v21", "ldrtl-v21"),
        ("port-v13", "port-v13"),
        ("notround", "notround-v23"),
        ("nowidecg", "nowidecg-v26"),
        ("highdr", "highdr-v26"),
        ("keyshidden", "keyshidden"),
        ("nokeys", "nokeys"),
        ("wheel", "wheel"),
        ("trackball", "trackball"),
        ("stylus", "stylus"),
        ("finger", "finger"),
        ("zh-rTW", "zh-rTW"),
        ("es-rus", "es-rUS"),
        ("b+zh+Hans", "b+zh+Hans"),
        ("b+sr+Latn+RS", "b+sr+Latn+RS"),
        ("b+en+GB+oxendict", "b+en+GB+oxendict"),
        ("anydpi-v21", "anydpi-v21*"),
        ("nodpi-v4", "nodpi-v4*"),
        ("xxhdpi-v21", "xxhdpi-v21*"),
        ("hdpi-land", "!"),
        ("640dpi", "xxxhdpi-v4*"),
        ("w600dp-land", "w600dp-land-v13"),
        ("h720dp", "h720dp-v13"),
        ("sw320dp-hdpi", "sw320dp-hdpi-v13"),
        ("watch-round", "!"),
        ("round-watch", "round-watch-v23"),
        ("night-car", "!"),
        ("v21-hdpi", "!"),
        ("neuter", "neuter-v34"),
        ("feminine-v33", "feminine-v34"),
        ("large-xlarge", "!"),
        ("car-desk", "!"),
        ("mcc001", "*"),
        ("mnc00", "*"),
        ("mnc000", "*"),
        ("mcc310-mnc04", "mcc310-mnc004"),
        ("sw0dp", "sw0dp-v13"),
        ("w0dp", "w0dp-v13"),
        ("0dpi", "0dpi-v4*"),
        ("1x1", "1x1"),
        ("0x0", "0x0"),
        ("b+en+001", "b+en+001"),
        ("b+EN+us", "en-rUS"),
        ("b+und", "und"),
        ("ast", "ast"),
        ("ast-rES", "ast-rES"),
        ("fil-rph", "fil-rPH"),
        ("b+de+DE+1901", "b+de+DE+1901"),
        ("en-rUS-rGB", "!"),
        ("01x02", "2x1"),
        ("2048x1536-v4", "2048x1536-v4"),
        ("MCC310", "mcc310"),
        ("Mnc26", "mnc026"),
        ("ldpi-v3", "ldpi-v4*"),
        ("tvdpi-v13", "tvdpi-v13*"),
        ("night-hdpi", "night-hdpi-v8"),
        ("notnight-xxxhdpi-v26", "notnight-xxxhdpi-v26"),
        ("land-", "!"),
    ];

    #[test]
    fn folder_configurations() {
        for (folder, expected) in CASES {
            let got = match Configuration::of_folder(folder) {
                Some(c) => format!("{}{}", c.qualifiers, if c.only_density_and_version { "*" } else { "" }),
                None => "!".to_string(),
            };
            assert_eq!(&got, expected, "values-{folder}");
        }
    }
}
