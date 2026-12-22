//! androidx Glance Wear lint (WearWidgetIssueRegistry), the two detectors that read resource XML and
//! the manifest: the checks that ship inside `androidx.glance.wear:wear-core`'s AAR (its `lint.jar`).
//!
//! Source: androidx `glance/wear/wear-lint` (`WearWidgetProviderXmlDetector`,
//! `WearWidgetConfigActivityDetector`, `WearWidgetContainerTypeResolver`), checked against wear-core
//! 1.0.0-alpha25's `lint.jar`. The provider detector is the same back to alpha17 (alpha16 has the first
//! two issues only, and no quotes around `previewImage`), the other back to alpha23.
//! Issues:
//! - WearWidgetMissingContainer: a `<wearwidget-provider>` without a `<container>` child
//! - WearWidgetMissingPreviewImage: a `<container>` without `previewImage`
//! - WearWidgetMissingContainerType: a `<container>` without `type`
//! - WearWidgetDuplicateContainerType: two `<container>`s of one provider with the same type
//! - WearWidgetUnsupportedContainerType: the tile compat type
//! - WearWidgetUnrecognizedContainerType: a type that is none of the three
//! - WearWidgetMissingProviderConfigCategory: an activity's `<intent-filter>` for a provider's
//!   `configIntentAction` without the `PROVIDER_CONFIG` category (xml-cross)
//!
//! The provider detector looks at every resource folder, and finds a `<wearwidget-provider>` and its
//! `<container>`s by local name; `type` and `previewImage` are the attributes written so, without a
//! prefix. The configuration detector looks at `res/xml*` and manifests, by tag name, and takes the
//! `android:configIntentAction` where there is no plain one (or an empty one).
//!
//! A type, a `configIntentAction` and an `<action>`'s name may be references to resources, which
//! both detectors follow through lint's resource repository: the first default (`values/`)
//! definition, else the first of all, its value unescaped as a string's is. lint's command-line
//! layout has the one `res` folder, so greenlight knows what that is, unless another directory of
//! the run defines the resource too: a project's libraries, which `project.properties` names, are
//! read after it. In a Gradle build the repository also holds the variant's other source sets,
//! generated values, the modules the module depends on and the libraries (AARs), in that order:
//! greenlight knows the value where the module's own `src/main/res` has a default definition, which
//! comes before all of those, and otherwise only that `glance_wear_container_type_large` and
//! `…_small` mean what wear-core defines them as, where the project does not define them itself.
//! What stays unknown is not judged: a container whose type is unknown is only ever a duplicate of
//! one with the same text.
//!
//! WearWidgetMissingProviderConfigCategory is decided per module (each has a lint analysis of its
//! own). An intent filter is reported when a provider greenlight is sure is analysed with it names one
//! of its actions (one of `src/main`, or of the filter's own source set), and no filter of any of
//! the module's manifests has that action and the category, or might. In the command-line layout
//! the directories of one run stand to each other as source sets do.

use super::credential_manager_digital_asset_link::{text_node, unescape_resource_string};
use super::locale_folder::folder_config;
use crate::rules::prelude::*;
use crate::xml::XmlDoc;

pub const IMPLEMENTED: bool = true;

const fn issue(id: &'static str, severity: Severity) -> RuleMeta {
    RuleMeta { id, origin: Origin::Lint, set: "Correctness", default_active: true, severity, default_excludes: &[], aliases: &[] }
}

pub static MISSING_CONTAINER: RuleMeta = issue("WearWidgetMissingContainer", Severity::Error);
pub static MISSING_PREVIEW_IMAGE: RuleMeta = issue("WearWidgetMissingPreviewImage", Severity::Error);
pub static MISSING_CONTAINER_TYPE: RuleMeta = issue("WearWidgetMissingContainerType", Severity::Error);
pub static DUPLICATE_CONTAINER_TYPE: RuleMeta = issue("WearWidgetDuplicateContainerType", Severity::Error);
pub static UNSUPPORTED_CONTAINER_TYPE: RuleMeta = issue("WearWidgetUnsupportedContainerType", Severity::Error);
pub static UNRECOGNIZED_CONTAINER_TYPE: RuleMeta = issue("WearWidgetUnrecognizedContainerType", Severity::Warning);
pub static MISSING_PROVIDER_CONFIG_CATEGORY: RuleMeta = issue("WearWidgetMissingProviderConfigCategory", Severity::Error);

