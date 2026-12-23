//! lint's `SecurityDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/SecurityDetector.java`.
//! Issues:
//! - ExportedContentProvider: Content provider does not require permission (xml-local)
//! - ExportedReceiver: Receiver does not require permission (xml-local)
//! - ExportedService: Exported service does not require permission (xml-local)
//! - GrantAllUris: Content provider shares everything (xml-local)
//! - SetWorldReadable: File.setReadable() used to make file world-readable (not ported)
//! - SetWorldWritable: File.setWritable() used to make file world-writable (not ported)
//! - WorldReadableFiles: openFileOutput() with MODE_WORLD_READABLE (kotlin-syntactic)
//! - WorldWriteableFiles: openFileOutput() with MODE_WORLD_WRITEABLE (kotlin-syntactic)
//!
//! The manifest issues. A service or receiver that says `android:exported="true"` and has no
//! permission is reported where it stands. One that is exported only by having an
//! `<intent-filter>` is reported by lint only if the main project's `targetSdkVersion` is below
//! 31 (`targetSdkLessThan(31)`): such a finding is noted as a fact and `finish` decides with
//! `main_target_sdk` (below), which says how the level is found.
//!
//! The two `MODE_WORLD_…` issues are about the name alone, wherever it is referred to: lint
//! visits every simple name reference (`USimpleNameReferenceExpression`) and compares its
//! identifier. Which `NameRef` nodes are such references was measured with lint: a name
//! expression, the name in a `$name` template, the receiver of `Name::member` and of
//! `Name::class`; not the name of a call (`MODE_WORLD_READABLE()`), of a type, of a named
//! argument or the member of a callable reference (imports, packages and labels have no
//! `NameRef`). Known gap: where a *class* has one of the two names, lint also reports calls of
//! its constructor (`MODE_WORLD_READABLE()`, `: MODE_WORLD_READABLE()`), which it tells from
//! other calls by resolving them; greenlight reports no call. Java sources are not read.

use super::types::Typed;
use crate::rules::prelude::*;
use crate::sem::ty;
use std::borrow::Cow;

pub const IMPLEMENTED: bool = true;

