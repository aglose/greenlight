//! lint's `PermissionErrorDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PermissionErrorDetector.kt`.
//! Issues:
//! - CustomPermissionTypo: Permission appears to be a custom permission with a typo (xml-local)
//! - KnownPermissionError: Value specified for permission is a known error (xml-local)
//! - PermissionNamingConvention: Permission name does not follow recommended convention (xml-local, off by default)
//! - ReservedSystemPermission: Permission name is a reserved Android permission (xml-local)
//! - SystemPermissionTypo: Permission appears to be a standard permission with a typo (xml-local)
//!
//! The per-element findings (`KnownPermissionError`, `ReservedSystemPermission`,
//! `SystemPermissionTypo`) are reported as the manifest goes by. `PermissionNamingConvention`
//! needs the module's namespace and `CustomPermissionTypo` the permissions every manifest
//! declares, so both are decided in `finish`.
//!
//! lint takes the SDK's permissions from the `android.jar` of the project's `compileSdk`; greenlight
//! has one list, that of the newest platform (see `PLATFORM_PERMISSIONS`). A project that
//! compiles against an older one and uses a permission added since gets no "did you mean" for it
//! here where lint might give one.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static CUSTOM_PERMISSION_TYPO: RuleMeta = RuleMeta {
    id: "CustomPermissionTypo",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static KNOWN_PERMISSION_ERROR: RuleMeta = RuleMeta {
    id: "KnownPermissionError",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static PERMISSION_NAMING_CONVENTION: RuleMeta = RuleMeta {
    id: "PermissionNamingConvention",
    origin: Origin::Lint,
    set: "Security",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static RESERVED_SYSTEM_PERMISSION: RuleMeta = RuleMeta {
    id: "ReservedSystemPermission",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static SYSTEM_PERMISSION_TYPO: RuleMeta = RuleMeta {
    id: "SystemPermissionTypo",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&CUSTOM_PERMISSION_TYPO, &KNOWN_PERMISSION_ERROR, &PERMISSION_NAMING_CONVENTION, &RESERVED_SYSTEM_PERMISSION, &SYSTEM_PERMISSION_TYPO];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

use super::fine_location::merged_groups;
use super::foreground_service_permission::CLI;
use super::relative_class_attribute::{module_namespace, note_namespace};

/// A `<permission>` that is a child of `<manifest>`: `a` its name.
const DEFINED: u16 = 1;
/// A permission asked for or required where lint's walk of the merged manifest looks: `a` its
/// name, `b` the key of the element it is on (see `finish`), `n` 1 for a `<uses-permission>`.
const USED: u16 = 2;
/// Any `<permission>`: `a` its name, `b` the manifest's `package`.
const NAMED: u16 = 3;
/// A manifest whose merge by lint's command line fails, losing the records that trace merged
/// nodes to the source (`manifest_merger::merge_state`), at its root.
const MERGE_LOST: u16 = 4;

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
        &["permission", "uses-permission", "application", "activity", "activity-alias", "receiver", "service", "provider"]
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
        let parent = f.parent(e);
        let top_level = parent.is_some() && parent == f.root();
        // Attributes by namespace (`getAttributeNodeNS`), their DOM values.
        let android = |e: u32, name: &[u8]| f.attr_uri(e, ANDROID_URI, name);
        match f.name(e) {
            b"permission" => {
                let Some(a) = android(e, b"name") else { return };
                let name = f.value(a);
                if is_standard(&name) {
                    report_value(f, e, a, &RESERVED_SYSTEM_PERMISSION, format!("`{}` is a reserved permission", String::from_utf8_lossy(&name)), out);
                } else if name.starts_with(b"android.") {
                    report_value(f, e, a, &RESERVED_SYSTEM_PERMISSION, format!("`{}` is using the reserved system prefix `android.`", String::from_utf8_lossy(&name)), out);
                }
                let package = f.root().and_then(|r| f.attr(r, b"package")).map(|r| f.value(r)).unwrap_or_default();
                out.fact(NAMED, e, a.value_start, &name, &package, &value_pos(f, a), 0);
                if top_level {
                    out.fact(DEFINED, e, a.value_start, &name, b"", b"", 0);
                }
            }
            b"uses-permission" => {
                let Some(a) = android(e, b"name") else { return };
                usage(f, e, a, out);
                if top_level {
                    out.fact(USED, e, a.value_start, &f.value(a), b"", &used_pos(f, e, a), 1);
                }
            }
            tag => {
                let Some(a) = android(e, b"permission") else { return };
                usage(f, e, a, out);
                // lint's walk of the merged manifest: the application, and the components that
                // are its children.
                if tag == b"application" && top_level {
                    out.fact(USED, e, a.value_start, &f.value(a), b"application", &used_pos(f, e, a), 0);
                } else if parent.is_some_and(|p| f.name(p) == b"application" && f.parent(p).is_some() && f.parent(p) == f.root()) {
                    // A finding on the merged manifest is traced back to the source by the key
                    // of its element, tag and class name in full. The merger completes a class
                    // name that starts with a dot and one that has no dot at all, but the key of
                    // the source element is completed only in the first case: for
                    // `android:name="Service"` the attribute is not found, and the finding lands
                    // on the element.
                    let name = android(e, b"name").map(|n| f.value(n)).unwrap_or_default();
                    if name.is_empty() || name.contains(&b'.') {
                        out.fact(USED, e, a.value_start, &f.value(a), b"", &used_pos(f, e, a), 0);
                    } else {
                        out.fact(USED, e, f.elem(e).start, &f.value(a), b"", b"", 0);
                    }
                }
            }
        }
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::Binary]
    }

    fn gradle_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        note_namespace(f, n, out);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        // PermissionNamingConvention: against the module's namespace (lint's
        // `buildVariant.package`), else the manifest's `package`; with neither every name passes.
        // A Gradle module whose namespace greenlight cannot read off its build script is left out.
        for fact in p.own(NAMED) {
            let package = match p.module_info(fact.file) {
                Some(_) => match module_namespace(p, p.module(fact.file)) {
                    Some(ns) => ns,
                    None => continue,
                },
                None => p.s(fact.b),
            };
            let name = p.s(fact.a);
            if !follows_naming_convention(package, name) {
                // The closing backtick is where lint puts it.
                report_fact(p, out, &PERMISSION_NAMING_CONVENTION, fact, format!("`{} does not follow recommended naming convention`", String::from_utf8_lossy(name)));
            }
        }

        // CustomPermissionTypo: lint walks the main project's merged manifest: in lint's command
        // line the root manifest, in a Gradle build the app's and its modules' manifests in one,
        // so a permission declared in one module is known in all.
        let defined = merged_groups(p, p.own(DEFINED));
        if defined.is_empty() {
            return;
        }
        let used = merged_groups(p, p.own(USED));
        let lost_merges = p.own(MERGE_LOST);
        let mut reported: Vec<&Fact> = Vec::new();
        for (main, uses) in &used {
            let Some((_, defs)) = defined.iter().find(|g| g.0 == *main) else { continue };
            for &fact in uses {
                let name = p.s(fact.a);
                if defs.iter().any(|d| p.s(d.a) == name) {
                    continue;
                }
                // The first declared permission within three edits, in the order declared.
                let Some(almost) = defs.iter().map(|d| p.s(d.a)).find(|d| (1..=3).contains(&edit_distance_text(name, d, 4))) else { continue };
                // Outside Gradle lint merges the manifest itself. When that merge fails (see
                // `manifest_merger::merge_state`) the records that trace a merged node back to the
                // source are lost, and the finding lands on the start of its own element. (A
                // manifest whose merge was not measured is taken as merged cleanly.)
                if *main == CLI && lost_merges.iter().any(|m| m.file == fact.file) {
                    if reported.iter().any(|r| std::ptr::eq(*r, fact)) || out.suppressed_at(&CUSTOM_PERMISSION_TYPO, fact) {
                        continue;
                    }
                    reported.push(fact);
                    let msg = format!("Did you mean `{}`?", String::from_utf8_lossy(almost));
                    match p.str(fact.c).split_once('/').and_then(|(_, e)| e.split_once(':')).and_then(|(l, c)| Some((l.parse().ok()?, c.parse().ok()?))) {
                        Some((line, col)) => out.report_at(&CUSTOM_PERMISSION_TYPO, fact.file, line, col, msg),
                        None => out.report(&CUSTOM_PERMISSION_TYPO, fact, msg),
                    }
                    continue;
                }
                // A `<uses-permission>` is keyed by the permission. Two of the same in one
                // manifest stay two in the merged manifest, and both are traced back to the
                // first; the same in two manifests is merged into one.
                let mut at = fact;
                if fact.n == 1 {
                    let first = uses.iter().find(|u| u.n == 1 && p.s(u.a) == name).copied().unwrap_or(fact);
                    if first.file != fact.file {
                        continue;
                    }
                    at = first;
                }
                // A library merged into more than one app is reported once.
                if reported.iter().any(|r| std::ptr::eq(*r, fact)) {
                    continue;
                }
                reported.push(fact);
                report_fact(p, out, &CUSTOM_PERMISSION_TYPO, at, format!("Did you mean `{}`?", String::from_utf8_lossy(almost)));
            }
        }
    }
}

/// lint's value location (`getLocation(attr, VALUE)`) as `line:column` (`value_line_col`), for a
/// fact's `c`: a value that starts on a later line than the name is on the name's line.
fn value_pos(f: &XmlFile, a: &Attr) -> Vec<u8> {
    let (line, col) = f.value_line_col(a);
    format!("{line}:{col}").into_bytes()
}

/// A `USED` fact's `c`: the value's position (`value_pos`), then `/` and the line and column of
/// the start of its element, where lint reports when its merge lost the records.
fn used_pos(f: &XmlFile, e: u32, a: &Attr) -> Vec<u8> {
    let mut v = value_pos(f, a);
    let (line, col) = f.line_col(f.elem(e).start);
    v.extend_from_slice(format!("/{line}:{col}").as_bytes());
    v
}

/// Report a fact at its `c` position (see `value_pos`), or where it was noted.
fn report_fact(p: &Project, out: &mut ProjectSink, issue: &'static RuleMeta, fact: &Fact, msg: String) {
    if out.suppressed_at(issue, fact) {
        return;
    }
    let pos = p.str(fact.c).split('/').next().unwrap_or("");
    match pos.split_once(':').and_then(|(l, c)| Some((l.parse().ok()?, c.parse().ok()?))) {
        Some((line, col)) => out.report_at(issue, fact.file, line, col, msg),
        None => out.report(issue, fact, msg),
    }
}

/// Report at lint's value location of an attribute.
fn report_value(f: &XmlFile, e: u32, a: &Attr, issue: &'static RuleMeta, msg: String, out: &mut Sink) {
    let (line, col) = f.value_line_col(a);
    out.report_line_col(issue, e, line, col, msg);
}

/// Java's `String.equalsIgnoreCase` against an ASCII lower-case word: unit by unit, equal, or
/// equal once upper-cased, or once that is lower-cased again (`Character.toUpperCase` /
/// `toLowerCase`, single-character mappings: `ſ` is an `s`).
fn equals_ignore_case(value: &[u8], word: &str) -> bool {
    let Ok(value) = std::str::from_utf8(value) else { return false };
    let upper = |c: char| {
        let mut u = c.to_uppercase();
        match (u.next(), u.next()) {
            (Some(x), None) => x,
            _ => c,
        }
    };
    let lower = |c: char| {
        let mut l = c.to_lowercase();
        match (l.next(), l.next()) {
            (Some(x), None) => x,
            _ => c,
        }
    };
    value.encode_utf16().count() == word.len()
        && value.chars().zip(word.chars()).all(|(c, w)| c == w || upper(c) == upper(w) || lower(upper(c)) == lower(upper(w)))
}

