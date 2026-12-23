//! lint's `PurposeDeclarationDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PurposeDeclarationDetector.kt`.
//! Issues:
//! - MissingPurpose: Missing purpose for permission (xml-cross)
//! - InvalidPurposeString: Invalid purpose string for permission (xml-cross)
//!
//! Both start from the compile SDK platform's `data/permission-versions.xml`: which permissions
//! require a `<purpose>` or a `purposeString`, from which target level, and which purposes are
//! valid at which levels. greenlight reads the file beside the `android.jar` of the classpath (the
//! module's own in a project model), as it does `annotations.zip` and `api-versions.xml`. Without
//! it lint's table is empty and it reports nothing, and neither does greenlight: no platform up to
//! 38.0-beta2 ships the file, so the reports of the fixtures (`tests/fixtures/lint-platform`) were
//! recorded on a copy of a platform with one added (`tools/lint/oracle-platform.sh`).
//!
//! `checkMergedProject`: when the main project targets 38 or more, each `<uses-permission>` and
//! `<uses-permission-sdk-23>` child of the merged manifest's root is compared with the table.
//!
//! - lint's command-line layout: the merged manifest is the root one (a project whose
//!   `project.properties` names libraries is not decided). Two elements with one key
//!   both stay in it; where the merger keeps its records (`manifest_merger::merge_state`) both are reported
//!   at the first, and a finding about the `purposeString` is at its value. Where they are lost,
//!   each is reported at itself (`matchXmlElement` goes by its place among its like), and a
//!   finding about the `purposeString` at the element's `<`.
//! - a Gradle build: greenlight decides for an application module that a project model describes and
//!   that has no dynamic features (their manifests are merged into its own), whose variants have the
//!   levels and manifests its `android` block says (`Module::variant_api`), and for a permission of its
//!   `main` manifest that nothing else in the merge can change: no other manifest of the module and
//!   no library's (AAR's) asks for it, those of the modules it depends on ask for it in the same
//!   words if they do, and it has no instructions to the merger. greenlight must have read them all.
//!   lint reports a permission of another module's manifest in that module's build directory.
//!
//! The string's value is the resource repository's, in every configuration, the first two that are
//! blank or too long named in the order lint reads the folders.

use super::credential_manager_digital_asset_link::{text_node, unescape_resource_string};
use super::fine_location::{merged_groups, to_int_or_null};
use super::foreground_service_permission::{target_of, CLI};
use super::manifest_merger::{merge_state, node_operation, throws};
use super::manifest_resource::Configuration;
use super::security::gradle_target_sdk;
use crate::model::{Model, Module};
use crate::rules::prelude::*;
use crate::xml::XmlDoc;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const IMPLEMENTED: bool = true;