pub static ISSUES: &[&RuleMeta] = &[
    &DUPLICATE_CONTAINER_TYPE,
    &MISSING_CONTAINER,
    &MISSING_CONTAINER_TYPE,
    &MISSING_PREVIEW_IMAGE,
    &MISSING_PROVIDER_CONFIG_CATEGORY,
    &UNRECOGNIZED_CONTAINER_TYPE,
    &UNSUPPORTED_CONTAINER_TYPE,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const CATEGORY_PROVIDER_CONFIG: &str = "com.google.android.clockwork.tiles.category.PROVIDER_CONFIG";

/// Facts. A `<container>`'s `type`: `a` as written, `n` the provider (its element).
const CONTAINER: u16 = 1;
/// A provider's `configIntentAction`: `a` as written.
const PROVIDER: u16 = 2;
/// An activity's `<intent-filter>`: `n` its element, times two, plus one if it has the category.
const FILTER: u16 = 3;
/// An `<action>`'s name in one: `a` as written, `n` the filter's element. `b` is `?` where the
/// manifest has a document type, which may say otherwise.
const ACTION: u16 = 4;
/// A string or integer lint reads and aapt2 does not: one whose element has a prefix (`<x:string
/// name="a">`), or in a `<declare-styleable>`. `a` the resource's name.
const LINTS_OWN: u16 = 5;
/// A provider without a container, or a container without an attribute: `n` which of `ISSUES`, `a`
/// the message.
const MISSING: u16 = 6;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        ALL_XML
    }

    fn elements(&self) -> &'static [&'static str] {
        &["wearwidget-provider", "intent-filter", "integer", "string", "item"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        // A folder that is none of resources (`res/unknown`): lint does not look in it.
        if f.kind == XmlKind::Other {
            return;
        }
        // Elements come by local name. The configuration detector then asks for the tag name.
        let tag = f.name(e);
        if matches!(local_name(tag), b"integer" | b"string" | b"item") {
            if f.kind == XmlKind::Values && (tag.contains(&b':') || f.parent(e).is_some_and(|p| f.name(p) == b"declare-styleable")) {
                if let Some(name) = f.value_of(e, b"name") {
                    out.fact(LINTS_OWN, u32::MAX, f.elem(e).start, &name, b"", b"", 0);
                }
            }
            return;
        }
        if local_name(tag) == b"intent-filter" {
            if tag == b"intent-filter" && f.kind == XmlKind::Manifest && f.path.rsplit('/').next() == Some("AndroidManifest.xml") {
                intent_filter(f, e, out);
            }
            return;
        }
        // What a document type's entities and default attributes make of a provider is not known.
        if has_document_type(f) {
            return;
        }
        if f.kind != XmlKind::Manifest {
            provider(f, e, out);
        }
        if tag == b"wearwidget-provider" && matches!(f.kind, XmlKind::Manifest | XmlKind::Xml) {
            let plain = f.value_of(e, b"configIntentAction").filter(|v| !v.is_empty());
            if let Some(action) = plain.or_else(|| f.attr_uri(e, ANDROID_URI, b"configIntentAction").map(|a| f.value(a))) {
                out.fact(PROVIDER, e, f.elem(e).start, &action, b"", b"", 0);
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let analysed = |d: &&Fact| !gradle(p) || source_set(p, d.file).is_some();
        for d in p.own(MISSING).iter().filter(analysed) {
            out.report(ISSUES[d.n as usize], d, String::from_utf8_lossy(p.s(d.a)));
        }
        // By provider: one inside another has its containers among the other's.
        let mut containers: Vec<&Fact> = p.own(CONTAINER).iter().filter(analysed).collect();
        containers.sort_by_key(|c| (c.file, c.n));
        for containers in containers.chunk_by(|a, b| (a.file, a.n) == (b.file, b.n)) {
            let types = containers.iter().map(|c| (p.s(c.a), container_type(p, c.file, p.s(c.a)))).collect::<Vec<_>>();
            judge(&types, |i, issue, msg| out.report(issue, containers[i], msg));
        }
        config_activities(p, out);
    }
}

fn local_name(tag: &[u8]) -> &[u8] {
    tag.iter().position(|&b| b == b':').map_or(tag, |i| &tag[i + 1..])
}

/// Whether a file has a document type: it may declare entities, which greenlight does not expand,
/// and attributes' default values.
fn has_document_type(f: &XmlFile) -> bool {
    f.root().is_some_and(|root| f.src[..f.elem(root).start as usize].windows(9).any(|w| w == b"<!DOCTYPE"))
}

// --- a provider's containers -------------------------------------------------------------------

/// `WearWidgetProviderXmlDetector.visitElement`.
fn provider(f: &XmlFile, e: u32, out: &mut Sink) {
    let containers: Vec<u32> = f.children(e).filter(|&c| local_name(f.name(c)) == b"container").collect();
    let mut missing = |issue: &'static RuleMeta, e: u32, msg: &str| {
        let n = ISSUES.iter().position(|i| i.id == issue.id).unwrap_or(0);
        out.fact(MISSING, e, f.elem(e).start, msg.as_bytes(), b"", b"", n as u64);
    };
    if containers.is_empty() {
        missing(&MISSING_CONTAINER, e, "Wear widget provider info must include at least one <container> tag");
        return;
    }
    let mut types = Vec::new();
    for c in containers {
        if f.attr(c, b"previewImage").is_none() {
            missing(&MISSING_PREVIEW_IMAGE, c, "This <container> tag is missing the 'previewImage' attribute");
        }
        match f.attr(c, b"type") {
            Some(a) => types.push((c, a)),
            None => missing(&MISSING_CONTAINER_TYPE, c, "This <container> tag is missing the 'type' attribute"),
        }
    }
    for (c, a) in types {
        out.fact(CONTAINER, c, a.name_start, &f.value(a), b"", b"", e as u64);
    }
}

/// `ResolvedContainerType`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum ContainerType {
    TileCompat,
    Large,
    Small,
    /// Of the text the container has (`Unrecognized(rawValue)`): two are the same type when their
    /// texts are.
    Unrecognized,
    /// A resource whose value greenlight does not know. The same text is the same type.
    Unknown,
}

