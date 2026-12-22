//! lint's `RtlDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/RtlDetector.java`.
//! Issues: RtlHardcoded, RtlCompat, RtlSymmetry, RtlEnabled.
//!
//! What the detector says about an attribute depends on the element (which other attributes it
//! has) and on the project: its `minSdkVersion` and `targetSdkVersion`, and whether the app's
//! manifest lets right-to-left layout happen. lint reports each incident provisionally with the
//! conditions it needs and filters when it knows the project; here the attribute hook notes a
//! candidate as a fact, having decided what the element decides, and `finish` applies the
//! project's conditions and writes the message.
//!
//! Attributes are matched by namespace, as lint does (`ANDROID_URI.equals(getNamespaceURI())`,
//! `hasAttributeNS(ANDROID_URI, …)`), whatever prefix the file binds it to; values are the DOM's
//! (references decoded).
//!
//! The project's side, as lint has it:
//!
//! - **Right-to-left applies** when the main project's `targetSdkVersion` is at least 17 and the
//!   merged manifest's `<application>` does not say `android:supportsRtl="false"`. An application
//!   that says nothing counts as enabled (lint tests `!"false".equals(value)`), a value such as
//!   `@bool/rtl` too, and so does a manifest with no `<application>` at all (the merged manifest
//!   always has one). No manifest: does not apply. lint decides this from the merged manifest
//!   with a fresh detector, so an `android:supportsRtl="false"` on an `<activity>` changes
//!   nothing (verified).
//! - The levels are lint's `Project.getMinSdk()` / `getTargetSdk()`: in the command-line layout
//!   the configured ones or the root manifest's `<uses-sdk>` (the target falls back to the
//!   minimum, and is -1 when neither is stated); in a Gradle build the main module's build script
//!   (`security::main_target_sdk`). A target greenlight cannot read there (a version catalog greenlight
//!   does not resolve, a convention plugin) is taken to be at least 17, which every build of the
//!   last decade is; the "Redundant attribute … targetSdkVersion N" message then prints the
//!   `minSdkVersion`. The lint command line refuses Gradle projects, so that part has no
//!   fixture.
//! - lint filters by the manifest of the app being analysed, merged with its libraries'. greenlight
//!   takes the main manifests of the whole tree together (the first `<application>` that sets
//!   `android:supportsRtl` decides).
//! - A folder's API level is its configuration's version qualifier, as sdk-common's
//!   `FolderConfiguration` reads the folder name: `layout-v17-land` is not a valid configuration,
//!   so it has none (-1), while `layout-land-v17` is 17 (verified).
//!
//! Quirks kept, because they are what lint reports:
//!
//! - a padding or margin attribute whose opposite has the same value is skipped altogether
//!   (`paddingLeft="8dp" paddingRight="8dp"` gets no "consider replacing");
//! - below API 17 an old attribute without its start/end twin gets "Consider adding …" whether
//!   or not right-to-left applies (the one message that does not ask for it);
//! - the suggested old value is made by replacing `Start`/`End` in the *value* as well
//!   (`layout_toStartOf="@id/btnStart"` suggests `layout_toLeftOf="@id/btnLeft"`);
//! - any attribute value merely containing `left` or `right` counts for `gravity`.
//!
//! Kotlin: `Gravity.LEFT` / `Gravity.RIGHT`, where lint resolves the name to a field of
//! `android.view.Gravity`. Here: the qualifier names `android.view.Gravity` (by the file's
//! imports, fully qualified, or a type alias of the file), or the name alone is the imported
//! constant or is used inside a class that extends `Gravity`; and nothing nearer (a local, a
//! parameter, a member, an enum entry, a companion's property) declares the name. A named
//! argument's name and a callable reference are not references.
//!
//! UAST shows some code to the detector more than once, and lint reports it each time:
//!
//! - the default value of a primary constructor's `val`/`var` parameter: once as the parameter's
//!   and once as the property's initializer (not in an annotation class or a value class);
//! - the `init` blocks and the superclass constructor call's arguments of a class for which
//!   Kotlin adds a parameterless constructor on the JVM (every parameter of a non-private primary
//!   constructor has a default value; not an inner, enum, sealed, annotation or value class, nor
//!   `@JvmOverloads`, nor when the class declares a constructor without parameters itself);
//! - and, not reproduced (it takes types): the value assigned to a synthetic property of a Java
//!   class (`view.gravity = Gravity.LEFT`), which UAST shows again as the setter's argument.
//!   Fixture `rtl/gap-java_synthetic_setter` shows it.
//!
//! A value class's `init` blocks and property accessors are not shown to the detector at all.
//! Java sources are not read.

use crate::rules::prelude::*;

use super::chrome_os_source::{resolve_local, type_name};
use super::foreground_service_permission::{mains, target_of};
use super::locale_folder::folder_config;
use super::security::main_target_sdk;

pub const IMPLEMENTED: bool = true;

