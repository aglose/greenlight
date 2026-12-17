//! lint's `AppLinksValidDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/AppLinksValidDetector.kt`.
//! Issues:
//! - AppLinkUrlError: URI invalid
//! - AppLinkWarning: App Link warning
//! - AppLinkUriRelativeFilterGroupError: URI relative filter group invalid
//! - IntentFilterUniqueDataAttributes: Data tags should only declare unique attributes
//! - TestAppLink: Unmatched URLs
//! - AppLinkSplitToWebAndCustom: Android App links should only use http(s) schemes
//!
//! The detector looks at the `<intent-filter>`s of a manifest: every one for the "one attribute
//! per `<data>`" advice, and those of an `<activity>` or `<activity-alias>` for everything else.
//! Attributes are found by namespace (`getAttributeNodeNS(ANDROID_URI, …)`), elements by tag name
//! (`<data>`, `<action>`, `<uri-relative-filter-group>`) or, for an activity's filters and its
//! `<validation>` children, by local name.
//!
//! Values. lint compares each attribute's value after `xmlEscape` (the DOM value with entities
//! decoded a second time, then encoded again: `rawValue`) and after substitution
//! (`substitutedValue`):
//!
//! - A resource reference (`@string/host`) becomes the first value lint's resource repository
//!   lists for it, or stays as written when there is none. greenlight knows that value when every
//!   definition of the resource it can see is the same plain word (and, in lint's command-line
//!   layout, that there is none). In a Gradle build the repository holds the manifest's module and
//!   the project modules on its compile classpath, not one a dependency reaches through
//!   `implementation`, nor one only a `release` configuration names (`resource_modules`). Where
//!   the build scripts leave that open (a product flavor's configuration, without a model that
//!   settles it), greenlight takes the value only from a definition in the manifest's own module,
//!   which lint lists first, and every definition in a module it depends on in any way must agree.
//!   A manifest holding such a value is therefore checked in `finish`, by the same code over the
//!   same text, parsed again.
//! - A manifest placeholder (`${host}`) becomes the build variant's value. Without Gradle (lint's
//!   command-line layout) lint has no variant and keeps the value; in a Gradle module greenlight cannot
//!   know the variant's placeholders.
//!
//! When a value cannot be known, the `<intent-filter>` holding it is not judged, nor are the test
//! URLs of its activity: lint would see a value greenlight cannot.
//!
//! AppLinkSplitToWebAndCustom is decided by lint from the merged manifest of an application
//! module: the finding is dropped when every host of the filter is also verified by a well-formed
//! App Link filter there (values as written: the merger substitutes placeholders, not resources).
//! greenlight takes for the merged manifest the manifests of the module and of the modules it depends
//! on (in lint's command-line layout, the project's), and reports nothing for a library, a module
//! whose kind it cannot tell, one whose merged manifest it cannot know (placeholders under
//! Gradle, `tools:node` rules), or one whose merge makes lint's merger throw (a default namespace
//! declaration, `xmlns="…"`, on any element of those manifests).
//!
//! An exception thrown by the detector ends lint's visit of the whole file (`ResourceVisitor
//! .visitFile` catches it and reports a LintError): a prefixed `<x:activity>` (the detector's
//! `when` has no branch for that tag name), an advanced pattern `PatternMatcher` rejects, a bad
//! `%` escape in a test URL. greenlight stops at the same place.

use crate::rules::prelude::*;
use crate::sem::fx::FxMap;
use crate::xml::XmlDoc;
use std::borrow::Cow;

pub const IMPLEMENTED: bool = true;