/// What the detector reports of the types of one provider's containers, in document order.
fn judge(types: &[(&[u8], ContainerType)], mut report: impl FnMut(usize, &'static RuleMeta, String)) {
    for (i, &(raw, ty)) in types.iter().enumerate() {
        let text = String::from_utf8_lossy(raw);
        match ty {
            ContainerType::TileCompat => report(i, &UNSUPPORTED_CONTAINER_TYPE, "Tile compat container type is not supported in widget's metadata.".into()),
            ContainerType::Unrecognized => report(i, &UNRECOGNIZED_CONTAINER_TYPE, format!("Unrecognized container type '{text}'.")),
            _ => {}
        }
        let by_text = matches!(ty, ContainerType::Unrecognized | ContainerType::Unknown);
        if types[..i].iter().any(|&(r, t)| t == ty && (!by_text || r == raw)) {
            report(i, &DUPLICATE_CONTAINER_TYPE, format!("Duplicate container types are not allowed. Type '{text}' is duplicated."));
        }
    }
}

/// The type a value that is no reference names.
fn literal_type(v: &[u8]) -> ContainerType {
    let is = |name: &str, number: &[u8]| v == number || equals_ignore_case(v, name);
    if is("TILE_COMPAT", b"0") {
        ContainerType::TileCompat
    } else if is("LARGE", b"1") {
        ContainerType::Large
    } else if is("SMALL", b"2") {
        ContainerType::Small
    } else {
        ContainerType::Unrecognized
    }
}

/// `String.equalsIgnoreCase` with an upper case ASCII word: three characters outside ASCII are an
/// `I` or an `S` to it.
fn equals_ignore_case(v: &[u8], upper: &str) -> bool {
    let fold = |c: char| match c {
        'ı' | 'İ' => 'I',
        'ſ' => 'S',
        c => c.to_ascii_uppercase(),
    };
    std::str::from_utf8(v).is_ok_and(|v| v.chars().map(fold).eq(upper.chars()))
}

/// The integer or string resource a type refers to, as `WearWidgetContainerTypeResolver` asks: a
/// theme's (`?string/x`) and another package's (`@android:string/x`) too, by name alone.
fn value_reference(v: &[u8]) -> Option<ResRef<'_>> {
    parse_ref(v).filter(|r| matches!(r.ty, b"integer" | b"string"))
}