pub static EXPORTED_CONTENT_PROVIDER: RuleMeta = RuleMeta {
    id: "ExportedContentProvider",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static EXPORTED_RECEIVER: RuleMeta = RuleMeta {
    id: "ExportedReceiver",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static EXPORTED_SERVICE: RuleMeta = RuleMeta {
    id: "ExportedService",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static GRANT_ALL_URIS: RuleMeta = RuleMeta {
    id: "GrantAllUris",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static WORLD_READABLE_FILES: RuleMeta = RuleMeta {
    id: "WorldReadableFiles",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static WORLD_WRITEABLE_FILES: RuleMeta = RuleMeta {
    id: "WorldWriteableFiles",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static SET_WORLD_READABLE: RuleMeta = RuleMeta {
    id: "SetWorldReadable",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static SET_WORLD_WRITABLE: RuleMeta = RuleMeta {
    id: "SetWorldWritable",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &EXPORTED_CONTENT_PROVIDER,
    &EXPORTED_RECEIVER,
    &EXPORTED_SERVICE,
    &GRANT_ALL_URIS,
    &WORLD_READABLE_FILES,
    &WORLD_WRITEABLE_FILES,
    &SET_WORLD_READABLE,
    &SET_WORLD_WRITABLE,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A service (`n` = 0) or receiver (`n` = 1) exported only by its `<intent-filter>`, at its
/// name.
const IMPLICITLY_EXPORTED: u16 = 1;

/// A name in an annotation's arguments, held until the annotation is known to resolve: `a` the
/// annotation's type as written, `b` the fully qualified names it can be (`\n`-separated), `n`
/// bit 0 for `MODE_WORLD_WRITEABLE`, bit 1 when only the first name counts (an explicit import or
/// a qualified name).
const ANNOTATION_ARGUMENT: u16 = 2;

const READABLE_MESSAGE: &str = "Using `MODE_WORLD_READABLE` when creating files can be risky, review carefully";
const WRITEABLE_MESSAGE: &str = "Using `MODE_WORLD_WRITEABLE` when creating files can be risky, review carefully";
const SERVICE_MESSAGE: &str = "Exported service does not require permission";
const RECEIVER_MESSAGE: &str = "Exported receiver does not require permission";

#[derive(Default)]
pub struct Check;

fn is_java_io_file(cx: &mut Typed, owner: &str) -> bool {
    owner == "java.io.File"
        || cx.sem.lin(owner).items.iter().any(|t| ty::fq_of(t) == Some("java.io.File"))
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        let Some(callee_node) = tree.first_child(call).filter(|&c| tree.k(c) == K::NameRef) else {
            return;
        };
        let (meta, msg) = match f.text_str(callee_node).trim_matches('`') {
            "setReadable" => (&SET_WORLD_READABLE, "Setting file permissions to world-readable can be risky, review carefully"),
            "setWritable" => (&SET_WORLD_WRITABLE, "Setting file permissions to world-writable can be risky, review carefully"),
            _ => return,
        };
        let Some(arg_list) = tree.child(call, K::ValueArgumentList) else { return };
        let args: Vec<u32> = tree
            .children(arg_list)
            .filter(|&c| tree.k(c) == K::ValueArgument)
            .filter_map(|a| tree.children(a).filter(|&c| tree.k(c) != K::ValueArgumentName).last())
            .collect();
        if args.len() != 2 {
            return;
        }
        if tree.k(args[0]) != K::BoolConst || f.text_str(args[0]).trim() != "true" {
            return;
        }
        if tree.k(args[1]) != K::BoolConst || f.text_str(args[1]).trim() != "false" {
            return;
        }
        let Some(true) = cx.for_all_callees(call, |cx, callee| Some(is_java_io_file(cx, &callee.sig.owner))) else {
            return;
        };
        let site = match tree.parent_of(call) {
            Some(p) if tree.k(p) == K::DotQualified && tree.last_child(p) == Some(call) => p,
            _ => call,
        };
        out.report(meta, site, f.span(site).0, msg);
    }

    // --- Kotlin: MODE_WORLD_READABLE, MODE_WORLD_WRITEABLE ---------------------------------

    fn kinds(&self) -> &'static [K] {
        &[K::NameRef]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        // Called for every name in every file: the length rules out nearly all of them.
        let (start, end) = f.span(n);
        if !(19..=22).contains(&(end - start)) {
            return;
        }
        let mut name = &f.src[start as usize..end as usize];
        if name[0] == b'`' {
            // The identifier is compared without its backticks, and reported with them.
            name = &name[1..name.len() - 1];
        }
        let (issue, message) = match name {
            b"MODE_WORLD_WRITEABLE" => (&WORLD_WRITEABLE_FILES, WRITEABLE_MESSAGE),
            b"MODE_WORLD_READABLE" => (&WORLD_READABLE_FILES, READABLE_MESSAGE),
            _ => return,
        };
        if let Some(parent) = f.tree.parent_of(n) {
            let skip = match f.tree.k(parent) {
                // A type's name is not an expression; nor is a named argument's name.
                K::UserType | K::ValueArgumentName => true,
                // A call's name is its method identifier, not a reference of its own.
                K::Call => f.tree.first_child(parent) == Some(n),
                // `receiver::member`: the member is not a simple reference, the receiver is.
                K::CallableRef => f.tree.last_child(parent) == Some(n),
                _ => false,
            };
            if skip {
                return;
            }
        }
        match in_annotation(f, n) {
            Annotation::No => out.report(issue, n, start, message),
            Annotation::Skip => {}
            Annotation::Held(entry) => {
                // Reported in `finish` if the annotation is one of the project's classes.
                let (name, candidates, explicit) = annotation_candidates(f, entry);
                out.fact(ANNOTATION_ARGUMENT, n, start, &name, &candidates, b"", u64::from(std::ptr::eq(issue, &WORLD_WRITEABLE_FILES)) | u64::from(explicit) << 1);
            }
        }
    }

    // --- the manifest -----------------------------------------------------------------------

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["service", "receiver", "provider", "grant-uri-permission"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        match f.name(e) {
            b"service" => {
                let Some(explicit) = exported_without_permission(f, e) else { return };
                if is_wearable_listener_service(f, e) {
                    return;
                }
                let at = f.elem(e).name_start;
                if explicit {
                    out.report(&EXPORTED_SERVICE, e, at, SERVICE_MESSAGE);
                } else {
                    out.fact(IMPLICITLY_EXPORTED, e, at, b"", b"", b"", 0);
                }
            }
            b"receiver" => {
                let Some(explicit) = exported_without_permission(f, e) else { return };
                if is_standard_receiver(f, e) {
                    return;
                }
                let at = f.elem(e).name_start;
                if explicit {
                    out.report(&EXPORTED_RECEIVER, e, at, RECEIVER_MESSAGE);
                } else {
                    out.fact(IMPLICITLY_EXPORTED, e, at, b"", b"", b"", 1);
                }
            }
            b"provider" => provider(f, e, out),
            _ => {
                // <grant-uri-permission>, wherever it is.
                for local in [&b"path"[..], b"pathPrefix", b"pathPattern"] {
                    if let Some(a) = f.attr_uri(e, ANDROID_URI, local) {
                        if *f.value(a) == *b"/" {
                            out.report_attr(&GRANT_ALL_URIS, e, a, "Content provider shares everything; this is potentially dangerous");
                        }
                    }
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        for fact in p.own(ANNOTATION_ARGUMENT) {
            let mut candidates = p.s(fact.b).split(|&b| b == b'\n');
            let resolved = if fact.n & 2 != 0 {
                candidates.next().is_some_and(|fq| declares_class(p, fact.file, fq))
            } else {
                candidates.any(|fq| declares_class(p, fact.file, fq))
            };
            if resolved {
                if fact.n & 1 != 0 {
                    out.report(&WORLD_WRITEABLE_FILES, fact, WRITEABLE_MESSAGE);
                } else {
                    out.report(&WORLD_READABLE_FILES, fact, READABLE_MESSAGE);
                }
            }
        }
        for fact in p.own(IMPLICITLY_EXPORTED) {
            // Implicitly exported: only an issue if targetSdkVersion < 31.
            if !main_target_sdk(p, fact.file).is_some_and(|target| target < 31) {
                continue;
            }
            if fact.n == 1 {
                out.report(&EXPORTED_RECEIVER, fact, RECEIVER_MESSAGE);
            } else {
                out.report(&EXPORTED_SERVICE, fact, SERVICE_MESSAGE);
            }
        }
    }
}

/// Where a name stands with respect to annotations.
enum Annotation {
    /// Not in an annotation's arguments.
    No,
    /// In the arguments of an annotation whose arguments lint visits if the annotation resolves.
    Held(u32),
    /// In arguments lint may not visit, whatever the annotation: not reported.
    Skip,
}

/// lint visits an annotation's arguments only where UAST keeps the annotation: it must resolve
/// (an unresolved one's arguments are never visited, measured on every position) and sit on an
/// element UAST keeps it on. Kept, whatever the annotation's targets: an annotated expression, a
/// file annotation, a function, class, object, enum entry or accessor, a parameter that is not a
/// property (of a function, constructor or setter), and a property's `@field:`, `@get:`,
/// `@set:`, `@delegate:`. Not decided here, so not reported: an annotation within a type (lint
/// never visits those), on a property or constructor property without such a target (dropped
/// where the annotation may apply to the property: its `@Target` decides), on a local variable,
/// loop variable or destructuring entry, on a type alias, and an annotation nested in another.
fn in_annotation(f: &KtFile, n: u32) -> Annotation {
    let t = &f.tree;
    let mut nested = false;
    let mut cur = n;
    let entry = loop {
        let Some(p) = t.parent_of(cur) else { return Annotation::No };
        match t.k(p) {
            K::AnnotationEntry => break p,
            K::Call => nested = true,
            K::Block | K::Lambda | K::ClassBody | K::File | K::Fun | K::Property | K::Class | K::ObjectDeclaration | K::Script => return Annotation::No,
            _ => {}
        }
        cur = p;
    };
    if nested {
        return Annotation::Skip;
    }
    let Some(mut parent) = t.parent_of(entry) else { return Annotation::Skip };
    if t.k(parent) == K::Annotation {
        // `@[A(x) B]`.
        let Some(up) = t.parent_of(parent) else { return Annotation::Skip };
        parent = up;
    }
    let kept = match t.k(parent) {
        K::Annotated | K::FileAnnotationList => true,
        K::ModifierList => match t.parent_of(parent).map(|o| (o, t.k(o))) {
            Some((_, K::Fun | K::Class | K::ObjectDeclaration | K::EnumEntry | K::PropertyAccessor)) => true,
            Some((param, K::ValueParameter)) => {
                let property = f.tok_range(param).any(|i| matches!(f.tok(i).kind, T::Val | T::Var));
                !property
                    && t.parent_of(param).filter(|&l| t.k(l) == K::ValueParameterList).and_then(|l| t.parent_of(l)).is_some_and(|o| {
                        matches!(t.k(o), K::Fun | K::PrimaryConstructor | K::SecondaryConstructor | K::PropertyAccessor)
                    })
            }
            Some((_, K::Property)) => {
                let text = f.text(entry);
                [&b"@field:"[..], b"@get:", b"@set:", b"@delegate:"].iter().any(|target| text.starts_with(target))
            }
            _ => false,
        },
        _ => false,
    };
    if kept {
        Annotation::Held(entry)
    } else {
        Annotation::Skip
    }
}

/// An annotation's type as written, the fully qualified names it may resolve to (an explicit
/// import's, or the file's package's then each `*` import's), and whether the first is the only
/// one.
fn annotation_candidates(f: &KtFile, entry: u32) -> (Vec<u8>, Vec<u8>, bool) {
    let name = f.tree.child(entry, K::TypeReference).map_or(&b""[..], |r| f.text(r)).to_vec();
    if name.is_empty() || name.iter().any(|&b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'.')) {
        // Generic, backticked or not a plain name: nothing to match.
        return (name, Vec::new(), true);
    }
    let first = name.split(|&b| b == b'.').next().unwrap_or(&name);
    let rest = &name[first.len()..];
    if let Some(import) = imports(f).find(|i| !i.star && i.local_name() == first) {
        let mut fq = import.path.to_vec();
        fq.extend_from_slice(rest);
        return (name, fq, true);
    }
    if !rest.is_empty() {
        // `a.b.Ann`, or `Outer.Inner` of the file's package.
        let mut candidates = name.clone();
        let package = package_name(f);
        if !package.is_empty() {
            candidates.push(b'\n');
            candidates.extend_from_slice(package);
            candidates.push(b'.');
            candidates.extend_from_slice(&name);
        }
        return (name, candidates, false);
    }
    let package = package_name(f);
    let mut candidates = Vec::new();
    if !package.is_empty() {
        candidates.extend_from_slice(package);
        candidates.push(b'.');
    }
    candidates.extend_from_slice(&name);
    for import in imports(f).filter(|i| i.star) {
        candidates.push(b'\n');
        candidates.extend_from_slice(import.path);
        candidates.push(b'.');
        candidates.extend_from_slice(&name);
    }
    (name, candidates, false)
}

/// Whether the project's Kotlin code declares a class by this fully qualified name where a file
/// can see it: in the file's module or one it depends on.
fn declares_class(p: &Project, file: u32, fq: &[u8]) -> bool {
    let module = p.module(file);
    p.core(core::CLASS).iter().any(|c| {
        p.s(c.a) == fq && {
            let m = p.module(c.file);
            m == module || p.module_info.get(module as usize).is_some() && depends_on(p, module, m)
        }
    })
}

/// `element.getAttributeNS(ANDROID_URI, local)`: the decoded value, empty when absent.
fn android_value<'a>(f: &XmlFile<'a>, e: u32, local: &[u8]) -> Cow<'a, [u8]> {
    f.attr_uri(e, ANDROID_URI, local).map_or(Cow::Borrowed(&b""[..]), |a| f.value(a))
}

/// For a service or receiver: `None` if it is not exported or is protected by a permission;
/// otherwise whether it is exported explicitly (`android:exported="true"`) rather than by
/// having an `<intent-filter>`.
fn exported_without_permission(f: &XmlFile, e: u32) -> Option<bool> {
    // `getExplicitExported`: an empty value is no value; `Boolean.parseBoolean` of the rest.
    let exported = android_value(f, e, b"exported");
    let explicit = if !exported.is_empty() {
        if !exported.eq_ignore_ascii_case(b"true") {
            return None;
        }
        true
    } else {
        // `isImplicitlyExportedPreS`.
        if !f.children(e).any(|c| f.name(c) == b"intent-filter") {
            return None;
        }
        false
    };
    // `isUnprotectedByPermission`: `TODO` is what the quick fix leaves and counts as none; with
    // no permission of its own the element has the `<application>`'s. An element that is not
    // directly in `<application>` (one in `<queries>`, say) counts as protected.
    let permission = android_value(f, e, b"permission");
    let unprotected = if *permission == *b"TODO" {
        true
    } else if permission.is_empty() {
        match f.parent(e) {
            Some(app) if f.name(app) == b"application" => android_value(f, app, b"permission").is_empty(),
            _ => false,
        }
    } else {
        false
    };
    unprotected.then_some(explicit)
}

/// The `<action>`s of an element's `<intent-filter>`s.
fn actions<'f, 'a>(f: &'f XmlFile<'a>, e: u32) -> impl Iterator<Item = u32> + 'f {
    f.children(e).filter(move |&c| f.name(c) == b"intent-filter").flat_map(move |filter| f.children(filter)).filter(move |&c| f.name(c) == b"action")
}

/// A `WearableListenerService` checks its caller itself, so needs no permission.
fn is_wearable_listener_service(f: &XmlFile, e: u32) -> bool {
    actions(f, e).any(|action| {
        matches!(
            &*android_value(f, action, b"name"),
            b"com.google.android.gms.wearable.BIND_LISTENER"
                | b"com.google.android.gms.wearable.DATA_CHANGED"
                | b"com.google.android.gms.wearable.MESSAGE_RECEIVED"
                | b"com.google.android.gms.wearable.CAPABILITY_CHANGED"
                | b"com.google.android.gms.wearable.CHANNEL_EVENT"
        )
    })
}

/// A receiver of a standard Android action. Quirk: only the first `<action>` the receiver
/// declares is looked at (lint returns from inside its loop).
fn is_standard_receiver(f: &XmlFile, e: u32) -> bool {
    if *android_value(f, e, b"name") == *b"com.google.android.gms.tagmanager.InstallReferrerReceiver" {
        return true;
    }
    actions(f, e).next().is_some_and(|action| android_value(f, action, b"name").starts_with(b"android."))
}

/// An element's local name: its tag name without the prefix.
fn local_name(tag: &[u8]) -> &[u8] {
    tag.iter().position(|&b| b == b':').map_or(tag, |i| &tag[i + 1..])
}

/// `checkProvider`.
fn provider(f: &XmlFile, e: u32, out: &mut Sink) {
    // Content providers are exported by default.
    let exported = android_value(f, e, b"exported");
    if !exported.is_empty() && !exported.eq_ignore_ascii_case(b"true") {
        return;
    }
    // Any use of a permission will do; unlike services, `TODO` and the application's
    // permission are not looked at.
    if [&b"readPermission"[..], b"writePermission", b"permission"].iter().any(|local| !android_value(f, e, local).is_empty()) {
        return;
    }
    // `<provider>` in `<queries>` and other places that are not the application.
    if !f.parent(e).is_some_and(|parent| f.name(parent) == b"application") {
        return;
    }
    // `SliceDetector.isSliceProvider`. Unlike the rest of the detector, it finds the
    // `<intent-filter>`s and their `<category>`s by local name (`XmlUtils.getFirstSubTagByName`),
    // so `<x:intent-filter>` counts.
    let is_slice_provider = f.children(e).filter(|&c| local_name(f.name(c)) == b"intent-filter").any(|filter| {
        f.children(filter).any(|c| local_name(f.name(c)) == b"category" && *android_value(f, c, b"name") == *b"android.app.slice.category.SLICE")
    });
    if is_slice_provider {
        return;
    }
    // A provider that is there to remove one a library merges in.
    if f.tools_attr(e, b"node").is_some_and(|a| *f.value(a) == *b"remove") {
        return;
    }
    if f.children(e).any(|c| f.name(c) == b"path-permission") {
        return;
    }
    out.report(&EXPORTED_CONTENT_PROVIDER, e, f.elem(e).name_start, "Exported content providers can provide access to potentially sensitive data");
}

// --- the target SDK, for this check and `package_visibility` -------------------------------------

/// lint's `context.mainProject.targetSdk` for a finding in `file` (-1 where lint does not know
/// it), or `None` where greenlight cannot tell what lint would.
///
/// - lint's command-line layout (no Gradle module): what lint reads from the root manifest's
///   `<uses-sdk>` (`cli_target_sdk`), a level configured on greenlight's command line or in
///   `greenlight.toml` taking the place of the manifest's.
/// - a Gradle build: the main project is the application module that depends on the file's
///   module (lint checks a library as part of the app), else the module itself; see
///   `gradle_target_sdk`.
pub(super) fn main_target_sdk(p: &Project, file: u32) -> Option<i64> {
    let module = p.module(file);
    if p.module_info.get(module as usize).is_none() {
        return cli_target_sdk(p);
    }
    gradle_target_sdk(p, main_project(p, module))
}

/// A level lint reads from `<uses-sdk>`: `Some(n)`, `Some(-1)` for none (`AndroidVersion.DEFAULT`),
/// or `None` where greenlight cannot tell.
type Level = Option<i64>;

/// `Project.readManifest` and `getTargetSdk` in the command-line layout. lint takes the first
/// element named `uses-sdk` anywhere in the root manifest (`getElementsByTagName`) and its
/// attributes in the Android namespace, whatever their prefix. A value is read by
/// `SdkVersionUtil.getVersion`: digits are a level; anything else (` 33`, `+33`, a codename such
/// as `Tiramisu`, which is a preview of the level before) is not decided here. With no
/// `targetSdkVersion` (or an empty one) the target is the minimum, and with neither, -1.
///
/// The engine's own reading (`Config::read_manifest_sdk`) goes by the `android:` prefix and only
/// looks among the root's children, so a level the configuration holds is taken as stated on
/// greenlight's command line only where it differs from what that reading gives.
fn cli_target_sdk(p: &Project) -> Option<i64> {
    let Ok(mut src) = std::fs::read(p.root.join("AndroidManifest.xml")) else {
        let level = p.target_sdk.or(p.min_sdk_known.then_some(p.min_sdk));
        return Some(level.map_or(-1, i64::from));
    };
    let mut doc = crate::xml::XmlDoc::default();
    doc.parse_file(&mut src);
    if doc.errors != 0 {
        // lint reads nothing from a manifest it cannot parse, and reports nothing in it.
        return None;
    }
    let f = XmlFile { path: "AndroidManifest.xml", src: &src, doc: &doc, kind: XmlKind::Manifest };
    let root = f.root()?;
    // The engine's reading.
    let prefixed = f.children(root).find(|&c| f.name(c) == b"uses-sdk");
    let engine = |name: &[u8]| -> Option<u32> {
        let v = f.android(prefixed?, name).map(|a| f.value(a))?;
        std::str::from_utf8(&v).ok()?.trim().parse().ok()
    };
    // lint's.
    let uses_sdk = f.elems().find(|&e| f.name(e) == b"uses-sdk");
    let lint = |name: &[u8]| -> Option<Level> { uses_sdk.and_then(|e| f.attr_uri(e, ANDROID_URI, name)).map(|a| sdk_version(&f.value(a))) };
    let min: Level = if p.min_sdk_known && engine(b"minSdkVersion") != Some(p.min_sdk) {
        Some(i64::from(p.min_sdk))
    } else {
        lint(b"minSdkVersion").unwrap_or(Some(-1))
    };
    let target: Level = match p.target_sdk {
        Some(t) if engine(b"targetSdkVersion") != Some(t) => Some(i64::from(t)),
        _ => lint(b"targetSdkVersion").unwrap_or(Some(-1)),
    };
    match target {
        Some(-1) => min,
        t => t,
    }
}

/// `SdkVersionUtil.getVersion(value)`'s API level where it is a plain number (`-1` for an empty
/// value, which lint does not read); `None` for anything else.
fn sdk_version(value: &[u8]) -> Level {
    if value.is_empty() {
        return Some(-1);
    }
    if !value.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(value).ok()?.parse::<i32>().ok().map(i64::from)
}

/// The target SDK of a Gradle module that is lint's main project (the lint model's
/// `targetSdkVersion`): its build script's `targetSdk`. Without one, the Android Gradle plugin
/// takes the `compileSdk` (measured with `./gradlew lint` on AGP 9.6: an application or library
/// with `minSdk = 21`, `compileSdk = 35` and no `targetSdk` has 35, not its `minSdk`). Where the
/// script sets either in a way greenlight does not read (a computed value, different values in
/// different places, a convention plugin), the target configured for greenlight (`--target-sdk`)
/// stands for it, else `None`.
pub(super) fn gradle_target_sdk(p: &Project, main: u32) -> Option<i64> {
    let dir = &p.modules[main as usize];
    if let Some(t) = p.model.as_deref().and_then(|m| m.modules.iter().find(|mm| mm.dir == *dir)).and_then(|mm| mm.target_sdk) {
        return Some(i64::from(t));
    }
    let info = &p.module_info[main as usize];
    let configured = p.target_sdk.map(i64::from);
    let stated = |key: &str| {
        let mut facts = p.core(core::GRADLE_SDK).iter().filter(move |f| p.module(f.file) == main && p.str(f.a) == key);
        match facts.next() {
            None => Some(false),
            // Different values in different blocks (a flavor's, say): which one lint's variant has
            // is not decided here.
            Some(first) => facts.all(|f| f.n == first.n && p.str(f.b) == p.str(first.b)).then_some(true),
        }
    };
    let script = std::fs::read(p.root.join(dir).join("build.gradle.kts")).unwrap_or_default();
    let mentions = |word: &[u8]| script.windows(word.len()).any(|w| w == word);
    match stated("targetSdk") {
        Some(true) => return info.target_sdk.map(i64::from).or(configured),
        None => return configured,
        Some(false) if mentions(b"targetSdk") => return configured,
        Some(false) => {}
    }
    if info.kind == ModuleKind::Unknown {
        return configured;
    }
    match stated("compileSdk") {
        Some(true) if info.compile_sdk.is_some() => info.compile_sdk.map(i64::from),
        _ => configured,
    }
}

/// The application module whose build includes `module` (itself, or the one application module
/// that depends on it, directly or not); else `module`.
fn main_project(p: &Project, module: u32) -> u32 {
    if p.module_info[module as usize].kind == ModuleKind::Application {
        return module;
    }
    let mut found = None;
    for (app, info) in p.module_info.iter().enumerate() {
        if info.kind != ModuleKind::Application || !depends_on(p, app as u32, module) {
            continue;
        }
        if found.is_some() {
            return module;
        }
        found = Some(app as u32);
    }
    found.unwrap_or(module)
}

/// Whether module `from` depends on module `to`, directly or through others.
fn depends_on(p: &Project, from: u32, to: u32) -> bool {
    let mut seen = vec![false; p.module_info.len()];
    let mut stack = vec![from];
    while let Some(m) = stack.pop() {
        for &d in &p.module_info[m as usize].dependencies {
            if d == to {
                return true;
            }
            if !std::mem::replace(&mut seen[d as usize], true) {
                stack.push(d);
            }
        }
    }
    false
}