pub static APP_LINK_WARNING: RuleMeta = RuleMeta {
    id: "AppLinkWarning",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static APP_LINK_SPLIT_TO_WEB_AND_CUSTOM: RuleMeta = RuleMeta {
    id: "AppLinkSplitToWebAndCustom",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static INTENT_FILTER_UNIQUE_DATA_ATTRIBUTES: RuleMeta = RuleMeta {
    id: "IntentFilterUniqueDataAttributes",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static TEST_APP_LINK: RuleMeta = RuleMeta {
    id: "TestAppLink",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static APP_LINK_URI_RELATIVE_FILTER_GROUP_ERROR: RuleMeta = RuleMeta {
    id: "AppLinkUriRelativeFilterGroupError",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static APP_LINK_URL_ERROR: RuleMeta = RuleMeta {
    id: "AppLinkUrlError",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] =
    &[&APP_LINK_WARNING, &APP_LINK_SPLIT_TO_WEB_AND_CUSTOM, &INTENT_FILTER_UNIQUE_DATA_ATTRIBUTES, &TEST_APP_LINK, &APP_LINK_URI_RELATIVE_FILTER_GROUP_ERROR, &APP_LINK_URL_ERROR];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// `_OLD_ISSUE_URL`: the id AppLinkUrlError had once. `reportUrlError` asks lint's driver whether
/// this issue is suppressed at the node, so whatever suppresses it (its id, its category
/// `Usability`, `all`, by `tools:ignore` or `<!--suppress -->`) silences an AppLinkUrlError there.
/// Not an issue of this check: only asked about.
static OLD_URL_ERROR: RuleMeta = RuleMeta {
    id: "GoogleAppIndexingUrlError",
    origin: Origin::Lint,
    set: "Usability",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

const VIEW: &[u8] = b"android.intent.action.VIEW";
const BROWSABLE: &[u8] = b"android.intent.category.BROWSABLE";
const DEFAULT: &[u8] = b"android.intent.category.DEFAULT";
const GROUP: &[u8] = b"uri-relative-filter-group";
/// Each list in lint's order (`PATH_ATTRIBUTES`, …): literal, prefix, simple glob, advanced glob,
/// suffix. An attribute's index is its kind of pattern.
const PATHS: [&[u8]; 5] = [b"path", b"pathPrefix", b"pathPattern", b"pathAdvancedPattern", b"pathSuffix"];
const QUERIES: [&[u8]; 5] = [b"query", b"queryPrefix", b"queryPattern", b"queryAdvancedPattern", b"querySuffix"];
const FRAGMENTS: [&[u8]; 5] = [b"fragment", b"fragmentPrefix", b"fragmentPattern", b"fragmentAdvancedPattern", b"fragmentSuffix"];
const LITERAL: usize = 0;
const PREFIX: usize = 1;
const GLOB: usize = 2;
const ADVANCED: usize = 3;

const SPLIT_MESSAGE: &str = "Split your `http(s)` and custom schemes into separate intent filters";

// Facts.
/// A filter that mixes web and custom schemes, at its name: `a` its hosts, comma-separated.
const SPLIT: u16 = 1;
/// A host of a well-formed App Link filter of the manifest (as the merged manifest has it):
/// `a` the host.
const VERIFIED: u16 = 2;
/// A manifest whose values need the project to be known: `a` its text.
const DEFERRED: u16 = 3;
/// An element of such a manifest, for the suppressions around it.
const PLACE: u16 = 4;
/// A resource whose value is a plain word: `a` its type, `b` its name, `c` the value.
const VALUE: u16 = 5;
/// A manifest whose merged form greenlight cannot know under Gradle (a placeholder the merger would
/// substitute where the App Links are read, or a `tools:node` rule).
const UNMERGEABLE: u16 = 6;
/// A manifest that makes lint's manifest merger throw: an element declares a default namespace
/// (`xmlns="…"`, even an empty one). `XmlAttribute.createXmlAttribute` builds a namespace-aware
/// name for every attribute with a namespace, and such a declaration (in the `xmlns` namespace)
/// has no prefix: `Preconditions.checkNotNull` throws a NullPointerException out of
/// `ManifestMerger2.load`, which `LintCliClient.getMergedManifest` does not catch (only a
/// `MergeFailureException` falls back to the raw manifest). `checkPartialResults` then ends with
/// lint's LintError, and no split filter of that project is reported. Likewise a manifest lint's
/// parser rejects (`duplicate_namespaced_attrs`): neither the merger nor the fallback (the raw
/// manifest) gives a document, and `checkPartialResults` returns.
const MERGE_CRASH: u16 = 7;
/// A deferred manifest's resource reference, with the same escaping as Cx::raw.
const REFERENCE: u16 = 8;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest, XmlKind::Values]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        if duplicate_namespaced_attrs(f) {
            // lint's parser rejects the file: no element of it is visited, and a manifest that
            // does not parse leaves its project without a merged manifest (no split reported).
            if f.kind == XmlKind::Manifest {
                out.fact(MERGE_CRASH, u32::MAX, 0, b"", b"", b"", 0);
            }
            return;
        }
        if f.kind == XmlKind::Values {
            note_values(f, out);
            return;
        }
        note_merged(f, out);
        if f.elems().any(|e| f.attrs(e).iter().any(|a| is_substitutable(f, e, a))) {
            out.fact(DEFERRED, u32::MAX, 0, f.src, b"", b"", 0);
            for e in f.elems() {
                out.fact(PLACE, e, f.elem(e).start, b"", b"", b"", 0);
                for a in f.attrs(e) {
                    let value = escaped(f.value(a));
                    if let Some(r) = parse_ref(&value).filter(|r| !r.is_framework()) {
                        out.fact(REFERENCE, u32::MAX, a.name_start, r.ty, r.name, b"", 0);
                    }
                }
            }
        } else {
            walk(&Cx { f, res: &Literal }, &mut Now { f, out });
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let gradle = !p.modules.is_empty();
        // Splits found while checking deferred manifests: the file, the filter's name location,
        // the place for its suppressions, and the hosts.
        let mut late: Vec<(u32, (u32, u32), usize, Vec<u8>)> = Vec::new();
        let places = p.own(PLACE);
        // `resource_modules` per module, of the manifests that look a resource up.
        let scopes: Scopes = Default::default();
        let index = std::cell::OnceCell::new();
        for fact in p.own(DEFERRED) {
            let text = p.s(fact.a);
            let mut doc = XmlDoc::default();
            doc.parse(text);
            let f = XmlFile { path: p.path(fact.file), src: text, doc: &doc, kind: XmlKind::Manifest };
            let lo = places.partition_point(|pl| pl.file < fact.file);
            let hi = places.partition_point(|pl| pl.file <= fact.file);
            let table = Table { p, gradle, scope: Default::default(), scopes: &scopes, index: &index, manifest: fact.file };
            let mut later = Later { f: &f, file: fact.file, places: &places[lo..hi], out: &mut *out, splits: Vec::new() };
            walk(&Cx { f: &f, res: &table }, &mut later);
            for (filter, hosts) in later.splits {
                let name = f.line_col(f.elem(filter).name_start);
                late.push((fact.file, name, lo + filter as usize, hosts));
            }
        }

        let splits = p.own(SPLIT);
        if splits.is_empty() && late.is_empty() {
            return;
        }
        let verified = Verified::new(p, gradle);
        for fact in splits {
            if verified.unverified(fact.file, p.s(fact.a)) {
                out.report(&APP_LINK_SPLIT_TO_WEB_AND_CUSTOM, fact, SPLIT_MESSAGE);
            }
        }
        for (file, (line, col), place, hosts) in &late {
            if verified.unverified(*file, hosts) && !out.suppressed_at(&APP_LINK_SPLIT_TO_WEB_AND_CUSTOM, &places[*place]) {
                out.report_at(&APP_LINK_SPLIT_TO_WEB_AND_CUSTOM, *file, *line, *col, SPLIT_MESSAGE);
            }
        }
    }
}

// --- the merged manifest ----------------------------------------------------------------------

/// What `checkPartialResults` reads back from the merged manifest: under
/// `manifest > application > activity | activity-alias > intent-filter` (by tag name), the hosts
/// of the filters that are App Links as they should be, with values as written.
fn note_merged(f: &XmlFile, out: &mut Sink) {
    let Some(root) = f.root() else { return };
    // The merger builds every element of the document (`initMergeableChildren`), whatever it is.
    if f.elems().any(|e| f.attrs(e).iter().any(|a| f.attr_name(a) == b"xmlns")) {
        out.fact(MERGE_CRASH, u32::MAX, 0, b"", b"", b"", 0);
    }
    let cx = Cx { f, res: &Literal };
    let mut unmergeable = false;
    for app in f.children(root).filter(|&c| f.name(c) == b"application") {
        for activity in f.children(app).filter(|&c| matches!(f.name(c), b"activity" | b"activity-alias")) {
            for filter in f.children(activity).filter(|&c| f.name(c) == b"intent-filter") {
                // The merger would substitute these, or move elements about.
                unmergeable |= [root, app, activity, filter].iter().any(|&e| f.tools_attr(e, b"node").is_some())
                    || (filter..f.elem(filter).end).any(|d| f.tools_attr(d, b"node").is_some() || f.attrs(d).iter().any(|a| has_placeholder(&f.value(a))));
                if cx.is_valid_app_link(filter) {
                    for (host, _) in cx.host_ports(filter) {
                        out.fact(VERIFIED, u32::MAX, f.elem(filter).start, &host, b"", b"", 0);
                    }
                }
            }
        }
    }
    if unmergeable {
        out.fact(UNMERGEABLE, u32::MAX, 0, b"", b"", b"", 0);
    }
}

/// The modules whose manifests one module's merged manifest takes in: itself and those it depends
/// on, transitively (`None`: the whole project, in lint's command-line layout). Its resources are
/// fewer: `resource_modules`.
fn visible_modules(p: &Project, file: u32) -> Option<Vec<bool>> {
    if p.modules.is_empty() {
        return None;
    }
    let mut seen = vec![false; p.modules.len()];
    let m = p.module(file);
    if m == u32::MAX {
        return Some(seen);
    }
    let mut stack = vec![m];
    while let Some(m) = stack.pop() {
        if std::mem::replace(&mut seen[m as usize], true) {
            continue;
        }
        if let Some(info) = p.module_info.get(m as usize) {
            stack.extend(info.dependencies.iter().copied().filter(|&d| (d as usize) < seen.len()));
        }
    }
    Some(seen)
}

/// The modules whose resources lint's repository for one module holds (`ALL_DEPENDENCIES`): itself
/// and the project modules on its compile classpath (`resource_scope`): not one a dependency
/// reaches through `implementation`, though its manifest is merged. `None`: the whole project, in
/// lint's command-line layout. The flag says whether greenlight knows those modules; when not
/// (`script_compile_projects` cannot tell), the modules are `visible_modules`', a superset.
fn resource_modules(p: &Project, file: u32) -> (Option<Vec<bool>>, bool) {
    if p.modules.is_empty() {
        return (None, true);
    }
    let mut seen = vec![false; p.modules.len()];
    let m = p.module(file);
    if m == u32::MAX {
        return (Some(seen), true);
    }
    let script;
    let deps = match super::resource_scope::module_compile_projects(p, m) {
        Some(deps) => deps,
        None => match super::resource_scope::script_compile_projects(p, m) {
            Some(deps) => {
                script = deps;
                &script[..]
            }
            None => return (visible_modules(p, file), false),
        },
    };
    seen[m as usize] = true;
    for &d in deps {
        seen[d as usize] = true;
    }
    (Some(seen), true)
}

/// `resource_modules` of a module's manifests, by module, once one of them looks a value up.
type Scopes = std::cell::RefCell<std::collections::HashMap<u32, std::rc::Rc<(Option<Vec<bool>>, bool)>>>;

fn sees(visible: &Option<Vec<bool>>, p: &Project, file: u32) -> bool {
    match visible {
        None => true,
        Some(seen) => {
            let m = p.module(file);
            m != u32::MAX && seen[m as usize]
        }
    }
}

/// The hosts App Links verify, per merged manifest.
struct Verified<'p> {
    p: &'p Project<'p>,
    gradle: bool,
}

impl<'p> Verified<'p> {
    fn new(p: &'p Project<'p>, gradle: bool) -> Verified<'p> {
        Verified { p, gradle }
    }

    /// Whether lint reports a split filter of this file with these hosts: some host is not
    /// verified. lint joins the hosts with commas and splits them again, so a host that holds a
    /// comma (not a domain name) is never found verified.
    fn unverified(&self, file: u32, hosts: &[u8]) -> bool {
        let p = self.p;
        // `if (context.project.isLibrary) return`
        if self.gradle {
            if p.module_info(file).is_none_or(|m| m.kind != ModuleKind::Application) {
                return false;
            }
        } else if p.android_library {
            return false;
        }
        let visible = visible_modules(p, file);
        // The merger throws on any manifest it merges: nothing is reported.
        if p.own(MERGE_CRASH).iter().any(|u| sees(&visible, p, u.file)) {
            return false;
        }
        if self.gradle && p.own(UNMERGEABLE).iter().any(|u| sees(&visible, p, u.file)) {
            return false;
        }
        let verified: Vec<&[u8]> = p.own(VERIFIED).iter().filter(|v| sees(&visible, p, v.file)).map(|v| p.s(v.a)).collect();
        hosts.split(|&b| b == b',').any(|h| !verified.contains(&h))
    }
}

// --- the file pass ----------------------------------------------------------------------------

/// lint's visit of the manifest's elements, in document order: `visitElement` dispatches on the
/// local name and the detector on the tag name. The check walks the elements itself rather than
/// take them from the engine's `elements()` (which also dispatches by local name) because an
/// exception ends the visit: nothing after the element that threw may be judged.
fn walk<R: Resources, E: Emit>(cx: &Cx<R>, em: &mut E) {
    let f = cx.f;
    for e in f.elems() {
        let name = f.name(e);
        let local = local_name(name);
        let activity = match local {
            b"intent-filter" => false,
            b"activity" | b"activity-alias" => true,
            _ => continue,
        };
        if local.len() != name.len() {
            // `else -> error("Unhandled tag $tag")`: the visit of the file ends.
            return;
        }
        if !activity {
            unique_data_attributes(cx, e, em);
        } else if check_activity(cx, e, em).is_err() {
            return;
        }
    }
}

/// `checkIntentFilter`: with more than one `<data>`, each should carry one kind of attribute
/// (a port goes with its host).
fn unique_data_attributes<R: Resources, E: Emit>(cx: &Cx<R>, filter: u32, em: &mut E) {
    let f = cx.f;
    if !f.elem(filter).has_child_elems || cx.kids(filter, b"data").nth(1).is_none() {
        return;
    }
    for d in cx.kids(filter, b"data") {
        let mut kinds = 0;
        for a in f.attrs(d) {
            let local = f.local(a);
            if (local == b"scheme" || local == b"host" || PATHS.contains(&local)) && cx.is_android(d, a) {
                kinds += 1;
            }
        }
        if kinds > 1 {
            em.report(&INTENT_FILTER_UNIQUE_DATA_ATTRIBUTES, d, Loc::At(f.elem(d).start), "Consider splitting data tag into multiple tags with individual attributes to avoid confusion".into());
        }
    }
}

/// The attributes whose values lint substitutes, and whose substitution greenlight may not know in
/// the file pass: a reference (by its first character; `&#64;` decodes to one) or a placeholder.
fn is_substitutable(f: &XmlFile, e: u32, a: &Attr) -> bool {
    let local = f.local(a);
    if !(matches!(local, b"name" | b"scheme" | b"host" | b"port" | b"mimeType" | b"autoVerify" | b"allow") || PATHS.contains(&local) || QUERIES.contains(&local) || FRAGMENTS.contains(&local)) {
        return false;
    }
    let v = f.value(a);
    (matches!(v.first(), Some(b'@' | b'?')) || has_placeholder(&v)) && f.attr_ns_uri(e, a) == Some(ANDROID_URI)
}

/// Whether an element has two attributes of one namespace and local name under different
/// prefixes (`android:scheme` and `a:scheme`, both prefixes bound to the Android URI). lint's
/// namespace-aware parser rejects such a document ("Attribute … was already specified"); greenlight's
/// parser checks duplicates by the name as written only.
fn duplicate_namespaced_attrs(f: &XmlFile) -> bool {
    f.elems().any(|e| {
        let attrs = f.attrs(e);
        attrs.len() > 1
            && attrs.iter().enumerate().any(|(k, a)| {
                let p = f.prefix(a);
                !p.is_empty()
                    && attrs[k + 1..].iter().any(|b| {
                        let q = f.prefix(b);
                        !q.is_empty() && q != p && f.local(a) == f.local(b) && f.attr_ns_uri(e, a) == f.attr_ns_uri(e, b)
                    })
            })
    })
}

/// Whether `resolvePlaceHolders` would look a placeholder up: a `${` with a `}` after it.
fn has_placeholder(v: &[u8]) -> bool {
    v.windows(2).position(|w| w == b"${").is_some_and(|i| v[i + 1..].contains(&b'}'))
}

/// A `<string>`, `<integer>` or `<bool>` whose value is one plain word: the only values greenlight
/// reads as lint's resource repository does without doubt (no escapes, quotes, markup, references
/// or white space to unpick).
fn note_values(f: &XmlFile, out: &mut Sink) {
    let Some(root) = f.root() else { return };
    for e in f.children(root) {
        let ty = f.name(e);
        if !matches!(ty, b"string" | b"integer" | b"bool") || f.elem(e).has_child_elems {
            continue;
        }
        let text = f.content(e);
        if text.is_empty() || text.len() > 255 || matches!(text[0], b'@' | b'?') || text.iter().any(|&b| b <= b' ' || matches!(b, b'\\' | b'"' | b'\'' | b'<' | b'&' | 0x7f)) {
            continue;
        }
        if let Some(name) = f.attr(e, b"name") {
            out.fact(VALUE, u32::MAX, name.name_start, ty, &f.value(name), text, 0);
        }
    }
}

// --- where findings go ------------------------------------------------------------------------

/// A location: an offset, or lint's `getValueLocation` of an attribute (the line of its name, the
/// column of its value).
#[derive(Clone, Copy)]
enum Loc {
    At(u32),
    Value(Attr),
}

trait Emit {
    fn report(&mut self, issue: &'static RuleMeta, elem: u32, loc: Loc, msg: String);
    /// `reportUrlError`: an AppLinkUrlError, unless the issue's old id is suppressed there.
    fn url_error(&mut self, elem: u32, loc: Loc, msg: String);
    /// A filter with web and custom schemes; whether it is reported is decided in `finish`.
    fn split(&mut self, filter: u32, hosts: Vec<u8>);
}

/// The file pass: straight to the sink.
struct Now<'s, 'f, 'a> {
    f: &'f XmlFile<'a>,
    out: &'s mut Sink,
}

impl Emit for Now<'_, '_, '_> {
    fn report(&mut self, issue: &'static RuleMeta, elem: u32, loc: Loc, msg: String) {
        match loc {
            Loc::At(off) => self.out.report(issue, elem, off, msg),
            Loc::Value(a) => {
                let (line, col) = self.f.value_line_col(&a);
                self.out.report_line_col(issue, elem, line, col, msg);
            }
        }
    }

    fn url_error(&mut self, elem: u32, loc: Loc, msg: String) {
        if !old_id_suppressed(self.f, elem) {
            self.report(&APP_LINK_URL_ERROR, elem, loc, msg);
        }
    }

    fn split(&mut self, filter: u32, hosts: Vec<u8>) {
        self.out.fact(SPLIT, filter, self.f.elem(filter).name_start, &hosts, b"", b"", 0);
    }
}

/// `isSuppressed(context, _OLD_ISSUE_URL, node)`, as the engine matches suppressions.
fn old_id_suppressed(f: &XmlFile, elem: u32) -> bool {
    let names = [OLD_URL_ERROR.id, OLD_URL_ERROR.set];
    let mut e = Some(elem);
    while let Some(el) = e {
        if let Some(a) = f.tools_attr(el, b"ignore") {
            let v = f.value(a);
            if names.iter().any(|n| crate::xml::suppress_list_matches(&v, n)) {
                return true;
            }
        }
        if f.doc.has_suppress_comment {
            if let Some(dir) = f.suppress_directive(el) {
                if names.iter().chain(&["all"]).any(|n| crate::xml::directive_names(dir, n)) {
                    return true;
                }
            }
        }
        e = f.parent(el);
    }
    false
}

/// `finish`, for a deferred manifest: reported at the places noted in the file pass, which carry
/// the suppressions around each element.
struct Later<'s, 'f, 'a, 'p> {
    f: &'f XmlFile<'a>,
    file: u32,
    /// One per element, in document order.
    places: &'f [Fact],
    out: &'s mut ProjectSink<'p>,
    splits: Vec<(u32, Vec<u8>)>,
}

impl Emit for Later<'_, '_, '_, '_> {
    fn report(&mut self, issue: &'static RuleMeta, elem: u32, loc: Loc, msg: String) {
        let place = &self.places[elem as usize];
        match loc {
            Loc::At(off) if off == place.off => self.out.report(issue, place, msg),
            _ => {
                if self.out.suppressed_at(issue, place) {
                    return;
                }
                let (line, col) = match loc {
                    Loc::At(off) => self.f.line_col(off),
                    Loc::Value(a) => self.f.value_line_col(&a),
                };
                self.out.report_at(issue, self.file, line, col, msg);
            }
        }
    }

    fn url_error(&mut self, elem: u32, loc: Loc, msg: String) {
        if !self.out.suppressed_at(&OLD_URL_ERROR, &self.places[elem as usize]) {
            self.report(&APP_LINK_URL_ERROR, elem, loc, msg);
        }
    }

    fn split(&mut self, filter: u32, hosts: Vec<u8>) {
        self.splits.push((filter, hosts));
    }
}

// --- values -----------------------------------------------------------------------------------

type Value<'a> = Cow<'a, [u8]>;

/// How a `rawValue` becomes a `substitutedValue`.
trait Resources {
    /// False when no value needs looking up, so that no filter needs asking about.
    const LOOKS_UP: bool;
    /// `None`: a value greenlight cannot know.
    fn substitute<'v>(&self, raw: Value<'v>) -> Option<Value<'v>>;
}