/// `WearWidgetContainerTypeResolver.resolve`, of a type written in `file`.
fn container_type(p: &Project, file: u32, raw: &[u8]) -> ContainerType {
    let mut visited: Vec<Vec<u8>> = Vec::new();
    let mut current = raw.to_vec();
    while !visited.contains(&current) {
        let Some(r) = value_reference(&current) else { return literal_type(&current) };
        let next = match definition(p, file, r.ty, r.name) {
            Definition::Value(v) => v,
            Definition::Absent if r.name == b"glance_wear_container_type_large" => return ContainerType::Large,
            Definition::Absent if r.name == b"glance_wear_container_type_small" => return ContainerType::Small,
            // Under Gradle a library may define it, or the build.
            Definition::Absent if !gradle(p) => return ContainerType::Unrecognized,
            _ => return ContainerType::Unknown,
        };
        visited.push(std::mem::replace(&mut current, next));
    }
    ContainerType::Unrecognized
}

// --- configuration activities ------------------------------------------------------------------

/// `visitIntentFilter`: the actions of an activity's filter, and whether it has the category.
fn intent_filter(f: &XmlFile, e: u32, out: &mut Sink) {
    if !f.parent(e).is_some_and(|a| matches!(f.name(a), b"activity" | b"activity-alias")) {
        return;
    }
    let unsure = has_document_type(f);
    let mut category = unsure;
    let mut actions = false;
    let start = f.elem(e).start;
    for c in f.children(e) {
        let tag = f.name(c);
        if !matches!(tag, b"action" | b"category") {
            continue;
        }
        let Some(name) = f.attr_uri(c, ANDROID_URI, b"name").map(|a| f.value(a)) else { continue };
        if tag == b"category" {
            category |= &*name == CATEGORY_PROVIDER_CONFIG.as_bytes();
        } else {
            actions = true;
            out.fact(ACTION, u32::MAX, start, &name, if unsure { b"?" } else { b"" }, b"", e as u64);
        }
    }
    if actions {
        out.fact(FILTER, e, start, b"", b"", b"", (e as u64) << 1 | category as u64);
    }
}

/// `resolveStringValue`.
#[derive(PartialEq, Debug)]
enum Action {
    Named(Vec<u8>),
    /// No action: a blank value.
    None,
    Unknown,
}

fn action(p: &Project, file: u32, raw: &[u8]) -> Action {
    let named = |v: Vec<u8>| if String::from_utf8_lossy(&v).chars().all(java::kotlin_is_whitespace) { Action::None } else { Action::Named(v) };
    let mut current = raw.to_vec();
    if !raw.starts_with(b"@") {
        return named(current);
    }
    let mut visited: Vec<Vec<u8>> = Vec::new();
    while !visited.contains(&current) {
        let Some(r) = parse_ref(&current).filter(|r| r.ty == b"string" && !r.is_framework()) else { break };
        let next = match definition(p, file, r.ty, r.name) {
            Definition::Value(v) => v,
            Definition::Absent if !gradle(p) => break,
            _ => return Action::Unknown,
        };
        visited.push(std::mem::replace(&mut current, next));
    }
    named(current)
}

/// Whether an action is among others as lint's analysis of `at` has them: certainly, certainly
/// not, or (`None`) perhaps.
fn among<'a>(action: &Action, at: &Place, others: impl Iterator<Item = (&'a Place<'a>, &'a Action)>) -> Option<bool> {
    let mut answer = Some(false);
    for (place, other) in others.filter(|(place, _)| place.project == at.project) {
        if other == action && (place.main || place == at && at.set.is_some()) {
            return Some(true);
        }
        if other == action || *other == Action::Unknown {
            answer = None;
        }
    }
    answer
}

