//! lint's `ManifestDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ManifestDetector.kt`.
//! Issues ported: DataExtractionRules, DeviceAdmin, DuplicateActivity, DuplicateUsesFeature,
//! IllegalResourceRef, MissingApplicationIcon, MultipleUsesSdk, ManifestOrder, RedundantLabel,
//! MissingVersion, UniquePermission, WrongManifestParent, AppIndexingService, GradleOverrides,
//! WearableBindListener, MockLocation, MipmapIcons.
//!
//! The detector walks a manifest once, keeping what it has seen in fields (`seenApplication`,
//! `seenUsesSdk`, the activities and features met so far); `xml_file` is that walk, with the
//! fields as locals. Attributes are found by namespace (`getAttributeNodeNS(ANDROID_URI, …)`),
//! whatever prefix the file binds it to, and compared by their DOM values (references decoded).
//!
//! What lint takes from the project rather than from the file is decided in `finish`, from facts:
//!
//! - *Is this a Gradle project?* `MissingVersion` is only for projects that are not; the package
//!   an activity's relative name is completed with, and the value of `${applicationId}` in a
//!   permission's name, come from the manifest's `package` attribute outside Gradle and from the
//!   build inside it (the namespace, the application id), which greenlight does not know: those names
//!   are left out, and a permission whose name has a placeholder makes the next one of its base
//!   name undecided. A manifest is in a Gradle project when a directory above it has a build file.
//! - *Library or application?* `MissingVersion`, `DataExtractionRules` and `MissingApplicationIcon`
//!   are not for libraries. Outside Gradle `project.properties` says (`android.library=true`); in
//!   a Gradle project the module's plugins do, and a module whose kind greenlight cannot tell (a
//!   convention plugin) is not decided.
//! - *The merged manifest.* `DataExtractionRules`, `MissingApplicationIcon` and `UniquePermission`
//!   read the manifest merged from the module's manifests and its dependencies'. For an
//!   application module of a Gradle build, the `<application>` attributes of the module's
//!   manifests and of the project modules it depends on are put together; an attribute declared
//!   in more than one of them (whose merged value depends on priorities and `tools:` markers) is
//!   not decided, and manifests of external libraries (AARs) are not seen. Permissions are
//!   compared within each manifest.
//! - *Where the merged manifest's findings go.* lint maps a merged node back to its source with
//!   the merger's records. Outside Gradle lint merges the manifest itself, and for many ordinary
//!   manifests (any `<intent-filter>`, a keyed element without its key, two different elements
//!   with one key, `tools:node="removeAll"`, …) those records are lost: lint then reports a
//!   `UniquePermission` with no line and a `DataExtractionRules` at the `<application` tag. A
//!   manifest is sorted into one of those two cases by what was measured with lint 9.6
//!   (`merge_state`); one with constructs whose effect was not measured is not decided for these
//!   two issues. In a Gradle build the build's merger records are used and the findings go to
//!   the attribute.
//! - *Which densities does the build keep?* `MipmapIcons` is only for a project whose variant's
//!   `resourceConfigurations` name one (`Project.getApplicableDensities`), so never outside
//!   Gradle. greenlight has them from the module's `build.gradle.kts` or the model
//!   (`ModuleInfo::densities`) and reports where every variant keeps one, in the manifest every
//!   variant is made of (`main`'s), but for a library that turns its resources off (it then has no
//!   `resourceConfigurations`). lint reads `debug`'s, another build type's or a flavor's only when
//!   the variant it takes has it, and `isDefault`, `testBuildType` and `beforeVariants` choose that.
//! - *minSdkVersion and targetSdkVersion.* Outside Gradle lint reads them from the manifest's
//!   `<uses-sdk>` (greenlight's `min-sdk` / `target-sdk`, else the root manifest); an unknown minimum
//!   is -1 (and shows as such in a message). In a Gradle module the build's literal levels.

use crate::rules::prelude::*;
use std::borrow::Cow;

use super::fine_location::to_int_or_null;
use super::foreground_service_permission::{target_of, CLI};

pub const IMPLEMENTED: bool = true;