/// Nothing to look up: the file pass (a manifest with values to substitute goes to `finish`), and
/// lint's reading of the merged manifest.
struct Literal;

impl Resources for Literal {
    const LOOKS_UP: bool = false;
    fn substitute<'v>(&self, raw: Value<'v>) -> Option<Value<'v>> {
        Some(raw)
    }
}

/// Keep only names mentioned in deferred manifests. Preserve all definitions in fact order:
/// module visibility and source-set eligibility depend on the manifest doing the lookup.
#[derive(Default)]
struct Matches<'p> {
    definitions: Vec<&'p Fact>,
    values: Vec<&'p Fact>,
}

type Index<'p> = FxMap<(&'p [u8], &'p [u8]), Matches<'p>>;

fn resource_index<'p>(p: &'p Project) -> Index<'p> {
    let mut index = Index::default();
    for r in p.own(REFERENCE) {
        index.entry((p.s(r.a), p.s(r.b))).or_default();
    }
    for d in p.core(core::RES_DEF) {
        if let Some(m) = index.get_mut(&(p.s(d.a), p.s(d.b))) {
            m.definitions.push(d);
        }
    }
    for v in p.own(VALUE) {
        if let Some(m) = index.get_mut(&(p.s(v.a), p.s(v.b))) {
            m.values.push(v);
        }
    }
    index
}

/// The project's resources and placeholders, as far as greenlight can tell their values.
struct Table<'p, 's> {
    p: &'p Project<'p>,
    gradle: bool,
    /// `resource_modules` of the manifest, once a value is looked up: the modules whose resources
    /// the manifest's module sees (`ALL_DEPENDENCIES`), and whether they are those lint's
    /// repository holds; if not, they are more, and a value is taken only where the manifest's own
    /// module defines it (lint lists those items first).
    scope: std::cell::OnceCell<std::rc::Rc<(Option<Vec<bool>>, bool)>>,
    /// Those of every manifest of the run, by module.
    scopes: &'s Scopes,
    index: &'s std::cell::OnceCell<Index<'p>>,
    /// The manifest whose values are looked up.
    manifest: u32,
}

impl Table<'_, '_> {
    fn scope(&self) -> &(Option<Vec<bool>>, bool) {
        self.scope.get_or_init(|| {
            let m = self.p.module(self.manifest);
            self.scopes.borrow_mut().entry(m).or_insert_with(|| std::rc::Rc::new(resource_modules(self.p, self.manifest))).clone()
        })
    }

    /// Whether lint's resource repository holds a definition in this file: `Some(true)` it does,
    /// `Some(false)` it does not, `None` greenlight cannot tell. In lint's command-line layout the
    /// project's one resource folder is `res` beside its manifest (`other/res`, `src/main/res`
    /// are not read). In a Gradle module the variant's source sets are: greenlight takes a
    /// definition in `main` and cannot tell for the others (a build type's or a flavor's may
    /// win, or not be in the variant lint analyses at all).
    fn holds(&self, file: u32) -> Option<bool> {
        let p = self.p;
        let path = p.path(file);
        if !self.gradle {
            let manifest = p.path(self.manifest);
            let dir = &manifest[..manifest.rfind('/').map_or(0, |i| i + 1)];
            return Some(path.strip_prefix(dir).is_some_and(|rest| rest.starts_with("res/")));
        }
        let m = p.module(file);
        let module_dir = if m == u32::MAX { "" } else { p.modules[m as usize].as_str() };
        let inner = path.strip_prefix(module_dir).unwrap_or(path).trim_start_matches('/');
        (inner.starts_with("src/main/res/") || inner.starts_with("src/androidMain/res/")).then_some(true)
    }
}

impl Resources for Table<'_, '_> {
    const LOOKS_UP: bool = true;
    fn substitute<'v>(&self, raw: Value<'v>) -> Option<Value<'v>> {
        if !matches!(raw.first(), Some(b'@' | b'?')) {
            // `resolvePlaceHolders(project, value) ?: value`: without a variant, every placeholder
            // is unresolved and the value stays; with one, greenlight does not know its placeholders.
            return if self.gradle && has_placeholder(&raw) { None } else { Some(raw) };
        }
        // `replaceUrlWithValue`: what is not a reference, or is the framework's, stays as written
        // (and no placeholder is resolved in it).
        let Some(r) = parse_ref(&raw) else { return Some(raw) };
        if r.is_framework() {
            return Some(raw);
        }
        let p = self.p;
        let matches = self.index.get_or_init(|| resource_index(p)).get(&(r.ty, r.name))?;
        let (modules, scope_known) = self.scope();
        let visible = |file: u32| sees(modules, p, file);
        let own = p.module(self.manifest);
        let mut defined = 0;
        // Whether the manifest's own module defines it (whose resources it sees, whether the
        // scope is known or not).
        let mut own_defines = false;
        for d in matches.definitions.iter().filter(|d| visible(d.file)) {
            if self.holds(d.file)? {
                defined += 1;
                own_defines |= p.module(d.file) == own;
            }
        }
        if defined == 0 {
            // lint finds nothing and keeps the value; under Gradle the resource may still come
            // from the build (`resValue`) or a library, which greenlight does not see.
            return if self.gradle { None } else { Some(raw) };
        }
        // lint takes the first item its repository lists. Which that is among several is not
        // greenlight's to know, so they must all be plain words, and agree.
        let mut first: Option<&[u8]> = None;
        let mut count = 0;
        for v in matches.values.iter().filter(|v| visible(v.file) && self.holds(v.file) == Some(true)) {
            match first {
                None => first = Some(p.s(v.c)),
                Some(f) if f != p.s(v.c) => return None,
                Some(_) => {}
            }
            count += 1;
        }
        let first = first?;
        if !scope_known && !own_defines {
            return None;
        }
        (count == defined).then(|| Cow::Owned(first.to_vec()))
    }
}

fn replace(v: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    if !v.windows(from.len()).any(|w| w == from) {
        return v;
    }
    let mut out = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        if v[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(v[i]);
            i += 1;
        }
    }
    out
}