pub static MISSING_PURPOSE: RuleMeta = RuleMeta {
    id: "MissingPurpose",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static INVALID_PURPOSE_STRING: RuleMeta = RuleMeta {
    id: "InvalidPurposeString",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INVALID_PURPOSE_STRING, &MISSING_PURPOSE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A permission the root of a manifest asks for, where lint reports the element. `a`: its name
/// (empty: none). `b`: its attributes but for `tools:` ones, sorted, `name=value` each. `c`: what
/// the detector reads of it (`Request`). `n`: the line (from bit 32) and column (from bit 8) of its
/// `purposeString`'s value, and the flags below.
const PERMISSION: u16 = 1;

/// A manifest that leaves open what the merged one asks for: its root has
/// `tools:node="mergeOnlyAttributes"`, and what the manifests of a lower priority ask for is not
/// merged into it, or it declares entities, which greenlight does not put in.
const OPEN: u16 = 2;

/// lint's own merge keeps its records, or loses them (neither: not known).
const KEPT: u64 = 1;
const LOST: u64 = 2;
/// Without the merger's records, `matchXmlElement` takes another element for this one.
const MISTAKEN: u64 = 4;
/// It, or a purpose of it, has instructions to the manifest merger, or a purpose a placeholder.
const EDITED: u64 = 8;
const SDK_23: u64 = 16;
/// The fact is at the element's name, one past its `<`.
const AT_NAME: u64 = 32;
/// The `<uses-sdk>` states a level that greenlight and lint may read differently.
const ODD_LEVELS: u64 = 64;
/// An element with its key stands before it, deeper in the manifest.
const DEEPER: u64 = 128;

/// `ANDROID_D_SDK_VERSION`.
const FIRST_TARGET: i64 = 38;
const MIN_DEFAULT: i64 = 1;
const MAX_DEFAULT: i64 = 999999;
const MAX_STRING_LENGTH: usize = 300;
const MAX_STRINGS_CHECKED: usize = 100;
const MAX_STRINGS_NAMED: usize = 2;

/// API levels, both ends included; none when the first is past the last.
type Range = (i64, i64);

fn both(a: Range, b: Range) -> Range {
    (a.0.max(b.0), a.1.min(b.1))
}

/// What a permission requires (`PermissionInfo`).
#[derive(Debug, PartialEq)]
struct Required {
    purpose: Range,
    string: Range,
    valid: HashMap<Vec<u8>, Range>,
}

type Table = HashMap<Vec<u8>, Required>;

/// `computePermissionsMap`: the table of a platform, by permission. Empty without the file or for
/// one that is not well-formed.
fn table(android_jar: &Path) -> Table {
    let mut table = Table::new();
    let Ok(mut src) = std::fs::read(android_jar.with_file_name("data").join("permission-versions.xml")) else { return table };
    let mut doc = XmlDoc::default();
    doc.parse_file(&mut src);
    // The pull parser stops at a byte order mark.
    if doc.errors > 0 || src.starts_with(b"\xEF\xBB\xBF") {
        return table;
    }
    let f = XmlFile { path: "permission-versions.xml", src: &src, doc: &doc, kind: XmlKind::Other };
    // The element whose content the detector has read as a permission's: nothing in it is one.
    let mut inside: Option<u32> = None;
    for e in f.elems() {
        if inside.is_some_and(|p| f.elem(e).start < f.elem(p).close_end) || f.name(e) != b"permission" {
            continue;
        }
        let level = |e: u32, name: &[u8]| f.value_of(e, name).and_then(|v| to_int_or_null(&v)).map(i64::from);
        let Some(name) = f.value_of(e, b"name").filter(|n| !n.is_empty()) else { continue };
        let range = |min: &[u8], max: &[u8]| (level(e, min).unwrap_or(MAX_DEFAULT), level(e, max).unwrap_or(MAX_DEFAULT));
        let purpose = range(b"requiresPurposeMinTargetSdkVersion", b"requiresPurposeMaxSdkVersion");
        let string = range(b"requiresPurposeStringMinTargetSdkVersion", b"requiresPurposeStringMaxSdkVersion");
        if purpose.0 == MAX_DEFAULT && string.0 == MAX_DEFAULT {
            continue;
        }
        inside = Some(e);
        let mut valid = HashMap::new();
        for v in f.elems().filter(|&v| v > e && f.elem(v).start < f.elem(e).close_end && f.name(v) == b"valid-purpose") {
            let Some(name) = f.value_of(v, b"name").filter(|n| !n.is_empty()) else { continue };
            let Some(min) = level(v, b"minSdkVersion") else { continue };
            valid.insert(name.into_owned(), (min, level(v, b"maxSdkVersion").unwrap_or(MAX_DEFAULT)));
        }
        if !valid.is_empty() || string.0 != MAX_DEFAULT {
            table.insert(name.into_owned(), Required { purpose, string, valid });
        }
    }
    table
}

/// What the detector reads of a permission's element, as its fact keeps it: the fields in this
/// order, a NUL (which XML has not) after each.
struct Request<'a> {
    /// The levels it is asked for at.
    range: Range,
    /// `android:purposeString`; empty as good as none.
    string: &'a [u8],
    /// Its `<purpose>` elements: the name, and the levels it is for.
    purposes: Vec<(&'a [u8], Range)>,
}

impl Request<'_> {
    fn write(f: &XmlFile, e: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut put = |v: &[u8]| {
            out.extend_from_slice(v);
            out.push(0);
        };
        let value = |e: u32, local: &[u8]| f.attr_uri(e, ANDROID_URI, local).map(|a| f.value(a)).unwrap_or_default();
        let level = |e: u32, local: &[u8], default: i64| to_int_or_null(&value(e, local)).map_or(default, i64::from).to_string().into_bytes();
        put(&level(e, b"minSdkVersion", MIN_DEFAULT));
        put(&level(e, b"maxSdkVersion", MAX_DEFAULT));
        put(&value(e, b"purposeString"));
        for p in purposes(f, e) {
            put(&value(p, b"name"));
            put(&level(p, b"minSdkVersion", MIN_DEFAULT));
            put(&level(p, b"maxSdkVersion", MAX_DEFAULT));
        }
        out
    }

    fn read(fact: &[u8]) -> Request<'_> {
        let mut fields = fact.split(|&b| b == 0);
        let mut next = || fields.next().unwrap_or_default();
        let level = |v: &[u8]| std::str::from_utf8(v).ok().and_then(|v| v.parse().ok()).unwrap_or_default();
        let range = (level(next()), level(next()));
        let string = next();
        let mut purposes = Vec::new();
        loop {
            let (name, min, max) = (next(), next(), next());
            if max.is_empty() {
                return Request { range, string, purposes };
            }
            purposes.push((name, (level(min), level(max))));
        }
    }
}

/// `getSubTagsByName(element, "purpose")`: by local name.
fn purposes<'a>(f: &'a XmlFile, e: u32) -> impl Iterator<Item = u32> + 'a {
    f.children(e).filter(|&c| f.name(c).rsplit(|&b| b == b':').next() == Some(b"purpose"))
}

/// What tells an element from others with its tag, to the merger: the name, completed with the
/// package, and the feature flag.
fn identity(f: &XmlFile, root: u32, e: u32) -> (Vec<u8>, Vec<u8>) {
    let value = |local: &[u8]| f.attr_uri(e, ANDROID_URI, local).map(|a| f.value(a).into_owned()).unwrap_or_default();
    let mut name = value(b"name");
    if name.starts_with(b".") {
        name = [f.value_of(root, b"package").unwrap_or_default().as_ref(), &name].concat();
    }
    (name, value(b"featureFlag"))
}