/// What lint reports about a permission where it is used: `<uses-permission android:name>` or a
/// component's `android:permission`.
fn usage(f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
    let value = f.value(a);
    if equals_ignore_case(&value, "true") || equals_ignore_case(&value, "false") {
        report_value(f, e, a, &KNOWN_PERMISSION_ERROR, format!("`{}` is not a valid permission value", String::from_utf8_lossy(&value)), out);
    }
    if let Some(almost) = find_almost_platform_permission(&value) {
        report_value(f, e, a, &SYSTEM_PERMISSION_TYPO, format!("Did you mean `{almost}`?"), out);
    }
}

/// lint's `followsCustomPermissionNamingConvention`: `<package…>permission.UPPER_SNAKE`. The
/// prefix need only start with the package (`com.examples.permission.X` passes for
/// `com.example`) and end with "permission" (`com.example.mypermission.X` passes).
fn follows_naming_convention(package: &[u8], permission: &[u8]) -> bool {
    if package.is_empty() {
        return true;
    }
    let (prefix, suffix) = match permission.iter().rposition(|&b| b == b'.') {
        Some(i) => (&permission[..i], &permission[i + 1..]),
        None => (&permission[..0], permission),
    };
    prefix.starts_with(package) && prefix.ends_with(b"permission") && !suffix.is_empty() && suffix.iter().all(|&b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// A permission of the SDK or one reserved for the system.
fn is_standard(permission: &[u8]) -> bool {
    let known = |list: &[&str]| list.binary_search_by(|p| p.as_bytes().cmp(permission)).is_ok();
    known(SYSTEM_PERMISSIONS) || known(PLATFORM_PERMISSIONS)
}

/// The standard permissions in the order lint walks them: the system's, then the SDK's that are
/// not among those. Where several are as good a match, the first wins.
fn standard_permissions() -> impl Iterator<Item = &'static str> {
    let sdk_only = PLATFORM_PERMISSIONS.iter().filter(|p| SYSTEM_PERMISSIONS.binary_search(p).is_err());
    SYSTEM_PERMISSIONS.iter().chain(sdk_only).copied()
}

/// lint's `findAlmostPlatformPermission`: the standard permission this one was probably meant to
/// be, if it is not one itself. In turn: the same name (after the last dot) in another case or
/// under another package; a standard permission contained in it once stray characters are gone
/// (several permissions in one attribute, whitespace); the one whose name is the fewest edits
/// away, three at most.
fn find_almost_platform_permission(required: &[u8]) -> Option<&'static str> {
    if is_standard(required) {
        return None;
    }
    let text = String::from_utf8_lossy(required);
    if platform_package_unlikely(&text) {
        return None;
    }
    let name = &text[text.rfind('.').map_or(0, |i| i + 1)..];
    let name_len = name.encode_utf16().count();
    for permission in standard_permissions() {
        let known = &permission[permission.rfind('.').map_or(0, |i| i + 1)..];
        if known.len() == name_len && known.chars().zip(name.chars()).all(|(a, b)| a == b || a.to_uppercase().eq(b.to_uppercase()) || a.to_lowercase().eq(b.to_lowercase())) {
            return Some(permission);
        }
    }
    // Only letters, digits, `_` and `.` are kept, in lower case.
    let trimmed: Vec<u8> = required.iter().filter(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.')).map(|b| b.to_ascii_lowercase()).collect();
    let suffix = &trimmed[trimmed.iter().rposition(|&b| b == b'.').map_or(0, |i| i + 1)..];
    let mut best = None;
    let mut best_distance = 4;
    let mut lower: Vec<u8> = Vec::new();
    let mut rows = Rows::default();
    for permission in standard_permissions() {
        lower.clear();
        lower.extend(permission.bytes().map(|b| b.to_ascii_lowercase()));
        if lower.len() <= trimmed.len() && trimmed.windows(lower.len()).any(|w| w == lower.as_slice()) {
            return Some(permission);
        }
        let known = &lower[lower.iter().rposition(|&b| b == b'.').map_or(0, |i| i + 1)..];
        let distance = edit_distance(suffix, known, best_distance, &mut rows);
        if distance < best_distance {
            best_distance = distance;
            best = Some(permission);
        }
    }
    best
}

/// lint's `platformPermissionPackageUnlikely`: a typo of a platform permission is looked for only
/// if the package (what precedes the last dot; all of it if there is none) is the platform's,
/// one of the usual mistakes for it, under `com.android.`, or within two edits of
/// `android.permission`; or if the value has characters no package has.
fn platform_package_unlikely(required: &str) -> bool {
    let package = required[..required.rfind('.').unwrap_or(required.len())].to_lowercase();
    if package != "android.permission"
        && package != "android"
        && package != "android.manifest.permission"
        && !package.starts_with("com.android.")
        && required.chars().all(|c| c == '.' || is_java_identifier_part(c))
    {
        return edit_distance_text(package.as_bytes(), b"android.permission", 3) >= 3;
    }
    false
}

/// `Character.isJavaIdentifierPart(char)` on each UTF-16 unit, as Kotlin's `all` over a string
/// asks it: half of a surrogate pair is not one.
fn is_java_identifier_part(c: char) -> bool {
    (c as u32) < 0x10000 && java::is_java_identifier_part(c)
}

/// The two rows of the edit distance table, kept between calls.
#[derive(Default)]
struct Rows {
    previous: Vec<usize>,
    current: Vec<usize>,
}

/// lint's `editDistance`: the Levenshtein distance, or `usize::MAX` when the lengths alone differ
/// by more than `max`. The distance itself is not capped by `max`.
fn edit_distance<T: PartialEq>(s: &[T], t: &[T], max: usize, rows: &mut Rows) -> usize {
    if s == t {
        return 0;
    }
    if s.len().abs_diff(t.len()) > max {
        return usize::MAX;
    }
    rows.previous.clear();
    rows.previous.extend(0..=t.len());
    for (i, a) in s.iter().enumerate() {
        rows.current.clear();
        rows.current.push(i + 1);
        for (j, b) in t.iter().enumerate() {
            let distance = if a == b { rows.previous[j] } else { 1 + rows.previous[j].min(rows.previous[j + 1]).min(rows.current[j]) };
            rows.current.push(distance);
        }
        std::mem::swap(&mut rows.previous, &mut rows.current);
    }
    rows.previous[t.len()]
}

/// `edit_distance` of two texts, counted in UTF-16 units as Java counts.
fn edit_distance_text(s: &[u8], t: &[u8], max: usize) -> usize {
    let mut rows = Rows::default();
    if s.is_ascii() && t.is_ascii() {
        return edit_distance(s, t, max, &mut rows);
    }
    let units = |text: &[u8]| String::from_utf8_lossy(text).encode_utf16().collect::<Vec<u16>>();
    edit_distance(&units(s), &units(t), max, &mut rows)
}

/// lint's `SystemPermissionsDetector.SYSTEM_PERMISSIONS`: the permissions only the system or
/// apps signed with its key can hold. Sorted.
static SYSTEM_PERMISSIONS: &[&str] = &[
    "android.intent.category.MASTER_CLEAR.permission.C2D_MESSAGE",
    "android.permission.ACCESSIBILITY_MOTION_EVENT_OBSERVING",
    "android.permission.ACCESS_ALL_EXTERNAL_STORAGE",
    "android.permission.ACCESS_AMBIENT_CONTEXT_EVENT",
    "android.permission.ACCESS_AMBIENT_LIGHT_STATS",
    "android.permission.ACCESS_BLOBS_ACROSS_USERS",
    "android.permission.ACCESS_BROADCAST_RADIO",
    "android.permission.ACCESS_BROADCAST_RESPONSE_STATS",
    "android.permission.ACCESS_CACHE_FILESYSTEM",
    "android.permission.ACCESS_CHECKIN_PROPERTIES",
    "android.permission.ACCESS_CONTENT_PROVIDERS_EXTERNALLY",
    "android.permission.ACCESS_CONTEXTUAL_SEARCH",
    "android.permission.ACCESS_CONTEXT_HUB",
    "android.permission.ACCESS_DRM_CERTIFICATES",
    "android.permission.ACCESS_EPHEMERAL_APPS",
    "android.permission.ACCESS_FM_RADIO",
    "android.permission.ACCESS_FPS_COUNTER",
    "android.permission.ACCESS_GPU_SERVICE",
    "android.permission.ACCESS_HIDDEN_PROFILES_FULL",
    "android.permission.ACCESS_IMS_CALL_SERVICE",
    "android.permission.ACCESS_INPUT_FLINGER",
    "android.permission.ACCESS_INSTANT_APPS",
    "android.permission.ACCESS_KEYGUARD_SECURE_STORAGE",
    "android.permission.ACCESS_LAST_KNOWN_CELL_ID",
    "android.permission.ACCESS_LOCUS_ID_USAGE_STATS",
    "android.permission.ACCESS_LOWPAN_STATE",
    "android.permission.ACCESS_MESSAGES_ON_ICC",
    "android.permission.ACCESS_MOCK_LOCATION",
    "android.permission.ACCESS_MTP",
    "android.permission.ACCESS_NETWORK_CONDITIONS",
    "android.permission.ACCESS_NOTIFICATIONS",
    "android.permission.ACCESS_PDB_STATE",
    "android.permission.ACCESS_SHARED_LIBRARIES",
    "android.permission.ACCESS_SHORTCUTS",
    "android.permission.ACCESS_SMARTSPACE",
    "android.permission.ACCESS_SURFACE_FLINGER",
    "android.permission.ACCESS_TUNED_INFO",
    "android.permission.ACCESS_TV_DESCRAMBLER",
    "android.permission.ACCESS_TV_SHARED_FILTER",
    "android.permission.ACCESS_TV_TUNER",
    "android.permission.ACCESS_UCE_OPTIONS_SERVICE",
    "android.permission.ACCESS_UCE_PRESENCE_SERVICE",
    "android.permission.ACCESS_ULTRASOUND",
    "android.permission.ACCESS_USB",
    "android.permission.ACCESS_VIBRATOR_STATE",
    "android.permission.ACCESS_VOICE_INTERACTION_SERVICE",
    "android.permission.ACCESS_VR_MANAGER",
    "android.permission.ACCESS_VR_STATE",
    "android.permission.ACCOUNT_MANAGER",
    "android.permission.ACTIVITY_EMBEDDING",
    "android.permission.ACT_AS_PACKAGE_FOR_ACCESSIBILITY",
    "android.permission.ADD_ALWAYS_UNLOCKED_DISPLAY",
    "android.permission.ADD_SYSTEM_SERVICE",
    "android.permission.ADD_TRUSTED_DISPLAY",
    "android.permission.ADJUST_RUNTIME_PERMISSIONS_POLICY",
    "android.permission.ALLOCATE_AGGRESSIVE",
    "android.permission.ALLOW_ANY_CODEC_FOR_PLAYBACK",
    "android.permission.ALLOW_PLACE_IN_MULTI_PANE_SETTINGS",
    "android.permission.ALLOW_SLIPPERY_TOUCHES",
    "android.permission.AMBIENT_WALLPAPER",
    "android.permission.APPROVE_INCIDENT_REPORTS",
    "android.permission.ASEC_ACCESS",
    "android.permission.ASEC_CREATE",
    "android.permission.ASEC_DESTROY",
    "android.permission.ASEC_MOUNT_UNMOUNT",
    "android.permission.ASEC_RENAME",
    "android.permission.ASSOCIATE_INPUT_DEVICE_TO_DISPLAY",
    "android.permission.ASSOCIATE_INPUT_DEVICE_TO_DISPLAY_BY_PORT",
    "android.permission.BACKUP",
    "android.permission.BACKUP_DATA",
    "android.permission.BATTERY_PREDICTION",
    "android.permission.BATTERY_STATS",
    "android.permission.BIND_ACCESSIBILITY_SERVICE",
    "android.permission.BIND_AMBIENT_CONTEXT_DETECTION_SERVICE",
    "android.permission.BIND_APPWIDGET",
    "android.permission.BIND_ATTENTION_SERVICE",
    "android.permission.BIND_ATTESTATION_VERIFICATION_SERVICE",
    "android.permission.BIND_AUGMENTED_AUTOFILL_SERVICE",
    "android.permission.BIND_AUTOFILL",
    "android.permission.BIND_AUTOFILL_FIELD_CLASSIFICATION_SERVICE",
    "android.permission.BIND_AUTOFILL_SERVICE",
    "android.permission.BIND_CACHE_QUOTA_SERVICE",
    "android.permission.BIND_CALL_DIAGNOSTIC_SERVICE",
    "android.permission.BIND_CALL_REDIRECTION_SERVICE",
    "android.permission.BIND_CALL_SERVICE",
    "android.permission.BIND_CALL_STREAMING_SERVICE",
    "android.permission.BIND_CARRIER_MESSAGING_CLIENT_SERVICE",
    "android.permission.BIND_CARRIER_MESSAGING_SERVICE",
    "android.permission.BIND_CARRIER_SERVICES",
    "android.permission.BIND_CELL_BROADCAST_SERVICE",
    "android.permission.BIND_CHOOSER_TARGET_SERVICE",
    "android.permission.BIND_COMPANION_DEVICE_MANAGER_SERVICE",
    "android.permission.BIND_COMPANION_DEVICE_SERVICE",
    "android.permission.BIND_CONDITION_PROVIDER_SERVICE",
    "android.permission.BIND_CONNECTION_SERVICE",
    "android.permission.BIND_CONTENT_CAPTURE_SERVICE",
    "android.permission.BIND_CONTENT_SUGGESTIONS_SERVICE",
    "android.permission.BIND_CONTROLS",
    "android.permission.BIND_CREDENTIAL_PROVIDER_SERVICE",
    "android.permission.BIND_DEVICE_ADMIN",
    "android.permission.BIND_DIRECTORY_SEARCH",
    "android.permission.BIND_DISPLAY_HASHING_SERVICE",
    "android.permission.BIND_DOMAIN_SELECTION_SERVICE",
    "android.permission.BIND_DOMAIN_VERIFICATION_AGENT",
    "android.permission.BIND_DREAM_SERVICE",
    "android.permission.BIND_EUICC_SERVICE",
    "android.permission.BIND_EXPLICIT_HEALTH_CHECK_SERVICE",
    "android.permission.BIND_EXTERNAL_STORAGE_SERVICE",
    "android.permission.BIND_FIELD_CLASSIFICATION_SERVICE",
    "android.permission.BIND_FINANCIAL_SMS_SERVICE",
    "android.permission.BIND_GAME_SERVICE",
    "android.permission.BIND_GBA_SERVICE",
    "android.permission.BIND_HOTWORD_DETECTION_SERVICE",
    "android.permission.BIND_IMS_SERVICE",
    "android.permission.BIND_INCALL_SERVICE",
    "android.permission.BIND_INLINE_SUGGESTION_RENDER_SERVICE",
    "android.permission.BIND_INPUT_METHOD",
    "android.permission.BIND_INTENT_FILTER_VERIFIER",
    "android.permission.BIND_JOB_SERVICE",
    "android.permission.BIND_KEYGUARD_APPWIDGET",
    "android.permission.BIND_MIDI_DEVICE_SERVICE",
    "android.permission.BIND_MUSIC_RECOGNITION_SERVICE",
    "android.permission.BIND_NETWORK_RECOMMENDATION_SERVICE",
    "android.permission.BIND_NFC_SERVICE",
    "android.permission.BIND_NOTIFICATION_ASSISTANT_SERVICE",
    "android.permission.BIND_NOTIFICATION_LISTENER_SERVICE",
    "android.permission.BIND_NOTIFICATION_RANKER_SERVICE",
    "android.permission.BIND_ON_DEVICE_INTELLIGENCE_SERVICE",
    "android.permission.BIND_ON_DEVICE_SANDBOXED_INFERENCE_SERVICE",
    "android.permission.BIND_PACKAGE_VERIFIER",
    "android.permission.BIND_PHONE_ACCOUNT_SUGGESTION_SERVICE",
    "android.permission.BIND_PRINT_RECOMMENDATION_SERVICE",
    "android.permission.BIND_PRINT_SERVICE",
    "android.permission.BIND_PRINT_SPOOLER_SERVICE",
    "android.permission.BIND_QUICK_ACCESS_WALLET_SERVICE",
    "android.permission.BIND_QUICK_SETTINGS_TILE",
    "android.permission.BIND_REMOTEVIEWS",
    "android.permission.BIND_REMOTE_DISPLAY",
    "android.permission.BIND_REMOTE_LOCKSCREEN_VALIDATION_SERVICE",
    "android.permission.BIND_RESOLVER_RANKER_SERVICE",
    "android.permission.BIND_RESUME_ON_REBOOT_SERVICE",
    "android.permission.BIND_ROTATION_RESOLVER_SERVICE",
    "android.permission.BIND_ROUTE_PROVIDER",
    "android.permission.BIND_RUNTIME_PERMISSION_PRESENTER_SERVICE",
    "android.permission.BIND_SATELLITE_GATEWAY_SERVICE",
    "android.permission.BIND_SATELLITE_SERVICE",
    "android.permission.BIND_SCREENING_SERVICE",
    "android.permission.BIND_SELECTION_TOOLBAR_RENDER_SERVICE",
    "android.permission.BIND_SETTINGS_SUGGESTIONS_SERVICE",
    "android.permission.BIND_SOUND_TRIGGER_DETECTION_SERVICE",
    "android.permission.BIND_TELECOM_CONNECTION_SERVICE",
    "android.permission.BIND_TELEPHONY_DATA_SERVICE",
    "android.permission.BIND_TELEPHONY_NETWORK_SERVICE",
    "android.permission.BIND_TEXTCLASSIFIER_SERVICE",
    "android.permission.BIND_TEXT_SERVICE",
    "android.permission.BIND_TIME_ZONE_PROVIDER_SERVICE",
    "android.permission.BIND_TRACE_REPORT_SERVICE",
    "android.permission.BIND_TRANSLATION_SERVICE",
    "android.permission.BIND_TRUST_AGENT",
    "android.permission.BIND_TV_AD_SERVICE",
    "android.permission.BIND_TV_INPUT",
    "android.permission.BIND_TV_INTERACTIVE_APP",
    "android.permission.BIND_TV_REMOTE_SERVICE",
    "android.permission.BIND_VISUAL_QUERY_DETECTION_SERVICE",
    "android.permission.BIND_VISUAL_VOICEMAIL_SERVICE",
    "android.permission.BIND_VOICE_INTERACTION",
    "android.permission.BIND_VPN_SERVICE",
    "android.permission.BIND_VR_LISTENER_SERVICE",
    "android.permission.BIND_WALLPAPER",
    "android.permission.BIND_WALLPAPER_EFFECTS_GENERATION_SERVICE",
    "android.permission.BIND_WEARABLE_SENSING_SERVICE",
    "android.permission.BLUETOOTH_MAP",
    "android.permission.BLUETOOTH_PRIVILEGED",
    "android.permission.BLUETOOTH_STACK",
    "android.permission.BRICK",
    "android.permission.BRIGHTNESS_SLIDER_USAGE",
    "android.permission.BROADCAST_CLOSE_SYSTEM_DIALOGS",
    "android.permission.BROADCAST_NETWORK_PRIVILEGED",
    "android.permission.BROADCAST_OPTION_INTERACTIVE",
    "android.permission.BROADCAST_PACKAGE_REMOVED",
    "android.permission.BROADCAST_SCORE_NETWORKS",
    "android.permission.BROADCAST_SMS",
    "android.permission.BROADCAST_WAP_PUSH",
    "android.permission.CACHE_CONTENT",
    "android.permission.CALL_AUDIO_INTERCEPTION",
    "android.permission.CALL_PRIVILEGED",
    "android.permission.CAMERA_DISABLE_TRANSMIT_LED",
    "android.permission.CAMERA_HEADLESS_SYSTEM_USER",
    "android.permission.CAMERA_INJECT_EXTERNAL_CAMERA",
    "android.permission.CAMERA_OPEN_CLOSE_LISTENER",
    "android.permission.CAMERA_PRIVACY_ALLOWLIST",
    "android.permission.CAMERA_SEND_SYSTEM_EVENTS",
    "android.permission.CAPTURE_AUDIO_HOTWORD",
    "android.permission.CAPTURE_AUDIO_OUTPUT",
    "android.permission.CAPTURE_BLACKOUT_CONTENT",
    "android.permission.CAPTURE_MEDIA_OUTPUT",
    "android.permission.CAPTURE_SECURE_VIDEO_OUTPUT",
    "android.permission.CAPTURE_TUNER_AUDIO_INPUT",
    "android.permission.CAPTURE_TV_INPUT",
    "android.permission.CAPTURE_VIDEO_OUTPUT",
    "android.permission.CAPTURE_VOICE_COMMUNICATION_OUTPUT",
    "android.permission.CARRIER_FILTER_SMS",
    "android.permission.CHANGE_ACCESSIBILITY_VOLUME",
    "android.permission.CHANGE_APP_IDLE_STATE",
    "android.permission.CHANGE_APP_LAUNCH_TIME_ESTIMATE",
    "android.permission.CHANGE_BACKGROUND_DATA_SETTING",
    "android.permission.CHANGE_COMPONENT_ENABLED_STATE",
    "android.permission.CHANGE_CONFIGURATION",
    "android.permission.CHANGE_DEVICE_IDLE_TEMP_WHITELIST",
    "android.permission.CHANGE_HDMI_CEC_ACTIVE_SOURCE",
    "android.permission.CHANGE_LOWPAN_STATE",
    "android.permission.CHANGE_OVERLAY_PACKAGES",
    "android.permission.CHECK_REMOTE_LOCKSCREEN",
    "android.permission.CLEAR_APP_CACHE",
    "android.permission.CLEAR_APP_GRANTED_URI_PERMISSIONS",
    "android.permission.CLEAR_APP_USER_DATA",
    "android.permission.CLEAR_FREEZE_PERIOD",
    "android.permission.COMPANION_APPROVE_WIFI_CONNECTIONS",
    "android.permission.CONFIGURE_DISPLAY_BRIGHTNESS",
    "android.permission.CONFIGURE_DISPLAY_COLOR_MODE",
    "android.permission.CONFIGURE_DISPLAY_COLOR_TRANSFORM",
    "android.permission.CONFIGURE_FACTORY_RESET_PROTECTION",
    "android.permission.CONFIGURE_INTERACT_ACROSS_PROFILES",
    "android.permission.CONFIGURE_WIFI_DISPLAY",
    "android.permission.CONFIRM_FULL_BACKUP",
    "android.permission.CONNECTIVITY_INTERNAL",
    "android.permission.CONNECTIVITY_USE_RESTRICTED_NETWORKS",
    "android.permission.CONTROL_ALWAYS_ON_VPN",
    "android.permission.CONTROL_AUTOMOTIVE_GNSS",
    "android.permission.CONTROL_DEVICE_LIGHTS",
    "android.permission.CONTROL_DEVICE_STATE",
    "android.permission.CONTROL_DISPLAY_BRIGHTNESS",
    "android.permission.CONTROL_DISPLAY_COLOR_TRANSFORMS",
    "android.permission.CONTROL_DISPLAY_SATURATION",
    "android.permission.CONTROL_INCALL_EXPERIENCE",
    "android.permission.CONTROL_KEYGUARD",
    "android.permission.CONTROL_KEYGUARD_SECURE_NOTIFICATIONS",
    "android.permission.CONTROL_LOCATION_UPDATES",
    "android.permission.CONTROL_OEM_PAID_NETWORK_PREFERENCE",
    "android.permission.CONTROL_REMOTE_APP_TRANSITION_ANIMATIONS",
    "android.permission.CONTROL_UI_TRACING",
    "android.permission.CONTROL_VPN",
    "android.permission.CONTROL_WIFI_DISPLAY",
    "android.permission.COPY_PROTECTED_DATA",
    "android.permission.CREATE_USERS",
    "android.permission.CRYPT_KEEPER",
    "android.permission.DELETE_CACHE_FILES",
    "android.permission.DELETE_PACKAGES",
    "android.permission.DELETE_STAGED_HEALTH_CONNECT_REMOTE_DATA",
    "android.permission.DEVICE_POWER",
    "android.permission.DIAGNOSTIC",
    "android.permission.DISABLE_HIDDEN_API_CHECKS",
    "android.permission.DISABLE_INPUT_DEVICE",
    "android.permission.DISABLE_SYSTEM_SOUND_EFFECTS",
    "android.permission.DISPATCH_NFC_MESSAGE",
    "android.permission.DISPATCH_PROVISIONING_MESSAGE",
    "android.permission.DOMAIN_VERIFICATION_AGENT",
    "android.permission.DUMP",
    "android.permission.DVB_DEVICE",
    "android.permission.EMERGENCY_INSTALL_PACKAGES",
    "android.permission.ENABLE_TEST_HARNESS_MODE",
    "android.permission.ENTER_CAR_MODE_PRIORITIZED",
    "android.permission.EXEMPT_FROM_AUDIO_RECORD_RESTRICTIONS",
    "android.permission.FACTORY_TEST",
    "android.permission.FILTER_EVENTS",
    "android.permission.FORCE_BACK",
    "android.permission.FORCE_DEVICE_POLICY_MANAGER_LOGS",
    "android.permission.FORCE_PERSISTABLE_URI_PERMISSIONS",
    "android.permission.FORCE_STOP_PACKAGES",
    "android.permission.FOTA_UPDATE",
    "android.permission.FRAME_STATS",
    "android.permission.FREEZE_SCREEN",
    "android.permission.GET_ACCOUNTS_PRIVILEGED",
    "android.permission.GET_ANY_PROVIDER_TYPE",
    "android.permission.GET_APP_GRANTED_URI_PERMISSIONS",
    "android.permission.GET_APP_METADATA",
    "android.permission.GET_APP_OPS_STATS",
    "android.permission.GET_BACKGROUND_INSTALLED_PACKAGES",
    "android.permission.GET_BINDING_UID_IMPORTANCE",
    "android.permission.GET_DETAILED_TASKS",
    "android.permission.GET_INTENT_SENDER_INTENT",
    "android.permission.GET_PACKAGE_IMPORTANCE",
    "android.permission.GET_PASSWORD",
    "android.permission.GET_PEOPLE_TILE_PREVIEW",
    "android.permission.GET_PROCESS_STATE_AND_OOM_SCORE",
    "android.permission.GET_RUNTIME_PERMISSIONS",
    "android.permission.GET_TOP_ACTIVITY_INFO",
    "android.permission.GLOBAL_SEARCH",
    "android.permission.GLOBAL_SEARCH_CONTROL",
    "android.permission.GRANT_PROFILE_OWNER_DEVICE_IDS_ACCESS",
    "android.permission.GRANT_REVOKE_PERMISSIONS",
    "android.permission.GRANT_RUNTIME_PERMISSIONS",
    "android.permission.GRANT_RUNTIME_PERMISSIONS_TO_TELEPHONY_DEFAULTS",
    "android.permission.HANDLE_CAR_MODE_CHANGES",
    "android.permission.HANDLE_QUERY_PACKAGE_RESTART",
    "android.permission.HARDWARE_TEST",
    "android.permission.HDMI_CEC",
    "android.permission.HIDE_NON_SYSTEM_OVERLAY_WINDOWS",
    "android.permission.INJECT_EVENTS",
    "android.permission.INPUT_CONSUMER",
    "android.permission.INSTALL_DPC_PACKAGES",
    "android.permission.INSTALL_DYNAMIC_SYSTEM",
    "android.permission.INSTALL_GRANT_RUNTIME_PERMISSIONS",
    "android.permission.INSTALL_LOCATION_PROVIDER",
    "android.permission.INSTALL_LOCATION_TIME_ZONE_PROVIDER_SERVICE",
    "android.permission.INSTALL_PACKAGES",
    "android.permission.INSTALL_PACKAGE_UPDATES",
    "android.permission.INSTALL_SELF_UPDATES",
    "android.permission.INSTALL_TEST_ONLY_PACKAGE",
    "android.permission.INTENT_FILTER_VERIFICATION_AGENT",
    "android.permission.INTERACT_ACROSS_PROFILES",
    "android.permission.INTERACT_ACROSS_USERS",
    "android.permission.INTERACT_ACROSS_USERS_FULL",
    "android.permission.INTERNAL_DELETE_CACHE_FILES",
    "android.permission.INTERNAL_SYSTEM_WINDOW",
    "android.permission.INVOKE_CARRIER_SETUP",
    "android.permission.KEEP_UNINSTALLED_PACKAGES",
    "android.permission.KEYPHRASE_ENROLLMENT_APPLICATION",
    "android.permission.KILL_ALL_BACKGROUND_PROCESSES",
    "android.permission.KILL_UID",
    "android.permission.LAUNCH_CREDENTIAL_SELECTOR",
    "android.permission.LAUNCH_DEVICE_MANAGER_SETUP",
    "android.permission.LAUNCH_MULTI_PANE_SETTINGS_DEEP_LINK",
    "android.permission.LAUNCH_PERMISSION_SETTINGS",
    "android.permission.LAUNCH_TRUST_AGENT_SETTINGS",
    "android.permission.LISTEN_ALWAYS_REPORTED_SIGNAL_STRENGTH",
    "android.permission.LIST_ENABLED_CREDENTIAL_PROVIDERS",
    "android.permission.LOCAL_MAC_ADDRESS",
    "android.permission.LOCATION_BYPASS",
    "android.permission.LOCATION_HARDWARE",
    "android.permission.LOCK_DEVICE",
    "android.permission.LOG_COMPAT_CHANGE",
    "android.permission.LOG_FOREGROUND_RESOURCE_USE",
    "android.permission.LOOP_RADIO",
    "android.permission.MAGNIFY_DISPLAY",
    "android.permission.MAKE_UID_VISIBLE",
    "android.permission.MANAGE_ACCESSIBILITY",
    "android.permission.MANAGE_ACTIVITY_STACKS",
    "android.permission.MANAGE_ACTIVITY_TASKS",
    "android.permission.MANAGE_APPOPS",
    "android.permission.MANAGE_APP_HIBERNATION",
    "android.permission.MANAGE_APP_OPS_MODES",
    "android.permission.MANAGE_APP_OPS_RESTRICTIONS",
    "android.permission.MANAGE_APP_PREDICTIONS",
    "android.permission.MANAGE_APP_TOKENS",
    "android.permission.MANAGE_AUDIO_POLICY",
    "android.permission.MANAGE_AUTO_FILL",
    "android.permission.MANAGE_BIND_INSTANT_SERVICE",
    "android.permission.MANAGE_BIOMETRIC",
    "android.permission.MANAGE_BIOMETRIC_DIALOG",
    "android.permission.MANAGE_BLUETOOTH_WHEN_PERMISSION_REVIEW_REQUIRED",
    "android.permission.MANAGE_BLUETOOTH_WHEN_WIRELESS_CONSENT_REQUIRED",
    "android.permission.MANAGE_CAMERA",
    "android.permission.MANAGE_CARRIER_OEM_UNLOCK_STATE",
    "android.permission.MANAGE_CA_CERTIFICATES",
    "android.permission.MANAGE_CLIPBOARD_ACCESS_NOTIFICATION",
    "android.permission.MANAGE_CLOUDSEARCH",
    "android.permission.MANAGE_COMPANION_DEVICES",
    "android.permission.MANAGE_CONTENT_CAPTURE",
    "android.permission.MANAGE_CONTENT_SUGGESTIONS",
    "android.permission.MANAGE_CRATES",
    "android.permission.MANAGE_CREDENTIAL_MANAGEMENT_APP",
    "android.permission.MANAGE_DEBUGGING",
    "android.permission.MANAGE_DEFAULT_APPLICATIONS",
    "android.permission.MANAGE_DEVICE_ADMINS",
    "android.permission.MANAGE_DISPLAYS",
    "android.permission.MANAGE_DOCUMENTS",
    "android.permission.MANAGE_DYNAMIC_SYSTEM",
    "android.permission.MANAGE_ENHANCED_CONFIRMATION_STATES",
    "android.permission.MANAGE_ETHERNET_NETWORKS",
    "android.permission.MANAGE_FACE",
    "android.permission.MANAGE_FACTORY_RESET_PROTECTION",
    "android.permission.MANAGE_FINGERPRINT",
    "android.permission.MANAGE_GAME_ACTIVITY",
    "android.permission.MANAGE_GAME_MODE",
    "android.permission.MANAGE_LOWPAN_INTERFACES",
    "android.permission.MANAGE_LOW_POWER_STANDBY",
    "android.permission.MANAGE_MEDIA_PROJECTION",
    "android.permission.MANAGE_MUSIC_RECOGNITION",
    "android.permission.MANAGE_NETWORK_POLICY",
    "android.permission.MANAGE_NOTIFICATIONS",
    "android.permission.MANAGE_NOTIFICATION_LISTENERS",
    "android.permission.MANAGE_ONE_TIME_PERMISSION_SESSIONS",
    "android.permission.MANAGE_PROFILE_AND_DEVICE_OWNERS",
    "android.permission.MANAGE_REMOTE_AUTH",
    "android.permission.MANAGE_ROLE_HOLDERS",
    "android.permission.MANAGE_ROLLBACKS",
    "android.permission.MANAGE_ROTATION_RESOLVER",
    "android.permission.MANAGE_SCOPED_ACCESS_DIRECTORY_PERMISSIONS",
    "android.permission.MANAGE_SEARCH_UI",
    "android.permission.MANAGE_SENSORS",
    "android.permission.MANAGE_SENSOR_PRIVACY",
    "android.permission.MANAGE_SLICE_PERMISSIONS",
    "android.permission.MANAGE_SMARTSPACE",
    "android.permission.MANAGE_SOUND_TRIGGER",
    "android.permission.MANAGE_SPEECH_RECOGNITION",
    "android.permission.MANAGE_SUBSCRIPTION_PLANS",
    "android.permission.MANAGE_SUBSCRIPTION_USER_ASSOCIATION",
    "android.permission.MANAGE_TEST_NETWORKS",
    "android.permission.MANAGE_TIME_AND_ZONE_DETECTION",
    "android.permission.MANAGE_TOAST_RATE_LIMITING",
    "android.permission.MANAGE_UI_TRANSLATION",
    "android.permission.MANAGE_USB",
    "android.permission.MANAGE_USERS",
    "android.permission.MANAGE_USER_OEM_UNLOCK_STATE",
    "android.permission.MANAGE_VOICE_KEYPHRASES",
    "android.permission.MANAGE_WALLPAPER_EFFECTS_GENERATION",
    "android.permission.MANAGE_WEAK_ESCROW_TOKEN",
    "android.permission.MANAGE_WEARABLE_SENSING_SERVICE",
    "android.permission.MANAGE_WIFI_COUNTRY_CODE",
    "android.permission.MANAGE_WIFI_INTERFACES",
    "android.permission.MANAGE_WIFI_NETWORK_SELECTION",
    "android.permission.MANAGE_WIFI_WHEN_PERMISSION_REVIEW_REQUIRED",
    "android.permission.MANAGE_WIFI_WHEN_WIRELESS_CONSENT_REQUIRED",
    "android.permission.MARK_DEVICE_ORGANIZATION_OWNED",
    "android.permission.MARK_NETWORK_SOCKET",
    "android.permission.MASTER_CLEAR",
    "android.permission.MEDIA_CONTENT_CONTROL",
    "android.permission.MEDIA_RESOURCE_OVERRIDE_PID",
    "android.permission.MIGRATE_HEALTH_CONNECT_DATA",
    "android.permission.MODIFY_ACCESSIBILITY_DATA",
    "android.permission.MODIFY_APPWIDGET_BIND_PERMISSIONS",
    "android.permission.MODIFY_AUDIO_ROUTING",
    "android.permission.MODIFY_AUDIO_SETTINGS_PRIVILEGED",
    "android.permission.MODIFY_CELL_BROADCASTS",
    "android.permission.MODIFY_DAY_NIGHT_MODE",
    "android.permission.MODIFY_DEFAULT_AUDIO_EFFECTS",
    "android.permission.MODIFY_HDR_CONVERSION_MODE",
    "android.permission.MODIFY_NETWORK_ACCOUNTING",
    "android.permission.MODIFY_PARENTAL_CONTROLS",
    "android.permission.MODIFY_PHONE_STATE",
    "android.permission.MODIFY_QUIET_MODE",
    "android.permission.MODIFY_REFRESH_RATE_SWITCHING_TYPE",
    "android.permission.MODIFY_SETTINGS_OVERRIDEABLE_BY_RESTORE",
    "android.permission.MODIFY_THEME_OVERLAY",
    "android.permission.MODIFY_TOUCH_MODE_STATE",
    "android.permission.MODIFY_USER_PREFERRED_DISPLAY_MODE",
    "android.permission.MONITOR_DEFAULT_SMS_PACKAGE",
    "android.permission.MONITOR_DEVICE_CONFIG_ACCESS",
    "android.permission.MONITOR_INPUT",
    "android.permission.MONITOR_KEYBOARD_BACKLIGHT",
    "android.permission.MONITOR_STICKY_MODIFIER_STATE",
    "android.permission.MOUNT_FORMAT_FILESYSTEMS",
    "android.permission.MOUNT_UNMOUNT_FILESYSTEMS",
    "android.permission.MOVE_PACKAGE",
    "android.permission.NETWORK_AIRPLANE_MODE",
    "android.permission.NETWORK_BYPASS_PRIVATE_DNS",
    "android.permission.NETWORK_CARRIER_PROVISIONING",
    "android.permission.NETWORK_FACTORY",
    "android.permission.NETWORK_MANAGED_PROVISIONING",
    "android.permission.NETWORK_SCAN",
    "android.permission.NETWORK_SETTINGS",
    "android.permission.NETWORK_SETUP_WIZARD",
    "android.permission.NETWORK_SIGNAL_STRENGTH_WAKEUP",
    "android.permission.NETWORK_STACK",
    "android.permission.NETWORK_STATS_PROVIDER",
    "android.permission.NET_ADMIN",
    "android.permission.NET_TUNNELING",
    "android.permission.NFC_HANDOVER_STATUS",
    "android.permission.NFC_SET_CONTROLLER_ALWAYS_ON",
    "android.permission.NOTIFICATION_DURING_SETUP",
    "android.permission.NOTIFY_PENDING_SYSTEM_UPDATE",
    "android.permission.NOTIFY_TV_INPUTS",
    "android.permission.OBSERVE_APP_USAGE",
    "android.permission.OBSERVE_GRANT_REVOKE_PERMISSIONS",
    "android.permission.OBSERVE_NETWORK_POLICY",
    "android.permission.OBSERVE_ROLE_HOLDERS",
    "android.permission.OEM_UNLOCK_STATE",
    "android.permission.OPEN_ACCESSIBILITY_DETAILS_SETTINGS",
    "android.permission.OPEN_APPLICATION_DETAILS_OPEN_BY_DEFAULT_PAGE",
    "android.permission.OPEN_APP_OPEN_BY_DEFAULT_SETTINGS",
    "android.permission.OVERRIDE_COMPAT_CHANGE_CONFIG",
    "android.permission.OVERRIDE_COMPAT_CHANGE_CONFIG_ON_RELEASE_BUILD",
    "android.permission.OVERRIDE_DISPLAY_MODE_REQUESTS",
    "android.permission.OVERRIDE_SYSTEM_KEY_BEHAVIOR_IN_FOCUSED_WINDOW",
    "android.permission.OVERRIDE_WIFI_CONFIG",
    "android.permission.PACKAGE_ROLLBACK_AGENT",
    "android.permission.PACKAGE_USAGE_STATS",
    "android.permission.PACKAGE_VERIFICATION_AGENT",
    "android.permission.PACKET_KEEPALIVE_OFFLOAD",
    "android.permission.PEEK_DROPBOX_DATA",
    "android.permission.PEERS_MAC_ADDRESS",
    "android.permission.PERFORM_CDMA_PROVISIONING",
    "android.permission.PERFORM_SIM_ACTIVATION",
    "android.permission.POWER_SAVER",
    "android.permission.PREPARE_FACTORY_RESET",
    "android.permission.PROVIDE_DEFAULT_ENABLED_CREDENTIAL_SERVICE",
    "android.permission.PROVIDE_REMOTE_CREDENTIALS",
    "android.permission.PROVIDE_RESOLVER_RANKER_SERVICE",
    "android.permission.PROVIDE_TRUST_AGENT",
    "android.permission.PROVISION_DEMO_DEVICE",
    "android.permission.QUARANTINE_APPS",
    "android.permission.QUERY_ADMIN_POLICY",
    "android.permission.QUERY_AUDIO_STATE",
    "android.permission.QUERY_CLONED_APPS",
    "android.permission.QUERY_DO_NOT_ASK_CREDENTIALS_ON_BOOT",
    "android.permission.QUERY_TIME_ZONE_RULES",
    "android.permission.QUERY_USERS",
    "android.permission.RADIO_SCAN_WITHOUT_LOCATION",
    "android.permission.READ_ACTIVE_EMERGENCY_SESSION",
    "android.permission.READ_APP_SPECIFIC_LOCALES",
    "android.permission.READ_BLOCKED_NUMBERS",
    "android.permission.READ_CARRIER_APP_INFO",
    "android.permission.READ_CLIPBOARD_IN_BACKGROUND",
    "android.permission.READ_COMPAT_CHANGE_CONFIG",
    "android.permission.READ_CONTENT_RATING_SYSTEMS",
    "android.permission.READ_DEVICE_CONFIG",
    "android.permission.READ_DREAM_STATE",
    "android.permission.READ_DREAM_SUPPRESSION",
    "android.permission.READ_DROPBOX_DATA",
    "android.permission.READ_FRAME_BUFFER",
    "android.permission.READ_INPUT_STATE",
    "android.permission.READ_INSTALLED_SESSION_PATHS",
    "android.permission.READ_LOGS",
    "android.permission.READ_LOWPAN_CREDENTIAL",
    "android.permission.READ_NEARBY_STREAMING_POLICY",
    "android.permission.READ_NETWORK_USAGE_HISTORY",
    "android.permission.READ_OEM_UNLOCK_STATE",
    "android.permission.READ_PEOPLE_DATA",
    "android.permission.READ_PRECISE_PHONE_STATE",
    "android.permission.READ_PRINT_SERVICES",
    "android.permission.READ_PRINT_SERVICE_RECOMMENDATIONS",
    "android.permission.READ_PRIVILEGED_PHONE_STATE",
    "android.permission.READ_PROJECTION_STATE",
    "android.permission.READ_RESTRICTED_STATS",
    "android.permission.READ_RUNTIME_PROFILES",
    "android.permission.READ_SAFETY_CENTER_STATUS",
    "android.permission.READ_SEARCH_INDEXABLES",
    "android.permission.READ_SYSTEM_GRAMMATICAL_GENDER",
    "android.permission.READ_SYSTEM_UPDATE_INFO",
    "android.permission.READ_WALLPAPER_INTERNAL",
    "android.permission.READ_WIFI_CREDENTIAL",
    "android.permission.READ_WRITE_SYNC_DISABLED_MODE_CONFIG",
    "android.permission.REAL_GET_TASKS",
    "android.permission.REBOOT",
    "android.permission.RECEIVE_BLUETOOTH_MAP",
    "android.permission.RECEIVE_DATA_ACTIVITY_CHANGE",
    "android.permission.RECEIVE_DEVICE_CUSTOMIZATION_READY",
    "android.permission.RECEIVE_EMERGENCY_BROADCAST",
    "android.permission.RECEIVE_MEDIA_RESOURCE_USAGE",
    "android.permission.RECEIVE_SENSITIVE_NOTIFICATIONS",
    "android.permission.RECEIVE_STK_COMMANDS",
    "android.permission.RECEIVE_WIFI_CREDENTIAL_CHANGE",
    "android.permission.RECORD_SENSITIVE_CONTENT",
    "android.permission.RECOVERY",
    "android.permission.RECOVER_KEYSTORE",
    "android.permission.REGISTER_CALL_PROVIDER",
    "android.permission.REGISTER_CONNECTION_MANAGER",
    "android.permission.REGISTER_MEDIA_RESOURCE_OBSERVER",
    "android.permission.REGISTER_NSD_OFFLOAD_ENGINE",
    "android.permission.REGISTER_SIM_SUBSCRIPTION",
    "android.permission.REGISTER_STATS_PULL_ATOM",
    "android.permission.REGISTER_WINDOW_MANAGER_LISTENERS",
    "android.permission.REMAP_MODIFIER_KEYS",
    "android.permission.REMOTE_AUDIO_PLAYBACK",
    "android.permission.REMOTE_DISPLAY_PROVIDER",
    "android.permission.REMOVE_DRM_CERTIFICATES",
    "android.permission.REMOVE_TASKS",
    "android.permission.RENOUNCE_PERMISSIONS",
    "android.permission.REPORT_USAGE_STATS",
    "android.permission.REQUEST_COMPANION_PROFILE_APP_STREAMING",
    "android.permission.REQUEST_COMPANION_PROFILE_COMPUTER",
    "android.permission.REQUEST_COMPANION_PROFILE_NEARBY_DEVICE_STREAMING",
    "android.permission.REQUEST_COMPANION_SELF_MANAGED",
    "android.permission.REQUEST_INCIDENT_REPORT_APPROVAL",
    "android.permission.REQUEST_NETWORK_SCORES",
    "android.permission.REQUEST_NOTIFICATION_ASSISTANT_SERVICE",
    "android.permission.REQUEST_OBSERVE_DEVICE_UUID_PRESENCE",
    "android.permission.REQUEST_UNIQUE_ID_ATTESTATION",
    "android.permission.RESET_APP_ERRORS",
    "android.permission.RESET_FACE_LOCKOUT",
    "android.permission.RESET_FINGERPRINT_LOCKOUT",
    "android.permission.RESET_PASSWORD",
    "android.permission.RESET_SHORTCUT_MANAGER_THROTTLING",
    "android.permission.RESTART_WIFI_SUBSYSTEM",
    "android.permission.RESTORE_RUNTIME_PERMISSIONS",
    "android.permission.RESTRICTED_VR_ACCESS",
    "android.permission.RESTRICT_DISPLAY_MODES",
    "android.permission.RETRIEVE_WINDOW_CONTENT",
    "android.permission.RETRIEVE_WINDOW_INFO",
    "android.permission.RETRIEVE_WINDOW_TOKEN",
    "android.permission.REVIEW_ACCESSIBILITY_SERVICES",
    "android.permission.REVOKE_POST_NOTIFICATIONS_WITHOUT_KILL",
    "android.permission.REVOKE_RUNTIME_PERMISSIONS",
    "android.permission.ROTATE_SURFACE_FLINGER",
    "android.permission.RUN_IN_BACKGROUND",
    "android.permission.SATELLITE_COMMUNICATION",
    "android.permission.SCHEDULE_PRIORITIZED_ALARM",
    "android.permission.SCORE_NETWORKS",
    "android.permission.SCREEN_TIMEOUT_OVERRIDE",
    "android.permission.SECURE_ELEMENT_PRIVILEGED_OPERATION",
    "android.permission.SEND_CATEGORY_CAR_NOTIFICATIONS",
    "android.permission.SEND_DEVICE_CUSTOMIZATION_READY",
    "android.permission.SEND_EMBMS_INTENTS",
    "android.permission.SEND_RESPOND_VIA_MESSAGE",
    "android.permission.SEND_SAFETY_CENTER_UPDATE",
    "android.permission.SEND_SHOW_SUSPENDED_APP_DETAILS",
    "android.permission.SEND_SMS_NO_CONFIRMATION",
    "android.permission.SERIAL_PORT",
    "android.permission.SETUP_FSVERITY",
    "android.permission.SET_ACTIVITY_WATCHER",
    "android.permission.SET_ALWAYS_FINISH",
    "android.permission.SET_AND_VERIFY_LOCKSCREEN_CREDENTIALS",
    "android.permission.SET_ANIMATION_SCALE",
    "android.permission.SET_APP_SPECIFIC_LOCALECONFIG",
    "android.permission.SET_BIOMETRIC_DIALOG_ADVANCED",
    "android.permission.SET_CLIP_SOURCE",
    "android.permission.SET_DEBUG_APP",
    "android.permission.SET_DISPLAY_OFFSET",
    "android.permission.SET_GAME_SERVICE",
    "android.permission.SET_HARMFUL_APP_WARNINGS",
    "android.permission.SET_INITIAL_LOCK",
    "android.permission.SET_INPUT_CALIBRATION",
    "android.permission.SET_KEYBOARD_LAYOUT",
    "android.permission.SET_LOW_POWER_STANDBY_PORTS",
    "android.permission.SET_MEDIA_KEY_LISTENER",
    "android.permission.SET_ORIENTATION",
    "android.permission.SET_POINTER_SPEED",
    "android.permission.SET_PREFERRED_APPLICATIONS",
    "android.permission.SET_PROCESS_FOREGROUND",
    "android.permission.SET_PROCESS_LIMIT",
    "android.permission.SET_SCREEN_COMPATIBILITY",
    "android.permission.SET_SYSTEM_AUDIO_CAPTION",
    "android.permission.SET_THEME_OVERLAY_CONTROLLER_READY",
    "android.permission.SET_TIME",
    "android.permission.SET_TIME_ZONE",
    "android.permission.SET_UNRESTRICTED_GESTURE_EXCLUSION",
    "android.permission.SET_UNRESTRICTED_KEEP_CLEAR_AREAS",
    "android.permission.SET_VOLUME_KEY_LONG_PRESS_LISTENER",
    "android.permission.SET_WALLPAPER_COMPONENT",
    "android.permission.SET_WALLPAPER_DIM_AMOUNT",
    "android.permission.SHOW_CUSTOMIZED_RESOLVER",
    "android.permission.SHOW_KEYGUARD_MESSAGE",
    "android.permission.SHUTDOWN",
    "android.permission.SIGNAL_PERSISTENT_PROCESSES",
    "android.permission.SIGNAL_REBOOT_READINESS",
    "android.permission.SOUNDTRIGGER_DELEGATE_IDENTITY",
    "android.permission.SOUND_TRIGGER_RUN_IN_BATTERY_SAVER",
    "android.permission.STAGE_HEALTH_CONNECT_REMOTE_DATA",
    "android.permission.START_ACTIVITIES_FROM_BACKGROUND",
    "android.permission.START_ACTIVITIES_FROM_SDK_SANDBOX",
    "android.permission.START_ACTIVITY_AS_CALLER",
    "android.permission.START_ANY_ACTIVITY",
    "android.permission.START_CROSS_PROFILE_ACTIVITIES",
    "android.permission.START_FOREGROUND_SERVICES_FROM_BACKGROUND",
    "android.permission.START_REVIEW_PERMISSION_DECISIONS",
    "android.permission.START_TASKS_FROM_RECENTS",
    "android.permission.START_VIEW_APP_FEATURES",
    "android.permission.START_VIEW_PERMISSION_USAGE",
    "android.permission.STATSCOMPANION",
    "android.permission.STATUS_BAR",
    "android.permission.STATUS_BAR_SERVICE",
    "android.permission.STOP_APP_SWITCHES",
    "android.permission.STORAGE_INTERNAL",
    "android.permission.SUBSCRIBE_TO_KEYGUARD_LOCKED_STATE",
    "android.permission.SUBSTITUTE_NOTIFICATION_APP_NAME",
    "android.permission.SUBSTITUTE_SHARE_TARGET_APP_NAME_AND_ICON",
    "android.permission.SUGGEST_EXTERNAL_TIME",
    "android.permission.SUGGEST_MANUAL_TIME_AND_ZONE",
    "android.permission.SUGGEST_TELEPHONY_TIME_AND_ZONE",
    "android.permission.SUPPRESS_CLIPBOARD_ACCESS_NOTIFICATION",
    "android.permission.SUSPEND_APPS",
    "android.permission.SYNC_FLAGS",
    "android.permission.SYSTEM_APPLICATION_OVERLAY",
    "android.permission.SYSTEM_CAMERA",
    "android.permission.TABLET_MODE",
    "android.permission.TEMPORARY_ENABLE_ACCESSIBILITY",
    "android.permission.TEST_BIOMETRIC",
    "android.permission.TEST_BLACKLISTED_PASSWORD",
    "android.permission.TEST_INPUT_METHOD",
    "android.permission.TEST_MANAGE_ROLLBACKS",
    "android.permission.TETHER_PRIVILEGED",
    "android.permission.THREAD_NETWORK_PRIVILEGED",
    "android.permission.TIS_EXTENSION_INTERFACE",
    "android.permission.TOGGLE_AUTOMOTIVE_PROJECTION",
    "android.permission.TRIGGER_LOST_MODE",
    "android.permission.TRIGGER_SHELL_BUGREPORT",
    "android.permission.TRIGGER_SHELL_PROFCOLLECT_UPLOAD",
    "android.permission.TRIGGER_TIME_ZONE_RULES_CHECK",
    "android.permission.TRUST_LISTENER",
    "android.permission.TUNER_RESOURCE_ACCESS",
    "android.permission.TV_INPUT_HARDWARE",
    "android.permission.TV_VIRTUAL_REMOTE_CONTROLLER",
    "android.permission.UNLIMITED_SHORTCUTS_API_CALLS",
    "android.permission.UNLIMITED_TOASTS",
    "android.permission.UPDATE_APP_OPS_STATS",
    "android.permission.UPDATE_CONFIG",
    "android.permission.UPDATE_DEVICE_MANAGEMENT_RESOURCES",
    "android.permission.UPDATE_DEVICE_STATS",
    "android.permission.UPDATE_DOMAIN_VERIFICATION_USER_SELECTION",
    "android.permission.UPDATE_FONTS",
    "android.permission.UPDATE_LOCK",
    "android.permission.UPDATE_LOCK_TASK_PACKAGES",
    "android.permission.UPDATE_TIME_ZONE_RULES",
    "android.permission.UPGRADE_RUNTIME_PERMISSIONS",
    "android.permission.USER_ACTIVITY",
    "android.permission.USE_ATTESTATION_VERIFICATION_SERVICE",
    "android.permission.USE_BIOMETRIC_INTERNAL",
    "android.permission.USE_COLORIZED_NOTIFICATIONS",
    "android.permission.USE_COMPANION_TRANSPORTS",
    "android.permission.USE_DATA_IN_BACKGROUND",
    "android.permission.USE_ON_DEVICE_INTELLIGENCE",
    "android.permission.USE_REMOTE_AUTH",
    "android.permission.USE_RESERVED_DISK",
    "android.permission.UWB_PRIVILEGED",
    "android.permission.VERIFY_ATTESTATION",
    "android.permission.VIBRATE_ALWAYS_ON",
    "android.permission.VIBRATE_SYSTEM_CONSTANTS",
    "android.permission.VIEW_INSTANT_APPS",
    "android.permission.VIRTUAL_INPUT_DEVICE",
    "android.permission.WAKEUP_SURFACE_FLINGER",
    "android.permission.WATCH_APPOPS",
    "android.permission.WHITELIST_AUTO_REVOKE_PERMISSIONS",
    "android.permission.WHITELIST_RESTRICTED_PERMISSIONS",
    "android.permission.WIFI_ACCESS_COEX_UNSAFE_CHANNELS",
    "android.permission.WIFI_SET_DEVICE_MOBILITY_STATE",
    "android.permission.WIFI_UPDATE_COEX_UNSAFE_CHANNELS",
    "android.permission.WIFI_UPDATE_USABILITY_STATS_SCORE",
    "android.permission.WRITE_ALLOWLISTED_DEVICE_CONFIG",
    "android.permission.WRITE_APN_SETTINGS",
    "android.permission.WRITE_BLOCKED_NUMBERS",
    "android.permission.WRITE_DEVICE_CONFIG",
    "android.permission.WRITE_DREAM_STATE",
    "android.permission.WRITE_EMBEDDED_SUBSCRIPTIONS",
    "android.permission.WRITE_FLAGS",
    "android.permission.WRITE_GSERVICES",
    "android.permission.WRITE_MEDIA_STORAGE",
    "android.permission.WRITE_OBB",
    "android.permission.WRITE_SECURE_SETTINGS",
    "android.permission.WRITE_SECURITY_LOG",
    "android.permission.WRITE_SETTINGS_HOMEPAGE_DATA",
    "android.permission.WRITE_VERIFICATION_STATE_E2EE_CONTACT_KEYS",
    "com.android.permission.BIND_EUICC_SERVICE",
    "com.android.permission.INSTALL_EXISTING_PACKAGES",
    "com.android.permission.USE_INSTALLER_V2",
    "com.android.permission.USE_SYSTEM_DATA_LOADERS",
    "com.android.permission.WRITE_EMBEDDED_SUBSCRIPTIONS",
    "com.android.voicemail.permission.READ_VOICEMAIL",
    "com.android.voicemail.permission.WRITE_VOICEMAIL",
];

/// The permissions of the SDK: the string constants of `android.Manifest.permission`, which lint
/// reads from the `android.jar` the project compiles against. These are the ones of API 37
/// (`platforms/android-37.2`); every level so far has only added to the list. Sorted.
static PLATFORM_PERMISSIONS: &[&str] = &[
    "android.permission.ACCEPT_HANDOVER",
    "android.permission.ACCESS_BACKGROUND_LOCATION",
    "android.permission.ACCESS_BIOMETRIC_SENSOR_STRENGTHS",
    "android.permission.ACCESS_BLOBS_ACROSS_USERS",
    "android.permission.ACCESS_CHECKIN_PROPERTIES",
    "android.permission.ACCESS_COARSE_LOCATION",
    "android.permission.ACCESS_FINE_LOCATION",
    "android.permission.ACCESS_HID",
    "android.permission.ACCESS_HIDDEN_PROFILES",
    "android.permission.ACCESS_LAUNCHER_DATA",
    "android.permission.ACCESS_LOCAL_NETWORK",
    "android.permission.ACCESS_LOCATION_EXTRA_COMMANDS",
    "android.permission.ACCESS_MEDIA_LOCATION",
    "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.ACCESS_NOTIFICATION_POLICY",
    "android.permission.ACCESS_WIFI_STATE",
    "android.permission.ACCOUNT_MANAGER",
    "android.permission.ACTIVITY_RECOGNITION",
    "android.permission.ANSWER_PHONE_CALLS",
    "android.permission.APPLY_PICTURE_PROFILE",
    "android.permission.BATTERY_STATS",
    "android.permission.BIND_ACCESSIBILITY_SERVICE",
    "android.permission.BIND_ALTERNATIVE_MESSAGE_TRANSPORT_SERVICE",
    "android.permission.BIND_APPWIDGET",
    "android.permission.BIND_APP_FUNCTION_SERVICE",
    "android.permission.BIND_AUTOFILL_SERVICE",
    "android.permission.BIND_CALL_REDIRECTION_SERVICE",
    "android.permission.BIND_CARRIER_MESSAGING_CLIENT_SERVICE",
    "android.permission.BIND_CARRIER_MESSAGING_SERVICE",
    "android.permission.BIND_CARRIER_SERVICES",
    "android.permission.BIND_CHOOSER_TARGET_SERVICE",
    "android.permission.BIND_COMPANION_DEVICE_SERVICE",
    "android.permission.BIND_CONDITION_PROVIDER_SERVICE",
    "android.permission.BIND_CONTENT_RESTRICTION_SERVICE",
    "android.permission.BIND_CONTENT_SAFETY_SERVICE",
    "android.permission.BIND_CONTROLS",
    "android.permission.BIND_CREDENTIAL_PROVIDER_SERVICE",
    "android.permission.BIND_DATA_MIGRATION_FOR_PRIVATECOMPUTE",
    "android.permission.BIND_DEVICE_ADMIN",
    "android.permission.BIND_DREAM_SERVICE",
    "android.permission.BIND_INCALL_SERVICE",
    "android.permission.BIND_INPUT_METHOD",
    "android.permission.BIND_MIDI_DEVICE_SERVICE",
    "android.permission.BIND_NFC_SERVICE",
    "android.permission.BIND_NOTIFICATION_LISTENER_SERVICE",
    "android.permission.BIND_PCC_EGRESS_SERVICE",
    "android.permission.BIND_PRINT_SERVICE",
    "android.permission.BIND_QUICK_ACCESS_WALLET_SERVICE",
    "android.permission.BIND_QUICK_SETTINGS_TILE",
    "android.permission.BIND_REMOTEVIEWS",
    "android.permission.BIND_SCREENING_SERVICE",
    "android.permission.BIND_TELECOM_CONNECTION_SERVICE",
    "android.permission.BIND_TEXT_SERVICE",
    "android.permission.BIND_TV_AD_SERVICE",
    "android.permission.BIND_TV_INPUT",
    "android.permission.BIND_TV_INTERACTIVE_APP",
    "android.permission.BIND_VISUAL_VOICEMAIL_SERVICE",
    "android.permission.BIND_VOICE_INTERACTION",
    "android.permission.BIND_VPN_SERVICE",
    "android.permission.BIND_VR_LISTENER_SERVICE",
    "android.permission.BIND_WALLPAPER",
    "android.permission.BLUETOOTH",
    "android.permission.BLUETOOTH_ADMIN",
    "android.permission.BLUETOOTH_ADVERTISE",
    "android.permission.BLUETOOTH_CONNECT",
    "android.permission.BLUETOOTH_PRIVILEGED",
    "android.permission.BLUETOOTH_SCAN",
    "android.permission.BODY_SENSORS",
    "android.permission.BODY_SENSORS_BACKGROUND",
    "android.permission.BROADCAST_PACKAGE_REMOVED",
    "android.permission.BROADCAST_SMS",
    "android.permission.BROADCAST_STICKY",
    "android.permission.BROADCAST_WAP_PUSH",
    "android.permission.CALL_COMPANION_APP",
    "android.permission.CALL_PHONE",
    "android.permission.CALL_PRIVILEGED",
    "android.permission.CAMERA",
    "android.permission.CAPTURE_AUDIO_OUTPUT",
    "android.permission.CAPTURE_KEYBOARD",
    "android.permission.CHANGE_COMPONENT_ENABLED_STATE",
    "android.permission.CHANGE_CONFIGURATION",
    "android.permission.CHANGE_NETWORK_STATE",
    "android.permission.CHANGE_WIFI_MULTICAST_STATE",
    "android.permission.CHANGE_WIFI_STATE",
    "android.permission.CLEAR_APP_CACHE",
    "android.permission.CONFIGURE_WIFI_DISPLAY",
    "android.permission.CONTROL_LOCATION_UPDATES",
    "android.permission.CREDENTIAL_MANAGER_QUERY_CANDIDATE_CREDENTIALS",
    "android.permission.CREDENTIAL_MANAGER_SET_ALLOWED_PROVIDERS",
    "android.permission.CREDENTIAL_MANAGER_SET_ORIGIN",
    "android.permission.DELETE_CACHE_FILES",
    "android.permission.DELETE_PACKAGES",
    "android.permission.DELIVER_COMPANION_MESSAGES",
    "android.permission.DETECT_SCREEN_CAPTURE",
    "android.permission.DETECT_SCREEN_RECORDING",
    "android.permission.DIAGNOSTIC",
    "android.permission.DISABLE_KEYGUARD",
    "android.permission.DUMP",
    "android.permission.ENFORCE_UPDATE_OWNERSHIP",
    "android.permission.EXECUTE_APP_ACTION",
    "android.permission.EXECUTE_APP_FUNCTIONS",
    "android.permission.EXPAND_STATUS_BAR",
    "android.permission.FACTORY_TEST",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_CAMERA",
    "android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    "android.permission.FOREGROUND_SERVICE_HEALTH",
    "android.permission.FOREGROUND_SERVICE_LOCATION",
    "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK",
    "android.permission.FOREGROUND_SERVICE_MEDIA_PROCESSING",
    "android.permission.FOREGROUND_SERVICE_MEDIA_PROJECTION",
    "android.permission.FOREGROUND_SERVICE_MICROPHONE",
    "android.permission.FOREGROUND_SERVICE_PHONE_CALL",
    "android.permission.FOREGROUND_SERVICE_REMOTE_MESSAGING",
    "android.permission.FOREGROUND_SERVICE_SPECIAL_USE",
    "android.permission.FOREGROUND_SERVICE_SYSTEM_EXEMPTED",
    "android.permission.GET_ACCOUNTS",
    "android.permission.GET_ACCOUNTS_PRIVILEGED",
    "android.permission.GET_PACKAGE_SIZE",
    "android.permission.GET_TASKS",
    "android.permission.GLOBAL_SEARCH",
    "android.permission.HIDE_OVERLAY_WINDOWS",
    "android.permission.HIGH_SAMPLING_RATE_SENSORS",
    "android.permission.INSTALL_LOCATION_PROVIDER",
    "android.permission.INSTALL_PACKAGES",
    "android.permission.INSTALL_PACKAGES_AS_REGISTERED_APP_STORE",
    "android.permission.INSTANT_APP_FOREGROUND_SERVICE",
    "android.permission.INTERACT_ACROSS_PROFILES",
    "android.permission.INTERNET",
    "android.permission.KILL_BACKGROUND_PROCESSES",
    "android.permission.LAUNCH_CAPTURE_CONTENT_ACTIVITY_FOR_NOTE",
    "android.permission.LAUNCH_MULTI_PANE_SETTINGS_DEEP_LINK",
    "android.permission.LOADER_USAGE_STATS",
    "android.permission.LOCATION_HARDWARE",
    "android.permission.LOCK_APPS",
    "android.permission.MANAGE_ASSISTANT_AUDIO",
    "android.permission.MANAGE_CONTACTS",
    "android.permission.MANAGE_DEVICE_LOCK_STATE",
    "android.permission.MANAGE_DEVICE_POLICY_ACCESSIBILITY",
    "android.permission.MANAGE_DEVICE_POLICY_ACCOUNT_MANAGEMENT",
    "android.permission.MANAGE_DEVICE_POLICY_ACROSS_USERS",
    "android.permission.MANAGE_DEVICE_POLICY_ACROSS_USERS_FULL",
    "android.permission.MANAGE_DEVICE_POLICY_ACROSS_USERS_SECURITY_CRITICAL",
    "android.permission.MANAGE_DEVICE_POLICY_AIRPLANE_MODE",
    "android.permission.MANAGE_DEVICE_POLICY_APPS_CONTROL",
    "android.permission.MANAGE_DEVICE_POLICY_APP_FUNCTIONS",
    "android.permission.MANAGE_DEVICE_POLICY_APP_RESTRICTIONS",
    "android.permission.MANAGE_DEVICE_POLICY_APP_USER_DATA",
    "android.permission.MANAGE_DEVICE_POLICY_ASSIST_CONTENT",
    "android.permission.MANAGE_DEVICE_POLICY_AUDIO_OUTPUT",
    "android.permission.MANAGE_DEVICE_POLICY_AUTOFILL",
    "android.permission.MANAGE_DEVICE_POLICY_BACKUP_SERVICE",
    "android.permission.MANAGE_DEVICE_POLICY_BLOCK_UNINSTALL",
    "android.permission.MANAGE_DEVICE_POLICY_BLUETOOTH",
    "android.permission.MANAGE_DEVICE_POLICY_BUGREPORT",
    "android.permission.MANAGE_DEVICE_POLICY_CALLS",
    "android.permission.MANAGE_DEVICE_POLICY_CAMERA",
    "android.permission.MANAGE_DEVICE_POLICY_CAMERA_TOGGLE",
    "android.permission.MANAGE_DEVICE_POLICY_CERTIFICATES",
    "android.permission.MANAGE_DEVICE_POLICY_COMMON_CRITERIA_MODE",
    "android.permission.MANAGE_DEVICE_POLICY_CONTENT_PROTECTION",
    "android.permission.MANAGE_DEVICE_POLICY_DEBUGGING_FEATURES",
    "android.permission.MANAGE_DEVICE_POLICY_DEFAULT_SMS",
    "android.permission.MANAGE_DEVICE_POLICY_DEVICE_IDENTIFIERS",
    "android.permission.MANAGE_DEVICE_POLICY_DISPLAY",
    "android.permission.MANAGE_DEVICE_POLICY_FACTORY_RESET",
    "android.permission.MANAGE_DEVICE_POLICY_FUN",
    "android.permission.MANAGE_DEVICE_POLICY_INPUT_METHODS",
    "android.permission.MANAGE_DEVICE_POLICY_INSTALL_UNKNOWN_SOURCES",
    "android.permission.MANAGE_DEVICE_POLICY_KEEP_UNINSTALLED_PACKAGES",
    "android.permission.MANAGE_DEVICE_POLICY_KEYGUARD",
    "android.permission.MANAGE_DEVICE_POLICY_LOCALE",
    "android.permission.MANAGE_DEVICE_POLICY_LOCATION",
    "android.permission.MANAGE_DEVICE_POLICY_LOCK",
    "android.permission.MANAGE_DEVICE_POLICY_LOCK_CREDENTIALS",
    "android.permission.MANAGE_DEVICE_POLICY_LOCK_TASK",
    "android.permission.MANAGE_DEVICE_POLICY_MANAGED_SUBSCRIPTIONS",
    "android.permission.MANAGE_DEVICE_POLICY_METERED_DATA",
    "android.permission.MANAGE_DEVICE_POLICY_MICROPHONE",
    "android.permission.MANAGE_DEVICE_POLICY_MICROPHONE_TOGGLE",
    "android.permission.MANAGE_DEVICE_POLICY_MOBILE_NETWORK",
    "android.permission.MANAGE_DEVICE_POLICY_MODIFY_USERS",
    "android.permission.MANAGE_DEVICE_POLICY_MTE",
    "android.permission.MANAGE_DEVICE_POLICY_NEARBY_COMMUNICATION",
    "android.permission.MANAGE_DEVICE_POLICY_NETWORK_LOGGING",
    "android.permission.MANAGE_DEVICE_POLICY_ORGANIZATION_IDENTITY",
    "android.permission.MANAGE_DEVICE_POLICY_OVERRIDE_APN",
    "android.permission.MANAGE_DEVICE_POLICY_PACKAGE_STATE",
    "android.permission.MANAGE_DEVICE_POLICY_PHYSICAL_MEDIA",
    "android.permission.MANAGE_DEVICE_POLICY_PRINTING",
    "android.permission.MANAGE_DEVICE_POLICY_PRIVATE_DNS",
    "android.permission.MANAGE_DEVICE_POLICY_PROFILES",
    "android.permission.MANAGE_DEVICE_POLICY_PROFILE_INTERACTION",
    "android.permission.MANAGE_DEVICE_POLICY_PROXY",
    "android.permission.MANAGE_DEVICE_POLICY_QUERY_SYSTEM_UPDATES",
    "android.permission.MANAGE_DEVICE_POLICY_RESET_PASSWORD",
    "android.permission.MANAGE_DEVICE_POLICY_RESTRICT_PRIVATE_DNS",
    "android.permission.MANAGE_DEVICE_POLICY_RUNTIME_PERMISSIONS",
    "android.permission.MANAGE_DEVICE_POLICY_RUN_IN_BACKGROUND",
    "android.permission.MANAGE_DEVICE_POLICY_SAFE_BOOT",
    "android.permission.MANAGE_DEVICE_POLICY_SCREEN_CAPTURE",
    "android.permission.MANAGE_DEVICE_POLICY_SCREEN_CONTENT",
    "android.permission.MANAGE_DEVICE_POLICY_SECURITY_LOGGING",
    "android.permission.MANAGE_DEVICE_POLICY_SETTINGS",
    "android.permission.MANAGE_DEVICE_POLICY_SMS",
    "android.permission.MANAGE_DEVICE_POLICY_STATUS_BAR",
    "android.permission.MANAGE_DEVICE_POLICY_SUPPORT_MESSAGE",
    "android.permission.MANAGE_DEVICE_POLICY_SUSPEND_PERSONAL_APPS",
    "android.permission.MANAGE_DEVICE_POLICY_SYSTEM_APPS",
    "android.permission.MANAGE_DEVICE_POLICY_SYSTEM_DIALOGS",
    "android.permission.MANAGE_DEVICE_POLICY_SYSTEM_UPDATES",
    "android.permission.MANAGE_DEVICE_POLICY_THREAD_NETWORK",
    "android.permission.MANAGE_DEVICE_POLICY_TIME",
    "android.permission.MANAGE_DEVICE_POLICY_UNIVERSAL_CLIPBOARD",
    "android.permission.MANAGE_DEVICE_POLICY_USB_DATA_SIGNALLING",
    "android.permission.MANAGE_DEVICE_POLICY_USB_FILE_TRANSFER",
    "android.permission.MANAGE_DEVICE_POLICY_USERS",
    "android.permission.MANAGE_DEVICE_POLICY_VPN",
    "android.permission.MANAGE_DEVICE_POLICY_WALLPAPER",
    "android.permission.MANAGE_DEVICE_POLICY_WIFI",
    "android.permission.MANAGE_DEVICE_POLICY_WINDOWS",
    "android.permission.MANAGE_DEVICE_POLICY_WIPE_DATA",
    "android.permission.MANAGE_DOCUMENTS",
    "android.permission.MANAGE_EXTERNAL_STORAGE",
    "android.permission.MANAGE_MEDIA",
    "android.permission.MANAGE_ONGOING_CALLS",
    "android.permission.MANAGE_OWN_CALLS",
    "android.permission.MANAGE_PERIPHERAL_CUSTOMIZATION",
    "android.permission.MANAGE_WIFI_INTERFACES",
    "android.permission.MANAGE_WIFI_NETWORK_SELECTION",
    "android.permission.MASTER_CLEAR",
    "android.permission.MEDIA_CONTENT_CONTROL",
    "android.permission.MEDIA_ROUTING_CONTROL",
    "android.permission.MODIFY_AUDIO_SETTINGS",
    "android.permission.MODIFY_PHONE_STATE",
    "android.permission.MOUNT_FORMAT_FILESYSTEMS",
    "android.permission.MOUNT_UNMOUNT_FILESYSTEMS",
    "android.permission.NEARBY_WIFI_DEVICES",
    "android.permission.NFC",
    "android.permission.NFC_PREFERRED_PAYMENT_INFO",
    "android.permission.NFC_TRANSACTION_EVENT",
    "android.permission.OVERRIDE_MEDIA_SESSION_OWNER",
    "android.permission.OVERRIDE_WIFI_CONFIG",
    "android.permission.PACKAGE_USAGE_STATS",
    "android.permission.PERSISTENT_ACTIVITY",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.POST_PROMOTED_NOTIFICATIONS",
    "android.permission.PROCESS_OUTGOING_CALLS",
    "android.permission.PROVIDE_OWN_AUTOFILL_SUGGESTIONS",
    "android.permission.PROVIDE_PRIVATE_COMPUTE_SERVICES",
    "android.permission.PROVIDE_REMOTE_CREDENTIALS",
    "android.permission.QUERY_ADVANCED_PROTECTION_MODE",
    "android.permission.QUERY_ALL_PACKAGES",
    "android.permission.QUERY_APP_USAGE",
    "android.permission.RANGING",
    "android.permission.READ_ASSISTANT_APP_SEARCH_DATA",
    "android.permission.READ_ASSIST_STRUCTURE_SCREEN_CONTENT",
    "android.permission.READ_BASIC_PHONE_STATE",
    "android.permission.READ_CALENDAR",
    "android.permission.READ_CALL_LOG",
    "android.permission.READ_COLOR_ZONES",
    "android.permission.READ_CONTACTS",
    "android.permission.READ_DROPBOX_DATA",
    "android.permission.READ_EXTERNAL_STORAGE",
    "android.permission.READ_HOME_APP_SEARCH_DATA",
    "android.permission.READ_HOME_TIME_ZONE",
    "android.permission.READ_INPUT_STATE",
    "android.permission.READ_LOGS",
    "android.permission.READ_MEDIA_AUDIO",
    "android.permission.READ_MEDIA_IMAGES",
    "android.permission.READ_MEDIA_VIDEO",
    "android.permission.READ_MEDIA_VISUAL_USER_SELECTED",
    "android.permission.READ_NEARBY_STREAMING_POLICY",
    "android.permission.READ_PHONE_NUMBERS",
    "android.permission.READ_PHONE_STATE",
    "android.permission.READ_PRECISE_PHONE_STATE",
    "android.permission.READ_SMS",
    "android.permission.READ_SYNC_SETTINGS",
    "android.permission.READ_SYNC_STATS",
    "android.permission.READ_SYSTEM_PREFERENCES",
    "android.permission.REBOOT",
    "android.permission.RECEIVE_BOOT_COMPLETED",
    "android.permission.RECEIVE_MMS",
    "android.permission.RECEIVE_SENSITIVE_NOTIFICATIONS",
    "android.permission.RECEIVE_SMS",
    "android.permission.RECEIVE_WAP_PUSH",
    "android.permission.RECORD_AUDIO",
    "android.permission.REORDER_TASKS",
    "android.permission.REPOSITION_SELF_WINDOWS",
    "android.permission.REQUEST_COMPANION_PROFILE_APP_STREAMING",
    "android.permission.REQUEST_COMPANION_PROFILE_AUTOMOTIVE_PROJECTION",
    "android.permission.REQUEST_COMPANION_PROFILE_COMPUTER",
    "android.permission.REQUEST_COMPANION_PROFILE_GLASSES",
    "android.permission.REQUEST_COMPANION_PROFILE_MEDICAL",
    "android.permission.REQUEST_COMPANION_PROFILE_NEARBY_DEVICE_STREAMING",
    "android.permission.REQUEST_COMPANION_PROFILE_WATCH",
    "android.permission.REQUEST_COMPANION_RUN_IN_BACKGROUND",
    "android.permission.REQUEST_COMPANION_SELF_MANAGED",
    "android.permission.REQUEST_COMPANION_START_FOREGROUND_SERVICES_FROM_BACKGROUND",
    "android.permission.REQUEST_COMPANION_USE_DATA_IN_BACKGROUND",
    "android.permission.REQUEST_DELETE_PACKAGES",
    "android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
    "android.permission.REQUEST_INSTALL_PACKAGES",
    "android.permission.REQUEST_OBSERVE_COMPANION_DEVICE_PRESENCE",
    "android.permission.REQUEST_OBSERVE_DEVICE_UUID_PRESENCE",
    "android.permission.REQUEST_PASSWORD_COMPLEXITY",
    "android.permission.RESTART_PACKAGES",
    "android.permission.RUN_USER_INITIATED_JOBS",
    "android.permission.SCHEDULE_EXACT_ALARM",
    "android.permission.SEND_RESPOND_VIA_MESSAGE",
    "android.permission.SEND_SMS",
    "android.permission.SET_ALWAYS_FINISH",
    "android.permission.SET_ANIMATION_SCALE",
    "android.permission.SET_BIOMETRIC_DIALOG_ADVANCED",
    "android.permission.SET_DEBUG_APP",
    "android.permission.SET_PREFERRED_APPLICATIONS",
    "android.permission.SET_PROCESS_LIMIT",
    "android.permission.SET_TIME",
    "android.permission.SET_TIME_ZONE",
    "android.permission.SET_WALLPAPER",
    "android.permission.SET_WALLPAPER_HINTS",
    "android.permission.SHOW_POWER_MENU",
    "android.permission.SHOW_POWER_MENU_PRIVILEGED",
    "android.permission.SIGNAL_PERSISTENT_PROCESSES",
    "android.permission.SMS_FINANCIAL_TRANSACTIONS",
    "android.permission.START_FOREGROUND_SERVICES_FROM_BACKGROUND",
    "android.permission.START_VIEW_APP_FEATURES",
    "android.permission.START_VIEW_PERMISSION_USAGE",
    "android.permission.STATUS_BAR",
    "android.permission.SUBSCRIBE_TO_KEYGUARD_LOCKED_STATE",
    "android.permission.SYSTEM_ALERT_WINDOW",
    "android.permission.TRANSMIT_IR",
    "android.permission.TURN_SCREEN_ON",
    "android.permission.TV_IMPLICIT_ENTER_PIP",
    "android.permission.UPDATE_DEVICE_STATS",
    "android.permission.UPDATE_PACKAGES_WITHOUT_USER_ACTION",
    "android.permission.USE_BIOMETRIC",
    "android.permission.USE_EXACT_ALARM",
    "android.permission.USE_FINGERPRINT",
    "android.permission.USE_FULL_SCREEN_INTENT",
    "android.permission.USE_ICC_AUTH_WITH_DEVICE_IDENTIFIER",
    "android.permission.USE_LOCATION_BUTTON",
    "android.permission.USE_PINNED_WINDOWING_LAYER",
    "android.permission.USE_SIP",
    "android.permission.UWB_RANGING",
    "android.permission.VIBRATE",
    "android.permission.WAKE_LOCK",
    "android.permission.WRITE_APN_SETTINGS",
    "android.permission.WRITE_CALENDAR",
    "android.permission.WRITE_CALL_LOG",
    "android.permission.WRITE_CONTACTS",
    "android.permission.WRITE_EXTERNAL_STORAGE",
    "android.permission.WRITE_GSERVICES",
    "android.permission.WRITE_SECURE_SETTINGS",
    "android.permission.WRITE_SETTINGS",
    "android.permission.WRITE_SYNC_SETTINGS",
    "android.permission.WRITE_SYSTEM_PREFERENCES",
    "com.android.alarm.permission.SET_ALARM",
    "com.android.launcher.permission.INSTALL_SHORTCUT",
    "com.android.launcher.permission.UNINSTALL_SHORTCUT",
    "com.android.voicemail.permission.ADD_VOICEMAIL",
    "com.android.voicemail.permission.READ_VOICEMAIL",
    "com.android.voicemail.permission.WRITE_VOICEMAIL",
];