/// `afterCheckRootProject`, for each project lint analyses: a module, or in lint's command-line
/// layout the directory of a manifest, with those of its libraries.
fn config_activities(p: &Project, out: &mut ProjectSink) {
    let (providers, filters) = (p.own(PROVIDER), p.own(FILTER));
    if providers.is_empty() || filters.is_empty() {
        return;
    }
    let declared: Vec<(Place, Action)> = providers.iter().filter_map(|d| Some((place(p, d.file)?, action(p, d.file, p.s(d.a))))).collect();
    let filters: Vec<(&Fact, Place, Vec<Action>)> = filters
        .iter()
        .filter_map(|filter| {
            let of_filter = |a: &&Fact| a.file == filter.file && a.n == filter.n >> 1;
            let actions = p.own(ACTION).iter().filter(of_filter).map(|a| if a.b.len == 0 { action(p, a.file, p.s(a.a)) } else { Action::Unknown });
            Some((filter, place(p, filter.file)?, actions.collect()))
        })
        .collect();
    let with_category = || filters.iter().filter(|(f, ..)| f.n & 1 == 1).flat_map(|(_, place, actions)| actions.iter().map(move |a| (place, a)));
    for (filter, at, actions) in filters.iter().filter(|(_, at, _)| at.set.is_some()) {
        // The first action that a provider declares and no filter with the category has.
        for a in actions {
            let name = match a {
                Action::Named(name) => String::from_utf8_lossy(name),
                Action::None => continue,
                Action::Unknown => break,
            };
            match (among(a, at, declared.iter().map(|(place, a)| (place, a))), among(a, at, with_category())) {
                (Some(false), _) | (_, Some(true)) => {}
                (Some(true), Some(false)) if replaced(p, filter.file) || manifest_left_out(p, filter.file) => break,
                (Some(true), Some(false)) => {
                    let msg = format!("Configuration activity intent-filter for action '{name}' must include '<category android:name=\"{CATEGORY_PROVIDER_CONFIG}\" />'");
                    out.report(&MISSING_PROVIDER_CONFIG_CATEGORY, filter, msg);
                    break;
                }
                // Perhaps the action lint names, perhaps not.
                _ => break,
            }
        }
    }
}

/// Whether a manifest under a module's `src/` may be one the build does not use: the module has
/// another outside it, which the build script may name in its place (`manifest.srcFile`). A project
/// model says which it is.
fn replaced(p: &Project, file: u32) -> bool {
    if !gradle(p) || p.model.as_deref().is_some_and(|m| m.source_dir_for_file(p.path(file)).is_some()) {
        return false;
    }
    let m = p.module(file);
    let in_src = |file: u32| in_module(p, file).is_some_and(|path| path.starts_with("src/"));
    in_src(file) && (0..p.files.len() as u32).any(|i| is_manifest(p, i) && p.module(i) == m && !in_src(i))
}

/// Whether the run did not read a manifest of the module's (`exclude`), which may have the category.
fn manifest_left_out(p: &Project, file: u32) -> bool {
    let Some(dir) = p.modules.get(p.module(file) as usize) else { return false };
    let of_model = p.model.as_deref().and_then(|m| m.module_for_file(p.path(file))).into_iter().flat_map(|m| &m.source_dirs).filter(|sd| sd.kind == "manifest");
    left_out(p, || of_model.map(|sd| sd.path.clone()).chain(list(p, &format!("{dir}/src")).map(|set| format!("{set}/AndroidManifest.xml"))))
}

// --- where a file belongs, and its resources -----------------------------------------------------

/// The project whose analysis a file is part of, and the source set it is in.
#[derive(PartialEq, Debug)]
struct Place<'p> {
    /// The module. In lint's command-line layout, where a project may take others in as its libraries
    /// (`project.properties`), all of them are one project here.
    project: &'p str,
    /// In lint's command-line layout, the directory that holds the manifest and `res`. `None` where
    /// the path does not say: a manifest the build script names, or one it does not use.
    set: Option<&'p str>,
    /// Every variant has the source set.
    main: bool,
}