/// Whether an element has `tools:` attributes the manifest merger may heed.
fn edited(f: &XmlFile, e: u32) -> bool {
    f.attrs(e).iter().any(|a| f.attr_ns_uri(e, a) == Some(TOOLS_URI) && !matches!(f.local(a), b"ignore" | b"targetApi"))
}

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        // lint's check ends with the merger.
        if throws(f) {
            return;
        }
        let entities = declares_entities(f, root);
        if entities || f.tools_attr(root, b"node").is_some_and(|a| node_operation(&f.value(a)) == Some(b"MERGE_ONLY_ATTRIBUTES")) {
            out.fact(OPEN, root, f.elem(root).start, b"", b"", b"", 0);
        }
        if entities {
            return;
        }
        // lint reads digits; a reference is no level to either. (An empty one fails the merger.)
        let odd_levels = f.children(root).filter(|&c| f.name(c) == b"uses-sdk").any(|c| {
            [&b"minSdkVersion"[..], b"targetSdkVersion", b"maxSdkVersion"]
                .iter()
                .filter_map(|level| f.attr_uri(c, ANDROID_URI, level).map(|a| f.value(a)))
                .any(|v| v.is_empty() || !(v[0] == b'@' || v.iter().all(u8::is_ascii_digit)))
        });
        let mut state = None;
        for e in f.children(root) {
            // `element.tagName`: the whole name.
            let sdk_23 = match f.name(e) {
                b"uses-permission" => 0,
                b"uses-permission-sdk-23" => SDK_23,
                _ => continue,
            };
            let mut n = sdk_23
                | *state.get_or_insert_with(|| match merge_state(f, root) {
                    Some(true) => KEPT,
                    Some(false) => LOST,
                    None => 0,
                });
            // `matchXmlElement` goes by an attribute `name` or `id` in no namespace if there is one,
            // else by the element's place among those with its tag, the root's first node left out.
            let first = f.children(root).next().filter(|&c| f.elem(c).start == f.elem(root).open_end);
            if f.attr(e, b"name").is_some() || f.attr(e, b"id").is_some() || first.is_some_and(|c| f.name(c) == f.name(e)) {
                n |= MISTAKEN;
            }
            if edited(f, e) || purposes(f, e).any(|p| edited(f, p) || f.attrs(p).iter().any(|a| contains(&f.value(a), b"${"))) {
                n |= EDITED;
            }
            if odd_levels {
                n |= ODD_LEVELS;
            }
            let same = |o: u32| f.name(o) == f.name(e) && f.parent(o) != Some(root) && identity(f, root, o) == identity(f, root, e);
            if f.elems().take_while(|&o| o != e).any(same) {
                n |= DEEPER;
            }
            let at = f.element_location(e);
            if at != f.elem(e).start {
                n |= AT_NAME;
            }
            if let Some(a) = f.attr_uri(e, ANDROID_URI, b"purposeString") {
                let (line, col) = f.value_line_col(a);
                n |= (line as u64) << 32 | (col as u64 & 0xff_ffff) << 8;
            }
            let name = f.attr_uri(e, ANDROID_URI, b"name").map(|a| f.value(a)).unwrap_or_default();
            let mut attrs: Vec<Vec<u8>> = f
                .attrs(e)
                .iter()
                .filter(|a| f.attr_ns_uri(e, a) != Some(TOOLS_URI) && f.prefix(a) != b"xmlns" && f.attr_name(a) != b"xmlns")
                .map(|a| [f.attr_name(a), b"=", f.value(a).as_ref(), b"\0"].concat())
                .collect();
            attrs.sort();
            out.fact(PERMISSION, e, at, &name, &attrs.concat(), &Request::write(f, e), n);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let facts = p.own(PERMISSION);
        if facts.is_empty() {
            return;
        }
        if p.modules.is_empty() {
            // Without a build of modules greenlight does not find (`buildFileName`).
            if !["settings.gradle.kts", "settings.gradle"].iter().any(|name| p.root.join(name).is_file()) {
                command_line(p, facts, out);
            }
            return;
        }
        for main in 0..p.modules.len() as u32 {
            if facts.iter().any(|f| p.module(f.file) == main) {
                application(p, main, facts, out);
            }
        }
    }
}

/// lint's command-line layout: the root manifest, merged by lint itself.
fn command_line(p: &Project, facts: &[Fact], out: &mut ProjectSink) {
    // The manifests and strings of the libraries it names are lint's too.
    if std::fs::read(p.root.join("project.properties")).is_ok_and(|text| contains(&text, b"android.library.reference")) {
        return;
    }
    let Some(target) = target_of(p, CLI).map(i64::from).filter(|&t| t >= FIRST_TARGET) else { return };
    let Some(jar) = android_jar(&p.classpath) else { return };
    let table = table(jar);
    if table.is_empty() {
        return;
    }
    let sdks = (if p.min_sdk_known { p.min_sdk as i64 } else { MIN_DEFAULT }, target);
    for (_, group) in merged_groups(p, facts) {
        if group.iter().any(|f| f.n & ODD_LEVELS != 0) {
            continue;
        }
        for &fact in &group {
            let Some(required) = table.get(p.s(fact.a)) else { continue };
            let findings = Findings::of(p, CLI, p.s(fact.a), required, sdks, &Request::read(p.s(fact.c)), p.android_library);
            // The merger's records lead to the first element with this key and feature flag, wherever
            // it is.
            let same = |f: &Fact| f.n & SDK_23 == fact.n & SDK_23 && p.s(f.a) == p.s(fact.a) && feature_flag(p.s(f.b)) == feature_flag(p.s(fact.b));
            let first = group.iter().copied().find(|f| same(f)).unwrap_or(fact);
            let at = match fact.n & (KEPT | LOST) {
                KEPT | 0 if first.n & DEEPER != 0 => continue,
                KEPT => first,
                _ if fact.n & MISTAKEN != 0 => continue,
                LOST => fact,
                _ if std::ptr::eq(first, fact) => fact,
                _ => continue,
            };
            if let Some(message) = &findings.element {
                out.report(&MISSING_PURPOSE, at, message.clone());
            }
            if let Some((issue, message)) = findings.value {
                let place = match fact.n & (KEPT | LOST) {
                    KEPT => value_place(at),
                    LOST => (at.line, if at.n & AT_NAME != 0 { at.col - 1 } else { at.col }),
                    _ => continue,
                };
                report_at(out, issue, at, place, message);
            }
        }
    }
}