/// lint's `xmlEscape(attr.value)`, the form every value is compared and printed in: the DOM value
/// through `XmlUtils.fromXmlAttributeValue` (entities decoded a second time, one after another)
/// and `toXmlAttributeValue`. So `a&amp;b` is `a&amp;b` here, and a `'` is `&apos;`.
fn escaped(dom: Value<'_>) -> Value<'_> {
    if !dom.iter().any(|&b| matches!(b, b'&' | b'\'' | b'"' | b'<' | b'>' | b'\n')) {
        return dom;
    }
    let mut v = dom.into_owned();
    if v.contains(&b'&') {
        for (from, to) in [(&b"&quot;"[..], &b"\""[..]), (b"&lt;", b"<"), (b"&apos;", b"'"), (b"&amp;", b"&"), (b"&gt;", b">"), (b"&#xA;", b"\n")] {
            v = replace(v, from, to);
        }
    }
    let mut out = Vec::with_capacity(v.len() + 8);
    let mut prev = 0;
    for &b in &v {
        match b {
            b'"' => out.extend_from_slice(b"&quot;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'\'' => out.extend_from_slice(b"&apos;"),
            b'&' => out.extend_from_slice(b"&amp;"),
            b'\n' => out.extend_from_slice(b"&#xA;"),
            b'>' if prev == b']' => out.extend_from_slice(b"&gt;"),
            _ => out.push(b),
        }
        prev = b;
    }
    Cow::Owned(out)
}

fn text(v: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(v)
}

/// Kotlin's `isBlank`: every character is white space (`Char.isWhitespace`).
fn is_blank(v: &[u8]) -> bool {
    if v.is_ascii() {
        v.iter().all(|&b| java::kotlin_is_whitespace(b as char))
    } else {
        text(v).chars().all(java::kotlin_is_whitespace)
    }
}

/// `Character.isUpperCase(char)` of a UTF-16 unit: a character outside the BMP is two surrogates,
/// neither of them upper case.
fn is_upper_unit(c: char) -> bool {
    (c as u32) < 0x10000 && java::is_upper_case(c)
}

/// `any(Char::isUpperCase)`.
fn any_upper(v: &[u8]) -> bool {
    v.iter().any(u8::is_ascii_uppercase) || (!v.is_ascii() && text(v).chars().any(is_upper_unit))
}

/// `isSubstituted`: a data-binding expression, or a manifest placeholder left in the value.
fn is_substituted(v: &[u8]) -> bool {
    v.starts_with(b"@{") || v.starts_with(b"@={") || v.windows(2).any(|w| w == b"${")
}

fn is_web(scheme: &[u8]) -> bool {
    scheme == b"http" || scheme == b"https"
}

fn index_in(names: &[&[u8]; 5], local: &[u8]) -> Option<usize> {
    names.iter().position(|n| *n == local)
}

/// A tag name without its namespace prefix.
fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().position(|&b| b == b':') {
        Some(i) => &name[i + 1..],
        None => name,
    }
}

fn push_unique<T: PartialEq>(v: &mut Vec<T>, item: T) {
    if !v.contains(&item) {
        v.push(item);
    }
}

/// `Integer.parseInt(s)` (Kotlin's `toInt`).
fn parse_int(s: &str) -> Option<i32> {
    let units: Vec<u16> = s.encode_utf16().collect();
    java_parse_int(&units, 10).ok()
}

/// `Integer.parseInt` over UTF-16 units, statement for statement: an optional sign, then digits
/// as `Character.digit(unit, radix)` reads them (any script's decimal digits; a character outside
/// the BMP is two surrogates, neither a digit), accumulated negatively within `int`'s range.
/// `Err`: the index (from the start of `s`) where it throws, as its message gives it.
fn java_parse_int(s: &[u16], radix: u32) -> Result<i32, usize> {
    let Some(&first) = s.first() else { return Err(0) };
    let mut i = 0;
    let mut negative = false;
    let mut limit = -i32::MAX;
    if first < b'0' as u16 {
        if first == b'-' as u16 {
            negative = true;
            limit = i32::MIN;
        } else if first != b'+' as u16 {
            return Err(0);
        }
        i = 1;
        if s.len() == 1 {
            return Err(1);
        }
    }
    let multmin = limit / radix as i32;
    let mut result: i32 = 0;
    while i < s.len() {
        let Some(digit) = java_digit_unit(s[i], radix) else { return Err(i) };
        let digit = digit as i32;
        if result < multmin {
            return Err(i);
        }
        result *= radix as i32;
        if result < limit + digit {
            return Err(i);
        }
        i += 1;
        result -= digit;
    }
    Ok(if negative { result } else { -result })
}

/// `Character.digit(unit, radix)` for radix 10 or 16: a decimal digit of any script (Unicode lays
/// each script's out as runs of whole blocks of ten, zero first), or above ten the Latin letters,
/// in ASCII or full width.
fn java_digit_unit(unit: u16, radix: u32) -> Option<u32> {
    let c = char::from_u32(unit as u32)?;
    let value = if c.is_ascii_digit() {
        unit as u32 - b'0' as u32
    } else if java::is_digit(c) {
        let mut start = c as u32;
        while start > 0 && char::from_u32(start - 1).is_some_and(java::is_digit) {
            start -= 1;
        }
        (c as u32 - start) % 10
    } else {
        match unit {
            0x41..=0x5A => unit as u32 - 0x41 + 10,
            0x61..=0x7A => unit as u32 - 0x61 + 10,
            0xFF21..=0xFF3A => unit as u32 - 0xFF21 + 10,
            0xFF41..=0xFF5A => unit as u32 - 0xFF41 + 10,
            _ => return None,
        }
    };
    (value < radix).then_some(value)
}

// --- the detector -----------------------------------------------------------------------------

/// A manifest and the resources its values are read with.
struct Cx<'f, 'a, R> {
    f: &'f XmlFile<'a>,
    res: &'f R,
}

impl<'f, 'a, R: Resources> Cx<'f, 'a, R> {
    /// Whether an attribute of `e` is in the Android namespace.
    fn is_android(&self, e: u32, a: &Attr) -> bool {
        self.f.attr_ns_uri(e, a) == Some(ANDROID_URI)
    }

    /// `rawValue`.
    fn raw(&self, a: &Attr) -> Value<'a> {
        escaped(self.f.value(a))
    }

    /// `substitutedValue`. An unknown value is empty and equal to nothing asked for; the filters
    /// that hold one are not judged (`known`).
    fn value(&self, a: &Attr) -> Value<'a> {
        self.res.substitute(self.raw(a)).unwrap_or(Cow::Borrowed(b""))
    }

    /// `getAttributeWrapper(name)?.substitutedValue`.
    fn attr(&self, e: u32, local: &[u8]) -> Option<Value<'a>> {
        self.f.attr_uri(e, ANDROID_URI, local).map(|a| self.value(a))
    }

    /// The child elements with this tag name.
    fn kids(&self, parent: u32, tag: &'static [u8]) -> impl Iterator<Item = u32> + 'f {
        let f = self.f;
        f.children(parent).filter(move |&c| f.name(c) == tag)
    }

    /// `XmlUtils.getSubTagsByName(activity, "intent-filter")`, which goes by local name.
    fn filters(&self, activity: u32) -> impl Iterator<Item = u32> + 'f {
        let f = self.f;
        f.children(activity).filter(move |&c| local_name(f.name(c)) == b"intent-filter")
    }

    /// Whether the filter has an `<action>` or `<category>` (`tag`) with this name.
    fn has_name(&self, filter: u32, tag: &'static [u8], name: &[u8]) -> bool {
        self.kids(filter, tag).any(|c| self.attr(c, b"name").is_some_and(|v| &*v == name))
    }

    /// Whether every value the detector reads in this filter is one greenlight can know.
    fn known(&self, filter: u32) -> bool {
        if !R::LOOKS_UP {
            return true;
        }
        let f = self.f;
        (filter..f.elem(filter).end).all(|d| f.attrs(d).iter().all(|a| !is_substitutable(f, d, a) || self.res.substitute(self.raw(a)).is_some()))
    }

    /// The values of an attribute over the `<data>` children, one per element that has it.
    fn data_values(&self, parent: u32, local: &'static [u8]) -> impl Iterator<Item = Value<'a>> + '_ {
        self.kids(parent, b"data").filter_map(move |d| self.attr(d, local))
    }

    /// `hostPortPairs`, not yet made distinct.
    fn host_ports(&self, parent: u32) -> impl Iterator<Item = (Value<'a>, Option<Value<'a>>)> + '_ {
        self.kids(parent, b"data").filter_map(move |d| Some((self.attr(d, b"host")?, self.attr(d, b"port"))))
    }

    /// The pattern attributes of one family over the `<data>` children, distinct, in lint's
    /// order: element by element, and within one in the family's order.
    fn patterns(&self, parent: u32, names: &'static [&'static [u8]; 5]) -> Vec<(usize, Value<'a>)> {
        let mut v = Vec::new();
        for d in self.kids(parent, b"data") {
            for (kind, name) in names.iter().enumerate() {
                if let Some(value) = self.attr(d, name) {
                    push_unique(&mut v, (kind, value));
                }
            }
        }
        v
    }

    /// `isValidAppLink`.
    fn is_valid_app_link(&self, filter: u32) -> bool {
        self.attr(filter, b"autoVerify").is_some_and(|v| &*v == b"true")
            && self.has_name(filter, b"action", VIEW)
            && self.has_name(filter, b"category", DEFAULT)
            && self.has_name(filter, b"category", BROWSABLE)
            && self.data_values(filter, b"scheme").next().is_some()
            && self.data_values(filter, b"scheme").all(|s| is_substituted(&s) || is_web(&s))
            && self.data_values(filter, b"host").next().is_some()
            && self.data_values(filter, b"mimeType").next().is_none()
    }
}

/// An exception out of the detector: lint's visit of the file ends.
struct Thrown;

/// `checkActivity`.
fn check_activity<R: Resources, E: Emit>(cx: &Cx<R>, activity: u32, em: &mut E) -> Result<(), Thrown> {
    let f = cx.f;
    let mut all_known = true;
    let mut view = false;
    for filter in cx.filters(activity) {
        if cx.known(filter) {
            check_filter(cx, filter, em);
        } else {
            all_known = false;
        }
        view = view || cx.has_name(filter, b"action", VIEW);
    }
    if view {
        // `exported` is read as the DOM has it: absent, blank or `true` is exported.
        let exported = f.attr_uri(activity, ANDROID_URI, b"exported").map(|a| f.value(a));
        if exported.is_some_and(|v| !is_blank(&v) && &*v != b"true") {
            em.url_error(activity, Loc::At(f.elem(activity).start), "Activity supporting ACTION_VIEW is not exported".into());
        }
    }
    // `getFirstSubTagByName` / `getNextTagByName`: by local name.
    for v in f.children(activity) {
        let name = f.name(v);
        let local = local_name(name);
        if local != b"validation" {
            continue;
        }
        let prefix = &name[..name.len() - local.len()];
        let prefix = prefix.strip_suffix(b":").unwrap_or(prefix);
        if f.ns_uri(v, prefix) != Some(TOOLS_URI) {
            em.report(&TEST_APP_LINK, v, Loc::At(f.elem(v).name_start), "Validation nodes should be in the `tools:` namespace to ensure they are removed from the manifest at build time".into());
            continue;
        }
        // `getAttributeNode("testUrl")`: the attribute of exactly that name, in no namespace.
        let Some(a) = f.attr(v, b"testUrl") else {
            em.url_error(v, Loc::At(f.elem(v).start), "Expected `testUrl` attribute".into());
            continue;
        };
        let spec = f.value(a);
        match Url::parse(&text(&spec)) {
            Err(Malformed::Message(message)) => em.report(&TEST_APP_LINK, v, Loc::Value(*a), format!("Invalid test URL: {message}")),
            Err(Malformed::NotModelled(protocol)) => {
                // lint matches the URL as the JDK's own handler parses it, which greenlight does not
                // know. Where that matching could throw (ending lint's visit of the file), greenlight
                // stops here rather than report what lint might not reach.
                if !all_known || matching_may_throw(cx, activity, &protocol) {
                    return Err(Thrown);
                }
            }
            Ok(url) => {
                if !all_known {
                    continue;
                }
                if let Some(reason) = test_url_mismatch(cx, activity, &url)? {
                    em.report(&TEST_APP_LINK, v, Loc::Value(*a), reason);
                }
            }
        }
    }
    Ok(())
}