/// Whether the run is of a Gradle build: its settings script says so where the modules' build scripts
/// have names of their own (`buildFileName`), which greenlight does not find.
fn gradle(p: &Project) -> bool {
    !p.modules.is_empty() || ["settings.gradle.kts", "settings.gradle"].iter().any(|name| p.root.join(name).is_file())
}

/// Whether there is a file among these that the run did not read (`exclude`).
fn left_out<I: Iterator<Item = String>>(p: &Project, files: impl FnOnce() -> I) -> bool {
    p.narrowed.is_some() && files().any(|path| p.root.join(&path).is_file() && !p.files.iter().any(|f| f.rel == path))
}

/// What a directory of the project holds.
fn list(p: &Project, dir: &str) -> impl Iterator<Item = String> {
    let dir = dir.trim_start_matches('/').to_string();
    std::fs::read_dir(p.root.join(&dir)).into_iter().flatten().flatten().map(move |e| format!("{dir}/{}", e.file_name().to_string_lossy()).trim_start_matches('/').to_string())
}

fn is_manifest(p: &Project, file: u32) -> bool {
    p.files[file as usize].kind == FileKind::Xml(XmlKind::Manifest)
}

/// A file's path in its module.
fn in_module<'p>(p: &'p Project, file: u32) -> Option<&'p str> {
    let dir = p.modules.get(p.module(file) as usize)?;
    p.path(file).strip_prefix(dir.as_str()).map(|path| path.trim_start_matches('/'))
}

/// The source set a manifest or resource file of a Gradle build is in (`Some(None)` where the path does not
/// say), or `None` where lint does not read it: in a test's source set (`checkTestSources` or not), in
/// one of Kotlin Multiplatform's that is not Android's, or in none of those the project model has.
fn source_set<'p>(p: &'p Project, file: u32) -> Option<Option<&'p str>> {
    if p.in_test_sources(file) {
        return None;
    }
    let (path, manifest) = (p.path(file), is_manifest(p, file));
    if let Some(model) = p.model.as_deref() {
        if let Some((_, sd)) = model.source_dir_for_file(path) {
            return (sd.kind == if manifest { "manifest" } else { "res" }).then_some(Some(sd.set.as_str()));
        }
        if model.module_for_file(path).is_some_and(|m| !m.source_dirs.is_empty()) {
            return None;
        }
    }
    let Some((set, rest)) = in_module(p, file).and_then(|path| path.strip_prefix("src/")?.split_once('/')) else { return Some(None) };
    let multiplatform = p.module_info.get(p.module(file) as usize).is_some_and(|m| m.plugins.iter().any(|p| p == "com.android.kotlin.multiplatform.library"));
    let test = ["test", "androidTest", "screenshotTest"].iter().any(|t| set.starts_with(t)) || set.ends_with("Test");
    if test || (set != "androidMain" && (multiplatform || set.ends_with("Main"))) {
        return None;
    }
    // `src/main/assets/AndroidManifest.xml` is a file like any other.
    Some((!manifest || rest == "AndroidManifest.xml").then_some(set))
}

/// `None` for a file lint does not analyse, or greenlight cannot place.
fn place<'p>(p: &'p Project, file: u32) -> Option<Place<'p>> {
    if !gradle(p) {
        let dir = |path: &'p str| path.rfind('/').map_or("", |i| &path[..i]);
        // `AndroidManifest.xml`, `res/xml/widget.xml`.
        let path = p.path(file);
        let set = if is_manifest(p, file) { dir(path) } else { dir(dir(dir(path))) };
        return Some(Place { project: "", set: Some(set), main: false });
    }
    let project = p.modules.get(p.module(file) as usize)?;
    let set = source_set(p, file)?;
    Some(Place { project, set, main: matches!(set, Some("main" | "androidMain")) })
}

/// What lint's resource repository has for a resource (`getResources(RES_AUTO, type, name)`).
enum Definition {
    /// The value of the item the detectors take: the first default one, else the first.
    Value(Vec<u8>),
    /// The project does not define it.
    Absent,
    /// greenlight cannot tell which definition that is, or what it holds.
    Unknown,
}