/// An application module of a Gradle build: the permissions of its `main` manifest.
fn application(p: &Project, main: u32, facts: &[Fact], out: &mut ProjectSink) {
    let info = &p.module_info[main as usize];
    if info.kind != ModuleKind::Application || p.narrowed.is_some() {
        return;
    }
    let Some(target) = gradle_target_sdk(p, main).filter(|&t| t >= FIRST_TARGET) else { return };
    let Some(min) = info.min_sdk else { return };
    let dir = &p.modules[main as usize];
    let Some(model) = p.model.as_deref().filter(|_| !p.stale_modules.contains(dir)) else { return };
    let Some(module) = model.find_module(dir) else { return };
    // A flavor's or a build type's own levels, of which lint's variant has those of some.
    if !module.variant_sdks.is_empty() {
        return;
    }
    // A level or a manifest that a script or a plugin gives a variant, libraries the model leaves
    // out, or a model that does not say.
    if module.variant_api.as_ref().is_none_or(|what| what.iter().any(|w| w != "res")) {
        return;
    }
    // The manifest of a dynamic feature is merged into the application's.
    if model.modules.iter().any(|m| m.kind.as_deref() != Some("test") && m.project_deps.contains(&module.path)) {
        return;
    }
    let table = match android_jar(&module.boot) {
        Some(jar) => table(jar),
        None => return,
    };
    if table.is_empty() {
        return;
    }
    let dependencies = p.transitive_deps(main);
    let Some(merged) = with_dependencies(p, model, module, &dependencies) else { return };
    if merged.iter().any(|m| !reads_manifests(p, model, m)) {
        return;
    }
    let Some(external) = model.module_manifests(if dir.is_empty() { "." } else { dir }) else { return };
    let Some(external) = external.iter().map(|path| std::fs::read(path).ok()).collect::<Option<Vec<_>>>() else { return };
    let Some(external) = external.iter().map(|manifest| permissions(manifest)).collect::<Option<Vec<_>>>() else { return };
    let in_module = |f: &&Fact| p.module(f.file) == main && !p.in_test_sources(f.file);
    if p.own(OPEN).iter().any(|f| dependencies.contains(&p.module(f.file)) && !p.in_test_sources(f.file)) {
        return;
    }
    // An element without a name is there for its instructions (`tools:node="removeAll"`).
    if facts.iter().filter(in_module).any(|f| f.a.len == 0) {
        return;
    }
    for fact in facts.iter().filter(in_module) {
        let name = p.s(fact.a);
        let Some(required) = table.get(name) else { continue };
        if fact.n & EDITED != 0 || !in_main(p, model, main, fact.file) || contains(p.s(fact.b), b"${") {
            continue;
        }
        let settled = facts.iter().filter(|f| !std::ptr::eq(*f, fact) && may_be(p.s(f.a), name) && !p.in_test_sources(f.file)).all(|other| {
            let module = p.module(other.file);
            module != main && (!dependencies.contains(&module) || (other.n & (EDITED | SDK_23) == fact.n & (EDITED | SDK_23) && p.s(other.b) == p.s(fact.b) && p.s(other.c) == p.s(fact.c)))
        });
        if !settled || external.iter().flatten().any(|asked| may_be(asked, name)) {
            continue;
        }
        let findings = Findings::of(p, main, name, required, (min as i64, target), &Request::read(p.s(fact.c)), false);
        if let Some(message) = findings.element {
            out.report(&MISSING_PURPOSE, fact, message);
        }
        if let Some((issue, message)) = findings.value {
            report_at(out, issue, fact, value_place(fact), message);
        }
    }
}

/// A module and those it depends on; `None` where the run does not have one of them, or the model
/// does not.
fn with_dependencies<'m>(p: &Project, model: &'m Model, module: &'m Module, dependencies: &[u32]) -> Option<Vec<&'m Module>> {
    let mut all = model.transitive_project_deps(module);
    all.push(module);
    let known = |path: &String| all.iter().any(|m| m.path == *path);
    let seen = |m: &Module| dependencies.iter().any(|&d| p.modules[d as usize] == if m.dir == "." { "" } else { m.dir.as_str() });
    all.iter().all(|m| seen(m) && m.project_deps.iter().all(known)).then_some(all)
}

/// The sources of a kind the build gives a module's variants, and not its tests.
fn sources<'m>(m: &'m Module, kind: &'m str) -> impl Iterator<Item = &'m str> {
    m.source_dirs.iter().filter(move |d| d.kind == kind && !d.set.starts_with("test") && !d.set.starts_with("androidTest")).map(|d| d.path.as_str())
}

/// Whether the run reads every manifest of a module, and as that module's: one may be outside the
/// project, in a directory greenlight passes over, another module's too, or a flavor's that is
/// taken for a test's (`abTest`).
fn reads_manifests(p: &Project, model: &Model, m: &Module) -> bool {
    sources(m, "manifest").all(|path| !model.shared_source_dir(path) && (0..).zip(p.files).any(|(i, f)| f.rel == path && !p.in_test_sources(i)))
}