/// Whether `checkTestUrlMatchesAtLeastOneInfo` could throw for a test URL of this protocol whose
/// other parts greenlight does not know: a filter takes the scheme, and then meets an advanced pattern
/// `AndroidPatternMatcher` rejects, or a group's query or fragment (decoded by `URLDecoder`).
fn matching_may_throw<R: Resources>(cx: &Cx<R>, activity: u32, protocol: &str) -> bool {
    let rejected = |patterns: Vec<(usize, Value)>| patterns.iter().any(|(kind, v)| *kind == ADVANCED && !is_substituted(v) && Pattern::new(*kind, &text(v)).is_err());
    cx.filters(activity).any(|filter| {
        let schemes: Vec<Value> = cx.data_values(filter, b"scheme").collect();
        let scheme_ok = if schemes.is_empty() && cx.data_values(filter, b"mimeType").next().is_some() {
            protocol == "file" || protocol == "content"
        } else {
            schemes.iter().any(|s| &**s == protocol.as_bytes() || is_substituted(s))
        };
        scheme_ok
            && (rejected(cx.patterns(filter, &PATHS))
                || cx.kids(filter, GROUP).any(|g| !cx.patterns(g, &QUERIES).is_empty() || !cx.patterns(g, &FRAGMENTS).is_empty() || rejected(cx.patterns(g, &PATHS))))
    })
}

/// `handleIntentFilterInActivity`.
fn check_filter<R: Resources, E: Emit>(cx: &Cx<R>, filter: u32, em: &mut E) {
    let f = cx.f;
    let auto = cx.attr(filter, b"autoVerify");
    let auto_true = auto.as_deref() == Some(b"true");
    let auto_false = auto.as_deref() == Some(b"false");
    let view = cx.has_name(filter, b"action", VIEW);
    let browsable = cx.has_name(filter, b"category", BROWSABLE);
    let default = cx.has_name(filter, b"category", DEFAULT);

    // What the `<data>` children hold between them. "Lenient": a scheme that is http(s) or may
    // be, once its placeholder is filled in.
    let mut first_data = None;
    let (mut any_scheme, mut any_web, mut all_web, mut any_custom, mut any_lenient, mut all_lenient) = (false, false, true, false, false, true);
    let (mut any_host, mut any_path, mut any_mime, mut lone_port) = (false, false, false, false);

    for d in cx.kids(filter, b"data") {
        first_data.get_or_insert(d);
        let has_host = f.attr_uri(d, ANDROID_URI, b"host").is_some();
        for a in f.attrs(d) {
            let local = f.local(a);
            let path = index_in(&PATHS, local);
            if !(matches!(local, b"mimeType" | b"scheme" | b"host" | b"port") || path.is_some()) || !cx.is_android(d, a) {
                continue;
            }
            match local {
                b"mimeType" => {
                    any_mime = true;
                    let value = cx.value(a);
                    if !is_substituted(&value) && any_upper(&value) {
                        let mut message = String::from("Mime-type matching is case sensitive and should only use lower-case characters");
                        if cx.raw(a) != value {
                            message.push_str(&format!(" (without placeholders, value is `{}`)", text(&value)));
                        }
                        em.url_error(d, Loc::Value(*a), message);
                    }
                }
                b"scheme" => {
                    let value = cx.value(a);
                    any_scheme = true;
                    let (web, lenient) = (is_web(&value), is_web(&value) || is_substituted(&value));
                    any_web |= web;
                    all_web &= web;
                    any_custom |= !web;
                    any_lenient |= lenient;
                    all_lenient &= lenient;
                    if is_substituted(&value) {
                    } else if is_blank(&value) {
                        em.url_error(d, Loc::At(a.name_start), format!("`{}` cannot be empty", text(f.attr_name(a))));
                    } else if value.ends_with(b":") {
                        em.url_error(d, Loc::Value(*a), "Don't include trailing colon in the `scheme` declaration".into());
                    } else if any_upper(&value) {
                        em.url_error(d, Loc::Value(*a), "Scheme matching is case sensitive and should only use lower-case characters".into());
                    }
                }
                b"host" => {
                    any_host = true;
                    let value = cx.value(a);
                    if is_substituted(&value) {
                    } else if is_blank(&value) {
                        em.url_error(d, Loc::At(a.name_start), format!("`{}` cannot be empty", text(f.attr_name(a))));
                    } else {
                        if value.iter().rposition(|&b| b == b'*').is_some_and(|i| i > 0) {
                            em.url_error(d, Loc::Value(*a), "The host wildcard (`*`) can only be the first character".into());
                        } else if any_upper(&value) {
                            em.url_error(d, Loc::Value(*a), "Host matching is case sensitive and should only use lower-case characters".into());
                        }
                        if auto_true && !value.contains(&b'.') {
                            em.url_error(d, Loc::Value(*a), "Android App Links' `host` attributes must be valid web domains".into());
                        }
                    }
                }
                b"port" => {
                    let value = cx.value(a);
                    if is_substituted(&value) {
                    } else if is_blank(&value) {
                        em.url_error(d, Loc::At(a.name_start), format!("`{}` cannot be empty", text(f.attr_name(a))));
                    } else if !parse_int(&text(&value)).is_some_and(|port| (1..=65535).contains(&port)) {
                        em.url_error(d, Loc::Value(*a), "not a valid port number".into());
                    }
                    // A port only counts on the element that has the host.
                    if !has_host {
                        lone_port = true;
                        em.url_error(d, Loc::Value(*a), "The port must be specified in the same `<data>` element as the `host`".into());
                    }
                }
                _ => {
                    any_path = true;
                    check_path(cx, auto_true, false, d, a, path.unwrap_or(LITERAL), em);
                }
            }
        }
    }

    if first_data.is_none() && browsable && !auto_true {
        em.url_error(filter, Loc::At(f.elem(filter).start), "Missing data element".into());
    }

    for group in cx.kids(filter, GROUP) {
        for d in cx.kids(group, b"data") {
            // Any attribute at all, whatever its namespace (`xmlns` declarations too), by local
            // name; `tools:ignore` is one of those let through.
            let permitted = |local: &[u8]| PATHS.contains(&local) || QUERIES.contains(&local) || FRAGMENTS.contains(&local) || local == b"ignore";
            if f.attrs(d).iter().any(|a| !permitted(f.local(a))) {
                em.report(&APP_LINK_URI_RELATIVE_FILTER_GROUP_ERROR, d, Loc::At(f.elem(d).start), "Attributes not starting with `path`, `query`, or `fragment` in `uri-relative-filter-group` are ignored".into());
            }
            for a in f.attrs(d) {
                let local = f.local(a);
                let path = index_in(&PATHS, local);
                let other = QUERIES.contains(&local) || FRAGMENTS.contains(&local);
                if !(path.is_some() || other) || !cx.is_android(d, a) {
                    continue;
                }
                if let Some(kind) = path {
                    check_path(cx, auto_true, true, d, a, kind, em);
                } else if is_blank(&cx.value(a)) {
                    // The local name here, where the other "cannot be empty" messages have the
                    // name as written.
                    em.report(&APP_LINK_URI_RELATIVE_FILTER_GROUP_ERROR, d, Loc::At(a.name_start), format!("`{}` cannot be empty", text(local)));
                }
            }
        }
    }

    // Everything an App Link has, but for `autoVerify`.
    if any_scheme && all_web && any_host && view && browsable && default && !auto_true && !auto_false {
        em.report(
            &APP_LINK_WARNING,
            filter,
            Loc::At(f.elem(filter).name_start),
            "This intent filter has the format of an Android App Link but is missing the `autoVerify` attribute; add `android:autoVerify=\"true\"` to ensure your domain will be validated and enable App Link-related Lint warnings. If you do not want clicked URLs to bring the user to your app, remove the `android.intent.category.BROWSABLE` category, or set `android:autoVerify=\"false\"` to make it clear this is not intended to be an Android App Link."
                .into(),
        );
    }

    // `hasAutoVerifyButInvalidAppLink`.
    if auto_true && !(view && default && browsable && any_lenient && any_host && all_lenient && !any_mime) {
        let mut missing: [&str; 5] = [""; 5];
        let mut n = 0;
        let mut add = |what: &'static str| {
            missing[n] = what;
            n += 1;
        };
        if !view {
            add("VIEW action");
        }
        if !browsable {
            add("BROWSABLE category");
        }
        if !default {
            add("DEFAULT category");
        }
        // Not when "at least one scheme must be specified" says it already.
        if !any_lenient && !(!any_scheme && any_host) {
            add("`http(s)` scheme");
        }
        // Not when "the port must be specified with the host" says it already.
        if !any_host && !lone_port {
            add("`host` attribute");
        }
        // The fix goes before the filter's first child node; a filter with none (nothing at all
        // between its tags) gets no report.
        if n > 0 && !f.content(filter).is_empty() {
            let message = match n {
                1 => format!("{} is missing, but is required for Android App Links", missing[0]),
                2 => format!("{} and {} are missing, but are required for Android App Links", missing[0], missing[1]),
                _ => format!("Several elements/attributes (such as {}) required for Android App Links are missing", missing[0]),
            };
            em.url_error(filter, Loc::At(f.elem(filter).name_start), message);
        }
        // Under the group issue's id, though no group is involved; and for a `mimeType` attribute
        // of any namespace.
        for d in cx.kids(filter, b"data") {
            if f.attrs(d).iter().any(|a| f.local(a) == b"mimeType") {
                em.report(&APP_LINK_URI_RELATIVE_FILTER_GROUP_ERROR, d, Loc::At(f.elem(d).start), "MIME types prevent Android App Links from matching".into());
            }
        }
        if any_web && any_custom && any_host {
            let mut hosts: Vec<Value> = Vec::new();
            for (host, _) in cx.host_ports(filter) {
                push_unique(&mut hosts, host);
            }
            em.split(filter, hosts.join(&b","[..]));
        }
    }

    let Some(first_data) = first_data else { return };
    let at = Loc::At(f.elem(first_data).start);
    // Hosts, ports and paths are ignored without a scheme.
    if !any_scheme && (any_path || any_host) {
        em.url_error(first_data, at, "At least one `scheme` must be specified".into());
    } else if view && !any_scheme && !any_mime {
        em.url_error(first_data, at, "VIEW actions require a URI".into());
    }
    // Paths are ignored without a host.
    if any_path && !any_host {
        em.url_error(first_data, at, "At least one `host` must be specified".into());
    }
    if view && any_web && !browsable {
        em.url_error(filter, Loc::At(f.elem(filter).start), "Activity supporting ACTION_VIEW is not set as BROWSABLE".into());
    }
}