/// The definition a file's reference to a resource finds.
fn definition(p: &Project, file: u32, ty: &[u8], name: &[u8]) -> Definition {
    let Some(at) = place(p, file) else { return Definition::Unknown };
    if p.own(LINTS_OWN).iter().any(|d| p.s(d.a) == name) {
        return Definition::Unknown;
    }
    let gradle = gradle(p);
    // The first by folder, then file, then place in the file: facts come in the last order.
    let mut first: Option<((bool, &str, &str), &Fact)> = None;
    let mut elsewhere = false;
    for d in p.core(core::RES_DEF) {
        if p.s(d.b) != name || p.s(d.a) != ty || d.n & (res_flags::FILE | res_flags::INLINE_ID) != 0 {
            continue;
        }
        let (dir, file_name) = p.path(d.file).rsplit_once('/').unwrap_or(("", p.path(d.file)));
        let folder = dir.rsplit('/').next().unwrap_or(dir);
        // `skipHidden`, and a folder that is no configuration.
        if file_name.starts_with('.') || folder_config(folder).is_none() {
            continue;
        }
        let qualified = d.c.len != 0;
        let here = place(p, d.file).is_some_and(|d| if gradle { d.project == at.project && d.main } else { d == at });
        if !here || (gradle && qualified) {
            elsewhere = true;
            continue;
        }
        let key = (qualified, folder, file_name);
        match &first {
            // Two `res` folders of one source set: which lint lists first is the build's to say.
            Some((_, f)) if gradle && res_dir(p.path(f.file)) != res_dir(p.path(d.file)) => return Definition::Unknown,
            Some((k, _)) if *k <= key => {}
            _ => first = Some((key, d)),
        }
    }
    match first {
        // The default definition may be the other project's, or in a file the run left out.
        Some(((true, ..), _)) if elsewhere || values_left_out(p, &at) => Definition::Unknown,
        Some((_, d)) => value(p, d.file, ty, name).map_or(Definition::Unknown, Definition::Value),
        // Another module's, another variant's or only a configuration's, unless a library has it.
        None if elsewhere || values_left_out(p, &at) => Definition::Unknown,
        None => Definition::Absent,
    }
}

/// Whether the run did not read a values file of a project in lint's command-line layout (`exclude`).
fn values_left_out(p: &Project, at: &Place) -> bool {
    let res = format!("{}/res", at.set.unwrap_or(""));
    !gradle(p) && left_out(p, || list(p, &res).filter(|dir| dir.rsplit('/').next().is_some_and(|name| name.starts_with("values"))).flat_map(|dir| list(p, &dir)).filter(|path| path.ends_with(".xml")))
}

/// The `res` folder of a resource file.
fn res_dir(path: &str) -> &str {
    path.rsplitn(3, '/').nth(2).unwrap_or("")
}