pub static RTL_COMPAT: RuleMeta = RuleMeta {
    id: "RtlCompat",
    origin: Origin::Lint,
    set: "Internationalization:Bidirectional Text",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static RTL_ENABLED: RuleMeta = RuleMeta {
    id: "RtlEnabled",
    origin: Origin::Lint,
    set: "Internationalization:Bidirectional Text",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static RTL_SYMMETRY: RuleMeta = RuleMeta {
    id: "RtlSymmetry",
    origin: Origin::Lint,
    set: "Internationalization:Bidirectional Text",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static RTL_HARDCODED: RuleMeta = RuleMeta {
    id: "RtlHardcoded",
    origin: Origin::Lint,
    set: "Internationalization:Bidirectional Text",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&RTL_COMPAT, &RTL_ENABLED, &RTL_SYMMETRY, &RTL_HARDCODED];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// API level in which right-to-left support was added.
const RTL_API: u32 = 17;

const GRAVITY: &str = "android.view.Gravity";

/// A finding that depends on the project: `n` is the kind (below) and flags; `a`, `b` what the
/// message needs (for most kinds the attribute's name as written and its value).
const CANDIDATE: u16 = 1;
/// The file uses right-to-left attributes (`textAlignment`, or a gravity of `start`/`end`).
const USES_RTL: u16 = 2;
/// The file has an `android:supportsRtl` attribute.
const SPECIFIES_RTL: u16 = 3;
/// A manifest: `a` is its `<application>`'s `android:supportsRtl`; `n` bit 0 says whether
/// `android:supportsRtl` is set, bit 1 whether an `<application>` element is present.
const MANIFEST: u16 = 4;

// Kinds of candidate.
/// `supportsRtl="true"`: needs a target of 17. At the value.
const K_TARGET: u64 = 1;
/// `textAlignment` without a gravity: `a` is the gravity to add.
const K_ALSO_GRAVITY: u64 = 2;
/// `textAlignment` and gravity disagree: `a` the gravity as written, `b` the one expected.
const K_INCONSISTENT: u64 = 3;
/// `gravity="left"`.
const K_GRAVITY: u64 = 4;
/// Padding on one side only.
const K_SYMMETRY: u64 = 5;
/// Left/right attribute next to its start/end twin.
const K_REDUNDANT: u64 = 6;
/// Left/right attribute alone (decided as add vs replace by per-module `minSdk` in `finish`).
const K_OLD_ALONE: u64 = 7;
/// Start/end attribute alone, below API 17.
const K_ALSO_OLD: u64 = 9;
/// `Gravity.LEFT` in Kotlin; bits from `TIMES_SHIFT` up: how many times UAST shows it.
const K_KOTLIN: u64 = 10;
const KIND_MASK: u64 = 0xff;
/// The file is in a folder for API 17 or later (`layout-v17`).
const F_V17: u64 = 1 << 8;
/// Left rather than right.
const F_LEFT: u64 = 1 << 9;
const TIMES_SHIFT: u32 = 16;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Layout, XmlKind::Manifest]
    }

    fn attributes(&self) -> &'static [&'static str] {
        &[
            "supportsRtl",
            "gravity",
            "layout_gravity",
            "textAlignment",
            "layout_alignParentLeft",
            "layout_alignParentStart",
            "layout_alignParentRight",
            "layout_alignParentEnd",
            "layout_marginLeft",
            "layout_marginStart",
            "layout_marginRight",
            "layout_marginEnd",
            "paddingLeft",
            "paddingStart",
            "paddingRight",
            "paddingEnd",
            "drawableLeft",
            "drawableStart",
            "drawableRight",
            "drawableEnd",
            "listPreferredItemPaddingLeft",
            "listPreferredItemPaddingStart",
            "listPreferredItemPaddingRight",
            "listPreferredItemPaddingEnd",
            "layout_toLeftOf",
            "layout_toStartOf",
            "layout_toRightOf",
            "layout_toEndOf",
            "layout_alignLeft",
            "layout_alignStart",
            "layout_alignRight",
            "layout_alignEnd",
        ]
    }

    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        if f.attr_ns_uri(e, a) != Some(ANDROID_URI) {
            // Not a framework attribute: `MissingPrefix`'s business, if anyone's.
            return;
        }
        let name = f.local(a);
        let value = f.value(a);
        let value: &[u8] = &value;
        // `element.getAttributeNodeNS(ANDROID_URI, name)`.
        let android = |local: &[u8]| f.attr_uri(e, ANDROID_URI, local);
        match name {
            b"supportsRtl" => {
                out.fact(SPECIFIES_RTL, e, a.name_start, b"", b"", b"", 0);
                if f.name(e) != b"application" {
                    out.report_attr(
                        &RTL_ENABLED,
                        e,
                        a,
                        format!("Wrong declaration: `{}` should be defined on the `<application>` element", String::from_utf8_lossy(f.attr_name(a))),
                    );
                }
                // `Boolean.valueOf`.
                if value.eq_ignore_ascii_case(b"true") {
                    out.fact(CANDIDATE, e, a.value_start, b"", b"", b"", K_TARGET);
                }
            }
            b"textAlignment" => {
                out.fact(USES_RTL, e, a.name_start, b"", b"", b"", 0);
                let expected: &[u8] = if value == b"center" {
                    b"center_horizontal"
                } else if value.ends_with(b"Start") {
                    b"start"
                } else if value.ends_with(b"End") {
                    b"end"
                } else {
                    // `inherit`, `gravity`, …
                    return;
                };
                match android(b"gravity").or_else(|| android(b"layout_gravity")) {
                    Some(gravity) => {
                        let spec = f.value(gravity);
                        // `center` stands for both of its directions (and `fill` for its, which
                        // no text alignment expects).
                        let agrees = spec.split(|&b| b == b'|').map(java_trim).any(|g| g == expected || (g == b"center" && expected == b"center_horizontal"));
                        if !agrees {
                            out.fact(CANDIDATE, e, a.value_start, &spec, expected, b"", K_INCONSISTENT);
                        }
                    }
                    None => {
                        if folder_version(f.folder()) < RTL_API as i32 {
                            out.fact(CANDIDATE, e, a.name_start, expected, b"", b"", K_ALSO_GRAVITY);
                        }
                    }
                }
            }
            b"gravity" | b"layout_gravity" => {
                let left = contains(value, b"left");
                if !left && !contains(value, b"right") {
                    if contains(value, b"start") || contains(value, b"end") {
                        out.fact(USES_RTL, e, a.name_start, b"", b"", b"", 0);
                    }
                    return;
                }
                out.fact(CANDIDATE, e, a.value_start, b"", b"", b"", K_GRAVITY | if left { F_LEFT } else { 0 });
            }
            _ => {
                let Some((twin, old)) = twin(name) else { return };
                if let Some(opposite) = opposite(name) {
                    // A padding or margin attribute.
                    match android(opposite.as_bytes()) {
                        Some(o) => {
                            if *f.value(o) == *value {
                                // Symmetric: lint says nothing more about it.
                                return;
                            }
                        }
                        None => {
                            // The opposite side may be given in the other vocabulary.
                            let other = self::twin(opposite.as_bytes()).map(|t| t.0).unwrap_or("");
                            if name.starts_with(b"padding") && android(other.as_bytes()).is_none() {
                                out.fact(CANDIDATE, e, a.name_start, f.attr_name(a), b"", b"", K_SYMMETRY);
                            }
                        }
                    }
                }
                let has_twin = android(twin.as_bytes()).is_some();
                let folder = folder_version(f.folder());
                let v17 = folder >= RTL_API as i32;
                if old {
                    if has_twin {
                        out.fact(CANDIDATE, e, a.name_start, f.attr_name(a), b"", b"", K_REDUNDANT | if v17 { F_V17 } else { 0 });
                    } else {
                        out.fact(CANDIDATE, e, a.name_start, f.attr_name(a), value, b"", K_OLD_ALONE | if v17 { F_V17 } else { 0 });
                    }
                } else if !has_twin && !v17 {
                    out.fact(CANDIDATE, e, a.name_start, f.attr_name(a), value, b"", K_ALSO_OLD);
                }
            }
        }
    }

    fn elements(&self) -> &'static [&'static str] {
        &["manifest"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if f.kind != XmlKind::Manifest || f.root() != Some(e) {
            return;
        }
        let mut n = 0u64;
        let mut supports = std::borrow::Cow::Borrowed(&b""[..]);
        // `getFirstSubTagByName(root, "application")`, `getAttributeNS(ANDROID_URI, …)`.
        if let Some(app) = f.children(e).find(|&c| f.name(c) == b"application") {
            n |= 2;
            if let Some(v) = f.attr_uri(app, ANDROID_URI, b"supportsRtl") {
                n |= 1;
                supports = f.value(v);
            }
        }
        out.fact(MANIFEST, u32::MAX, 0, &supports, b"", b"", n);
    }

    fn kinds(&self) -> &'static [K] {
        &[K::NameRef]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let text = f.text(n);
        let left = text == b"LEFT";
        if !left && text != b"RIGHT" {
            return;
        }
        let Some(parent) = f.tree.parent_of(n) else { return };
        let qualifier = match f.tree.k(parent) {
            // `Gravity::LEFT` is a reference to the property, and a named argument's name is no
            // reference at all: UAST has no simple name for either.
            K::CallableRef | K::ValueArgumentName => return,
            K::DotQualified => match qualified_parts(f, parent) {
                Some((receiver, selector)) if selector == n => Some(receiver),
                _ => None,
            },
            _ => None,
        };
        let is_gravity = match qualifier {
            Some(r) => match f.tree.k(r) {
                K::NameRef => names_gravity(f, r),
                K::DotQualified => f.text(r) == GRAVITY.as_bytes(),
                _ => false,
            },
            // The constant by its simple name: imported, or inherited by a subclass of `Gravity`,
            // unless something nearer has that name.
            None => {
                !shadowed(f, n, text) && (in_gravity_subclass(f, n) || refers_to(f, text, if left { "android.view.Gravity.LEFT" } else { "android.view.Gravity.RIGHT" }))
            }
        };
        if !is_gravity {
            return;
        }
        let times = uast_visits(f, n);
        if times > 0 {
            out.fact(CANDIDATE, n, f.span(n).0, b"", b"", b"", K_KOTLIN | if left { F_LEFT } else { 0 } | times << TIMES_SHIFT);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let candidates = p.own(CANDIDATE);
        let uses = p.own(USES_RTL);
        if candidates.is_empty() && uses.is_empty() {
            return;
        }

        // Each module's main manifest.
        let mut modules: Vec<(u32, u8, &Fact)> = Vec::new();
        for m in p.own(MANIFEST) {
            let module = p.module(m.file);
            let rank = manifest_rank(p.path(m.file), if module == u32::MAX { "" } else { p.modules[module as usize].as_str() });
            match modules.iter_mut().find(|x| x.0 == module) {
                Some(x) => {
                    if rank < x.1 {
                        *x = (module, rank, m);
                    }
                }
                None => modules.push((module, rank, m)),
            }
        }
        let specifies = p.own(SPECIFIES_RTL);
        let gradle = !p.modules.is_empty();
        // Per-main-project merged manifest RTL state (memoized for Gradle builds).
        let merged_cache: std::cell::RefCell<std::collections::HashMap<u32, MergedRtl>> = std::cell::RefCell::new(std::collections::HashMap::new());
        let merged_rtl = |main: u32| -> MergedRtl {
            *merged_cache.borrow_mut().entry(main).or_insert_with(|| compute_merged_rtl(p, main, &modules, specifies))
        };

        // Command-line fallback: any manifest at all, and the first `<application>` that sets
        // `supportsRtl`.
        let any_manifest = !modules.is_empty();
        let global_says_false = modules.iter().map(|m| m.2).find(|f| f.n & 1 != 0).is_some_and(|f| p.s(f.a) == b"false");
        // `mainProject.targetSdk >= 17`; a level greenlight cannot read is taken to be (see the head
        // of the file).
        let target_17 = |file: u32| main_target_sdk(p, file).map_or(true, |t| t >= RTL_API as i64);
        let rtl = |file: u32| {
            if !target_17(file) {
                return false;
            }
            if !gradle {
                return any_manifest && !global_says_false;
            }
            let ms = mains(p, file);
            if ms.iter().any(|&m| {
                let info = merged_rtl(m);
                info.any_manifest && info.specifies_rtl && !info.says_false
            }) {
                return true;
            }
            if ms.iter().all(|&m| merged_rtl(m).says_false) {
                return false;
            }
            any_manifest && !global_says_false
        };

        let min_of = |file: u32| p.module_info(file).and_then(|i| i.min_sdk).unwrap_or(p.min_sdk);
        // Whether the file's minSdk is known: its module's, the configured one, or lint's
        // command-line layout (no Gradle build), where a manifest without `<uses-sdk>` means 1. In
        // a Gradle build whose level greenlight cannot read (modules that disagree, no model),
        // taking it to be 1 would ask every modern layout for pre-17 attributes: `RtlCompat`,
        // which only asks for those, stays silent there.
        let min_known = |file: u32| !gradle || p.min_sdk_known || p.module_info(file).is_some_and(|i| i.min_sdk.is_some());

        for c in candidates {
            let min = min_of(c.file);
            let kind = c.n & KIND_MASK;
            let v17 = c.n & F_V17 != 0;
            let left = c.n & F_LEFT != 0;
            // The attribute as written (`android:paddingLeft`), its prefix and its own name.
            let attr = p.str(c.a);
            let (prefix, name) = attr.split_once(':').unwrap_or(("", attr));
            let value = p.str(c.b);
            let twin_name = twin(name.as_bytes()).map(|t| t.0).unwrap_or("");
            match kind {
                K_TARGET => {
                    if min < RTL_API && !target_17(c.file) {
                        out.report(&RTL_ENABLED, c, "You must set `android:targetSdkVersion` to at least 17 when enabling RTL support");
                    }
                }
                K_ALSO_GRAVITY => {
                    if rtl(c.file) && min < RTL_API && min_known(c.file) {
                        out.report(
                            &RTL_COMPAT,
                            c,
                            format!("To support older versions than API 17 (project specifies {min}) you must **also** specify `gravity` or `layout_gravity=\"{attr}\"`"),
                        );
                    }
                }
                K_INCONSISTENT => {
                    if rtl(c.file) {
                        out.report(
                            &RTL_COMPAT,
                            c,
                            format!("Inconsistent alignment specification between `textAlignment` and `gravity` attributes: was `{attr}`, expected `{value}`"),
                        );
                    }
                }
                K_GRAVITY => {
                    if rtl(c.file) {
                        let (new, old) = if left { ("start", "left") } else { ("end", "right") };
                        out.report(&RTL_HARDCODED, c, format!("Use \"`{new}`\" instead of \"`{old}`\" to ensure correct behavior in right-to-left locales"));
                    }
                }
                K_SYMMETRY => {
                    if rtl(c.file) {
                        let opposite = opposite(name.as_bytes()).unwrap_or("");
                        out.report(&RTL_SYMMETRY, c, format!("When you define `{name}` you should probably also define `{opposite}` for right-to-left symmetry"));
                    }
                }
                K_REDUNDANT => {
                    if rtl(c.file) && (min >= RTL_API || v17) {
                        let target = own_target(p, c.file);
                        out.report(&RTL_HARDCODED, c, format!("Redundant attribute `{name}`; already defining `{twin_name}` with `targetSdkVersion` {target}"));
                    }
                }
                K_OLD_ALONE => {
                    if min < RTL_API {
                        // The one message that does not ask whether right-to-left applies.
                        if !v17 {
                            out.report(&RTL_HARDCODED, c, format!("Consider adding `{prefix}:{twin_name}=\"{value}\"` to better support right-to-left layouts"));
                        }
                    } else if rtl(c.file) {
                        out.report(
                            &RTL_HARDCODED,
                            c,
                            format!("Consider replacing `{attr}` with `{prefix}:{twin_name}=\"{value}\"` to better support right-to-left layouts"),
                        );
                    }
                }
                K_ALSO_OLD => {
                    if rtl(c.file) && min < RTL_API && min_known(c.file) {
                        // `convertNewToOld` on the value too.
                        let old_value = if value.contains("Start") { value.replace("Start", "Left") } else { value.replace("End", "Right") };
                        out.report(
                            &RTL_COMPAT,
                            c,
                            format!("To support older versions than API 17 (project specifies {min}) you should **also** add `{prefix}:{twin_name}=\"{old_value}\"`"),
                        );
                    }
                }
                K_KOTLIN => {
                    if rtl(c.file) {
                        let (new, old) = if left { ("START", "LEFT") } else { ("END", "RIGHT") };
                        for _ in 0..c.n >> TIMES_SHIFT {
                            out.report(&RTL_HARDCODED, c, format!("Use \"`Gravity.{new}`\" instead of \"`Gravity.{old}`\" to ensure correct behavior in right-to-left locales"));
                        }
                    }
                }
                _ => {}
            }
        }

        if !gradle {
            // Command-line layout: one project, reported at its manifest if it uses RTL
            // attributes and nowhere specifies `supportsRtl`.
            let mut seen: Vec<u32> = Vec::new();
            for u in uses {
                let module = p.module(u.file);
                if seen.contains(&module) {
                    continue;
                }
                seen.push(module);
                if !rtl(u.file) || specifies.iter().any(|s| p.module(s.file) == module) {
                    continue;
                }
                let Some(manifest) = modules.iter().find(|x| x.0 == module).map(|x| x.2) else { continue };
                out.report_file(
                    &RTL_ENABLED,
                    manifest.file,
                    "The project references RTL attributes, but does not explicitly enable or disable RTL support with `android:supportsRtl` in the manifest",
                );
            }
        } else {
            // Gradle builds: `RtlDetector.afterCheckRootProject` reports `RtlEnabled` once on the
            // main project's manifest when its merged manifest has an `<application>` element,
            // does not specify `android:supportsRtl` anywhere in the merged manifest (main module,
            // transitive project dependencies, or external AAR manifests), and targets API >= 17.
            let multi_module = p.modules.len() > 1;
            let has_any_app = p.module_info.iter().any(|info| info.kind == crate::project::ModuleKind::Application);
            let has_any_unknown = p.module_info.iter().any(|info| info.kind == crate::project::ModuleKind::Unknown);
            let mut seen_mains: Vec<u32> = Vec::new();
            for u in uses {
                for main in mains(p, u.file) {
                    if seen_mains.contains(&main) {
                        continue;
                    }
                    seen_mains.push(main);
                    let main_kind = p.module_info.get(main as usize).map(|i| i.kind).unwrap_or(crate::project::ModuleKind::Unknown);
                    // In a multi-module build without `.greenlight/model`, convention plugins hide
                    // `com.android.application` / `com.android.library` (`ModuleKind::Unknown`),
                    // so a library manifest declaring `<application>` (e.g. for services or
                    // activities) cannot be distinguished from an application module. Stay silent
                    // rather than over-reporting `RtlEnabled` on library manifests.
                    if multi_module && main_kind == crate::project::ModuleKind::Unknown {
                        continue;
                    }
                    // In a multi-module build with an application module (or unknown-kind modules
                    // that may include an app), library modules do not own the app's
                    // `android:supportsRtl` setting.
                    if main_kind == crate::project::ModuleKind::Library && (has_any_app || (multi_module && has_any_unknown)) {
                        continue;
                    }
                    if target_of(p, main).is_some_and(|t| t < RTL_API) {
                        continue;
                    }
                    let info = merged_rtl(main);
                    // `getMergedManifestRtlSetting` returns null (so `rtlApplies` is false) when
                    // the merged manifest has no `<application>` element.
                    if !info.has_app || info.specifies_rtl || info.says_false {
                        continue;
                    }
                    let Some(manifest) = modules.iter().find(|x| x.0 == main).map(|x| x.2) else { continue };
                    out.report_file(
                        &RTL_ENABLED,
                        manifest.file,
                        "The project references RTL attributes, but does not explicitly enable or disable RTL support with `android:supportsRtl` in the manifest",
                    );
                }
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct MergedRtl {
    any_manifest: bool,
    has_app: bool,
    specifies_rtl: bool,
    says_false: bool,
}

fn compute_merged_rtl(p: &Project, main: u32, modules: &[(u32, u8, &Fact)], specifies: &[Fact]) -> MergedRtl {
    let mut out = MergedRtl::default();
    let deps = p.transitive_deps(main);
    let in_merged = |m: u32| m == main || deps.contains(&m);
    // Highest priority first: `main`'s own manifest before dependency modules' manifests.
    let mut decided = false;
    let mut consider = |f: &Fact| {
        out.any_manifest = true;
        if f.n & 2 != 0 {
            out.has_app = true;
        }
        if f.n & 1 != 0 {
            out.specifies_rtl = true;
            if !decided {
                let raw = p.str(f.a);
                let resolved = p.substitute_placeholders(main, raw);
                out.says_false = resolved == "false";
                decided = true;
            }
        }
    };
    if let Some((_, _, m)) = modules.iter().find(|x| x.0 == main) {
        consider(m);
    }
    for &(m, _, f) in modules {
        if m != main && in_merged(m) {
            consider(f);
        }
    }
    if specifies.iter().any(|s| in_merged(p.module(s.file))) {
        out.specifies_rtl = true;
    }
    for path in &p.merged_manifests(main).external_paths {
        if let Ok(src) = std::fs::read(path) {
            let (app, sup) = lib_manifest_rtl(p, main, &src);
            if app {
                out.has_app = true;
            }
            if let Some(is_false) = sup {
                out.specifies_rtl = true;
                if !decided {
                    out.says_false = is_false;
                    decided = true;
                }
            }
        }
    }
    out
}

/// Reads `<application>` presence and `android:supportsRtl` from a raw manifest XML (used for
/// external AAR manifests from `.greenlight/model`). Returns `(has_app, Option<is_false>)`.
fn lib_manifest_rtl(p: &Project, main: u32, src: &[u8]) -> (bool, Option<bool>) {
    let mut doc = crate::xml::XmlDoc::default();
    doc.parse(src);
    let f = XmlFile { path: "AndroidManifest.xml", src, doc: &doc, kind: XmlKind::Manifest };
    let Some(root) = f.root() else { return (false, None) };
    let Some(app) = f.children(root).find(|&c| f.name(c) == b"application") else {
        return (false, None);
    };
    match f.attr_uri(app, ANDROID_URI, b"supportsRtl") {
        Some(v) => {
            let val = f.value(v);
            let raw = std::str::from_utf8(val.as_ref()).unwrap_or("");
            let resolved = p.substitute_placeholders(main, raw);
            (true, Some(resolved == "false"))
        }
        None => (true, None),
    }
}

/// lint's `context.project.targetSdk` for a file, as the "Redundant attribute" message prints
/// it: the module's own level (not the main project's), with lint's fallbacks; where greenlight
/// cannot read it, the configured `minSdkVersion`.
fn own_target(p: &Project, file: u32) -> i64 {
    let run = p.target_sdk.or(if p.min_sdk_known { Some(p.min_sdk) } else { None });
    match p.module_info(file) {
        Some(info) => info.target_sdk.or(info.min_sdk).or(p.target_sdk).map_or(p.min_sdk as i64, i64::from),
        None => run.map_or(-1, i64::from),
    }
}

/// Which of a module's manifests is the main one: the one of the `main` source set (or, in the
/// old project layout, the one at the top), then a multiplatform module's Android one.
fn manifest_rank(path: &str, module_dir: &str) -> u8 {
    let rel = path.strip_prefix(module_dir).unwrap_or(path).trim_start_matches('/');
    match rel {
        "src/main/AndroidManifest.xml" | "AndroidManifest.xml" => 0,
        "src/androidMain/AndroidManifest.xml" => 1,
        _ => 2,
    }
}

// --- Kotlin --------------------------------------------------------------------------------------

/// Whether a simple name used as a qualifier means the class `android.view.Gravity`: imported
/// (or in scope as the compiler resolves it), or a type alias of it in this file, and not a
/// local, parameter or property of that name.
fn names_gravity(f: &KtFile, r: u32) -> bool {
    let name = f.text(r);
    if resolve_local(f, r, name).is_some() {
        return false;
    }
    refers_to(f, name, GRAVITY) || f.tree.children(0).any(|d| f.tree.k(d) == K::TypeAlias && f.name(d) == Some(name) && aliases_gravity(f, d))
}

/// Whether a type alias stands for `android.view.Gravity`.
fn aliases_gravity(f: &KtFile, alias: u32) -> bool {
    let Some(ty) = f.tree.child(alias, K::TypeReference) else { return false };
    match type_name(f, ty) {
        Some(written) => written == GRAVITY.as_bytes() || (!written.contains(&b'.') && refers_to_type(f, written, GRAVITY)),
        None => false,
    }
}

/// Whether a simple name is declared nearer than an import: a local or parameter, a property of
/// an enclosing class or object, an enum entry of an enclosing enum, or a property of an
/// enclosing class's companion object.
fn shadowed(f: &KtFile, n: u32, name: &[u8]) -> bool {
    if resolve_local(f, n, name).is_some() {
        return true;
    }
    let tree = f.tree;
    let mut p = tree.parent_of(n);
    while let Some(a) = p {
        if tree.k(a) == K::ClassBody {
            for m in tree.children(a) {
                match tree.k(m) {
                    K::EnumEntry if f.name(m) == Some(name) => return true,
                    K::ObjectDeclaration if is_companion(f, m) => {
                        if members(f, m).any(|x| tree.k(x) == K::Property && f.name(x) == Some(name)) {
                            return true;
                        }
                    }
                    _ => {}
                }
            }
        }
        p = tree.parent_of(a);
    }
    false
}

/// Whether a name is used inside a class or object whose supertypes name `android.view.Gravity`:
/// Kotlin lets a subclass use a Java superclass's static fields by their simple names.
fn in_gravity_subclass(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    let mut p = tree.parent_of(n);
    while let Some(a) = p {
        if matches!(tree.k(a), K::Class | K::ObjectDeclaration) {
            if let Some(list) = tree.child(a, K::SuperTypeList) {
                for entry in tree.children(list) {
                    let Some(ty) = tree.child(entry, K::TypeReference) else { continue };
                    let Some(written) = type_name(f, ty) else { continue };
                    if written == GRAVITY.as_bytes() || (!written.contains(&b'.') && refers_to_type(f, written, GRAVITY)) {
                        return true;
                    }
                }
            }
        }
        p = tree.parent_of(a);
    }
    false
}

/// How many times lint's UAST visitor meets an expression (see the head of the file): 1 for most
/// code, twice for each enclosing construct UAST shows twice, 0 inside a value class's `init`
/// blocks and property accessors.
fn uast_visits(f: &KtFile, n: u32) -> u64 {
    let tree = f.tree;
    let mut times = 1;
    let mut child = n;
    while let Some(p) = tree.parent_of(child) {
        match tree.k(p) {
            K::ValueParameter => {
                // The default value of a primary constructor's property parameter is also the
                // property's initializer.
                if is_expression(tree.k(child)) && (f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some()) {
                    let class = tree.parent_of(p).filter(|&l| tree.k(l) == K::ValueParameterList).and_then(|l| tree.parent_of(l)).filter(|&c| tree.k(c) == K::PrimaryConstructor).and_then(|c| tree.parent_of(c));
                    if let Some(class) = class {
                        if !f.has_modifier(class, Soft::Annotation) && !is_value_class(f, class) {
                            times *= 2;
                        }
                    }
                }
            }
            K::ClassInitializer => {
                if let Some(class) = tree.parent_of(p).and_then(|b| tree.parent_of(b)) {
                    if is_value_class(f, class) {
                        return 0;
                    }
                    if has_jvm_no_arg_constructor(f, class) {
                        times *= 2;
                    }
                }
            }
            K::SuperTypeCallEntry => {
                if tree.k(child) == K::ValueArgumentList {
                    if let Some(class) = tree.parent_of(p).and_then(|l| tree.parent_of(l)) {
                        if has_jvm_no_arg_constructor(f, class) {
                            times *= 2;
                        }
                    }
                }
            }
            K::PropertyAccessor => {
                let class = tree.parent_of(p).and_then(|prop| tree.parent_of(prop)).filter(|&b| tree.k(b) == K::ClassBody).and_then(|b| tree.parent_of(b));
                if class.is_some_and(|c| is_value_class(f, c)) {
                    return 0;
                }
            }
            _ => {}
        }
        child = p;
    }
    times
}

pub(super) fn is_value_class(f: &KtFile, class: u32) -> bool {
    f.tree.k(class) == K::Class && (f.has_modifier(class, Soft::Value) || f.has_modifier(class, Soft::Inline))
}

/// Whether Kotlin gives the class an extra constructor without parameters on the JVM, which
/// UAST shows with the `init` blocks and the superclass call as its body: every parameter of the
/// primary constructor has a default value (and there is at least one), the constructor is not
/// private nor `@JvmOverloads`, the class declares no constructor without parameters itself and
/// is not an interface, enum, annotation, sealed, inner or value class (measured with lint).
pub(super) fn has_jvm_no_arg_constructor(f: &KtFile, class: u32) -> bool {
    let tree = f.tree;
    if tree.k(class) != K::Class || is_interface(f, class) || is_enum(f, class) || is_value_class(f, class) {
        return false;
    }
    if f.has_modifier(class, Soft::Annotation) || f.has_modifier(class, Soft::Sealed) || f.has_modifier(class, Soft::Inner) {
        return false;
    }
    let Some(ctor) = tree.child(class, K::PrimaryConstructor) else { return false };
    if f.has_modifier(ctor, Soft::Private) || f.has_annotation(ctor, &[b"JvmOverloads"]) {
        return false;
    }
    let mut params = value_params(f, ctor).peekable();
    if params.peek().is_none() || !params.all(|prm| tree.children(prm).any(|c| is_expression(tree.k(c)))) {
        return false;
    }
    !members(f, class).any(|m| tree.k(m) == K::SecondaryConstructor && value_params(f, m).next().is_none())
}

// --- attributes ----------------------------------------------------------------------------------

/// The start/end attribute of a left/right one and the other way round, and whether the name
/// given is the old (left/right) one.
fn twin(name: &[u8]) -> Option<(&'static str, bool)> {
    Some(match name {
        b"layout_alignParentLeft" => ("layout_alignParentStart", true),
        b"layout_alignParentRight" => ("layout_alignParentEnd", true),
        b"layout_marginLeft" => ("layout_marginStart", true),
        b"layout_marginRight" => ("layout_marginEnd", true),
        b"paddingLeft" => ("paddingStart", true),
        b"paddingRight" => ("paddingEnd", true),
        b"drawableLeft" => ("drawableStart", true),
        b"drawableRight" => ("drawableEnd", true),
        b"listPreferredItemPaddingLeft" => ("listPreferredItemPaddingStart", true),
        b"listPreferredItemPaddingRight" => ("listPreferredItemPaddingEnd", true),
        b"layout_toLeftOf" => ("layout_toStartOf", true),
        b"layout_toRightOf" => ("layout_toEndOf", true),
        b"layout_alignLeft" => ("layout_alignStart", true),
        b"layout_alignRight" => ("layout_alignEnd", true),
        b"layout_alignParentStart" => ("layout_alignParentLeft", false),
        b"layout_alignParentEnd" => ("layout_alignParentRight", false),
        b"layout_marginStart" => ("layout_marginLeft", false),
        b"layout_marginEnd" => ("layout_marginRight", false),
        b"paddingStart" => ("paddingLeft", false),
        b"paddingEnd" => ("paddingRight", false),
        b"drawableStart" => ("drawableLeft", false),
        b"drawableEnd" => ("drawableRight", false),
        b"listPreferredItemPaddingStart" => ("listPreferredItemPaddingLeft", false),
        b"listPreferredItemPaddingEnd" => ("listPreferredItemPaddingRight", false),
        b"layout_toStartOf" => ("layout_toLeftOf", false),
        b"layout_toEndOf" => ("layout_toRightOf", false),
        b"layout_alignStart" => ("layout_alignLeft", false),
        b"layout_alignEnd" => ("layout_alignRight", false),
        _ => return None,
    })
}

/// The opposite side of a padding or margin attribute, in the same vocabulary.
fn opposite(name: &[u8]) -> Option<&'static str> {
    Some(match name {
        b"paddingLeft" => "paddingRight",
        b"paddingRight" => "paddingLeft",
        b"paddingStart" => "paddingEnd",
        b"paddingEnd" => "paddingStart",
        b"layout_marginLeft" => "layout_marginRight",
        b"layout_marginRight" => "layout_marginLeft",
        b"layout_marginStart" => "layout_marginEnd",
        b"layout_marginEnd" => "layout_marginStart",
        _ => return None,
    })
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The API level of a resource folder (`layout-v17`, `layout-land-v21`): its configuration's
/// version qualifier, the last one in a valid configuration; -1 when there is none or the name is
/// not a valid configuration (`layout-v17-land`), as `FolderConfiguration` reads it.
fn folder_version(folder: &str) -> i32 {
    let Some(last) = folder.rsplit('-').next().filter(|_| folder.contains('-')) else { return -1 };
    let b = last.as_bytes();
    if b.len() < 2 || !b[0].eq_ignore_ascii_case(&b'v') || !b[1].is_ascii_digit() {
        return -1;
    }
    if folder_config(folder).is_none() {
        return -1;
    }
    let digits = b[1..].iter().take_while(|c| c.is_ascii_digit()).fold(0i64, |n, &d| (n * 10 + (d - b'0') as i64).min(i32::MAX as i64));
    digits as i32
}