/// `handlePath`, for a `path*` attribute of a `<data>` in a filter or in a group.
fn check_path<R: Resources, E: Emit>(cx: &Cx<R>, auto_true: bool, in_group: bool, d: u32, a: &Attr, kind: usize, em: &mut E) {
    let f = cx.f;
    let value = cx.value(a);
    if is_blank(&value) || is_blank(&cx.raw(a)) {
        em.url_error(d, Loc::At(a.name_start), format!("`{}` cannot be empty", text(f.attr_name(a))));
        return;
    }
    if is_substituted(&value) {
        return;
    }
    let slash = value.starts_with(b"/");
    if !slash && (kind == LITERAL || kind == PREFIX) {
        em.url_error(d, Loc::Value(*a), format!("`{}` attribute should start with `/`, but it is `{}`", text(f.attr_name(a)), text(&value)));
    }
    if kind == GLOB && !slash && !value.starts_with(b".*") {
        em.url_error(d, Loc::Value(*a), format!("`{}` attribute should start with `/` or `.*`, but it is `{}`", text(f.attr_name(a)), text(&value)));
    }
    // What follows `?` or `#` never reaches the app from a browser; said only of App Links.
    if auto_true && has_query_or_fragment(&value) {
        let message = if in_group {
            "`path` attributes do not support query parameters or fragments"
        } else {
            "App link matching does not support query parameters or fragments, unless using `<uri-relative-filter-group>` (introduced in Android 15)"
        };
        em.url_error(d, Loc::At(f.elem(d).start), message.into());
    }
    if (kind == GLOB || kind == ADVANCED) && value.contains(&b'?') {
        em.url_error(d, Loc::Value(*a), format!("{} does not support `?` as a Regex character", text(f.local(a))));
    }
}

/// Whether a path names query parameters (after its one `?`, up to a `#`) or a fragment (after
/// its one `#`, up to a `?`). With two `?` or two `#`, lint finds neither.
fn has_query_or_fragment(value: &[u8]) -> bool {
    let after_only = |sep: u8, stop: u8| -> &[u8] {
        let mut parts = value.split(|&b| b == sep);
        match (parts.next(), parts.next(), parts.next()) {
            (Some(_), Some(second), None) => second.split(|&b| b == stop).next().unwrap_or(second),
            _ => b"",
        }
    };
    // `splitToSequence("&amp;", "&")`: the value is escaped, so an `&` in it is `&amp;`.
    let query = after_only(b'?', b'#');
    let mut i = 0;
    let mut start = 0;
    let mut any_parameter = false;
    while i <= query.len() {
        if i == query.len() || query[i] == b'&' {
            any_parameter |= !is_blank(&query[start..i]);
            i += if query[i.min(query.len())..].starts_with(b"&amp;") { 5 } else { 1 };
            start = i;
        } else {
            i += 1;
        }
    }
    any_parameter || !is_blank(after_only(b'#', b'?'))
}

// --- tools:validation testUrl -----------------------------------------------------------------

/// `checkTestUrlMatchesAtLeastOneInfo`: `None` when a filter matches, else why none does.
fn test_url_mismatch<R: Resources>(cx: &Cx<R>, activity: u32, url: &Url) -> Result<Option<String>, Thrown> {
    let mut reasons: Vec<String> = Vec::new();
    for filter in cx.filters(activity) {
        match filter_mismatch(cx, filter, url)? {
            None => return Ok(None),
            Some(reason) => push_unique(&mut reasons, reason),
        }
    }
    Ok(if reasons.is_empty() { None } else { Some(format!("Test URL {}", reasons.join(" or "))) })
}

fn join(values: &[Value], separator: &str) -> String {
    values.iter().map(|v| text(v)).collect::<Vec<_>>().join(separator)
}

/// `IntentFilterData.match`.
fn filter_mismatch<R: Resources>(cx: &Cx<R>, filter: u32, url: &Url) -> Result<Option<String>, Thrown> {
    let mut schemes: Vec<Value> = Vec::new();
    for scheme in cx.data_values(filter, b"scheme") {
        push_unique(&mut schemes, scheme);
    }
    let protocol = url.protocol.as_bytes();
    let scheme_ok = if schemes.is_empty() && cx.data_values(filter, b"mimeType").next().is_some() {
        // A type without a scheme means `file:` and `content:`.
        protocol == b"file" || protocol == b"content"
    } else {
        schemes.iter().any(|s| &**s == protocol || is_substituted(s))
    };
    if !scheme_ok {
        return Ok(Some(format!("did not match scheme {}", join(&schemes, ", "))));
    }

    let mut pairs: Vec<(Value, Option<Value>)> = Vec::new();
    for pair in cx.host_ports(filter) {
        push_unique(&mut pairs, pair);
    }
    if !pairs.is_empty() {
        let port = url.port.to_string();
        let host_ok = pairs.iter().any(|(h, p)| {
            // `*` first stands for anything before the rest (`Regex(".*" + quote(rest))`, whose
            // `.` matches no line terminator).
            let host_matches = match h.strip_prefix(b"*") {
                Some(rest) => url.host.as_bytes().ends_with(rest) && !url.host[..url.host.len() - rest.len()].contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']),
                None => url.host.as_bytes() == &**h,
            };
            (host_matches || is_substituted(h)) && p.as_ref().is_none_or(|p| &**p == port.as_bytes() || is_substituted(p))
        });
        if !host_ok {
            let list: Vec<String> = pairs
                .iter()
                .map(|(h, p)| match p {
                    Some(p) => format!("host+port {}:{}", text(h), text(p)),
                    None => format!("host {}", text(h)),
                })
                .collect();
            return Ok(Some(format!("did not match{} {}", if pairs.len() > 1 { " any of" } else { "" }, list.join(", "))));
        }
    }

    let paths = cx.patterns(filter, &PATHS);
    if paths.is_empty() && cx.kids(filter, GROUP).next().is_none() {
        return Ok(None);
    }
    // The filter's own paths first, then the groups in order: the first that matches decides.
    for (kind, path) in &paths {
        if is_substituted(path) || pattern_matches(*kind, &text(path), &url.path)? {
            return Ok(None);
        }
    }
    let groups: Vec<UrlGroup> = cx.kids(filter, GROUP).map(|g| UrlGroup::new(cx, g)).collect();
    for group in &groups {
        if group.matches(url)? {
            return Ok(if group.allow { None } else { Some(format!("matched exclusion rule {}", group.describe())) });
        }
    }
    let mut list = String::new();
    for (kind, path) in &paths {
        list.push_str("path ");
        list.push_str(&describe_path(*kind, path));
        list.push_str(", ");
    }
    for group in &groups {
        list.push_str(&group.describe());
        list.push_str(", ");
    }
    if list.ends_with(", ") {
        list.truncate(list.len() - 2);
    }
    let mut message = format!("did not match {list}");
    let upper = |filters: &[(usize, Value)]| filters.iter().any(|(_, v)| !is_substituted(v) && any_upper(v));
    if upper(&paths) || groups.iter().any(|g| upper(&g.paths) || upper(&g.queries) || upper(&g.fragments)) || url.path.chars().any(is_upper_unit) {
        message.push_str(" Note that matching is case sensitive.");
    }
    Ok(Some(message))
}

const PATTERN_TYPES: [&str; 5] = ["LITERAL", "PREFIX", "GLOB", "ADVANCED_GLOB", "SUFFIX"];

/// `Path.toString`.
fn describe_path(kind: usize, value: &[u8]) -> String {
    format!("{} {}", ["literal", "prefix", "glob", "advanced", "suffix"][kind], text(value))
}