/// The same for its values files.
fn reads_values(p: &Project, model: &Model, m: &Module) -> bool {
    let entries = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
    sources(m, "res").all(|res| {
        let dir = p.root.join(res);
        !model.shared_source_dir(res)
            && entries(&dir).iter().filter(|folder| folder.starts_with("values")).all(|folder| {
                let files = entries(&dir.join(folder));
                files.iter().filter(|file| file.ends_with(".xml")).all(|file| p.files.iter().any(|f| f.rel == format!("{res}/{folder}/{file}")))
            })
    })
}

/// Whether the document type before the root declares entities.
fn declares_entities(f: &XmlFile, root: u32) -> bool {
    contains(&f.src[..f.elem(root).start as usize], b"<!ENTITY")
}

/// The names of the permissions a library's manifest asks for; `None` if it is not well-formed, or
/// declares entities.
fn permissions(manifest: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut src = manifest.to_vec();
    let mut doc = XmlDoc::default();
    doc.parse_file(&mut src);
    if doc.errors > 0 {
        return None;
    }
    let f = XmlFile { path: "AndroidManifest.xml", src: &src, doc: &doc, kind: XmlKind::Manifest };
    if f.root().is_some_and(|root| declares_entities(&f, root)) {
        return None;
    }
    let asked = f.elems().filter(|&e| matches!(f.name(e), b"uses-permission" | b"uses-permission-sdk-23"));
    Some(asked.filter_map(|e| f.attr_uri(e, ANDROID_URI, b"name").map(|a| f.value(a).into_owned())).collect())
}

/// Whether a name in a manifest is this one, or can be with values for its placeholders
/// (`${applicationId}.X`).
fn may_be(written: &[u8], name: &[u8]) -> bool {
    let Some(from) = written.windows(2).position(|w| w == b"${") else { return written == name };
    let to = written.iter().rposition(|&b| b == b'}').map_or(from, |i| i + 1).max(from);
    let (before, after) = (&written[..from], &written[to..]);
    name.len() >= before.len() + after.len() && name.starts_with(before) && name.ends_with(after)
}

/// The `android:featureFlag` among a fact's attributes, which is part of an element's identity.
fn feature_flag(attrs: &[u8]) -> Option<&[u8]> {
    attrs.split(|&b| b == 0).find_map(|a| {
        let at = a.iter().position(|&b| b == b'=')?;
        (a[..at].rsplit(|&b| b == b':').next() == Some(b"featureFlag")).then(|| &a[at + 1..])
    })
}

/// `getValueLocation` of the fact's `purposeString`.
fn value_place(fact: &Fact) -> (u32, u32) {
    ((fact.n >> 32) as u32, (fact.n >> 8 & 0xff_ffff) as u32)
}

fn report_at(out: &mut ProjectSink, issue: &'static RuleMeta, fact: &Fact, (line, col): (u32, u32), message: String) {
    if !out.suppressed_at(issue, fact) {
        out.report_at(issue, fact.file, line, col, message);
    }
}

/// The platform's `android.jar` among these entries: the first, as for the API database.
fn android_jar(entries: &[PathBuf]) -> Option<&PathBuf> {
    entries.iter().find(|e| e.file_name().is_some_and(|n| n == "android.jar"))
}

/// Whether a file of a Gradle module is in its `main` source set.
fn in_main(p: &Project, model: &Model, module: u32, file: u32) -> bool {
    let path = p.path(file);
    if let Some((_, dir)) = model.source_dir_for_file(path) {
        return dir.set == "main";
    }
    let dir = &p.modules[module as usize];
    let modelled = model.find_module(dir).is_some_and(|m| !m.source_dirs.is_empty());
    !modelled && !p.module_info[module as usize].manifest_moved && path.strip_prefix(dir.as_str()).is_some_and(|rest| rest.trim_start_matches('/').starts_with("src/main/"))
}