/// The value of the first resource of this type and name in a values file, as lint's repository
/// reads it.
fn value(p: &Project, file: u32, ty: &[u8], name: &[u8]) -> Option<Vec<u8>> {
    let read = |_, bytes: Option<&[u8]>| {
        let mut src = bytes?.to_vec();
        let mut doc = XmlDoc::default();
        doc.parse_file(&mut src);
        let f = XmlFile { path: p.path(file), src: &src, doc: &doc, kind: XmlKind::Values };
        let e = f.children(f.root()?).find(|&e| value_type(&f, e) == Some(ty) && f.value_of(e, b"name").as_deref() == Some(name))?;
        // An entity of the document type's.
        if f.content(e).contains(&b'&') && has_document_type(&f) {
            return None;
        }
        Some(unescape_resource_string(&text_node(&f, e)))
    };
    p.read_files(&[file], read).pop().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::engine::Engine;

    /// What a run finds in a project of these files, as `path:line id`.
    fn findings(name: &str, files: &[(&str, &str)], with: impl FnOnce(&mut Config)) -> Vec<String> {
        let dir = std::env::temp_dir().join(format!("greenlight-glance-wear-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let mut cfg = Config::new(dir.clone());
        cfg.only = ISSUES.iter().map(|i| i.id.to_string()).collect();
        with(&mut cfg);
        let run = Engine::new(cfg).run();
        let _ = std::fs::remove_dir_all(&dir);
        run.findings.iter().map(|f| format!("{}:{} {}", run.files[f.file as usize].rel, f.line, run.metas[f.rule as usize].id)).collect()
    }

    const CONFIG: &str = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application><activity>\n<intent-filter><action android:name=\"a.CONFIG\"/></intent-filter>\n</activity></application></manifest>";
    const SATISFIED: &str = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application><activity>\n<intent-filter><action android:name=\"a.CONFIG\"/><category android:name=\"com.google.android.clockwork.tiles.category.PROVIDER_CONFIG\"/></intent-filter>\n</activity></application></manifest>";
    const WIDGET: &str = "<wearwidget-provider configIntentAction=\"a.CONFIG\">\n<container type=\"@integer/a\" previewImage=\"a\"/>\n<container type=\"9\" previewImage=\"a\"/>\n</wearwidget-provider>";

    /// A file `exclude` leaves out may define what a type refers to, or have the category.
    #[test]
    fn files_the_run_leaves_out() {
        let files = [("AndroidManifest.xml", "<manifest/>"), ("res/values/types.xml", "<resources><integer name=\"a\">1</integer></resources>"), ("res/values/more.xml", "<resources/>"), ("res/xml/widget.xml", WIDGET)];
        let run = |files: &[(&str, &str)], exclude: &str| findings("exclude", files, |cfg| cfg.exclude.push(exclude.into()));
        let nine = "res/xml/widget.xml:3 WearWidgetUnrecognizedContainerType";
        assert_eq!(run(&files, "res/values/types.xml"), [nine]);
        assert_eq!(run(&files, "none"), [nine]);
        let undefined = [files[0], files[2], files[3]];
        assert_eq!(run(&undefined, "none"), ["res/xml/widget.xml:2 WearWidgetUnrecognizedContainerType", nine]);
        assert_eq!(run(&undefined, "res/values/more.xml"), [nine]);

        let files = [("build.gradle.kts", ""), ("app/build.gradle.kts", ""), ("app/src/main/AndroidManifest.xml", CONFIG), ("app/src/debug/AndroidManifest.xml", SATISFIED), ("app/src/main/res/xml/widget.xml", WIDGET)];
        let run = |files: &[(&str, &str)], exclude: &str| findings("exclude-manifest", files, |cfg| cfg.exclude.push(exclude.into()));
        let (config, nine) = ("app/src/main/AndroidManifest.xml:2 WearWidgetMissingProviderConfigCategory", "app/src/main/res/xml/widget.xml:3 WearWidgetUnrecognizedContainerType");
        assert_eq!(run(&files, "app/src/debug/**"), [nine]);
        assert_eq!(run(&[files[0], files[1], files[2], files[4]], "app/src/debug/**"), [config, nine]);
    }

    /// The project model says which directories lint reads.
    #[test]
    fn source_sets_of_the_model() {
        let files = [
            ("app/build.gradle.kts", ""),
            ("app/config/AndroidManifest.xml", CONFIG),
            ("app/resources/xml/widget.xml", WIDGET),
            ("app/resources/values/types.xml", "<resources><integer name=\"a\">0</integer></resources>"),
            ("app/src/main/AndroidManifest.xml", CONFIG),
            ("app/src/main/res/xml/stale.xml", WIDGET),
        ];
        let model = "greenlight-model\t2\nkey\t0\nmodule\t:app\tapp\nkind\tapp\nsrc-dir\tmain\tres\tapp/resources\nsrc-dir\tmain\tmanifest\tapp/config/AndroidManifest.xml\n";
        let found = findings("model", &files, |cfg| cfg.model = Some(std::sync::Arc::new(crate::model::Model::parse(model).unwrap())));
        assert_eq!(
            found,
            [
                "app/config/AndroidManifest.xml:2 WearWidgetMissingProviderConfigCategory",
                "app/resources/xml/widget.xml:2 WearWidgetUnsupportedContainerType",
                "app/resources/xml/widget.xml:3 WearWidgetUnrecognizedContainerType",
            ]
        );
    }
}