/// A `<uri-relative-filter-group>` as a test URL meets it.
struct UrlGroup<'a> {
    allow: bool,
    paths: Vec<(usize, Value<'a>)>,
    queries: Vec<(usize, Value<'a>)>,
    fragments: Vec<(usize, Value<'a>)>,
}

impl<'a> UrlGroup<'a> {
    fn new<R: Resources>(cx: &Cx<'_, 'a, R>, group: u32) -> UrlGroup<'a> {
        UrlGroup {
            allow: cx.attr(group, b"allow").is_none_or(|v| &*v == b"true"),
            paths: cx.patterns(group, &PATHS),
            queries: cx.patterns(group, &QUERIES),
            fragments: cx.patterns(group, &FRAGMENTS),
        }
    }
    /// Every filter of the group must match its part of the URL.
    fn matches(&self, url: &Url) -> Result<bool, Thrown> {
        for (kind, path) in &self.paths {
            if !(is_substituted(path) || pattern_matches(*kind, &text(path), &url.path)?) {
                return Ok(false);
            }
        }
        for (kind, query) in &self.queries {
            if is_substituted(query) {
                continue;
            }
            let Some(url_query) = &url.query else { return Ok(false) };
            let pattern = Pattern::new(*kind, &text(query))?;
            // Parameters are separated by `&` or, if there is none, by `;`; one must match.
            let mut parameters = split_amp(url_query);
            if parameters.len() == 1 {
                parameters = url_query.split(';').collect();
            }
            let mut any = false;
            for parameter in parameters {
                if pattern.matches(&url_decode(parameter)?) {
                    any = true;
                    break;
                }
            }
            if !any {
                return Ok(false);
            }
        }
        for (kind, fragment) in &self.fragments {
            if is_substituted(fragment) {
                continue;
            }
            let Some(url_fragment) = &url.fragment else { return Ok(false) };
            if !Pattern::new(*kind, &text(fragment))?.matches(&url_decode(url_fragment)?) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `UriRelativeFilterGroup.toString`.
    fn describe(&self) -> String {
        let mut s = format!("UriRelativeFilterGroup {{ allow = {}, uri_filters = ", self.allow);
        for (kind, path) in &self.paths {
            s.push_str(&describe_path(*kind, path));
            s.push_str(", ");
        }
        for (part, filters) in [("QUERY", &self.queries), ("FRAGMENT", &self.fragments)] {
            for (kind, value) in filters {
                s.push_str(&format!("UriRelativeFilter {{ uriPart = {part}, patternType = {}, filter = {} }}, ", PATTERN_TYPES[*kind], text(value)));
            }
        }
        if s.ends_with(", ") {
            s.truncate(s.len() - 2);
        }
        s.push_str(" }");
        s
    }
}

/// Kotlin's `split("&amp;", "&")`.
fn split_amp(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'&' {
            parts.push(&s[start..i]);
            i += if s[i..].starts_with("&amp;") { 5 } else { 1 };
            start = i;
        } else {
            i += 1;
        }
    }
    parts.push(&s[start..]);
    parts
}

/// `URLDecoder.decode(s, UTF_8)` over UTF-16 units: each run of `%xx` escapes is decoded as
/// UTF-8 on its own, and it throws on a `%` that two units `Integer.parseInt(…, 16)` reads do not
/// follow (any script's decimal digits and full-width letters count; a sign is read too: `%+5`
/// is 5, `%-0` is 0, `%-5` is refused as negative).
fn url_decode(s: &str) -> Result<String, Thrown> {
    if !s.contains(['%', '+']) {
        return Ok(s.to_string());
    }
    let units: Vec<u16> = s.encode_utf16().collect();
    let n = units.len();
    let percent = b'%' as u16;
    let mut out: Vec<u16> = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let c = units[i];
        if c == b'+' as u16 {
            out.push(b' ' as u16);
            i += 1;
        } else if c == percent {
            let mut bytes = Vec::new();
            while i + 2 < n && units[i] == percent {
                let v = java_parse_int(&units[i + 1..i + 3], 16).map_err(|_| Thrown)?;
                if v < 0 {
                    return Err(Thrown);
                }
                bytes.push(v as u8);
                i += 3;
            }
            // An incomplete escape at the end.
            if i < n && units[i] == percent {
                return Err(Thrown);
            }
            out.extend(String::from_utf8_lossy(&bytes).encode_utf16());
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(String::from_utf16_lossy(&out))
}

fn pattern_matches(kind: usize, pattern: &str, s: &str) -> Result<bool, Thrown> {
    Ok(Pattern::new(kind, pattern)?.matches(s))
}

// --- AndroidPatternMatcher --------------------------------------------------------------------

// The parsed form of an advanced pattern: a character, or one of these.
const SET_START: i32 = -1;
const SET_INVERSE_START: i32 = -2;
const SET_STOP: i32 = -3;
const ANY: i32 = -4;
const RANGE_START: i32 = -5;
const RANGE_STOP: i32 = -6;
const ZERO_OR_MORE: i32 = -7;
const ONE_OR_MORE: i32 = -8;

/// lint's copy of `android.os.PatternMatcher`, statement for statement where the result depends
/// on it, over UTF-16 units as Java's strings are.
struct Pattern {
    kind: usize,
    pattern: Vec<u16>,
    parsed: Vec<i32>,
}

impl Pattern {
    /// Fails where the constructor throws: an advanced pattern that does not parse.
    fn new(kind: usize, pattern: &str) -> Result<Pattern, Thrown> {
        let pattern: Vec<u16> = pattern.encode_utf16().collect();
        let parsed = if kind == ADVANCED { parse_advanced(&pattern)? } else { Vec::new() };
        Ok(Pattern { kind, pattern, parsed })
    }

    fn matches(&self, s: &str) -> bool {
        let m: Vec<u16> = s.encode_utf16().collect();
        match self.kind {
            LITERAL => self.pattern == m,
            PREFIX => m.starts_with(&self.pattern),
            GLOB => match_glob(&self.pattern, &m),
            ADVANCED => match_advanced(&self.parsed, &m),
            _ => m.ends_with(&self.pattern),
        }
    }
}

/// `matchGlobPattern`: `*` repeats the character before it, `.` is any character, `\` escapes.
fn match_glob(pattern: &[u16], m: &[u16]) -> bool {
    let np = pattern.len();
    if np == 0 {
        return m.is_empty();
    }
    let nm = m.len();
    let at = |ip: usize| if ip < np { pattern[ip] } else { 0 };
    let (mut ip, mut im) = (0, 0);
    let mut next = pattern[0];
    while ip < np && im < nm {
        let mut c = next;
        ip += 1;
        next = at(ip);
        let escaped = c == (b'\\' as u16);
        if escaped {
            c = next;
            ip += 1;
            next = at(ip);
        }
        if next == (b'*' as u16) {
            if !escaped && c == (b'.' as u16) {
                if ip >= np - 1 {
                    // `.*` at the end: the rest matches whatever it is.
                    return true;
                }
                ip += 1;
                next = pattern[ip];
                // Everything up to the next character of the pattern.
                if next == (b'\\' as u16) {
                    ip += 1;
                    next = at(ip);
                }
                loop {
                    if m[im] == next {
                        break;
                    }
                    im += 1;
                    if im >= nm {
                        break;
                    }
                }
                if im == nm {
                    return false;
                }
                ip += 1;
                next = at(ip);
                im += 1;
            } else {
                // Only the character before the `*`.
                loop {
                    if m[im] != c {
                        break;
                    }
                    im += 1;
                    if im >= nm {
                        break;
                    }
                }
                ip += 1;
                next = at(ip);
            }
        } else {
            if c != (b'.' as u16) && m[im] != c {
                return false;
            }
            im += 1;
        }
    }
    if ip >= np && im >= nm {
        return true;
    }
    // The string is used up, and what is left of the pattern is `.*`.
    np >= 2 && ip == np - 2 && pattern[ip] == (b'.' as u16) && pattern[ip + 1] == (b'*' as u16)
}

/// `parseAndVerifyAdvancedPattern`.
fn parse_advanced(pattern: &[u16]) -> Result<Vec<i32>, Thrown> {
    const MAX_PATTERN_STORAGE: usize = 2048;
    let lp = pattern.len();
    let at = |i: usize| pattern.get(i).copied().ok_or(Thrown);
    let is_modifier = |t: i32| matches!(t, ONE_OR_MORE | ZERO_OR_MORE | RANGE_STOP | RANGE_START);
    let mut out: Vec<i32> = Vec::new();
    let mut ip = 0;
    let (mut in_set, mut in_range, mut in_char_class) = (false, false, false);
    while ip < lp {
        if out.len() > MAX_PATTERN_STORAGE - 3 {
            return Err(Thrown);
        }
        let mut c = pattern[ip];
        let mut add = false;
        match char::from_u32(c as u32).unwrap_or('\0') {
            '[' => {
                if in_set {
                    add = true;
                } else {
                    if at(ip + 1)? == b'^' as u16 {
                        out.push(SET_INVERSE_START);
                        ip += 1;
                    } else {
                        out.push(SET_START);
                    }
                    ip += 1;
                    in_set = true;
                    continue;
                }
            }
            ']' => {
                if !in_set {
                    add = true;
                } else {
                    if matches!(out.last(), Some(&SET_START | &SET_INVERSE_START)) {
                        return Err(Thrown);
                    }
                    out.push(SET_STOP);
                    in_set = false;
                    in_char_class = false;
                }
            }
            '{' => {
                if !in_set {
                    if out.last().is_none_or(|&t| is_modifier(t)) {
                        return Err(Thrown);
                    }
                    out.push(RANGE_START);
                    ip += 1;
                    in_range = true;
                }
            }
            '}' => {
                if in_range {
                    out.push(RANGE_STOP);
                    in_range = false;
                }
            }
            '*' | '+' => {
                if !in_set {
                    if out.last().is_none_or(|&t| is_modifier(t)) {
                        return Err(Thrown);
                    }
                    out.push(if c == b'*' as u16 { ZERO_OR_MORE } else { ONE_OR_MORE });
                }
            }
            '.' => {
                if !in_set {
                    out.push(ANY);
                }
            }
            '\\' => {
                ip += 1;
                c = at(ip)?;
                add = true;
            }
            _ => add = true,
        }
        if in_set {
            if in_char_class {
                out.push(c as i32);
                in_char_class = false;
            } else if ip + 2 < lp && pattern[ip + 1] == b'-' as u16 && pattern[ip + 2] != b']' as u16 {
                // The low end of a range of characters.
                in_char_class = true;
                out.push(c as i32);
                ip += 1;
            } else {
                // One character: a range from itself to itself.
                out.push(c as i32);
                out.push(c as i32);
            }
        } else if in_range {
            let end = pattern[ip.min(lp)..].iter().position(|&ch| ch == b'}' as u16).map(|i| i + ip).ok_or(Thrown)?;
            let range = &pattern[ip..end];
            let int = |s: &[u16]| java_parse_int(s, 10).map_err(|_| Thrown);
            let (min, max) = match range.iter().position(|&ch| ch == b',' as u16) {
                None => {
                    let n = int(range)?;
                    (n, n)
                }
                Some(comma) => {
                    let min = int(&range[..comma])?;
                    let max = if comma == range.len() - 1 { i32::MAX } else { int(&range[comma + 1..])? };
                    (min, max)
                }
            };
            if min > max {
                return Err(Thrown);
            }
            out.push(min);
            out.push(max);
            ip = end;
            continue;
        } else if add {
            out.push(c as i32);
        }
        ip += 1;
    }
    if in_set {
        return Err(Thrown);
    }
    Ok(out)
}

/// `matchAdvancedPattern`: token by token, each as often as it can, never going back.
fn match_advanced(parsed: &[i32], m: &[u16]) -> bool {
    #[derive(Clone, Copy)]
    enum Token {
        Literal,
        Any,
        Set,
        InverseSet,
    }
    let (lp, lm) = (parsed.len(), m.len());
    let (mut ip, mut im) = (0, 0);
    while ip < lp {
        let (token, set_start, set_end);
        match parsed[ip] {
            ANY => {
                token = Token::Any;
                (set_start, set_end) = (0, 0);
                ip += 1;
            }
            start @ (SET_START | SET_INVERSE_START) => {
                token = if start == SET_START { Token::Set } else { Token::InverseSet };
                set_start = ip + 1;
                ip += 1;
                while ip < lp && parsed[ip] != SET_STOP {
                    ip += 1;
                }
                set_end = ip - 1;
                ip += 1;
            }
            _ => {
                token = Token::Literal;
                (set_start, set_end) = (ip, ip);
                ip += 1;
            }
        }
        let (min, max) = if ip >= lp {
            (1, 1)
        } else {
            match parsed[ip] {
                ZERO_OR_MORE => {
                    ip += 1;
                    (0, i32::MAX)
                }
                ONE_OR_MORE => {
                    ip += 1;
                    (1, i32::MAX)
                }
                RANGE_START => {
                    let range = (parsed[ip + 1], parsed[ip + 2]);
                    ip += 4;
                    range
                }
                _ => (1, 1),
            }
        };
        if min > max {
            return false;
        }
        let mut matched = 0;
        while matched < max && im + (matched as usize) < lm {
            let ch = m[im + matched as usize] as i32;
            // The set's entries are pairs, the low and the high end of a range.
            let in_set = || (set_start..set_end).step_by(2).any(|i| ch >= parsed[i] && ch <= parsed[i + 1]);
            let ok = match token {
                Token::Any => true,
                Token::Set => in_set(),
                Token::InverseSet => !in_set(),
                Token::Literal => ch == parsed[set_start],
            };
            if !ok {
                break;
            }
            matched += 1;
        }
        if matched < min {
            return false;
        }
        im += matched as usize;
    }
    ip >= lp && im >= lm
}

// --- java.net.URL -----------------------------------------------------------------------------

/// What `URL(spec)` makes of a test URL.
struct Url {
    protocol: String,
    host: String,
    port: i32,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

enum Malformed {
    /// `MalformedURLException.getMessage()`.
    Message(String),
    /// A protocol the JDK has a handler of its own for (`jar:`, `mailto:`, `jrt:`, `jmod:`),
    /// which parses in its own way; greenlight says nothing about such a test URL.
    NotModelled(String),
}

impl Url {
    /// `java.net.URL(String)` and `URLStreamHandler.parseURL`, for the protocols whose handlers
    /// use the latter as it is.
    fn parse(original: &str) -> Result<Url, Malformed> {
        let message = |m: String| Malformed::Message(m);
        let b = original.as_bytes();
        let mut limit = b.len();
        while limit > 0 && b[limit - 1] <= b' ' {
            limit -= 1;
        }
        let mut start = 0;
        while start < limit && b[start] <= b' ' {
            start += 1;
        }
        if b.len() >= start + 4 && b[start..start + 4].eq_ignore_ascii_case(b"url:") {
            start += 4;
        }
        let mut protocol = None;
        if !(start < b.len() && b[start] == b'#') {
            let mut i = start;
            while i < limit && b[i] != b'/' {
                if b[i] == b':' {
                    // `isValidProtocol`, after lower-casing: `Character.isLetter` and
                    // `isLetterOrDigit` of UTF-16 units (a character outside the BMP is two
                    // surrogates, neither).
                    let s = original[start..i].to_lowercase();
                    let bmp = |c: char| (c as u32) < 0x10000;
                    let mut chars = s.chars();
                    if chars.next().is_some_and(|c| bmp(c) && java::is_letter(c)) && chars.all(|c| (bmp(c) && java::is_letter_or_digit(c)) || matches!(c, '.' | '+' | '-')) {
                        protocol = Some(s);
                        start = i + 1;
                    }
                    break;
                }
                i += 1;
            }
        }
        let Some(protocol) = protocol else { return Err(message(format!("no protocol: {original}"))) };
        match protocol.as_str() {
            "http" | "https" | "ftp" | "file" => {}
            "jar" | "mailto" | "jrt" | "jmod" => return Err(Malformed::NotModelled(protocol)),
            _ => return Err(message(format!("unknown protocol: {protocol}"))),
        }
        let mut fragment = None;
        if let Some(i) = original[start..].find('#').map(|i| i + start) {
            fragment = Some(original[i + 1..limit.max(i + 1)].to_string());
            limit = i;
        }

        // parseURL
        let mut spec = original;
        let mut query = None;
        if start < limit {
            if let Some(q) = spec.find('?') {
                if q < limit {
                    query = Some(spec[q + 1..limit].to_string());
                    limit = q;
                    spec = &spec[..q];
                }
            }
        }
        let sb = spec.as_bytes();
        let mut host = "";
        let mut port = -1;
        let mut authority = None;
        let unc = start + 4 <= limit && &sb[start..start + 4] == b"////";
        if !unc && start + 2 <= limit && &sb[start..start + 2] == b"//" {
            start += 2;
            let mut i = spec[start..].find('/').map(|i| i + start).filter(|&i| i <= limit);
            if i.is_none() {
                i = spec[start..].find('?').map(|i| i + start).filter(|&i| i <= limit);
            }
            let i = i.unwrap_or(limit);
            let auth = &spec[start..i];
            authority = Some(auth);
            let mut server = Some(auth);
            if let Some(at) = auth.find('@') {
                // More than one `@`: not a server-based authority.
                server = if auth.rfind('@') != Some(at) { None } else { Some(&auth[at + 1..]) };
            }
            if let Some(h) = server {
                host = h;
                if h.starts_with('[') {
                    // An IPv6 address in brackets (`indexOf(']') > 2`, in UTF-16 units).
                    let Some(end) = h.find(']').filter(|&end| h[..end].encode_utf16().count() > 2) else { return Err(message(format!("Invalid authority field: {auth}"))) };
                    host = &h[..=end];
                    let address: Vec<u16> = h[1..end].encode_utf16().collect();
                    if !is_ipv6_literal(&address) {
                        return Err(message(format!("Invalid host: {host}")));
                    }
                    if h.len() > end + 1 {
                        if h.as_bytes()[end + 1] != b':' {
                            return Err(message(format!("Invalid authority field: {auth}")));
                        }
                        if h.len() > end + 2 {
                            port = parse_port(&h[end + 2..]).map_err(message)?;
                        }
                    }
                } else if let Some(colon) = h.find(':') {
                    if h.len() > colon + 1 {
                        port = parse_port(&h[colon + 1..]).map_err(message)?;
                    }
                    host = &h[..colon];
                }
            }
            if port < -1 {
                return Err(message(format!("Invalid port number :{port}")));
            }
            start = i;
        }
        let mut path = String::new();
        if start < limit {
            if sb[start] != b'/' && authority.is_some() {
                path.push('/');
            }
            path.push_str(&spec[start..limit]);
        }
        // (The handler tidies `/./` and `/../` away only in a path relative to a context URL.)
        Ok(Url { protocol, host: host.to_string(), port, path, query, fragment })
    }
}

/// `Integer.parseInt(host, from, to, 10)` (never empty here), with the message of the exception
/// it throws (`NumberFormatException.forCharSequence`: the index in UTF-16 units).
fn parse_port(s: &str) -> Result<i32, String> {
    let units: Vec<u16> = s.encode_utf16().collect();
    java_parse_int(&units, 10).map_err(|i| format!("Error at index {i} in: \"{s}\""))
}

/// `IPAddressUtil.isIPv6LiteralAddress` (`textToNumericFormatV6` of JDK 21, whose digits are
/// ASCII ones): groups of any number of hex digits worth at most `0xffff`, one `::`, an optional
/// dotted IPv4 tail, and an optional `%scope` that is not empty.
fn is_ipv6_literal(src: &[u16]) -> bool {
    const ADDRESS: usize = 16;
    let unit = |c: u8| c as u16;
    let hex = |c: u16| -> Option<u32> {
        match c {
            0x30..=0x39 => Some(c as u32 - 0x30),
            0x41..=0x46 => Some(c as u32 - 0x41 + 10),
            0x61..=0x66 => Some(c as u32 - 0x61 + 10),
            _ => None,
        }
    };
    if src.len() < 2 {
        return false;
    }
    let pc = src.iter().position(|&c| c == unit(b'%'));
    if pc == Some(src.len() - 1) {
        return false;
    }
    let len = pc.unwrap_or(src.len());
    let mut colonp: Option<usize> = None;
    let (mut i, mut j) = (0, 0);
    // A leading `::`.
    if src[0] == unit(b':') {
        i = 1;
        if src[1] != unit(b':') {
            return false;
        }
    }
    let mut curtok = i;
    let mut saw_xdigit = false;
    let mut val: u32 = 0;
    while i < len {
        let ch = src[i];
        i += 1;
        if let Some(v) = hex(ch) {
            val = (val << 4) | v;
            if val > 0xffff {
                return false;
            }
            saw_xdigit = true;
            continue;
        }
        if ch == unit(b':') {
            curtok = i;
            if !saw_xdigit {
                if colonp.is_some() {
                    return false;
                }
                colonp = Some(j);
                continue;
            } else if i == len {
                return false;
            }
            if j + 2 > ADDRESS {
                return false;
            }
            j += 2;
            saw_xdigit = false;
            val = 0;
            continue;
        }
        if ch == unit(b'.') && j + 4 <= ADDRESS {
            let ia4 = &src[curtok..len];
            if ia4.iter().filter(|&&c| c == unit(b'.')).count() != 3 || !is_ipv4_literal(ia4) {
                return false;
            }
            j += 4;
            saw_xdigit = false;
            break;
        }
        return false;
    }
    if saw_xdigit {
        if j + 2 > ADDRESS {
            return false;
        }
        j += 2;
    }
    if colonp.is_some() {
        if j == ADDRESS {
            return false;
        }
        j = ADDRESS;
    }
    j == ADDRESS
}

/// `IPAddressUtil.textToNumericFormatV4(…) != null`, with ASCII digits.
fn is_ipv4_literal(src: &[u16]) -> bool {
    if src.is_empty() || src.len() > 15 {
        return false;
    }
    let mut value: i64 = 0;
    let mut byte = 0;
    let mut new_octet = true;
    for &c in src {
        if c == b'.' as u16 {
            if new_octet || value > 0xff || byte == 3 {
                return false;
            }
            byte += 1;
            value = 0;
            new_octet = true;
        } else {
            let Some(digit) = (c as u8 as char).to_digit(10).filter(|_| c < 0x80) else { return false };
            value = value * 10 + digit as i64;
            new_octet = false;
        }
    }
    !new_octet && value < 1i64 << ((4 - byte) * 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn esc(s: &str) -> String {
        String::from_utf8(escaped(Cow::Borrowed(s.as_bytes())).into_owned()).unwrap()
    }

    #[test]
    fn escapes_as_xml_utils() {
        assert_eq!(esc("plain"), "plain");
        assert_eq!(esc("a&b"), "a&amp;b");
        // Entities left in the DOM value are decoded a second time first.
        assert_eq!(esc("a&amp;b"), "a&amp;b");
        assert_eq!(esc("it's \"x\" <y>"), "it&apos;s &quot;x&quot; &lt;y>");
        assert_eq!(esc("]]>"), "]]&gt;");
        assert_eq!(esc("a\nb"), "a&#xA;b");
    }

    #[test]
    fn query_and_fragment_as_kotlin_splits() {
        assert!(has_query_or_fragment(b"/a?x=1"));
        assert!(has_query_or_fragment(b"/a#frag"));
        assert!(!has_query_or_fragment(b"/a?"));
        assert!(!has_query_or_fragment(b"/a?x?y"));
        assert!(!has_query_or_fragment(b"/a?&amp;&amp;"));
        assert!(has_query_or_fragment(b"/a?&amp;b"));
    }

    #[test]
    fn numbers_as_java() {
        assert_eq!(parse_int("8080"), Some(8080));
        assert_eq!(parse_int("+1"), Some(1));
        assert_eq!(parse_int("\u{0668}\u{0660}"), Some(80));
        assert_eq!(parse_int("0x50"), None);
        assert_eq!(parse_int(""), None);
    }

    #[test]
    fn integers_by_utf16_units() {
        let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        assert_eq!(parse_int("\u{1D7D6}\u{1D7CE}"), None);
        assert_eq!(java_parse_int(&units("-0"), 16), Ok(0));
        assert_eq!(java_parse_int(&units("\u{FF21}\u{0661}"), 16), Ok(0xA1));
        assert_eq!(java_parse_int(&units("8\u{1D7CE}"), 10), Err(1));
        assert!(matches!(Url::parse("https://h:\u{0668}\u{0660}/"), Ok(u) if u.port == 80));
    }

    #[test]
    fn ipv6_as_the_jdk() {
        let v6 = |s: &str| is_ipv6_literal(&s.encode_utf16().collect::<Vec<u16>>());
        assert!(v6("::1") && v6("::01234") && v6("::1.2.3.04") && v6("::1%eth0") && v6("::ffff:1.2.3.4"));
        assert!(!v6("::1%") && !v6("::\u{0661}") && !v6("1.2.3.4") && !v6("1::2::3") && !v6(":1") && !v6("1:"));
    }

    #[test]
    fn decodes_as_url_decoder() {
        assert_eq!(url_decode("a%+41%-0b+").ok().as_deref(), Some("a\u{4}1\0b "));
        assert_eq!(url_decode("%\u{0662}\u{0661}").ok().as_deref(), Some("!"));
        assert!(url_decode("%-5").is_err() && url_decode("%4").is_err() && url_decode("%41%").is_err());
    }

    #[test]
    fn glob_counts_utf16_units() {
        let p = Pattern::new(GLOB, "/\u{1F600}.").ok().unwrap();
        assert!(p.matches("/\u{1F600}z"));
        assert!(!p.matches("/\u{1F600}"));
    }

    #[test]
    fn urls_as_java() {
        let Ok(u) = Url::parse("https://example.com:8080/a/b?q=1#f") else { panic!() };
        assert_eq!((u.protocol.as_str(), u.host.as_str(), u.port, u.path.as_str()), ("https", "example.com", 8080, "/a/b"));
        assert_eq!((u.query.as_deref(), u.fragment.as_deref()), (Some("q=1"), Some("f")));
        assert!(matches!(Url::parse("example.com"), Err(Malformed::Message(m)) if m == "no protocol: example.com"));
        assert!(matches!(Url::parse("myapp://x"), Err(Malformed::Message(m)) if m == "unknown protocol: myapp"));
    }
}