pub static MISSING_APPLICATION_ICON: RuleMeta = RuleMeta {
    id: "MissingApplicationIcon",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static DATA_EXTRACTION_RULES: RuleMeta = RuleMeta {
    id: "DataExtractionRules",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static DEVICE_ADMIN: RuleMeta = RuleMeta {
    id: "DeviceAdmin",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static DUPLICATE_ACTIVITY: RuleMeta = RuleMeta {
    id: "DuplicateActivity",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static DUPLICATE_USES_FEATURE: RuleMeta = RuleMeta {
    id: "DuplicateUsesFeature",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ILLEGAL_RESOURCE_REF: RuleMeta = RuleMeta {
    id: "IllegalResourceRef",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static MULTIPLE_USES_SDK: RuleMeta = RuleMeta {
    id: "MultipleUsesSdk",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static MANIFEST_ORDER: RuleMeta = RuleMeta {
    id: "ManifestOrder",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REDUNDANT_LABEL: RuleMeta = RuleMeta {
    id: "RedundantLabel",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static MISSING_VERSION: RuleMeta = RuleMeta {
    id: "MissingVersion",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static UNIQUE_PERMISSION: RuleMeta = RuleMeta {
    id: "UniquePermission",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static WRONG_MANIFEST_PARENT: RuleMeta = RuleMeta {
    id: "WrongManifestParent",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static APP_INDEXING_SERVICE: RuleMeta = RuleMeta {
    id: "AppIndexingService",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static GRADLE_OVERRIDES: RuleMeta = RuleMeta {
    id: "GradleOverrides",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static WEARABLE_BIND_LISTENER: RuleMeta = RuleMeta {
    id: "WearableBindListener",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static MOCK_LOCATION: RuleMeta = RuleMeta {
    id: "MockLocation",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static MIPMAP_ICONS: RuleMeta = RuleMeta {
    id: "MipmapIcons",
    origin: Origin::Lint,
    set: "Usability:Icons",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &MISSING_APPLICATION_ICON,
    &DATA_EXTRACTION_RULES,
    &DEVICE_ADMIN,
    &DUPLICATE_ACTIVITY,
    &DUPLICATE_USES_FEATURE,
    &ILLEGAL_RESOURCE_REF,
    &MULTIPLE_USES_SDK,
    &MANIFEST_ORDER,
    &REDUNDANT_LABEL,
    &MISSING_VERSION,
    &UNIQUE_PERMISSION,
    &WRONG_MANIFEST_PARENT,
    &APP_INDEXING_SERVICE,
    &GRADLE_OVERRIDES,
    &WEARABLE_BIND_LISTENER,
    &MOCK_LOCATION,
    &MIPMAP_ICONS,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// One per manifest, at the root element's name: `a` the `package` attribute, `n` the `M_*` bits.
const MANIFEST: u16 = 1;
/// An `<activity>` with a name, at its `android:name`: `a` the name.
const ACTIVITY: u16 = 2;
/// A `<permission>` or `<permission-group>` child of the root that the manifest merger keeps, at
/// the `android:name` lint's merger records point to: `a` the name; `n` is `P_GROUP` for a
/// group, plus the element's place among them shifted by `P_SEQ_SHIFT`.
const PERMISSION: u16 = 3;
/// The manifest's first `<application>`, at its name: `n` the `A_*` bits.
const APPLICATION: u16 = 4;
/// An attribute of that `<application>` the checks read (`allowBackup`, `dataExtractionRules`,
/// `fullBackupContent`, `icon`), at its value: `a` its local name, `b` its value, `c` the line and
/// column of the `<application` tag (two little-endian `u32`); `n` is lint's line (high 32 bits)
/// and column of the value.
const APP_ATTR: u16 = 5;
/// A file in `res/raw` whose root element is `<WatchFace>` (a declarative watch face).
const WATCH_FACE: u16 = 6;
/// `<service>` -> `<intent-filter>` -> `<action android:name="com.google.firebase.appindexing.UPDATE_INDEX"/>`.
const APP_INDEXING_ACTION: u16 = 7;
/// `<service>` -> `<intent-filter>` -> `<action android:name="com.google.android.gms.wearable.BIND_LISTENER"/>`.
const WEAR_BIND_LISTENER: u16 = 8;
/// `<uses-sdk android:minSdkVersion|targetSdkVersion="..."/>`: `a` attr local name, `b` value.
const USES_SDK_OVERRIDE: u16 = 9;
/// `<manifest package="...${...}...">`.
const PKG_PLACEHOLDER: u16 = 10;
/// `<uses-permission android:name="android.permission.ACCESS_MOCK_LOCATION"/>`.
const MOCK_LOCATION_PERM: u16 = 11;
/// An `<application>` or launchable `<activity>` whose `android:icon` is a `@drawable/`, at that
/// attribute.
const DRAWABLE_ICON: u16 = 12;

const M_HAS_PACKAGE: u64 = 1;
const M_NO_VERSION_CODE: u64 = 2;
const M_NO_VERSION_NAME: u64 = 4;
/// lint's own merge of this manifest keeps its records (`merge_state`).
const M_MERGE_CLEAN: u64 = 8;
/// lint's own merge of this manifest loses them.
const M_MERGE_LOST: u64 = 16;

const P_GROUP: u64 = 1;
/// The merger's records point to the name attribute of another element than this one (the
/// first with the same name), or to one written with another prefix.
const P_SEQ_SHIFT: u32 = 8;

/// The `<application>` has a `<property>` naming the watch face format version.
const A_WATCH_FACE_PROPERTY: u64 = 1;
/// No attributes and no content at all: what the manifest merger injects, and lint skips.
const A_EMPTY: u64 = 2;

#[derive(Default)]
pub struct Check;

/// The elements the detector asks for (`getApplicableElements`). lint finds the detectors of an
/// element by its local name.
fn applicable(local: &[u8]) -> bool {
    matches!(
        local,
        b"application"
            | b"uses-permission"
            | b"permission"
            | b"permission-tree"
            | b"permission-group"
            | b"uses-sdk"
            | b"uses-configuration"
            | b"uses-feature"
            | b"supports-screens"
            | b"compatible-screens"
            | b"supports-gl-texture"
            | b"uses-library"
            | b"activity"
            | b"service"
            | b"provider"
            | b"receiver"
    )
}

#[inline]
fn text(b: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(b)
}

/// `getAttributeNodeNS(ANDROID_URI, local)`.
#[inline]
fn android<'a>(f: &XmlFile<'a>, e: u32, local: &[u8]) -> Option<&'a Attr> {
    f.attr_uri(e, ANDROID_URI, local)
}

/// `getAttributeNS(ANDROID_URI, local)`: the value, or "" when there is none.
fn android_value<'a>(f: &XmlFile<'a>, e: u32, local: &[u8]) -> Cow<'a, [u8]> {
    match android(f, e, local) {
        Some(a) => f.value(a),
        None => Cow::Borrowed(b""),
    }
}

fn local_name(tag: &[u8]) -> &[u8] {
    match tag.iter().position(|&b| b == b':') {
        Some(i) => &tag[i + 1..],
        None => tag,
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest, XmlKind::Raw]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        if f.kind == XmlKind::Raw {
            // `WatchFaceFormatUtils.hasDeclarativeWatchFaceFile`: the root's tag name, as written.
            if f.name(root) == b"WatchFace" {
                out.fact(WATCH_FACE, root, f.elem(root).start, b"", b"", b"", 0);
            }
            return;
        }
        let mut seen_application = false;
        let mut seen_uses_sdk = 0u32;
        let mut features: Vec<Cow<[u8]>> = Vec::new();
        for e in f.elems() {
            let tag = f.name(e);
            let local = local_name(tag);
            if !applicable(local) {
                continue;
            }
            let name_at = f.elem(e).name_start;
            // The detector compares the tag with its prefix, so `<x:activity>` is visited and is
            // none of the elements below: all that is left for it is the order check.
            let plain = tag.len() == local.len();
            let parent = f.parent(e);
            if plain {
                // `parentNode.nodeName`: the document element's parent is the document.
                let parent_is = |name: &[u8]| parent.is_some_and(|p| f.name(p) == name);
                match tag {
                    b"uses-library" | b"activity" | b"service" | b"receiver" => {
                        if tag == b"receiver" {
                            device_admin(f, e, out);
                        }
                        if !parent_is(b"application") {
                            // No backquotes around <application> in this one.
                            out.report(&WRONG_MANIFEST_PARENT, e, name_at, format!("The `<{}>` element must be a direct child of the <application> element", text(tag)));
                        }
                        if tag == b"activity" {
                            if let Some(a) = android(f, e, b"name") {
                                let name = f.value(a);
                                if !name.is_empty() {
                                    out.fact(ACTIVITY, e, a.name_start, &name, b"", b"", 0);
                                }
                            }
                            if launchable(f, e) {
                                drawable_icon(f, e, out);
                            }
                            redundant_label(f, e, parent, out);
                        } else if tag == b"service" {
                            service_actions(f, e, out);
                        }
                        continue;
                    }
                    b"provider" => {
                        if !parent_is(b"application") && !parent_is(b"queries") {
                            out.report(
                                &WRONG_MANIFEST_PARENT,
                                e,
                                name_at,
                                "The `<provider>` element must be a direct child of the `<application>` element or the `<queries>` element",
                            );
                        }
                        continue;
                    }
                    _ => {}
                }
                if parent != Some(root) {
                    out.report(&WRONG_MANIFEST_PARENT, e, name_at, format!("The `<{}>` element must be a direct child of the `<manifest>` root element", text(tag)));
                }
                if tag == b"uses-sdk" {
                    seen_uses_sdk += 1;
                    if seen_uses_sdk == 2 {
                        // Only the second is reported, and lint is done with it there: it is not
                        // checked for resource references, nor for its place after <application>.
                        out.report(&MULTIPLE_USES_SDK, e, name_at, "There should only be a single `<uses-sdk>` element in the manifest: merge these together");
                        continue;
                    }
                    for (attr, what) in [(&b"minSdkVersion"[..], "minSdkVersion"), (&b"targetSdkVersion"[..], "targetSdkVersion")] {
                        if let Some(a) = android(f, e, attr) {
                            let val = f.value(a);
                            if attr != b"minSdkVersion" || f.tools_attr(e, b"overrideLibrary").is_none() {
                                out.fact(USES_SDK_OVERRIDE, e, a.name_start, attr, &val, b"", 0);
                            }
                            if val.starts_with(b"@") {
                                out.report_attr(
                                    &ILLEGAL_RESOURCE_REF,
                                    e,
                                    a,
                                    format!("The `android:{what}` cannot be a resource url, it must be a literal integer (or string if a preview codename)"),
                                );
                            }
                        }
                    }
                }
                if tag == b"uses-permission" {
                    if let Some(a) = android(f, e, b"name") {
                        if f.value(a).as_ref() == b"android.permission.ACCESS_MOCK_LOCATION" {
                            out.fact(MOCK_LOCATION_PERM, e, a.name_start, b"", b"", b"", 0);
                        }
                    }
                }
            }
            if plain && tag == b"application" {
                seen_application = true;
                drawable_icon(f, e, out);
            } else if seen_application {
                out.report(&MANIFEST_ORDER, e, name_at, format!("`<{}>` tag appears after `<application>` tag", text(tag)));
                // Not for every element that follows.
                seen_application = false;
            }
            if plain && tag == b"uses-feature" {
                if let Some(a) = android(f, e, b"name") {
                    let name = f.value(a);
                    if !name.is_empty() {
                        if features.contains(&name) {
                            out.report_attr(&DUPLICATE_USES_FEATURE, e, a, format!("Duplicate declaration of uses-feature `{}`", text(&name)));
                        } else {
                            features.push(name);
                        }
                    }
                }
            }
        }

        // afterCheckFile: the document element, whatever it is.
        let mut bits = 0;
        match android(f, root, b"versionCode") {
            Some(a) => {
                if f.value(a).starts_with(b"@") {
                    out.report_attr(&ILLEGAL_RESOURCE_REF, root, a, "The `android:versionCode` cannot be a resource url, it must be a literal integer");
                }
            }
            None => bits |= M_NO_VERSION_CODE,
        }
        if android(f, root, b"versionName").is_none() {
            bits |= M_NO_VERSION_NAME;
        }
        // `getAttributeNode("package")`: by its whole name.
        let package = f.attr(root, b"package").map(|a| {
            let v = f.value(a);
            if contains(&v, b"${") {
                out.fact(PKG_PLACEHOLDER, root, a.name_start, b"", b"", b"", 0);
            }
            v
        });
        if package.is_some() {
            bits |= M_HAS_PACKAGE;
        }
        match merge_state(f, root) {
            Some(true) => bits |= M_MERGE_CLEAN,
            Some(false) => bits |= M_MERGE_LOST,
            None => {}
        }
        out.fact(MANIFEST, root, f.elem(root).name_start, package.as_deref().unwrap_or(b""), b"", b"", bits);

        // What the merged manifest is made of, for checkMergedProject.
        permissions(f, root, out);
        if let Some(application) = f.children(root).find(|&c| local_name(f.name(c)) == b"application") {
            let mut flags = 0;
            let el = f.elem(application);
            if f.attrs(application).is_empty() && el.open_end == el.content_end {
                flags |= A_EMPTY;
            }
            if f.children(application).any(|c| f.name(c) == b"property" && android_value(f, c, b"name").as_ref() == b"com.google.wear.watchface.format.version") {
                flags |= A_WATCH_FACE_PROPERTY;
            }
            out.fact(APPLICATION, application, el.name_start, b"", b"", b"", flags);
            let (line, col) = f.line_col(el.start);
            let mut tag_at = [0u8; 8];
            tag_at[..4].copy_from_slice(&line.to_le_bytes());
            tag_at[4..].copy_from_slice(&col.to_le_bytes());
            for name in [&b"allowBackup"[..], b"dataExtractionRules", b"fullBackupContent", b"icon"] {
                if let Some(a) = android(f, application, name) {
                    // `getValueLocation`: the line of the attribute's name, the column of its value.
                    let (line, col) = f.value_line_col(a);
                    out.fact(APP_ATTR, application, a.value_start, name, &f.value(a), &tag_at, (line as u64) << 32 | col as u64);
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let manifests = p.own(MANIFEST);
        let manifest_of = |file: u32| -> Option<&Fact> { manifests.binary_search_by_key(&file, |m| m.file).ok().map(|i| &manifests[i]) };

        for m in manifests {
            // Not required in Gradle projects, where the build script says it; not for libraries.
            if p.module(m.file) != u32::MAX || p.android_library {
                continue;
            }
            if m.n & M_NO_VERSION_CODE != 0 {
                out.report(&MISSING_VERSION, m, "Should set `android:versionCode` to specify the application version");
            }
            if m.n & M_NO_VERSION_NAME != 0 {
                out.report(&MISSING_VERSION, m, "Should set `android:versionName` to specify the application version");
            }
        }

        duplicate_activities(p, out, &manifest_of);
        unique_permissions(p, out, &manifest_of);
        merged_application(p, out, &manifest_of);
        gradle_manifest_checks(p, out);
    }
}

/// Record `<service>` intent-filter actions for `AppIndexingService` and `WearableBindListener`.
fn service_actions(f: &XmlFile, service: u32, out: &mut Sink) {
    let mut last_wear: Option<(u32, u32)> = None;
    for filter in f.children(service) {
        if local_name(f.name(filter)) != b"intent-filter" {
            continue;
        }
        let mut indexing_reported = false;
        let mut wear_found = false;
        for action in f.children(filter) {
            if local_name(f.name(action)) != b"action" {
                continue;
            }
            let Some(a) = android(f, action, b"name") else { continue };
            let val = f.value(a);
            if !indexing_reported && val.as_ref() == b"com.google.firebase.appindexing.UPDATE_INDEX" {
                out.fact(APP_INDEXING_ACTION, action, a.name_start, b"", b"", b"", 0);
                indexing_reported = true;
            }
            if !wear_found && val.as_ref() == b"com.google.android.gms.wearable.BIND_LISTENER" {
                last_wear = Some((action, a.name_start));
                wear_found = true;
            }
        }
    }
    if let Some((action, off)) = last_wear {
        out.fact(WEAR_BIND_LISTENER, action, off, b"", b"", b"", 0);
    }
}

/// `isLaunchableActivity`: one of the activity's intent filters has the launcher category.
fn launchable(f: &XmlFile, activity: u32) -> bool {
    f.children(activity)
        .filter(|&c| f.name(c) == b"intent-filter")
        .flat_map(|filter| f.children(filter))
        .any(|c| f.name(c) == b"category" && android_value(f, c, b"name").as_ref() == b"android.intent.category.LAUNCHER")
}

/// `checkMipmapIcon`, up to the densities the build keeps.
fn drawable_icon(f: &XmlFile, e: u32, out: &mut Sink) {
    if let Some(a) = android(f, e, b"icon").filter(|a| f.value(a).starts_with(b"@drawable/")) {
        out.fact(DRAWABLE_ICON, e, a.name_start, b"", b"", b"", 0);
    }
}

/// Whether every variant of the module is made of this manifest: it is the `main` source set's, as
/// the model has it, else by its place (if the build script moves none).
fn in_every_variant(p: &Project, file: u32) -> bool {
    let path = p.path(file);
    let Some(module) = p.modules.get(p.module(file) as usize) else { return false };
    if let Some(mm) = p.model.as_deref().and_then(|m| m.find_module(module)) {
        let mut manifests = mm.source_dirs.iter().filter(|d| d.kind == "manifest").peekable();
        if manifests.peek().is_some() {
            return manifests.any(|d| d.path == path && d.set == "main");
        }
    }
    !p.module_info(file).is_some_and(|mi| mi.manifest_moved) && path.strip_prefix(module.as_str()).unwrap_or(path).trim_start_matches('/') == "src/main/AndroidManifest.xml"
}

/// Gradle- and model-backed manifest checks: `AppIndexingService`, `GradleOverrides`,
/// `WearableBindListener`, `MockLocation` and `MipmapIcons`.
fn gradle_manifest_checks(p: &Project, out: &mut ProjectSink) {
    // 1. GradleOverrides (manifest `package` attribute containing `${...}` in a Gradle project).
    if out.is_enabled(&GRADLE_OVERRIDES) {
        for fact in p.own(PKG_PLACEHOLDER) {
            if p.module(fact.file) != u32::MAX {
                out.report(
                    &GRADLE_OVERRIDES,
                    fact,
                    "Cannot use placeholder for the package in the manifest; set `applicationId` in `build.gradle` instead",
                );
            }
        }
    }

    // 2. AppIndexingService (`<service>` with `UPDATE_INDEX` in Gradle project targeting API >= 26).
    if out.is_enabled(&APP_INDEXING_SERVICE) {
        for fact in p.own(APP_INDEXING_ACTION) {
            if p.in_test_sources(fact.file) {
                continue;
            }
            let m = p.module(fact.file);
            if m == u32::MAX {
                continue;
            }
            if target_of(p, m).is_some_and(|t| t >= 26) {
                out.report(
                    &APP_INDEXING_SERVICE,
                    fact,
                    "`UPDATE_INDEX` is configured as a service in your app, which is no longer supported for the API level you're targeting. Use a `BroadcastReceiver` instead.",
                );
            }
        }
    }

    // 3. MipmapIcons (a `@drawable/` launcher icon where the build keeps only some densities).
    if out.is_enabled(&MIPMAP_ICONS) {
        for fact in p.own(DRAWABLE_ICON) {
            // A `com.android.test` module has no lint task: its kind is unknown here.
            let restricted = |mi: &ModuleInfo| match mi.kind {
                ModuleKind::Unknown => false,
                _ if mi.densities.every.is_empty() => false,
                ModuleKind::Application => true,
                // The model does not say whether a library has resources.
                ModuleKind::Library => !mi.no_resources && !p.unread_build().android_resources,
            };
            if p.module_info(fact.file).is_some_and(restricted) && in_every_variant(p, fact.file) && p.densities(fact.file).is_some() {
                out.report(&MIPMAP_ICONS, fact, "Should use `@mipmap` instead of `@drawable` for launcher icons");
            }
        }
    }

    // The remaining checks require `.greenlight/model` (`buildVariant` / `buildModule` in lint).
    let Some(model) = p.model.as_deref() else { return };

    // 4. GradleOverrides (`<uses-sdk>` `minSdkVersion` / `targetSdkVersion` overridden by Gradle).
    if out.is_enabled(&GRADLE_OVERRIDES) {
        for fact in p.own(USES_SDK_OVERRIDE) {
            if p.in_test_sources(fact.file) {
                continue;
            }
            let m = p.module(fact.file);
            if m == u32::MAX {
                continue;
            }
            let Some(mod_dir) = p.modules.get(m as usize) else { continue };
            let Some(mm) = model.find_module(mod_dir) else { continue };
            let attr = p.str(fact.a);
            let gradle_val = match attr {
                "minSdkVersion" => mm.min_sdk,
                "targetSdkVersion" => mm.target_sdk,
                _ => None,
            };
            if let Some(gv) = gradle_val {
                let mval = p.str(fact.b);
                out.report(
                    &GRADLE_OVERRIDES,
                    fact,
                    format!("This `{attr}` value (`{mval}`) is not used; it is always overridden by the value specified in the Gradle build script (`{gv}`)"),
                );
            }
        }
    }

    // 5. WearableBindListener (`BIND_LISTENER` with resolved `play-services-wearable >= 8.2.0`).
    if out.is_enabled(&WEARABLE_BIND_LISTENER) {
        for fact in p.own(WEAR_BIND_LISTENER) {
            if p.in_test_sources(fact.file) {
                continue;
            }
            let m = p.module(fact.file);
            if m == u32::MAX {
                continue;
            }
            let Some(mod_dir) = p.modules.get(m as usize) else { continue };
            let Some(mm) = model.find_module(mod_dir) else { continue };
            let has_wearable_8_2 = mm.classpaths.iter().any(|(cfg, ids)| {
                !cfg.to_ascii_lowercase().contains("test")
                    && ids.iter().any(|&idx| {
                        model.artifacts.get(idx).is_some_and(|a| {
                            a.coordinates
                                .strip_prefix("com.google.android.gms:play-services-wearable:")
                                .is_some_and(|ver| {
                                    super::media_browser_service_compat_version::compare_gradle_version(ver, "8.2.0")
                                        != std::cmp::Ordering::Less
                                })
                        })
                    })
            });
            if has_wearable_8_2 {
                out.report(
                    &WEARABLE_BIND_LISTENER,
                    fact,
                    "The `com.google.android.gms.wearable.BIND_LISTENER` action is deprecated",
                );
            }
        }
    }

    // 6. MockLocation (`ACCESS_MOCK_LOCATION` in `src/main/AndroidManifest.xml` when `buildModule` exists).
    if out.is_enabled(&MOCK_LOCATION) {
        for fact in p.own(MOCK_LOCATION_PERM) {
            if p.in_test_sources(fact.file) {
                continue;
            }
            let m = p.module(fact.file);
            if m == u32::MAX {
                continue;
            }
            let Some(mod_dir) = p.modules.get(m as usize) else { continue };
            if model.find_module(mod_dir).is_none() {
                continue;
            }
            let rel = p.path(fact.file);
            let within = if mod_dir.is_empty() || mod_dir == "." {
                rel
            } else {
                match rel.strip_prefix(mod_dir).and_then(|r| r.strip_prefix('/')) {
                    Some(r) => r,
                    None => continue,
                }
            };
            // `src/main/AndroidManifest.xml` is never a debug-only or test source provider.
            if within == "src/main/AndroidManifest.xml" {
                out.report(
                    &MOCK_LOCATION,
                    fact,
                    "Mock locations should only be requested in a test or debug-specific manifest file (typically `src/debug/AndroidManifest.xml`)",
                );
            }
        }
    }
}

/// Activities registered twice in one manifest, by the name lint completes with the package.
fn duplicate_activities<'p>(p: &'p Project, out: &mut ProjectSink, manifest_of: &dyn Fn(u32) -> Option<&'p Fact>) {
    let mut seen: Vec<Cow<[u8]>> = Vec::new();
    for group in p.own(ACTIVITY).chunk_by(|a, b| a.file == b.file) {
        if group.len() < 2 {
            continue;
        }
        let file = group[0].file;
        // The manifest's `package` attribute; without one, the project's package, which outside
        // Gradle is null (and the name is completed with the text "null"), and inside it the
        // build's namespace, which greenlight does not know.
        let package: Option<&[u8]> = match manifest_of(file) {
            Some(m) if m.n & M_HAS_PACKAGE != 0 => Some(p.s(m.a)),
            _ if p.module(file) == u32::MAX => Some(b"null"),
            _ => None,
        };
        seen.clear();
        for fact in group {
            let name = p.s(fact.a);
            let relative = name[0] == b'.' || !name.contains(&b'.');
            let full: Cow<[u8]> = if !relative {
                Cow::Borrowed(name)
            } else if let Some(package) = package {
                let mut v = Vec::with_capacity(package.len() + 1 + name.len());
                v.extend_from_slice(package);
                if name[0] != b'.' {
                    v.push(b'.');
                }
                v.extend_from_slice(name);
                Cow::Owned(v)
            } else {
                continue;
            };
            if seen.contains(&full) {
                out.report(&DUPLICATE_ACTIVITY, fact, format!("Duplicate registration for activity `{}`", text(&full)));
            } else {
                seen.push(full);
            }
        }
    }
}

/// `lookForNonUniqueNames`: permissions (and permission groups) whose names end alike but differ.
fn unique_permissions<'p>(p: &'p Project, out: &mut ProjectSink, manifest_of: &dyn Fn(u32) -> Option<&'p Fact>) {
    const PLACEHOLDER: &[u8] = b"${applicationId}";
    // Per base name: the full name last seen, `None` when it is one greenlight cannot know.
    let mut names: Vec<(&[u8], Option<Cow<[u8]>>)> = Vec::new();
    let mut ordered: Vec<&Fact> = Vec::new();
    for group in p.own(PERMISSION).chunk_by(|a, b| a.file == b.file) {
        if group.len() < 2 {
            continue;
        }
        let file = group[0].file;
        let Some(m) = manifest_of(file) else { continue };
        let gradle = p.module(file) != u32::MAX;
        // Where lint reports: at the name, or, when its own merge lost the records, the file.
        let whole_file = if gradle {
            false
        } else if m.n & M_MERGE_CLEAN != 0 {
            false
        } else if m.n & M_MERGE_LOST != 0 {
            true
        } else {
            continue;
        };
        let library = if gradle { p.module_info(file).is_some_and(|mi| mi.kind == ModuleKind::Library) } else { p.android_library };
        // Outside Gradle lint puts the package in for `${applicationId}` (an application's);
        // a Gradle application's merged manifest has its application id there, unknown here.
        let application_id = if !gradle && !library && m.n & M_HAS_PACKAGE != 0 { Some(p.s(m.a)) } else { None };
        ordered.clear();
        ordered.extend(group.iter());
        ordered.sort_by_key(|f| f.n >> P_SEQ_SHIFT);
        for (kind, human) in [(0, "Permission"), (P_GROUP, "Permission group")] {
            names.clear();
            for &fact in ordered.iter().filter(|f| f.n & P_GROUP == kind) {
                let written = p.s(fact.a);
                // The field of `Manifest.permission` the name becomes: what follows its last dot.
                let base = &written[written.iter().rposition(|&b| b == b'.').map_or(0, |i| i + 1)..];
                let mut name: Option<Cow<[u8]>> = Some(Cow::Borrowed(written));
                if contains(written, PLACEHOLDER) {
                    if let Some(id) = application_id {
                        name = Some(Cow::Owned(replace_all(written, PLACEHOLDER, id)));
                    } else if gradle && !library {
                        // The build puts its application id there.
                        name = None;
                    }
                }
                if let Some(n) = &name {
                    if contains(n, b"${") {
                        if gradle && !library {
                            // The build fills in its placeholders: a name, but not one known here.
                            name = None;
                        } else {
                            // An unknown placeholder: the names may or may not turn out the same.
                            continue;
                        }
                    }
                }
                match names.iter_mut().find(|(b, _)| *b == base) {
                    Some((_, previous)) => {
                        if let (Some(prev), Some(now)) = (previous.as_ref(), name.as_ref()) {
                            if prev != now {
                                let msg = format!(
                                    "{human} name `{}` is not unique (appears in both `{}` and `{}`)",
                                    text(base),
                                    text(prev),
                                    text(now)
                                );
                                if whole_file {
                                    out.report_file(&UNIQUE_PERMISSION, file, msg);
                                } else {
                                    out.report(&UNIQUE_PERMISSION, fact, msg);
                                }
                            }
                        }
                        // The later name is the one the next is compared with.
                        *previous = name;
                    }
                    None => names.push((base, name)),
                }
            }
        }
    }
}

/// `checkApplication` on the merged manifest: `checkBackup` and `checkIcon`.
fn merged_application<'p>(p: &'p Project, out: &mut ProjectSink, manifest_of: &dyn Fn(u32) -> Option<&'p Fact>) {
    let applications = p.own(APPLICATION);
    let attrs = p.own(APP_ATTR);
    let watch_faces = p.own(WATCH_FACE);
    let attrs_of = |file: u32| -> &[Fact] {
        let lo = attrs.partition_point(|a| a.file < file);
        let hi = attrs.partition_point(|a| a.file <= file);
        &attrs[lo..hi]
    };

    // Outside Gradle: each manifest by itself (lint's command-line project).
    if !p.android_library {
        let min: i64 = if p.min_sdk_known { p.min_sdk as i64 } else { -1 };
        // lint's `targetSdk`: the stated one, else the minimum, else -1.
        let target: i64 = target_of(p, CLI).map_or(-1, |t| t as i64);
        for app in applications.iter().filter(|a| p.module(a.file) == u32::MAX && !p.in_test_sources(a.file)) {
            if app.n & A_EMPTY != 0 {
                continue;
            }
            let Some(m) = manifest_of(app.file) else { continue };
            let file_attrs: Vec<&Fact> = attrs_of(app.file).iter().collect();
            let wff = app.n & A_WATCH_FACE_PROPERTY != 0 || watch_faces.iter().any(|w| p.module(w.file) == u32::MAX);
            let place = if m.n & M_MERGE_CLEAN != 0 {
                Some(false)
            } else if m.n & M_MERGE_LOST != 0 {
                Some(true)
            } else {
                None
            };
            check_icon(p, out, app, &file_attrs, wff);
            if let Some(at_tag) = place {
                check_backup(p, out, &file_attrs, min, Some(target), at_tag);
            }
        }
    }

    // Gradle: each application module, with the project modules it depends on.
    let mut members: Vec<bool> = Vec::new();
    for (index, mi) in p.module_info.iter().enumerate() {
        if mi.kind != ModuleKind::Application {
            continue;
        }
        let module = index as u32;
        members.clear();
        members.resize(p.modules.len(), false);
        let mut stack = vec![module];
        while let Some(m) = stack.pop() {
            if std::mem::replace(&mut members[m as usize], true) {
                continue;
            }
            stack.extend(p.module_info[m as usize].dependencies.iter().copied());
        }
        let in_set = |file: u32| {
            let m = p.module(file);
            m != u32::MAX && members[m as usize] && !p.in_test_sources(file)
        };
        let apps: Vec<&Fact> = applications.iter().filter(|a| in_set(a.file)).collect();
        if apps.iter().all(|a| a.n & A_EMPTY != 0) {
            continue;
        }
        let merged: Vec<&Fact> = attrs.iter().filter(|a| in_set(a.file)).collect();
        // An attribute declared in more than one of the manifests: which value wins is the
        // merger's business (priorities, `tools:replace`), not decided here.
        let ambiguous = merged.iter().enumerate().any(|(i, a)| merged[..i].iter().any(|b| p.s(b.a) == p.s(a.a)));
        if ambiguous {
            continue;
        }
        // The `<application>` lint reports about is the module's own (its first manifest's).
        let Some(own) = apps.iter().filter(|a| p.module(a.file) == module).min_by_key(|a| p.lint_rank(a.file)) else { continue };
        let wff = apps.iter().any(|a| a.n & A_WATCH_FACE_PROPERTY != 0) || watch_faces.iter().any(|w| p.module(w.file) == module);
        check_icon(p, out, own, &merged, wff);
        let min = mi.min_sdk.or(if p.min_sdk_known { Some(p.min_sdk) } else { None });
        let target = target_of(p, module);
        if let Some(min) = min {
            check_backup(p, out, &merged, min as i64, target.map(|t| t as i64), false);
        }
    }
}

/// `checkIcon`: the merged `<application>` has no `android:icon`, and the project is not a
/// watch face.
fn check_icon(p: &Project, out: &mut ProjectSink, application: &Fact, attrs: &[&Fact], watch_face: bool) {
    if watch_face || attrs.iter().any(|a| p.s(a.a) == b"icon") {
        return;
    }
    // The location of the merged element is found again in the project's manifest by matching
    // elements, which does not depend on the merger's records: always the tag's name.
    out.report(&MISSING_APPLICATION_ICON, application, "Should explicitly set `android:icon`, there is no default");
}

/// `checkBackup`. `target` is `None` when unknown (then only what does not depend on it is
/// decided); `at_tag` reports at the `<application` tag instead of the attribute's value.
fn check_backup(p: &Project, out: &mut ProjectSink, attrs: &[&Fact], min: i64, target: Option<i64>, at_tag: bool) {
    let find = |name: &[u8]| attrs.iter().copied().find(|a| p.s(a.a) == name);
    let allow_backup = find(b"allowBackup");
    let rules = find(b"dataExtractionRules");
    let full_backup = find(b"fullBackupContent");
    let mut report = |at: &Fact, msg: String| {
        if out.suppressed_at(&DATA_EXTRACTION_RULES, at) {
            return;
        }
        let (line, col) = if at_tag {
            let c = p.s(at.c);
            (u32::from_le_bytes(c[..4].try_into().unwrap()), u32::from_le_bytes(c[4..8].try_into().unwrap()))
        } else {
            ((at.n >> 32) as u32, at.n as u32)
        };
        out.report_at(&DATA_EXTRACTION_RULES, at.file, line, col, msg);
    };
    if min < 31 {
        let Some(target) = target else { return };
        if target < 31 {
            return;
        }
        if let Some(a) = allow_backup.filter(|a| p.s(a.b) == b"false" && rules.is_none()) {
            report(
                a,
                "The attribute `android:allowBackup` is deprecated from Android 12 and higher and may be removed in future versions. Consider adding the attribute `android:dataExtractionRules` specifying an `@xml` resource which configures cloud backups and device transfers on Android 12 and higher.".into(),
            );
        } else if let (Some(a), None) = (full_backup, rules) {
            report(
                a,
                "The attribute `android:fullBackupContent` is deprecated from Android 12 and higher and may be removed in future versions. Consider adding the attribute `android:dataExtractionRules` specifying an `@xml` resource which configures cloud backups and device transfers on Android 12 and higher.".into(),
            );
        } else if let (Some(a), None) = (rules, full_backup) {
            report(
                a,
                format!("The attribute `android:dataExtractionRules` only applies for Android 12 and higher; since `minSdkVersion` is API {min} you should also set `android:fullBackupContent`"),
            );
        }
    } else if rules.is_none() {
        if let Some(a) = allow_backup {
            if full_backup.is_none() && p.s(a.b) == b"true" {
                report(a, "The attribute `android:allowBackup` is deprecated from Android 12 and the default allows backup".into());
            } else {
                report(
                    a,
                    "The attribute `android:allowBackup` is deprecated from Android 12 and may be removed in future versions. Consider adding the attribute `android:dataExtractionRules` specifying an `@xml` resource which configures backups and device transfers on Android 12 and higher.".into(),
                );
            }
        }
        if let Some(a) = full_backup {
            report(
                a,
                "The attribute `android:fullBackupContent` is deprecated from Android 12 and higher and may be removed in future versions. Consider adding the attribute `android:dataExtractionRules` specifying an `@xml` resource which configures backups and device transfers on Android 12 and higher.".into(),
            );
        }
    }
}

/// The `<permission>` and `<permission-group>` children of the root that the merged manifest
/// keeps, as facts, in order.
fn permissions(f: &XmlFile, root: u32, out: &mut Sink) {
    let mut seq: u64 = 0;
    for e in f.children(root) {
        let group = match f.name(e) {
            b"permission" => 0,
            b"permission-group" => P_GROUP,
            _ => continue,
        };
        // The manifest merger drops an element marked tools:node="remove…" or "replace".
        let dropped = f.tools_attr(e, b"node").is_some_and(|a| {
            let v = f.value(a);
            v.starts_with(b"remove") || v.as_ref() == b"replace"
        });
        if dropped {
            continue;
        }
        let Some(a) = android(f, e, b"name") else { continue };
        let name = f.value(a);
        // The merger's records point to the first element with this key: a later duplicate is
        // reported there.
        let first = f
            .children(root)
            .filter(|&c| f.name(c) == f.name(e))
            .find_map(|c| android(f, c, b"name").filter(|n| f.value(n) == name))
            .unwrap_or(a);
        out.fact(PERMISSION, e, first.name_start, &name, b"", b"", group | seq << P_SEQ_SHIFT);
        seq += 1;
    }
}

/// Whether lint's own manifest merge (outside Gradle) keeps the records that map merged nodes to
/// the source: `Some(true)` when it does, `Some(false)` when it loses them, `None` when the
/// manifest has something whose effect was not measured.
///
/// The records are lost when the merger reports an error (lint then falls back to a document
/// without them, and a finding on an attribute lands on its element). Measured with lint 9.6:
/// lost with `tools:node="removeAll"`, a `tools:node` value that is no instruction,
/// `tools:selector`, a `tools:replace` of an attribute the element does not have or a
/// `tools:remove` of one it has, an element of a type the merger keys by an attribute without it
/// (an `<action>` or `<category>` of an intent filter without a name, an `<intent-filter>` with no
/// child element), two elements with one key that differ, and an `<activity>`,
/// `<activity-alias>`, `<service>` or `<receiver>` of the `<application>` with an
/// `<intent-filter>` and no `android:exported` when the manifest's target level is above 30
/// (`ManifestMerger2.checkExportedDeclaration`), and a value its element's model does not take: a
/// `<purpose>`'s level that is no number, a `required` that is no boolean, a `glEsVersion` that is
/// no version, a `protectionLevel` of another name.
/// Kept with none of those in a manifest of only the elements below.
pub(super) fn merge_state(f: &XmlFile, root: u32) -> Option<bool> {
    let mut unknown = false;
    let (mut applications, mut uses_sdks) = (0, 0);
    let package = f.attr(root, b"package").map(|a| f.value(a));
    // An application's package has two segments (an error).
    if package.as_ref().is_some_and(|p| !p.contains(&b'.')) {
        unknown = true;
    }
    for e in f.elems() {
        let tag = f.name(e);
        for a in f.attrs(e) {
            if f.attr_ns_uri(e, a) != Some(TOOLS_URI) {
                continue;
            }
            let value = f.value(a);
            match f.local(a) {
                b"ignore" | b"targetApi" => {}
                b"node" => match value.as_ref() {
                    b"merge" | b"replace" | b"remove" | b"strict" | b"mergeOnlyAttributes" => {}
                    // The merger reads `merge_only_attributes` too.
                    v if v.contains(&b'_') => unknown = true,
                    _ => return Some(false),
                },
                b"selector" => return Some(false),
                b"replace" | b"remove" => {
                    let want = f.local(a) == b"replace";
                    for name in value.split(|&b| b == b',') {
                        let name = java_trim(name);
                        if f.attr(e, name).is_some() != want {
                            return Some(false);
                        }
                    }
                }
                _ => unknown = true,
            }
        }
        if e == root {
            continue;
        }
        // The values the merger validates (`AttributeModel.setOnReadValidator`): `None` for a
        // reference, where that is one.
        let valid = match tag {
            b"uses-feature" | b"uses-library" => match android(f, e, b"required").map(|a| f.value(a)) {
                Some(v) if matches!(v.first(), Some(b'@' | b'?')) => None,
                Some(v) if !matches!(v.as_ref(), b"true" | b"True" | b"TRUE" | b"false" | b"False" | b"FALSE") => Some(false),
                _ => Some(tag != b"uses-feature" || android(f, e, b"glEsVersion").is_none_or(|a| is_gles_version(&f.value(a)))),
            },
            b"permission" => Some(android(f, e, b"protectionLevel").is_none_or(|a| is_protection_level(&f.value(a)))),
            b"purpose" => {
                let levels = [b"minSdkVersion", b"maxSdkVersion"].map(|level| android(f, e, level).map(|a| f.value(a)));
                if levels.iter().flatten().any(|v| matches!(v.first(), Some(b'@' | b'?'))) {
                    None
                } else {
                    Some(levels.iter().flatten().all(|v| to_int_or_null(v).is_some()))
                }
            }
            _ => Some(true),
        };
        match valid {
            Some(true) => {}
            Some(false) => return Some(false),
            None => unknown = true,
        }
        let in_filter = || f.parent(e).is_some_and(|p| f.name(p) == b"intent-filter");
        let key: &[&[u8]] = match tag {
            // Keyed by its actions and categories (and data); with no child element it has no
            // key. Two alike are not an error, whatever they hold.
            b"intent-filter" => {
                if !f.elem(e).has_child_elems {
                    return Some(false);
                }
                &[]
            }
            b"action" | b"category" if in_filter() => &[b"name"],
            b"data" if in_filter() => &[],
            b"application" => {
                applications += 1;
                &[]
            }
            b"uses-sdk" => {
                uses_sdks += 1;
                &[]
            }
            b"supports-screens" | b"profileable" | b"queries" => &[],
            // Keyed by a resolver of its own, measured only with a name.
            b"provider" => {
                if android(f, e, b"name").is_none() {
                    unknown = true;
                }
                &[]
            }
            b"uses-feature" => &[b"name", b"glEsVersion"],
            b"activity" | b"activity-alias" | b"service" | b"receiver" | b"uses-permission" | b"uses-permission-sdk-23" | b"permission" | b"permission-group"
            | b"permission-tree" | b"meta-data" | b"uses-library" | b"package" | b"property" | b"purpose" => &[b"name"],
            // Elements of the merger's model whose effect was not measured.
            b"manifest" | b"action" | b"category" | b"data" | b"intent" | b"compatible-screens" | b"screen" | b"grant-uri-permission" | b"path-permission" | b"instrumentation"
            | b"key-sets" | b"module" | b"original-package" | b"restrict-update" | b"protected-broadcast" | b"nav-graph" | b"processes" | b"sdk-library"
            | b"supports-gl-texture" | b"uses-configuration" | b"general-purpose" | b"specific-purpose" | b"uses-sdk-library" | b"attribution"
            | b"allow-component-access" => {
                unknown = true;
                &[]
            }
            // Anything else is no element of the merger's model (measured with one).
            t if t.contains(&b':') => {
                unknown = true;
                &[]
            }
            _ => &[],
        };
        if key.is_empty() {
            continue;
        }
        let key_of = |el: u32| {
            let v = key.iter().find_map(|k| android(f, el, k).map(|a| f.value(a)).filter(|v| !v.is_empty()))?;
            // A name of the manifest's package may leave it out.
            Some(match &package {
                Some(p) if v.starts_with(b".") => Cow::Owned([p.as_ref(), v.as_ref()].concat()),
                _ => v,
            })
        };
        let Some(k) = key_of(e) else { return Some(false) };
        // An earlier sibling with the same key: the same element twice is a warning, two that
        // differ an error.
        let Some(parent) = f.parent(e) else { continue };
        for s in f.children(parent).take_while(|&s| s != e) {
            if f.name(s) != tag || key_of(s).as_deref() != Some(k.as_ref()) {
                continue;
            }
            // One written with the package and one without: whether they differ is not decided here.
            if android_value(f, s, b"name") != android_value(f, e, b"name") {
                unknown = true;
                continue;
            }
            // So is text in one of them.
            if [s, e].iter().any(|&x| f.text_nodes(x).any(|t| !f.node_value(&t).iter().all(u8::is_ascii_whitespace))) {
                unknown = true;
                continue;
            }
            if f.elem(s).has_child_elems || f.elem(e).has_child_elems {
                // Measured with the purposes of a permission: the same ones, in any order.
                let measured = matches!(tag, b"uses-permission" | b"uses-permission-sdk-23") && f.children(s).chain(f.children(e)).all(|c| f.name(c) == b"purpose" && !f.elem(c).has_child_elems);
                if !measured {
                    unknown = true;
                } else if !same_attributes(f, s, e) || !same_children(f, s, e) {
                    return Some(false);
                }
            } else if !same_attributes(f, s, e) {
                return Some(false);
            }
        }
    }
    // `checkExportedDeclaration`: the target level is the `<uses-sdk>`'s `targetSdkVersion`, else
    // its `minSdkVersion`, else 1. A codename or another value is not decided here.
    let target = || -> Option<u32> {
        let Some(uses_sdk) = f.elems().find(|&e| f.name(e) == b"uses-sdk") else { return Some(1) };
        if uses_sdks > 1 || f.parent(uses_sdk) != Some(root) {
            return None;
        }
        let Some(a) = android(f, uses_sdk, b"targetSdkVersion").or_else(|| android(f, uses_sdk, b"minSdkVersion")) else { return Some(1) };
        let v = f.value(a);
        if v.is_empty() || !v.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(&v).ok()?.parse().ok()
    };
    let application = f.children(root).find(|&c| f.name(c) == b"application");
    let needs_exported = application.is_some_and(|app| {
        f.children(app).any(|c| {
            matches!(f.name(c), b"activity" | b"activity-alias" | b"service" | b"receiver")
                && f.children(c).any(|i| f.name(i) == b"intent-filter")
                && android(f, c, b"exported").is_none()
        })
    });
    if needs_exported {
        match target() {
            Some(t) if t > 30 => return Some(false),
            Some(_) => {}
            None => unknown = true,
        }
    }
    if unknown || applications > 1 || uses_sdks > 1 {
        None
    } else {
        Some(true)
    }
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

/// The same attributes with the same values, in any order; `tools:` attributes (instructions to
/// the merger) do not count.
fn same_attributes(f: &XmlFile, a: u32, b: u32) -> bool {
    let own = |e: u32| -> Vec<&Attr> { f.attrs(e).iter().filter(|p| f.attr_ns_uri(e, p) != Some(TOOLS_URI)).collect() };
    let (x, y) = (own(a), own(b));
    x.len() == y.len() && x.iter().all(|p| y.iter().any(|q| f.attr_name(q) == f.attr_name(p) && f.value(q) == f.value(p)))
}

/// The same child elements, in any order.
fn same_children(f: &XmlFile, a: u32, b: u32) -> bool {
    f.children(a).count() == f.children(b).count() && f.children(a).all(|x| f.children(b).any(|y| f.name(x) == f.name(y) && same_attributes(f, x, y)))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    find(hay, needle).is_some()
}

fn replace_all(hay: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(hay.len() + with.len());
    let mut rest = hay;
    while let Some(i) = find(rest, needle) {
        v.extend_from_slice(&rest[..i]);
        v.extend_from_slice(with);
        rest = &rest[i + needle.len()..];
    }
    v.extend_from_slice(rest);
    v
}

/// `checkLabel`: an activity's label that says what its application's label says.
fn redundant_label(f: &XmlFile, activity: u32, parent: Option<u32>, out: &mut Sink) {
    let Some(label) = android(f, activity, b"label") else { return };
    let Some(application) = parent.filter(|&p| f.name(p) == b"application") else { return };
    // `getAttributeNS` gives the empty string for an attribute that is not there: an activity
    // with `android:label=""` under an application without a label is reported too.
    if f.value(label) == android_value(f, application, b"label") {
        out.report_attr(&REDUNDANT_LABEL, activity, label, "Redundant label can be removed");
    }
}

/// `checkDeviceAdmin`: a receiver with the device-admin meta-data needs an intent filter for
/// `DEVICE_ADMIN_ENABLED` that has no `<data>`.
fn device_admin(f: &XmlFile, receiver: u32, out: &mut Sink) {
    let mut filter_found = false;
    let mut admin = None;
    for child in f.children(receiver) {
        let tag = f.name(child);
        if tag == b"intent-filter" && !filter_found {
            let (mut data, mut action) = (false, false);
            for c in f.children(child) {
                match f.name(c) {
                    b"action" => action |= android_value(f, c, b"name").as_ref() == b"android.app.action.DEVICE_ADMIN_ENABLED",
                    b"data" => data = true,
                    _ => {}
                }
            }
            filter_found = action && !data;
        } else if tag == b"meta-data" {
            if let Some(a) = android(f, child, b"name") {
                if f.value(a).as_ref() == b"android.app.device_admin" {
                    // The last one is where lint reports.
                    admin = Some((child, a));
                }
            }
        }
    }
    if let (Some((meta, a)), false) = (admin, filter_found) {
        out.report_attr(&DEVICE_ADMIN, meta, a, "You must have an intent filter for action `android.app.action.DEVICE_ADMIN_ENABLED`");
    }
}