/// What the detector finds about one permission: about the element, and about its `purposeString`.
struct Findings {
    element: Option<String>,
    value: Option<(&'static RuleMeta, String)>,
}

impl Findings {
    /// `evaluatePermissionRequest`. `sdks`: the main project's `minSdkVersion` and `targetSdkVersion`.
    fn of(p: &Project, main: u32, name: &[u8], required: &Required, sdks: Range, request: &Request, library: bool) -> Findings {
        let levels = both(sdks, request.range);
        let mut missing: Vec<String> = Vec::new();
        let purpose = both(required.purpose, levels);
        if purpose.0 <= purpose.1 {
            let gaps = uncovered(purpose, required, request);
            if !gaps.is_empty() {
                let gaps: Vec<String> = gaps.iter().map(|r| if r.0 == r.1 { r.0.to_string() } else { format!("{}-{}", r.0, r.1) }).collect();
                missing.push(format!("missing one or more `<purpose>` tags required for API level(s) {}", gaps.join(", ")));
            }
        }
        let mut value = None;
        let string = both(required.string, levels);
        if !library && string.0 <= string.1 {
            if request.string.is_empty() {
                missing.push("missing `purposeString` attribute".into());
            } else {
                match parse_ref(request.string).filter(|r| r.ty == b"string") {
                    None => value = Some((&MISSING_PURPOSE, "`purposeString` must reference a string resource (e.g. `@string/my_purpose_resource`)".to_string())),
                    Some(r) => {
                        if let Some(names) = invalid_strings(p, main, r.name).filter(|names| !names.is_empty()) {
                            value = Some((
                                &INVALID_PURPOSE_STRING,
                                format!("The referenced `purposeString` must be non-blank and have no more than {MAX_STRING_LENGTH} characters. Invalid example(s) include: {}", names.join(", ")),
                            ));
                        }
                    }
                }
            }
        }
        let element = (!missing.is_empty()).then(|| format!("{} permission is missing required purpose attributes/elements: {}", String::from_utf8_lossy(name), missing.join("; ")));
        Findings { element, value }
    }
}

/// The levels of `range` for which no declared purpose is valid (`getValidCoverageRanges`,
/// `subtractRanges`).
fn uncovered(range: Range, required: &Required, request: &Request) -> Vec<Range> {
    let mut covered: Vec<Range> = request.purposes.iter().filter_map(|(name, levels)| Some(both(*required.valid.get(*name)?, *levels))).filter(|r| r.0 <= r.1).collect();
    covered.sort();
    let mut gaps = Vec::new();
    let mut next = range.0;
    for (from, to) in covered {
        if next > range.1 {
            break;
        }
        if next < from {
            gaps.push((next, range.1.min(from - 1)));
        }
        next = next.max(to + 1);
    }
    if next <= range.1 {
        gaps.push((next, range.1));
    }
    gaps
}

/// The first two definitions of a string that are blank or too long, as the message names them;
/// `None` where greenlight does not see every definition that could be among them.
fn invalid_strings(p: &Project, main: u32, name: &[u8]) -> Option<Vec<String>> {
    // The values files that may define it, in the order lint's repository reads them: by folder,
    // then by file.
    let model = p.model.as_deref().filter(|_| main != CLI);
    let mut files: Vec<(&str, &str, u32)> = Vec::new();
    let mut elsewhere: Vec<u32> = Vec::new();
    let dependencies = if main == CLI { Vec::new() } else { p.transitive_deps(main) };
    for (i, file) in p.files.iter().enumerate().filter(|(_, f)| f.kind == FileKind::Xml(XmlKind::Values)) {
        let i = i as u32;
        let Some((dir, file_name)) = file.rel.rsplit_once('/') else { continue };
        let (res, folder) = dir.rsplit_once('/').unwrap_or(("", dir));
        if file_name.starts_with('.') || folder.starts_with('.') {
            continue;
        }
        if main == CLI {
            if res == "res" {
                files.push((folder, file_name, i));
            }
        } else if p.module(i) == main && in_main(p, model?, main, i) {
            files.push((folder, file_name, i));
        } else if dependencies.contains(&p.module(i)) && !p.in_test_sources(i) {
            elsewhere.push(i);
        }
    }
    files.sort();
    // Two `res` folders of the source set: which comes first is the build's to say.
    let res = |file: u32| p.path(file).rsplitn(3, '/').nth(2);
    if files.iter().any(|f| res(f.2) != res(files[0].2)) {
        return None;
    }
    let order: Vec<u32> = files.iter().map(|f| f.2).collect();
    let mut seen = 0;
    let mut names = Vec::new();
    for (&(folder, ..), values) in files.iter().zip(p.read_files(&order, |_, bytes| values(bytes?, name))) {
        let qualifiers = folder.split_once('-').map(|f| f.1);
        // `values-` is no configuration.
        if qualifiers == Some("") {
            continue;
        }
        let values = values?;
        // A minor version (`v36.1`) is one, which greenlight does not read.
        if qualifiers.is_some_and(|q| q.contains('.')) && !values.is_empty() {
            return None;
        }
        let Some(configuration) = Configuration::of_folder(qualifiers.unwrap_or("")) else { continue };
        for value in values {
            seen += 1;
            if seen > MAX_STRINGS_CHECKED {
                return Some(names);
            }
            let value = String::from_utf8_lossy(&value).into_owned();
            if value.chars().all(java::kotlin_is_whitespace) || java::utf16_len(&value) > MAX_STRING_LENGTH {
                let configuration = if configuration.qualifiers.is_empty() { "Default" } else { &configuration.qualifiers };
                names.push(format!("{} ({configuration})", String::from_utf8_lossy(name)));
                if names.len() == MAX_STRINGS_NAMED {
                    return Some(names);
                }
            }
        }
    }
    if p.narrowed.is_some() {
        return None;
    }
    if main == CLI || names.is_empty() {
        return Some(names);
    }
    // Another source set, another module or a library may have one more.
    let model = model?;
    let module = model.find_module(&p.modules[main as usize])?;
    if module.variant_api.as_ref()?.iter().any(|w| w == "res") || !with_dependencies(p, model, module, &dependencies)?.iter().all(|m| reads_values(p, model, m)) {
        return None;
    }
    let mentioned = p.read_files(&elsewhere, |_, bytes| bytes.is_none_or(|b| contains(b, name)));
    if mentioned.contains(&true) || module.res_values.iter().any(|v| v.name.as_bytes() == name) {
        return None;
    }
    for manifest in model.module_manifests(if module.dir.is_empty() { "." } else { &module.dir })? {
        // Beside the manifest of an unpacked AAR, `R.txt` lists its resources: `int string name 0x…`.
        let symbols = std::fs::read(manifest.with_file_name("R.txt")).ok()?;
        if contains(&symbols, &[b" string ", name, b" "].concat()) {
            return None;
        }
    }
    Some(names)
}

/// The values a values file gives a string, as lint's repository reads them: in document order, none
/// of a file lint cannot parse. `None` where greenlight cannot tell one.
fn values(bytes: &[u8], name: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut src = bytes.to_vec();
    let mut doc = XmlDoc::default();
    doc.parse_file(&mut src);
    if doc.errors > 0 {
        return Some(Vec::new());
    }
    let f = XmlFile { path: "", src: &src, doc: &doc, kind: XmlKind::Values };
    let Some(root) = f.root() else { return Some(Vec::new()) };
    let document_type = contains(&src[..f.elem(root).start as usize], b"<!DOCTYPE");
    let mut found = Vec::new();
    for e in f.children(root) {
        // `ResourceType.fromXmlTag`: by local name.
        let is_string = match f.name(e).rsplit(|&b| b == b':').next() {
            Some(b"string") => true,
            Some(b"item") => f.value_of(e, b"type").as_deref() == Some(b"string"),
            _ => false,
        };
        if !is_string || f.value_of(e, b"name").as_deref() != Some(name) {
            continue;
        }
        // An entity of the document type's.
        if document_type && f.content(e).contains(&b'&') {
            return None;
        }
        found.push(unescape_resource_string(&text_node(&f, e)));
    }
    Some(found)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::engine::Engine;
    use crate::oracle;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lint-platform/purpose_declaration")
    }

    /// What a run of a fixture finds, and lint's report of it: found by both, missed, and how the rest
    /// differs. `platform` holds the platform's `data/`.
    fn compare(case: &Path, platform: &Path, with: impl FnOnce(&mut Config)) -> (u32, u32, String) {
        let mut cfg = Config::new(case.to_path_buf());
        cfg.only = ISSUES.iter().map(|i| i.id.to_string()).collect();
        cfg.classpath = vec![platform.join("android.jar")];
        with(&mut cfg);
        let engine = Engine::new(cfg);
        let expected = oracle::read_lint(&case.join("expected.xml"), case, Some("")).unwrap();
        let (mut both, mut missed, mut differ) = (0, 0, String::new());
        let ours = |rule: &str| ISSUES.iter().any(|i| i.id == rule);
        for (rule, r) in &oracle::compare(&engine.run(), &expected, &ours, false) {
            both += r.both;
            missed += r.missed;
            if r.extra != 0 || r.same_col != r.both || r.same_msg != r.both || r.same_sev != r.both {
                differ.push_str(&format!("{rule}: {:?}\n", [&r.extra_examples, &r.msg_examples, &r.sev_examples]));
            }
        }
        (both, missed, differ)
    }

    /// The reports lint wrote for lint's command-line layout (`tools/lint/oracle-platform.sh`).
    #[test]
    fn the_command_line_cases_are_as_lint_reports_them() {
        let (mut ran, mut all) = (0, 0);
        for case in std::fs::read_dir(fixtures()).unwrap().map(|e| e.unwrap().path()) {
            if !case.join("AndroidManifest.xml").is_file() {
                continue;
            }
            let (both, missed, differ) = compare(&case, &case.join("platform"), Config::read_manifest_sdk);
            let left: u32 = std::fs::read_to_string(case.join("missed.txt")).map_or(0, |s| s.trim().parse().unwrap());
            assert_eq!((missed, differ.as_str()), (left, ""), "{}", case.display());
            ran += 1;
            all += both;
        }
        assert!(ran > 50 && all > 100, "{ran} cases, {all} findings");
    }

    /// A Gradle build (`gradle lint`): what the application's own `main` manifest settles, by the
    /// project model.
    #[test]
    fn a_gradle_build_is_judged_where_the_model_settles_it() {
        let case = fixtures().join("gradle-modules");
        let work = std::env::temp_dir().join(format!("greenlight-purpose-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let model_of = |libraries: &str, app: &str, variants: &str| {
            let manifests = if libraries.is_empty() { "" } else { "0" };
            let boot = case.join("platform/android.jar");
            format!(
                "greenlight-model\t2\nkey\t0\n{libraries}module\t:app\tapp\nkind\tapp\nsdk\t30\t41\t37\nboot\t{}\nproject-deps\t:lib\n{variants}manifest-set\tdebugRuntimeClasspath\t{manifests}\n{app}module\t:lib\tlib\nkind\tlib\nsdk\t30\t\t37\nboot\t{}\nmanifest-set\tdebugRuntimeClasspath\t\n",
                boot.display(),
                boot.display()
            )
        };
        let model = |libraries: &str, app: &str| model_of(libraries, app, "variant-api\t\n");
        let found = |model: Option<String>| {
            let (both, missed, differ) = compare(&case, &case.join("platform"), |cfg| cfg.model = model.map(|m| std::sync::Arc::new(crate::model::Model::parse(&m).unwrap())));
            assert_eq!(differ, "");
            assert_eq!(both + missed, 20);
            both
        };
        assert_eq!(found(Some(model("", ""))), 8);
        // Nothing says what the merged manifest is made of, or which levels lint's variant has.
        assert_eq!(found(None), 0);
        assert_eq!(found(Some(model("", "variant-sdk\tflavor:free\t\t38\n"))), 0);
        // Nor what a plugin gave its variants. One more string may be a second one to name.
        assert_eq!(found(Some(model_of("", "", ""))), 0);
        assert_eq!(found(Some(model_of("", "", "variant-api\tsdk\n"))), 0);
        assert_eq!(found(Some(model_of("", "", "variant-api\tmanifest res\n"))), 0);
        assert_eq!(found(Some(model_of("", "", "variant-api\tlibraries\n"))), 0);
        assert_eq!(found(Some(model_of("", "", "variant-api\tres\n"))), 7);
        assert_eq!(found(Some(model("", "failed\t:app debugRuntimeClasspath\tno\n"))), 0);
        // A library that asks for APP_ONLY may give it a purpose. One whose resources are not known
        // may define the string of STRING_APP, and so may one that says it has a string of the name.
        let library = work.join("AndroidManifest.xml");
        let libraries = format!("lib-manifest\tg:a:1\t{}\n", library.display());
        std::fs::write(&library, "<manifest/>").unwrap();
        assert_eq!(found(Some(model(&libraries, ""))), 7);
        std::fs::write(work.join("R.txt"), "int string app 0x7f010001\n").unwrap();
        assert_eq!(found(Some(model(&libraries, ""))), 7);
        std::fs::write(work.join("R.txt"), "int string application 0x7f010001\n").unwrap();
        assert_eq!(found(Some(model(&libraries, ""))), 8);
        // By any spelling, or perhaps by a placeholder.
        for (name, matched) in [("APP_ONLY", 7), ("&#65;PP_ONLY", 7), ("${x}_ONLY", 7), ("${applicationId}.APP_ONLY", 8), ("NOT_APP_ONLY", 8)] {
            let asks = format!("<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><uses-permission android:name=\"{name}\"/></manifest>");
            std::fs::write(&library, asks).unwrap();
            assert_eq!(found(Some(model(&libraries, ""))), matched, "{name}");
        }
        std::fs::write(&library, "<!DOCTYPE manifest [<!ENTITY a \"APP_ONLY\">]><manifest/>").unwrap();
        assert_eq!(found(Some(model(&libraries, ""))), 0);
        std::fs::write(&library, "<manifest><").unwrap();
        assert_eq!(found(Some(model(&libraries, ""))), 0);
        let _ = std::fs::remove_dir_all(&work);
    }

    /// What the merger or the build script brings into the merged manifest: a purpose by a
    /// placeholder, those of a dynamic feature, a variant's levels.
    #[test]
    fn a_gradle_build_is_not_judged_where_its_own_manifest_is_not_all() {
        let found = |case: &str, modules: &[(&str, &str, &str)]| {
            let case = fixtures().join(case);
            let mut model = String::from("greenlight-model\t2\nkey\t0\n");
            for (module, kind, rest) in modules {
                let target = if *kind == "app" { "41" } else { "" };
                let boot = case.join("platform/android.jar");
                model.push_str(&format!("module\t:{module}\t{module}\nkind\t{kind}\nsdk\t30\t{target}\t37\nboot\t{}\nvariant-api\t{rest}manifest-set\tdebugRuntimeClasspath\t\n", boot.display()));
            }
            compare(&case, &case.join("platform"), |cfg| cfg.model = Some(std::sync::Arc::new(crate::model::Model::parse(&model).unwrap())))
        };
        // PLAIN in :app is found, and nothing in :base.
        assert_eq!(found("gradle-merged", &[("app", "app", "\n"), ("base", "app", "\n"), ("feature", "feature", "\nproject-deps\t:base\n")]), (1, 3, String::new()));
        assert_eq!(found("gradle-variants", &[("app", "app", "sdk\n")]), (0, 1, String::new()));
        // Sources of a variant's that another file names, or that greenlight does not read: only the
        // permission of :plain and that of :values are found.
        let sources = |module: &str, more: &[(&str, &str, &str)]| {
            let main = format!("{module}/src/main/AndroidManifest.xml");
            more.iter().chain([&("main", "manifest", main.as_str())]).map(|(set, kind, path)| format!("src-dir\t{set}\t{kind}\t{path}\n")).collect::<String>()
        };
        let plain = format!("\n{}", sources("plain", &[]));
        let placeholder = format!("\n{}", sources("placeholder", &[("debug", "manifest", "placeholder/src/debug/AndroidManifest.xml")]));
        let attributes = format!("\n{}", sources("attributes", &[("debug", "manifest", "attributes/src/debug/AndroidManifest.xml")]));
        let skipped = format!("\n{}", sources("skipped", &[("debug", "manifest", "skipped/node_modules/debug/AndroidManifest.xml")]));
        let shared = format!("\n{}", sources("shared", &[("debug", "manifest", "common/Debug.xml")]));
        let sharing = format!("\n{}", sources("sharing", &[("debug", "manifest", "common/Debug.xml")]));
        // Without the word of the libraries, to see that the flavor's manifest alone settles it.
        let flavors = format!("\n{}", sources("flavors", &[("abTest", "manifest", "flavors/src/abTest/AndroidManifest.xml")]));
        let values = format!("\n{}", sources("values", &[("debug", "res", "values/node_modules/res"), ("main", "res", "values/src/main/res")]));
        let modules = [
            ("plain", "app", plain.as_str()),
            ("placeholder", "app", &placeholder),
            ("attributes", "app", &attributes),
            ("skipped", "app", &skipped),
            ("shared", "app", &shared),
            ("sharing", "app", &sharing),
            ("flavors", "app", &flavors),
            ("values", "app", &values),
        ];
        assert_eq!(found("gradle-sources", &modules), (2, 1, String::new()));
    }
}
